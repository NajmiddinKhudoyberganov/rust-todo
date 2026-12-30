use argon2::password_hash::{rand_core::{OsRng, RngCore}, PasswordHash, SaltString};
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use axum::extract::{Form, Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::Next;
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use crate::storage::List;
use axum::Router;
use rusqlite::Connection;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

type Db = State<PathBuf>;
type Fields = Form<HashMap<String, String>>;
const COOKIE: &str = "HttpOnly; SameSite=Strict; Path=/";

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let db = Connection::open(path)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS users (name TEXT PRIMARY KEY, hash TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS sessions (token TEXT PRIMARY KEY, name TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS tasks (user TEXT NOT NULL, line TEXT NOT NULL);",
    )?;
    Ok(db)
}

fn fail<E>(_: E) -> StatusCode {
    StatusCode::INTERNAL_SERVER_ERROR
}

pub fn routes(db: PathBuf) -> Router {
    Router::new()
        .route("/login", get(login_page).post(login))
        .route("/register", get(register_page).post(register))
        .route("/logout", post(logout))
        .with_state(db)
}

fn token(headers: &HeaderMap) -> Option<String> {
    let cookies = headers.get(header::COOKIE)?.to_str().ok()?;
    cookies.split("; ").find_map(|c| c.strip_prefix("session=")).map(String::from)
}

/// Kirmagan odamni kirish sahifasiga yuboradi
pub async fn require(State(path): Db, mut request: Request, next: Next) -> Response {
    let user: Option<String> = token(request.headers()).and_then(|t| {
        let db = open(&path).ok()?;
        db.query_row("SELECT name FROM sessions WHERE token = ?1", [t], |r| r.get(0)).ok()
    });

    let Some(user) = user else {
        return Redirect::to("/login").into_response();
    };
    // handlerlar faqat shu odamning ro'yxati bilan ishlaydi
    request.extensions_mut().insert(List { db: path, user });
    next.run(request).await
}

fn start_session(db: &Connection, name: &str) -> Result<Response, StatusCode> {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    db.execute("INSERT INTO sessions VALUES (?1, ?2)", [&token, name]).map_err(fail)?;

    let cookie = format!("session={token}; Max-Age=2592000; {COOKIE}");
    Ok(([(header::SET_COOKIE, cookie)], Redirect::to("/")).into_response())
}

async fn register(State(path): Db, Form(f): Fields) -> Result<Response, StatusCode> {
    let field = |k| f.get(k).map(String::as_str).unwrap_or("");
    let (name, password) = (field("name").trim().to_lowercase(), field("password"));

    if name.is_empty() || password.chars().count() < 8 {
        return Ok(form(true, "Ism kiriting, parol kamida 8 ta belgi bo'lsin"));
    }

    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(fail)?
        .to_string();

    let db = open(&path).map_err(fail)?;
    let added = db
        .execute("INSERT OR IGNORE INTO users VALUES (?1, ?2)", [&name, &hash])
        .map_err(fail)?;
    if added == 0 {
        return Ok(form(true, "Bu ism band"));
    }
    start_session(&db, &name)
}

async fn login(State(path): Db, Form(f): Fields) -> Result<Response, StatusCode> {
    let field = |k| f.get(k).map(String::as_str).unwrap_or("");
    let name = field("name").trim().to_lowercase();
    let db = open(&path).map_err(fail)?;

    let hash: Option<String> = db
        .query_row("SELECT hash FROM users WHERE name = ?1", [&name], |r| r.get(0))
        .ok();
    let correct = hash.is_some_and(|h| {
        PasswordHash::new(&h).is_ok_and(|h| {
            Argon2::default().verify_password(field("password").as_bytes(), &h).is_ok()
        })
    });

    if !correct {
        return Ok(form(false, "Ism yoki parol noto'g'ri"));
    }
    start_session(&db, &name)
}

async fn logout(State(path): Db, headers: HeaderMap) -> Result<Response, StatusCode> {
    if let Some(t) = token(&headers) {
        open(&path)
            .and_then(|db| db.execute("DELETE FROM sessions WHERE token = ?1", [t]))
            .map_err(fail)?;
    }
    let cookie = format!("session=; Max-Age=0; {COOKIE}");
    Ok(([(header::SET_COOKIE, cookie)], Redirect::to("/login")).into_response())
}

async fn login_page() -> Response {
    form(false, "")
}

async fn register_page() -> Response {
    form(true, "")
}

/// `error` faqat o'zimizning matnlar, shuning uchun escape kerak emas
fn form(register: bool, error: &str) -> Response {
    let (title, action, link, other) = if register {
        ("Ro'yxatdan o'tish", "/register", "/login", "Kirish")
    } else {
        ("Kirish", "/login", "/register", "Ro'yxatdan o'tish")
    };
    Html(format!(
        r#"<!doctype html><html lang="uz"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<style>
:root {{ color-scheme: light dark; }}
body {{ font: 1rem/1.5 system-ui, sans-serif; max-width: 20rem; margin: 4rem auto; padding: 0 1rem; }}
h1 {{ font-family: Georgia, serif; }}
input, button {{ font: inherit; display: block; box-sizing: border-box; width: 100%; margin: .5rem 0; padding: .5rem; }}
</style>
<h1>{title}</h1>
<p role="alert">{error}</p>
<form method="post" action="{action}">
<input name="name" placeholder="Ism" aria-label="Ism" required>
<input type="password" name="password" placeholder="Parol" aria-label="Parol" required>
<button>{title}</button>
</form>
<a href="{link}">{other}</a>"#
    ))
    .into_response()
}
