use crate::auth;
use argon2::password_hash::rand_core::{OsRng, RngCore};
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{AppendHeaders, IntoResponse, Redirect, Response};
use std::collections::HashMap;
use std::env::var;
use std::path::PathBuf;

/// GOOGLE_CLIENT_ID va GOOGLE_CLIENT_SECRET berilgan bo'lsa yoqiladi
pub fn keys() -> Option<(String, String)> {
    Some((var("GOOGLE_CLIENT_ID").ok()?, var("GOOGLE_CLIENT_SECRET").ok()?))
}

fn redirect_uri() -> String {
    match var("TODO_HOST") {
        Ok(host) => format!("https://{host}/google/callback"),
        Err(_) => "http://127.0.0.1:3000/google/callback".to_string(),
    }
}

/// TODO_EMAILS berilsa faqat shu manzillar, aks holda hamma
fn may_join(email: &str) -> bool {
    var("TODO_EMAILS").map_or(true, |list| {
        list.split(',').any(|e| e.trim().eq_ignore_ascii_case(email))
    })
}

fn fail<E>(_: E) -> StatusCode {
    StatusCode::BAD_GATEWAY
}

pub async fn start() -> Result<Response, StatusCode> {
    let (id, _) = keys().ok_or(StatusCode::NOT_FOUND)?;
    let state = OsRng.next_u64().to_string();
    let url = reqwest::Url::parse_with_params(
        "https://accounts.google.com/o/oauth2/v2/auth",
        [
            ("client_id", id.as_str()),
            ("redirect_uri", redirect_uri().as_str()),
            ("response_type", "code"),
            ("scope", "openid email profile"),
            ("state", state.as_str()),
            ("prompt", "select_account"),
        ],
    )
    .map_err(fail)?;
    let cookie = format!("state={state}; Max-Age=600; HttpOnly; SameSite=Lax; Path=/");
    Ok(([(header::SET_COOKIE, cookie)], Redirect::to(url.as_str())).into_response())
}

pub async fn callback(
    State(path): State<PathBuf>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, StatusCode> {
    let (id, secret) = keys().ok_or(StatusCode::NOT_FOUND)?;
    // so'rovni aynan shu brauzer boshlaganini tekshiramiz
    let expected = q.get("state").map(|s| format!("state={s}"));
    let cookies = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()).unwrap_or("");
    if !expected.is_some_and(|e| cookies.split("; ").any(|c| c == e)) {
        return Err(StatusCode::FORBIDDEN);
    }
    let Some(code) = q.get("code") else {
        return Ok(Redirect::to("/login").into_response());
    };

    let http = reqwest::Client::new();
    let token: serde_json::Value = http
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("code", code.as_str()),
            ("client_id", &id),
            ("client_secret", &secret),
            ("redirect_uri", &redirect_uri()),
            ("grant_type", "authorization_code"),
        ])
        .send().await.map_err(fail)?
        .json().await.map_err(fail)?;
    let access = token["access_token"].as_str().ok_or(StatusCode::BAD_GATEWAY)?;
    let info: serde_json::Value = http
        .get("https://openidconnect.googleapis.com/v1/userinfo")
        .bearer_auth(access)
        .send().await.map_err(fail)?
        .json().await.map_err(fail)?;

    if info["email_verified"].as_bool() != Some(true) {
        return Err(StatusCode::FORBIDDEN);
    }
    let email = info["email"].as_str().ok_or(StatusCode::BAD_GATEWAY)?.to_lowercase();

    let db = auth::open(&path).map_err(fail)?;
    let known = db
        .query_row("SELECT 1 FROM users WHERE name = ?1", [&email], |_| Ok(()))
        .is_ok();
    if !known {
        if !may_join(&email) {
            return Err(StatusCode::FORBIDDEN);
        }
        // "google" xesh emas, shuning uchun parol bilan kirib bo'lmaydi
        db.execute("INSERT INTO users VALUES (?1, 'google')", [&email]).map_err(fail)?;
    }
    // ism har kirishda yangilanadi
    if let Some(name) = info["name"].as_str() {
        db.execute("INSERT OR REPLACE INTO names VALUES (?1, ?2)", [email.as_str(), name])
            .map_err(fail)?;
    }
    let session = auth::start_session(&db, &email)?;
    Ok((AppendHeaders([(header::SET_COOKIE, "state=; Max-Age=0; Path=/")]), session).into_response())
}
