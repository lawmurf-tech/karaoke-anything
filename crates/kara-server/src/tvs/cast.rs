//! Starts a web page on a device with Google Cast: finding the devices, and the part of the
//! protocol needed for it. Doing this on the host instead of in the browser makes it work from
//! every browser; only Chrome can cast by itself.
use crate::{
    error::{ApiResult, AppError},
    security::is_private,
};
use kara_core::ErrorCode;
use serde_json::{Value, json};
use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{Instant, timeout, timeout_at},
};
use tokio_rustls::client::TlsStream;

/// DashCast, a public receiver app that opens the page it is given.
pub const APP: &str = "84912283";
const CONNECTION: &str = "urn:x-cast:com.google.cast.tp.connection";
const HEARTBEAT: &str = "urn:x-cast:com.google.cast.tp.heartbeat";
const RECEIVER: &str = "urn:x-cast:com.google.cast.receiver";
const PLATFORM: &str = "receiver-0";
const ME: &str = "sender-karaoke";
/// Messages are small; anything larger is not a cast device.
const MAX_MESSAGE: usize = 256 * 1024;
const CONNECT: Duration = Duration::from_secs(5);
const ANSWER: Duration = Duration::from_secs(8);
/// Old devices take a while to load the app.
const START: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub model: String,
    pub addr: SocketAddr,
}

/// Look for devices that have a screen. Blocks for as long as `wait`.
pub fn find(wait: Duration) -> Vec<Device> {
    let found = (|| -> Result<Vec<Device>, mdns_sd::Error> {
        let d = mdns_sd::ServiceDaemon::new()?;
        let rx = d.browse("_googlecast._tcp.local.")?;
        let end = std::time::Instant::now() + wait;
        let mut all: Vec<Device> = vec![];
        while let Some(left) = end.checked_duration_since(std::time::Instant::now()) {
            let Ok(e) = rx.recv_timeout(left) else { break };
            let mdns_sd::ServiceEvent::ServiceResolved(s) = e else { continue };
            let text = |k: &str| s.get_property_val_str(k).unwrap_or_default().to_string();
            let Some(ip) = s.get_addresses_v4().into_iter().min() else { continue };
            if let Some(x) =
                device(text("id"), text("fn"), text("md"), &text("ca"), ip.into(), s.port)
            {
                all.retain(|o| o.id != x.id);
                all.push(x);
            }
        }
        let _ = d.shutdown();
        Ok(all)
    })();
    let mut all = found.unwrap_or_else(|e| {
        tracing::warn!("cannot look for cast devices: {e}");
        vec![]
    });
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
}
/// `ca` is a set of flags; the lowest one is a picture. Speakers do not have it.
fn device(
    id: String,
    name: String,
    model: String,
    ca: &str,
    ip: IpAddr,
    port: u16,
) -> Option<Device> {
    let screen = ca.parse::<u64>().is_ok_and(|c| c & 1 == 1);
    (screen && !id.is_empty() && is_private(ip)).then(|| Device {
        id,
        name: if name.is_empty() { model.clone() } else { name },
        model,
        addr: SocketAddr::new(ip, port),
    })
}

// ---- Messages: a length, then a protobuf with six fields ----

fn varint(mut v: u64, out: &mut Vec<u8>) {
    while v > 0x7f {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}
fn encode(from: &str, to: &str, namespace: &str, text: &str) -> Vec<u8> {
    // Field 1 is the protocol version and field 5 the kind of content, both 0.
    let mut b = vec![0x08, 0];
    for (tag, s) in [(0x12, from), (0x1a, to), (0x22, namespace), (0x32, text)] {
        if tag == 0x32 {
            b.extend([0x28, 0]);
        }
        b.push(tag);
        varint(s.len() as u64, &mut b);
        b.extend(s.as_bytes());
    }
    let mut out = (b.len() as u32).to_be_bytes().to_vec();
    out.extend(b);
    out
}
#[derive(Debug, Default, PartialEq)]
struct Message {
    from: String,
    namespace: String,
    text: String,
}
fn decode(mut b: &[u8]) -> Option<Message> {
    fn number(b: &mut &[u8]) -> Option<u64> {
        let mut v = 0;
        for shift in (0..64).step_by(7) {
            let (x, rest) = b.split_first()?;
            *b = rest;
            v |= u64::from(x & 0x7f) << shift;
            if x & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }
    let mut m = Message::default();
    while !b.is_empty() {
        let tag = number(&mut b)?;
        match tag & 7 {
            0 => {
                number(&mut b)?;
            }
            2 => {
                let n = usize::try_from(number(&mut b)?).ok()?;
                let (x, rest) = b.split_at_checked(n)?;
                b = rest;
                let text = || String::from_utf8_lossy(x).into_owned();
                match tag >> 3 {
                    2 => m.from = text(),
                    4 => m.namespace = text(),
                    6 => m.text = text(),
                    _ => {}
                }
            }
            _ => return None,
        }
    }
    Some(m)
}

// ---- Connection ----

/// Cast devices make their own certificates, so there is nothing to check them against. Whoever
/// poses as the device that was chosen can open the stage, and nothing beyond that.
#[derive(Debug)]
struct AnyDevice(rustls::crypto::WebPkiSupportedAlgorithms);
impl rustls::client::danger::ServerCertVerifier for AnyDevice {
    fn verify_server_cert(
        &self,
        _: &rustls::pki_types::CertificateDer<'_>,
        _: &[rustls::pki_types::CertificateDer<'_>],
        _: &rustls::pki_types::ServerName<'_>,
        _: &[u8],
        _: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        m: &[u8],
        c: &rustls::pki_types::CertificateDer<'_>,
        d: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(m, c, d, &self.0)
    }
    fn verify_tls13_signature(
        &self,
        m: &[u8],
        c: &rustls::pki_types::CertificateDer<'_>,
        d: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(m, c, d, &self.0)
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.0.supported_schemes()
    }
}

fn unreachable(e: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::Offline, format!("the TV does not answer: {e}"))
}
fn refused(e: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::SourceUnavailable, format!("the TV cannot open the stage: {e}"))
}

pub struct Link {
    io: TlsStream<TcpStream>,
    asked: u64,
}
impl Link {
    pub async fn open(addr: SocketAddr) -> ApiResult<Self> {
        #[allow(deprecated)] // as in lib.rs
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let any = Arc::new(AnyDevice(provider.signature_verification_algorithms));
        let tls = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(AppError::internal)?
            .dangerous()
            .with_custom_certificate_verifier(any)
            .with_no_client_auth();
        let io = timeout(CONNECT, async {
            let tcp = TcpStream::connect(addr).await?;
            tokio_rustls::TlsConnector::from(Arc::new(tls)).connect(addr.ip().into(), tcp).await
        })
        .await
        .map_err(unreachable)?
        .map_err(unreachable)?;
        let mut l = Self { io, asked: 0 };
        l.join(PLATFORM).await?;
        Ok(l)
    }
    async fn join(&mut self, to: &str) -> ApiResult<()> {
        self.send(to, CONNECTION, &json!({"type": "CONNECT", "origin": {}})).await
    }
    async fn send(&mut self, to: &str, namespace: &str, v: &Value) -> ApiResult<()> {
        self.io.write_all(&encode(ME, to, namespace, &v.to_string())).await.map_err(unreachable)?;
        self.io.flush().await.map_err(unreachable)
    }
    async fn next(&mut self) -> ApiResult<Value> {
        loop {
            let n = self.io.read_u32().await.map_err(unreachable)? as usize;
            if n > MAX_MESSAGE {
                return Err(unreachable("unexpected data"));
            }
            let mut b = vec![0; n];
            self.io.read_exact(&mut b).await.map_err(unreachable)?;
            let m = decode(&b).ok_or_else(|| unreachable("unexpected data"))?;
            let v: Value = serde_json::from_str(&m.text).unwrap_or_default();
            if m.namespace == HEARTBEAT && v["type"] == "PING" {
                self.send(&m.from, HEARTBEAT, &json!({"type": "PONG"})).await?;
            } else if m.namespace == RECEIVER {
                return Ok(v);
            }
        }
    }
    /// Ask the device itself and wait for the status it answers with.
    async fn ask(&mut self, mut v: Value, wait: Duration) -> ApiResult<Value> {
        self.asked += 1;
        v["requestId"] = self.asked.into();
        self.send(PLATFORM, RECEIVER, &v).await?;
        let end = Instant::now() + wait;
        loop {
            let a = timeout_at(end, self.next()).await.map_err(unreachable)??;
            if a["requestId"] != self.asked {
                continue;
            }
            return match a["type"].as_str() {
                Some("RECEIVER_STATUS") => Ok(a["status"].clone()),
                t => Err(refused(format_args!(
                    "{} {}",
                    t.unwrap_or_default(),
                    a["reason"].as_str().unwrap_or_default()
                ))),
            };
        }
    }
    pub async fn status(&mut self) -> ApiResult<Value> {
        self.ask(json!({"type": "GET_STATUS"}), ANSWER).await
    }
    /// Whether the page opened from here is on the screen.
    pub async fn showing(&mut self) -> ApiResult<bool> {
        Ok(ours(&self.status().await?).is_some())
    }
    pub async fn stop(&mut self) -> ApiResult<()> {
        let s = self.status().await?;
        if let Some(id) = ours(&s).and_then(|a| a["sessionId"].as_str()) {
            self.ask(json!({"type": "STOP", "sessionId": id}), ANSWER).await?;
        }
        Ok(())
    }
    /// Open the app and hand it the page. That the page then works is up to the caller to confirm.
    pub async fn show(&mut self, url: &str) -> ApiResult<()> {
        // Once the app has opened a page it is replaced by it and no longer listens.
        self.stop().await?;
        let mut s = self.ask(json!({"type": "LAUNCH", "appId": APP}), START).await?;
        let end = Instant::now() + START;
        // The app is ready once it has registered the kind of message it listens to.
        let (to, namespace) = loop {
            let a = ours(&s);
            let listens = a.and_then(|a| a["namespaces"].as_array()).and_then(|v| {
                v.iter().filter_map(|n| n["name"].as_str()).find(|n| n.ends_with(".dashcast"))
            });
            if let (Some(t), Some(n)) = (a.and_then(|a| a["transportId"].as_str()), listens) {
                break (t.to_string(), n.to_string());
            }
            if Instant::now() > end {
                return Err(refused("the app did not start"));
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
            s = self.status().await?;
        };
        self.join(&to).await?;
        // `force` opens the page itself instead of a frame, which may not load plain HTTP.
        let m = json!({"url": url, "force": true, "reload": false, "reload_time": 0});
        self.send(&to, &namespace, &m).await?;
        // The app waits a second before it opens the page.
        let _ = timeout(Duration::from_secs(2), async {
            loop {
                if self.next().await.is_err() {
                    std::future::pending::<()>().await;
                }
            }
        })
        .await;
        Ok(())
    }
}
fn ours(status: &Value) -> Option<&Value> {
    status["applications"].as_array()?.iter().find(|a| a["appId"] == APP)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{net::TcpListener, sync::mpsc};

    #[test]
    fn messages_survive_the_trip() {
        let long = "ä".repeat(300);
        let b = encode("a", "b", "ns", &long);
        assert_eq!(u32::from_be_bytes(b[..4].try_into().unwrap()) as usize, b.len() - 4);
        let m = decode(&b[4..]).unwrap();
        assert_eq!((&*m.from, &*m.namespace, &*m.text), ("a", "ns", &*long));
        // Cut off or nonsense
        assert!(decode(&b[4..b.len() - 1]).is_none());
        assert!(decode(&[0xff; 12]).is_none());
    }
    #[test]
    fn known_bytes() {
        // CONNECT as other implementations send it
        let b = encode("sender-0", "receiver-0", "n", "{}");
        let want = b"\x08\x00\x12\x08sender-0\x1a\x0areceiver-0\x22\x01n\x28\x00\x32\x02{}";
        assert_eq!(&b[4..], want);
    }
    #[test]
    fn only_devices_with_a_screen() {
        let ip: IpAddr = "192.168.1.5".parse().unwrap();
        let d = |ca: &str| device("1".into(), "".into(), "TV".into(), ca, ip, 8009);
        // A Nest Mini says 198660, a Chromecast 201221
        assert!(d("198660").is_none() && d("").is_none());
        assert_eq!(d("201221").unwrap().name, "TV");
        let out: IpAddr = "8.8.8.8".parse().unwrap();
        assert!(device("1".into(), "".into(), "TV".into(), "5", out, 8009).is_none());
    }

    /// A pretend device. Reports every message it gets.
    async fn device_at(refuse: bool) -> (SocketAddr, mpsc::UnboundedReceiver<(String, Value)>) {
        let key = rcgen::generate_simple_self_signed(vec!["tv".into()]).unwrap();
        #[allow(deprecated)]
        let tls = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![key.cert.der().clone()],
            rustls::pki_types::PrivateKeyDer::Pkcs8(key.signing_key.serialize_der().into()),
        )
        .unwrap();
        let l = TcpListener::bind("0.0.0.0:0").await.unwrap();
        let addr = SocketAddr::new([127, 0, 0, 1].into(), l.local_addr().unwrap().port());
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            // Something else is on screen first; the app needs two looks until it listens.
            let state = Arc::new(std::sync::Mutex::new((false, 0)));
            let tls = tokio_rustls::TlsAcceptor::from(Arc::new(tls));
            while let Ok((tcp, _)) = l.accept().await {
                let (tls, tx, state) = (tls.clone(), tx.clone(), state.clone());
                // Phones and speakers at home also come by when a device appears.
                tokio::spawn(async move {
                    let Ok(mut io) = tls.accept(tcp).await else { return };
                    while let Ok(n) = io.read_u32().await {
                        let mut b = vec![0; n as usize];
                        if io.read_exact(&mut b).await.is_err() {
                            return;
                        }
                        let m = decode(&b).unwrap();
                        let Ok(v) = serde_json::from_str::<Value>(&m.text) else { continue };
                        let _ = tx.send((m.namespace.clone(), v.clone()));
                        if m.namespace != RECEIVER {
                            continue;
                        }
                        let mut answer =
                            json!({"type": "RECEIVER_STATUS", "requestId": v["requestId"]});
                        let (on, looks) = {
                            let mut s = state.lock().unwrap();
                            match v["type"].as_str().unwrap_or_default() {
                                "LAUNCH" if refuse => answer["type"] = "LAUNCH_ERROR".into(),
                                "LAUNCH" => s.0 = true,
                                "STOP" => *s = (false, 0),
                                _ if s.0 => s.1 += 1,
                                _ => {}
                            }
                            *s
                        };
                        let names = if looks > 1 {
                            json!([{"name": "urn:x-cast:x"}, {"name": "urn:x-cast:es.offd.dashcast"}])
                        } else {
                            json!([])
                        };
                        answer["status"]["applications"] = if on {
                            json!([{"appId": APP, "sessionId": "s", "transportId": "t", "namespaces": names}])
                        } else {
                            json!([{"appId": "other", "sessionId": "o", "transportId": "o"}])
                        };
                        // In between: a question whether we are still there, and a status nobody
                        // asked for
                        let ping = json!({"type": "PING"});
                        let news = json!({"type": "RECEIVER_STATUS", "requestId": 0});
                        for (ns, v) in [(HEARTBEAT, ping), (RECEIVER, news), (RECEIVER, answer)] {
                            if io
                                .write_all(&encode(PLATFORM, ME, ns, &v.to_string()))
                                .await
                                .is_err()
                            {
                                break;
                            }
                        }
                    }
                });
            }
        });
        (addr, rx)
    }
    #[tokio::test]
    async fn opens_and_ends_a_page() {
        let (addr, mut rx) = device_at(false).await;
        let mut l = Link::open(addr).await.unwrap();
        assert!(!l.showing().await.unwrap());
        l.show("http://192.168.1.2:7800/tv#x").await.unwrap();
        assert!(l.showing().await.unwrap());
        l.stop().await.unwrap();
        assert!(!l.showing().await.unwrap());
        let (mut page, mut stopped, mut pongs) = (None, vec![], 0);
        while let Ok((ns, v)) = rx.try_recv() {
            if ns.ends_with(".dashcast") {
                page = Some(v);
            } else if v["type"] == "STOP" {
                stopped.push(v["sessionId"].clone());
            } else if v["type"] == "PONG" {
                pongs += 1;
            }
        }
        let page = page.unwrap();
        assert_eq!(page["url"], "http://192.168.1.2:7800/tv#x");
        assert_eq!(page["force"], true);
        // What someone else was watching is never ended by looking or stopping
        assert_eq!(stopped, [json!("s")]);
        assert!(pongs > 2);
    }
    #[tokio::test]
    async fn says_why_it_did_not_work() {
        let (addr, _rx) = device_at(true).await;
        let mut l = Link::open(addr).await.unwrap();
        assert_eq!(l.show("x").await.unwrap_err().0.code, ErrorCode::SourceUnavailable);
        // Nothing listens there
        let free = TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap();
        assert_eq!(Link::open(free).await.err().unwrap().0.code, ErrorCode::Offline);
    }
    /// Only looks at the devices at home and changes nothing:
    /// `cargo test -p kara-server --lib tvs::cast::tests::real -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "needs a cast device on the network"]
    async fn real_device() {
        let addr = std::env::var("CAST_DEVICE").expect("CAST_DEVICE=ip:8009").parse().unwrap();
        println!("with a screen: {:?}", find(Duration::from_secs(3)));
        let mut l = Link::open(addr).await.unwrap();
        println!("{}", l.status().await.unwrap());
        assert!(!l.showing().await.unwrap());
    }
    /// A device on the network that only writes down the page it is given, to try the whole way
    /// without a TV. Runs for `CAST_SECONDS`.
    #[tokio::test]
    #[ignore = "runs until its time is up"]
    async fn pretend_device() {
        let (addr, mut rx) = device_at(false).await;
        let ip = std::env::var("CAST_ADDRESS").expect("CAST_ADDRESS=the address of this computer");
        let d = mdns_sd::ServiceDaemon::new().unwrap();
        let text = [("id", "pretend"), ("fn", "Pretend TV"), ("md", "Chromecast"), ("ca", "5")];
        let s = mdns_sd::ServiceInfo::new(
            "_googlecast._tcp.local.",
            "pretend",
            "pretend-tv.local.",
            &*ip,
            addr.port(),
            &text[..],
        );
        d.register(s.unwrap()).unwrap();
        let end = std::env::var("CAST_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(60);
        let _ = timeout(Duration::from_secs(end), async {
            while let Some((ns, v)) = rx.recv().await {
                if ns.ends_with(".dashcast") {
                    println!("PAGE {}", v["url"].as_str().unwrap());
                }
            }
        })
        .await;
        let _ = d.shutdown();
    }
}
