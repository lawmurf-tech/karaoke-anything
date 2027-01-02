mod common;
use common::*;
use reqwest::Method;
use serde_json::{Value, json};

#[tokio::test]
async fn a_browser_on_the_tv_becomes_the_stage() {
    let s = start(Opts::default()).await;
    let (o, oid) = s.owner().await;
    let (g, _) = s.guest("G").await;
    // The TV is not signed in
    let tv = async |path: &str, body: Value| {
        send(
            s.req(Method::POST, path)
                .header(LAN.0, LAN.1)
                .header("user-agent", "Mozilla/5.0 (Web0S; Linux/SmartTV)")
                .json(&body),
        )
        .await
    };
    let (st, t) = tv("/tvs/pages", json!({})).await;
    assert_eq!(st, 201, "{t}");
    let page = format!("/tvs/pages/{}", t["id"].as_str().unwrap());
    let mine = json!({"secret": t["secret"]});
    assert_eq!(tv(&page, mine.clone()).await.0, 202);
    assert_eq!(tv(&page, json!({"secret": "x"})).await.0, 404);

    // Only members see it and let it in
    assert_eq!(s.get("/tvs", None).await.0, 401);
    assert_eq!(s.get("/tvs", Some(&g)).await.0, 403);
    let (st, l) = s.get("/tvs", Some(&o)).await;
    assert_eq!(st, 200);
    assert_eq!(
        l,
        json!([{"id": t["id"], "name": "LG TV", "kind": "page", "code": t["code"], "on": false}])
    );
    let pick = format!("/tvs/{}", t["id"].as_str().unwrap());
    assert_eq!(s.post(&pick, Some(&g), json!({})).await.0, 403);
    assert_eq!(s.post("/tvs/nothing", Some(&o), json!({})).await.0, 404);
    assert_eq!(s.post(&pick, Some(&o), json!({})).await.0, 204);
    assert_eq!(s.get("/tvs", Some(&o)).await.1, json!([]));
    let (st, a) = tv(&page, mine.clone()).await;
    assert_eq!((st.as_u16(), &a["me"]["profile"]["id"]), (200, &json!(oid)));
    assert_eq!(a["me"]["profile"]["role"], "member");
    assert_eq!(tv(&page, mine).await.0, 404);

    // It can be the stage although the public API is off, but it has no owner rights
    let token = a["token"].as_str().unwrap();
    let mut w = s.ws_as(json!({"kind": "stage", "token": token}), None, &[LAN]).await;
    w.send(Ws::enqueue("song-0")).await;
    w.until("queued", |m| m["type"] == "room_state").await;
    assert_eq!(s.get("/me", Some(token)).await.1["profile"]["role"], "member");
    for p in ["/settings", "/tokens"] {
        let r = s.req(Method::GET, p).bearer_auth(token).header(LAN.0, LAN.1);
        assert_eq!(send(r).await.0, 403, "{p}");
    }
    let pin = s.call(Method::PATCH, "/me", Some(token), json!({"pin": "1234"})).await;
    assert_eq!(pin.0, 403);

    // It is listed and can be revoked; nobody can make one by hand
    let l = s.get("/tokens", Some(&o)).await.1;
    assert_eq!((&l[0]["name"], &l[0]["scope"]), (&json!("LG TV"), &json!("tv")));
    let id = l[0]["id"].as_str().unwrap();
    assert_eq!(s.call(Method::DELETE, &format!("/tokens/{id}"), Some(&o), json!({})).await.0, 204);
    assert_eq!(s.get("/me", Some(token)).await.0, 401);
    s.stop().await;

    let s = start(Opts { patch: json!({"features": {"public_api": true}}), ..Default::default() })
        .await;
    let (o, _) = s.owner().await;
    let made = s.post("/tokens", Some(&o), json!({"name": "x", "scope": "tv"})).await;
    assert_eq!(made.0, 400);
    s.stop().await;
}

#[tokio::test]
async fn screens_elsewhere_are_not_listed() {
    let s = start(Opts { tunnel: true, ..Default::default() }).await;
    let r =
        s.req(Method::POST, "/tvs/pages").header("x-forwarded-for", "203.0.113.9").json(&json!({}));
    assert_eq!(send(r).await.0, 403);
    s.stop().await;
}

#[tokio::test]
async fn old_screens_make_room_for_new_ones() {
    let s = start(Opts::default()).await;
    let (o, _) = s.owner().await;
    let mut last = String::new();
    for _ in 0..10 {
        let t = s.post("/tvs/pages", None, json!({})).await.1;
        let id = t["id"].as_str().unwrap();
        assert_eq!(s.post(&format!("/tvs/{id}"), Some(&o), json!({})).await.0, 204);
        let a = s.post(&format!("/tvs/pages/{id}"), None, json!({"secret": t["secret"]})).await.1;
        last = a["token"].as_str().unwrap().into();
    }
    assert_eq!(s.get("/tokens", Some(&o)).await.1.as_array().unwrap().len(), 8);
    assert_eq!(s.get("/me", Some(&last)).await.0, 200);
    s.stop().await;
}
