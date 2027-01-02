//! Showing the stage on a TV.
use super::{Body, accounts};
use crate::{
    error::{ApiResult, AppError},
    security::Auth,
    state::AppState,
    tvs::{self, Claim, Ticket, Tv},
};
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::json;

/// Only at home: a TV elsewhere must not appear in the list here.
fn home(auth: &Auth) -> ApiResult<()> {
    if auth.peer.outside() {
        return Err(AppError::forbidden("only available on the local network"));
    }
    Ok(())
}
pub async fn list(State(app): State<AppState>, auth: Auth) -> ApiResult<Json<Vec<Tv>>> {
    home(&auth)?;
    auth.member()?;
    Ok(Json(tvs::list(&app).await))
}
/// Takes as long as the TV needs to open the page.
pub async fn start(
    State(app): State<AppState>,
    auth: Auth,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    home(&auth)?;
    let me = auth.member()?;
    app.limiter.check(&format!("tv:{}", me.id), 12, 60.0)?;
    tvs::start(&app, &id, me).await?;
    Ok(StatusCode::NO_CONTENT)
}
pub async fn stop(
    State(app): State<AppState>,
    auth: Auth,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    home(&auth)?;
    auth.member()?;
    tvs::stop(&app, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}
pub async fn wait(
    State(app): State<AppState>,
    auth: Auth,
    headers: HeaderMap,
) -> ApiResult<(StatusCode, Json<Ticket>)> {
    home(&auth)?;
    app.limiter.check(&format!("tv-page:{}", auth.peer.key()), 20, 60.0)?;
    let agent = headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or_default();
    Ok((StatusCode::CREATED, Json(app.tvs.wait(tvs::screen_name(agent))?)))
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Secret {
    secret: String,
}
pub async fn claim(
    State(app): State<AppState>,
    auth: Auth,
    Path(id): Path<String>,
    Body(b): Body<Secret>,
) -> ApiResult<Response> {
    home(&auth)?;
    match app.tvs.claim(&id, &b.secret)? {
        Claim::Waiting => Ok((StatusCode::ACCEPTED, Json(json!({}))).into_response()),
        Claim::By(by, name) => {
            let (token, me) = tvs::sign_in(&app, by, &name).await?;
            Ok(accounts::respond(&app, &auth, token, me, StatusCode::OK, true))
        }
    }
}
