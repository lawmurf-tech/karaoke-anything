//! The stage on a TV, started from any browser. Every screen ends up at `/tv`, which holds a ticket
//! that can be exchanged once for a sign-in with the rights of a member:
//! - a device with Google Cast is sent there with a ticket that is already approved,
//! - any other browser opens the page itself, shows a code, and waits until someone picks it.
pub mod cast;

use crate::{
    error::{ApiResult, AppError},
    profiles,
    state::{App, AppState},
    util::{hex, new_id, now_ms, random_below, random_bytes, sha256_hex},
};
use cast::Device;
use kara_core::*;
use rusqlite::params;
use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};
use tokio::sync::oneshot;

/// A page that stops asking is gone.
const AWAY: Duration = Duration::from_secs(12);
/// How long a cast device has until it opens the page. Slow ones need most of it.
const OPENS: Duration = Duration::from_secs(40);
const MAX_PAGES: usize = 12;
/// Sign-ins kept per person. Casting again makes a new one and replaces the oldest.
const KEPT: i64 = 8;
const DAYS: f64 = 30.0;
const LOOK: Duration = Duration::from_millis(2500);
const FRESH: Duration = Duration::from_secs(8);

struct Page {
    name: String,
    code: String,
    secret: String,
    until: Instant,
    /// Who let it in
    by: Option<Id>,
    /// Made for a cast device, which is told here that the page was opened
    opened: Option<oneshot::Sender<()>>,
}
#[derive(Default)]
pub struct Tvs {
    pages: Mutex<HashMap<String, Page>>,
    found: tokio::sync::Mutex<Option<(Instant, Vec<Device>)>>,
    /// Devices that show the stage because of us
    casting: Mutex<HashMap<String, Device>>,
}

#[derive(serde::Serialize)]
pub struct Ticket {
    pub id: String,
    pub secret: String,
    pub code: String,
}
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Tv {
    id: String,
    /// Empty when the browser does not say what it runs on
    name: String,
    /// `cast`: a device found on the network; `page`: a browser that waits with a code
    kind: &'static str,
    code: Option<String>,
    on: bool,
}
pub enum Claim {
    Waiting,
    By(Id, String),
}

/// What a browser runs on, as far as it is useful to tell two screens apart. Brand names are not
/// translated.
pub fn screen_name(agent: &str) -> &'static str {
    const KNOWN: [(&str, &str); 14] = [
        ("Tizen", "Samsung TV"),
        ("Web0S", "LG TV"),
        ("webOS", "LG TV"),
        ("AFT", "Fire TV"),
        ("CrKey", "Chromecast"),
        ("BRAVIA", "Sony TV"),
        ("Android TV", "Android TV"),
        ("GoogleTV", "Google TV"),
        ("PlayStation", "PlayStation"),
        ("Xbox", "Xbox"),
        ("iPad", "iPad"),
        ("iPhone", "iPhone"),
        ("Android", "Android"),
        ("Macintosh", "Mac"),
    ];
    KNOWN.iter().find(|(k, _)| agent.contains(k)).map_or("", |(_, n)| n)
}

impl Tvs {
    fn pages(&self) -> std::sync::MutexGuard<'_, HashMap<String, Page>> {
        let mut m = self.pages.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        m.retain(|_, p| p.until > now);
        m
    }
    fn casting(&self) -> std::sync::MutexGuard<'_, HashMap<String, Device>> {
        self.casting.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn add(&self, name: &str, cast: Option<(Id, oneshot::Sender<()>)>) -> ApiResult<Ticket> {
        let mut m = self.pages();
        if cast.is_none() && m.values().filter(|p| p.opened.is_none()).count() >= MAX_PAGES {
            return Err(AppError::new(ErrorCode::RateLimited, "too many screens are waiting"));
        }
        let code = loop {
            let c = format!("{:03}", random_below(1000));
            if m.values().all(|p| p.code != c) {
                break c;
            }
        };
        let (id, secret) = (new_id(), hex(&random_bytes::<32>()));
        let until = Instant::now() + if cast.is_some() { OPENS } else { AWAY };
        let (by, opened) = cast.unzip();
        let (name, hash) = (name.into(), sha256_hex(secret.as_bytes()));
        m.insert(id.clone(), Page { name, code: code.clone(), secret: hash, until, by, opened });
        Ok(Ticket { id, secret, code })
    }
    /// A screen that opened the page by itself.
    pub fn wait(&self, name: &str) -> ApiResult<Ticket> {
        self.add(name, None)
    }
    /// The screen asks whether it was picked. An approved ticket works exactly once.
    pub fn claim(&self, id: &str, secret: &str) -> ApiResult<Claim> {
        let mut m = self.pages();
        let gone = || AppError::not_found("screen");
        let p = m.get_mut(id).ok_or_else(gone)?;
        if !crate::security::same(sha256_hex(secret.as_bytes()).as_bytes(), p.secret.as_bytes()) {
            return Err(gone());
        }
        if p.by.is_none() {
            p.until = Instant::now() + AWAY;
            return Ok(Claim::Waiting);
        }
        let p = m.remove(id).ok_or_else(gone)?;
        if let Some(o) = p.opened {
            let _ = o.send(());
        }
        Ok(p.by.map_or(Claim::Waiting, |by| Claim::By(by, p.name)))
    }
    /// Let a waiting screen in. False when it is not one.
    fn approve(&self, id: &str, by: &Id) -> bool {
        match self.pages().get_mut(id).filter(|p| p.opened.is_none()) {
            Some(p) => {
                p.by = Some(by.clone());
                true
            }
            None => false,
        }
    }
}

async fn devices(app: &App) -> Vec<Device> {
    if !app.net.finds() {
        return vec![];
    }
    // Everyone who asks meanwhile waits for the same search.
    let mut f = app.tvs.found.lock().await;
    if let Some((_, v)) = f.as_ref().filter(|(t, _)| t.elapsed() < FRESH) {
        return v.clone();
    }
    let v = tokio::task::spawn_blocking(|| cast::find(LOOK)).await.unwrap_or_default();
    *f = Some((Instant::now(), v.clone()));
    v
}

pub async fn list(app: &App) -> Vec<Tv> {
    let found = devices(app).await;
    // The remote of the TV can end it too, so ask.
    let started: Vec<Device> = app.tvs.casting().values().cloned().collect();
    let asked = started.into_iter().map(|d| async move {
        let on = async { cast::Link::open(d.addr).await?.showing().await }.await;
        (d, on.unwrap_or(false))
    });
    for (d, on) in futures_util::future::join_all(asked).await {
        if !on {
            app.tvs.casting().remove(&d.id);
        }
    }
    let on = app.tvs.casting().keys().cloned().collect::<Vec<_>>();
    let mut all: Vec<Tv> = app
        .tvs
        .pages()
        .iter()
        .filter(|(_, p)| p.opened.is_none() && p.by.is_none())
        .map(|(id, p)| Tv {
            id: id.clone(),
            name: p.name.clone(),
            kind: "page",
            code: Some(p.code.clone()),
            on: false,
        })
        .collect();
    all.sort_by(|a, b| a.code.cmp(&b.code));
    all.extend(found.into_iter().map(|d| Tv {
        on: on.contains(&d.id),
        id: d.id,
        name: d.name,
        kind: "cast",
        code: None,
    }));
    all
}

/// The address of this server that `to` can reach: in the same network if there is one.
fn address_for(own: &[IpAddr], to: IpAddr) -> Option<IpAddr> {
    let near = |ip: &IpAddr| match (ip, to) {
        (IpAddr::V4(a), IpAddr::V4(b)) => {
            a.octets().iter().zip(b.octets()).take_while(|(x, y)| **x == *y).count()
        }
        _ => 0,
    };
    let v4 = || own.iter().filter(|i| i.is_ipv4());
    v4().find(|i| near(i) >= 3).or_else(|| v4().next()).copied()
}

/// Show the stage on a TV from the list.
pub async fn start(app: &AppState, id: &str, by: &Profile) -> ApiResult<()> {
    if app.tvs.approve(id, &by.id) {
        return Ok(());
    }
    let d = devices(app)
        .await
        .into_iter()
        .find(|d| d.id == id)
        .ok_or_else(|| AppError::not_found("TV"))?;
    let port = app.net.address(false).map(|a| a.port());
    let own = app.net.lan_addresses(&app.settings().network);
    let (Some(ip), Some(port)) = (address_for(&own, d.addr.ip()), port) else {
        return Err(AppError::disabled("network.lan"));
    };
    let (tx, rx) = oneshot::channel();
    let t = app.tvs.add(&d.name, Some((by.id.clone(), tx)))?;
    let url = format!("http://{ip}:{port}/tv#{}.{}", t.id, t.secret);
    let r = async {
        let mut l = cast::Link::open(d.addr).await?;
        l.show(&url).await?;
        // The device takes any address, so it only worked once the page has been here.
        if !matches!(tokio::time::timeout(OPENS, rx).await, Ok(Ok(()))) {
            let _ = l.stop().await;
            return Err(AppError::new(
                ErrorCode::SourceUnavailable,
                "the TV did not open the stage",
            ));
        }
        Ok(())
    }
    .await;
    match r {
        Ok(()) => {
            app.tvs.casting().insert(d.id.clone(), d);
        }
        Err(_) => {
            app.tvs.pages().remove(&t.id);
        }
    }
    r
}

/// End what was started here. Ending a screen that is already gone is fine.
pub async fn stop(app: &App, id: &str) -> ApiResult<()> {
    let d = app.tvs.casting().get(id).cloned().ok_or_else(|| AppError::not_found("TV"))?;
    cast::Link::open(d.addr).await?.stop().await?;
    app.tvs.casting().remove(id);
    Ok(())
}

/// The sign-in of a screen: what a member can do, listed and revocable with the API tokens.
pub async fn sign_in(app: &App, by: Id, name: &str) -> ApiResult<(String, Me)> {
    let token = format!("{}{}", profiles::API_PREFIX, hex(&random_bytes::<32>()));
    let (hash, now, ui) = (sha256_hex(token.as_bytes()), now_ms(), app.settings().ui.clone());
    let name = if name.is_empty() { "TV".to_string() } else { name.chars().take(60).collect() };
    let me = app
        .db
        .write(move |c| {
            // The account may have changed since it let the screen in.
            let p = profiles::get(c, &by)?.ok_or_else(AppError::unauthorized)?;
            if p.role == Role::Guest || p.pending {
                return Err(AppError::forbidden("members only"));
            }
            c.execute(
                "DELETE FROM api_tokens WHERE profile_id=?1 AND scope='tv' AND (expires_at<?2 OR id NOT IN
                   (SELECT id FROM api_tokens WHERE profile_id=?1 AND scope='tv' ORDER BY created_at DESC LIMIT ?3))",
                params![by, now, KEPT - 1],
            )?;
            c.execute(
                "INSERT INTO api_tokens(id,profile_id,name,scope,token_hash,created_at,expires_at) VALUES(?1,?2,?3,'tv',?4,?5,?6)",
                params![new_id(), by, name, hash, now, now + DAYS * 86_400_000.0],
            )?;
            let mut me = profiles::me(c, &by, &ui)?;
            if me.profile.role == Role::Owner {
                me.profile.role = Role::Member;
            }
            Ok(me)
        })
        .await?;
    Ok((token, me))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ticket_works_once_and_only_when_approved() {
        let t = Tvs::default();
        let a = t.wait("LG TV").unwrap();
        assert_eq!(a.code.len(), 3);
        assert!(matches!(t.claim(&a.id, &a.secret), Ok(Claim::Waiting)));
        assert!(t.claim(&a.id, "guess").is_err() && t.claim("x", &a.secret).is_err());
        assert!(!t.approve("x", &"me".into()) && t.approve(&a.id, &"me".into()));
        assert!(t.claim(&a.id, "guess").is_err());
        assert!(
            matches!(t.claim(&a.id, &a.secret), Ok(Claim::By(p, n)) if p == "me" && n == "LG TV")
        );
        assert!(t.claim(&a.id, &a.secret).is_err());
    }
    #[test]
    fn a_cast_ticket_tells_when_the_page_opened() {
        let (t, (tx, mut rx)) = (Tvs::default(), oneshot::channel());
        let a = t.add("TV", Some(("me".into(), tx))).unwrap();
        // Nobody else can let it in
        assert!(!t.approve(&a.id, &"other".into()) && rx.try_recv().is_err());
        assert!(matches!(t.claim(&a.id, &a.secret), Ok(Claim::By(p, _)) if p == "me"));
        assert!(rx.try_recv().is_ok());
    }
    #[test]
    fn waiting_screens_are_limited_and_have_their_own_codes() {
        let t = Tvs::default();
        let all: std::collections::HashSet<_> =
            (0..MAX_PAGES).map(|_| t.wait("").unwrap().code).collect();
        assert_eq!(all.len(), MAX_PAGES);
        assert_eq!(t.wait("").err().unwrap().0.code, ErrorCode::RateLimited);
        // A cast device still fits
        assert!(t.add("TV", Some(("me".into(), oneshot::channel().0))).is_ok());
    }
    #[test]
    fn the_tv_gets_an_address_it_can_reach() {
        let ip = |v: &[&str]| v.iter().map(|x| x.parse().unwrap()).collect::<Vec<IpAddr>>();
        let own = ip(&["fe80::1", "10.0.0.2", "192.168.1.120"]);
        let to = |x: &str| address_for(&own, x.parse().unwrap()).map(|i| i.to_string());
        assert_eq!(to("192.168.1.7").as_deref(), Some("192.168.1.120"));
        assert_eq!(to("172.16.0.1").as_deref(), Some("10.0.0.2"));
        assert_eq!(address_for(&ip(&["::1"]), own[1]), None);
    }
    #[test]
    fn names_a_screen() {
        assert_eq!(screen_name("Mozilla/5.0 (SMART-TV; LINUX; Tizen 6.0)"), "Samsung TV");
        assert_eq!(screen_name("Mozilla/5.0 (Web0S; Linux/SmartTV)"), "LG TV");
        assert_eq!(screen_name("Mozilla/5.0 (Linux; Android 9; AFTKA) Silk/1"), "Fire TV");
        assert_eq!(screen_name("Mozilla/5.0 (Windows NT 10.0) Firefox/162.0"), "");
    }
}
