use crate::{auth, storage::{self, List}, web::escape};
use argon2::password_hash::{rand_core::OsRng, PasswordHash, SaltString};
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use axum::extract::{Extension, Form};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Redirect, Response};
use chrono::Local;
use std::collections::HashMap;

pub const STYLE: &str = include_str!("style.css");
pub const NAV: &str = r#"<nav><a href="/">Vazifalar</a><a href="/stats">Statistika</a><a href="/profile">Profil</a></nav>"#;

fn fail<E>(_: E) -> StatusCode {
    StatusCode::INTERNAL_SERVER_ERROR
}

fn layout(title: &str, body: &str) -> Html<String> {
    Html(format!(
        r#"<!doctype html><html lang="uz"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title><style>{STYLE}</style>
<main>{NAV}<h1>{title}</h1>{body}</main>"#
    ))
}

pub async fn stats(Extension(list): Extension<List>) -> Result<Html<String>, StatusCode> {
    let tasks = storage::load(&list).map_err(fail)?;
    let today = Local::now().date_naive();
    let done = tasks.iter().filter(|t| t.done_at.is_some()).count();

    let streaks: String = tasks
        .iter()
        .filter(|t| t.daily)
        .map(|t| format!("<li><span class=\"text\">{}</span>{} kun</li>", escape(&t.title), t.current_streak(today)))
        .collect();
    let body = format!(
        r#"<p>Jami {total} ta vazifa, {done} tasi bajarilgan.</p>
<progress value="{done}" max="{max}"></progress>
<h2>Ketma-ketlik</h2><ul>{streaks}</ul>"#,
        total = tasks.len(),
        max = tasks.len().max(1),
    );
    Ok(layout("Statistika", &body))
}

fn profile_page(list: &List, message: &str) -> Result<Html<String>, StatusCode> {
    let db = auth::open(&list.db).map_err(fail)?;
    // Google ismi bo'lsa o'sha, bo'lmasa email
    let (hash, name): (String, String) = db
        .query_row(
            "SELECT hash, COALESCE(full_name, name) FROM users
             LEFT JOIN names ON email = name WHERE name = ?1",
            [&list.user],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(fail)?;

    // Google orqali kiradiganlarda parol yo'q
    let password = if hash == "google" {
        String::new()
    } else {
        format!(
            r#"<h2>Parolni o‘zgartirish</h2><p role="alert">{message}</p>
<form class="row" method="post" action="/profile">
<input type="password" name="old" placeholder="Eski parol" aria-label="Eski parol" required>
<input type="password" name="new" placeholder="Yangi parol" aria-label="Yangi parol" required>
<button>Saqlash</button></form>"#
        )
    };
    let body = format!(
        r#"<p>{name}</p>{password}
<form method="post" action="/logout"><button>Chiqish</button></form>"#,
        name = escape(&name),
    );
    Ok(layout("Profil", &body))
}

pub async fn profile(Extension(list): Extension<List>) -> Result<Html<String>, StatusCode> {
    profile_page(&list, "")
}

pub async fn change_password(
    Extension(list): Extension<List>,
    Form(f): Form<HashMap<String, String>>,
) -> Result<Response, StatusCode> {
    let field = |k| f.get(k).map(String::as_str).unwrap_or("");
    let db = auth::open(&list.db).map_err(fail)?;
    let hash: String = db
        .query_row("SELECT hash FROM users WHERE name = ?1", [&list.user], |r| r.get(0))
        .map_err(fail)?;
    let Ok(parsed) = PasswordHash::new(&hash) else {
        return Ok(profile_page(&list, "Siz Google orqali kirasiz, parol yo‘q")?.into_response());
    };

    if Argon2::default().verify_password(field("old").as_bytes(), &parsed).is_err() {
        return Ok(profile_page(&list, "Eski parol noto‘g‘ri")?.into_response());
    }
    if field("new").chars().count() < 8 {
        return Ok(profile_page(&list, "Yangi parol kamida 8 ta belgi bo‘lsin")?.into_response());
    }

    let salt = SaltString::generate(&mut OsRng);
    let new = Argon2::default()
        .hash_password(field("new").as_bytes(), &salt)
        .map_err(fail)?
        .to_string();
    db.execute("UPDATE users SET hash = ?1 WHERE name = ?2", [&new, &list.user]).map_err(fail)?;
    // barcha qurilmalardan chiqariladi, yangi parol bilan qayta kiriladi
    db.execute("DELETE FROM sessions WHERE name = ?1", [&list.user]).map_err(fail)?;
    Ok(Redirect::to("/login").into_response())
}
