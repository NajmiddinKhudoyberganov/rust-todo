use crate::{auth, new_task, sort, storage::{self, List}, task::Task, watch};
use axum::extract::{Extension, Form, Request};
use axum::http::{header, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::Router;
use chrono::Local;
use std::collections::HashMap;
use std::io;
use std::path::PathBuf;

const ADDR: &str = "127.0.0.1:3000";
type File = Extension<List>;
type Fields = Form<HashMap<String, String>>;

pub fn run(path: PathBuf) -> io::Result<()> {
    let reminders = path.with_file_name("users.db");
    let app = Router::new()
        .route("/", get(index))
        .route("/add", post(add))
        .route("/done", post(done))
        .route("/undo", post(undo))
        .route("/edit", post(change))
        .route("/remove", post(remove));

    let db = path.with_file_name("users.db");
    if let Some(dir) = db.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // vazifa sahifalari faqat kirganlarga ochiq
    let app = app
        .route_layer(middleware::from_fn_with_state(db.clone(), auth::require))
        .merge(auth::routes(db))
        .layer(middleware::from_fn(local_only));

    // bitta oqim va handlerlarda await yo'q: fayl bilan so'rovlar navbat bilan ishlaydi
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let listener = tokio::net::TcpListener::bind(ADDR).await?;
            // eslatmalar sayt bilan birga, alohida oqimda ishlaydi
            std::thread::spawn(move || {
                if let Err(e) = watch::run(&reminders) {
                    eprintln!("Eslatma to'xtadi: {e}");
                }
            });
            println!("Brauzerda oching: http://{ADDR}  (to'xtatish: Ctrl+C)");
            axum::serve(listener, app).await
        })
}

/// Boshqa saytlar brauzeringiz orqali ro'yxatni o'qiy yoki o'zgartira olmasin
async fn local_only(request: Request, next: Next) -> Response {
    let allowed = {
        let text = |name| request.headers().get(name).and_then(|v| v.to_str().ok());
        let local = |host: &str| host == ADDR || host == "localhost:3000";

        text(header::HOST).is_some_and(local)
            && (request.method() != Method::POST
                || text(header::ORIGIN)
                    .and_then(|o| o.strip_prefix("http://"))
                    .is_some_and(local))
    };

    if allowed {
        next.run(request).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    }
}

fn load(path: &List) -> Result<Vec<Task>, StatusCode> {
    let mut tasks = storage::load(path).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    sort(&mut tasks);
    Ok(tasks)
}

fn save(path: &List, tasks: &[Task]) -> Result<Redirect, StatusCode> {
    storage::save(path, tasks).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Redirect::to("/"))
}

async fn index(Extension(path): File) -> Result<Html<String>, StatusCode> {
    Ok(Html(page(&load(&path)?, None)))
}

async fn add(Extension(path): File, Form(f): Fields) -> Result<Response, StatusCode> {
    let field = |name| f.get(name).map(String::as_str).unwrap_or("");
    let mut words: Vec<String> = Vec::new();
    if !field("time").is_empty() {
        words.push(field("time").to_string());
    }
    words.extend(field("title").split_whitespace().map(String::from));
    if f.contains_key("daily") {
        words.push("--daily".to_string());
    }

    let mut tasks = load(&path)?;
    let task = match new_task(&words) {
        Ok(task) => task,
        Err(message) => {
            let html = Html(page(&tasks, Some(message)));
            return Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response());
        }
    };
    tasks.push(task);
    sort(&mut tasks);
    Ok(save(&path, &tasks)?.into_response())
}

/// Raqam va matn mos kelsagina topadi: ro'yxat boshqa oynada o'zgargan bo'lishi mumkin
fn find(tasks: &[Task], f: &HashMap<String, String>) -> Option<usize> {
    let i: usize = f.get("i")?.parse().ok()?;
    (tasks.get(i)?.title == *f.get("old")?).then_some(i)
}

async fn done(Extension(path): File, Form(f): Fields) -> Result<Redirect, StatusCode> {
    let mut tasks = load(&path)?;
    if let Some(i) = find(&tasks, &f) {
        tasks[i].complete();
    }
    save(&path, &tasks)
}

async fn undo(Extension(path): File, Form(f): Fields) -> Result<Redirect, StatusCode> {
    let mut tasks = load(&path)?;
    if let Some(i) = find(&tasks, &f) {
        tasks[i].uncomplete(Local::now().date_naive());
    }
    save(&path, &tasks)
}

async fn change(Extension(path): File, Form(f): Fields) -> Result<Response, StatusCode> {
    let field = |name| f.get(name).map(String::as_str).unwrap_or("").trim();
    let mut tasks = load(&path)?;

    if field("title").is_empty() {
        let html = Html(page(&tasks, Some("Vazifa matnini yozing")));
        return Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response());
    }
    if let Some(i) = find(&tasks, &f) {
        tasks[i].title = Task::new(field("title"), None).title;
        tasks[i].time = Task::parse_time(field("time"));
        tasks[i].daily = f.contains_key("daily");
        sort(&mut tasks);
    }
    Ok(save(&path, &tasks)?.into_response())
}

async fn remove(Extension(path): File, Form(f): Fields) -> Result<Redirect, StatusCode> {
    let mut tasks = load(&path)?;
    if let Some(i) = find(&tasks, &f) {
        tasks.remove(i);
    }
    save(&path, &tasks)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn page(tasks: &[Task], error: Option<&str>) -> String {
    let now = Local::now();
    let today = now.date_naive();
    let left = tasks.iter().filter(|t| t.done_at.is_none()).count();
    let error = error
        .map(|m| format!(r#"<p class="error" role="alert">{}</p>"#, escape(m)))
        .unwrap_or_default();
    let mut rows = String::new();

    for (i, task) in tasks.iter().enumerate() {
        let title = escape(&task.title);
        let time = escape(task.time.as_deref().unwrap_or(""));
        let checked = if task.daily { "checked" } else { "" };
        let note = if task.daily {
            format!("<small>har kuni, {} kun ketma-ket</small>", task.current_streak(today))
        } else {
            String::new()
        };
        let hidden = format!(
            r#"<input type="hidden" name="i" value="{i}"><input type="hidden" name="old" value="{title}">"#
        );
        let (class, action, label, mark) = if task.done_at.is_some() {
            ("done", "/undo", "Qaytarish", "✓")
        } else {
            ("", "/done", "Bajarildi", "")
        };
        rows.push_str(&format!(
            r#"<li class="{class}">
<form method="post" action="{action}">{hidden}<button class="check" aria-label="{label}" title="{label}">{mark}</button></form>
<time>{time}</time><div class="text"><span>{title}</span>{note}</div>
<details><summary>Tahrirlash</summary>
<form class="row" method="post" action="/edit">{hidden}
<input type="time" name="time" value="{time}" aria-label="Soat">
<input name="title" value="{title}" aria-label="Vazifa" required>
<label><input type="checkbox" name="daily" {checked}> har kuni</label>
<button>Saqlash</button></form>
<form method="post" action="/remove">{hidden}<button class="delete">O‘chirish</button></form>
</details></li>"#
        ));
    }
    if rows.is_empty() {
        rows = "<li>Ro‘yxat bo‘sh. Birinchi vazifani yuqorida qo‘shing.</li>".to_string();
    }
    let date = now.format("%d.%m.%Y");

    format!(
        r#"<!doctype html><html lang="uz"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Bugungi ishlar</title>
<style>
:root {{ color-scheme: light dark; --bg: light-dark(#eef3fb, #101828); --paper: light-dark(#fff, #18233a); --ink: light-dark(#17233d, #e6ecf7); --line: light-dark(#cbd8ef, #31405f); --blue: light-dark(#1f55c4, #8fb0ff); --red: light-dark(#b3263a, #ff9aa5); }}
body {{ background: var(--bg); color: var(--ink); font: 1rem/1.5 system-ui, sans-serif; margin: 0; padding: 2rem 1rem; }}
main {{ max-width: 42rem; margin: auto; background: var(--paper); border-left: 3px double var(--red); padding: 1.5rem; }}
h1 {{ font: 600 2.2rem/1.2 Georgia, serif; margin: 0; }}
header p {{ margin: .25rem 0 1.5rem; }}
input, button {{ font: inherit; color: inherit; background: transparent; border: 1px solid var(--line); border-radius: 4px; padding: .35rem .6rem; }}
button, summary {{ color: var(--blue); cursor: pointer; }}
.row {{ display: flex; flex-wrap: wrap; gap: .5rem; align-items: center; margin: .5rem 0; }}
.row [name=title] {{ flex: 1; min-width: 10rem; }}
ul {{ list-style: none; padding: 0; }}
li {{ display: flex; flex-wrap: wrap; gap: .75rem; align-items: center; padding: .75rem 0; border-bottom: 1px solid var(--line); }}
.check {{ width: 2rem; height: 2rem; padding: 0; border: 2px solid var(--blue); border-radius: 50%; }}
time {{ width: 3.5rem; color: var(--blue); font-variant-numeric: tabular-nums; }}
.text {{ flex: 1; min-width: 0; overflow-wrap: anywhere; }}
small {{ display: block; opacity: .7; }}
.done .text span {{ text-decoration: line-through; opacity: .55; }}
details[open] {{ flex-basis: 100%; }}
.delete, .error {{ color: var(--red); }}
</style>
<main>
<header><h1>Bugungi ishlar</h1><p>{date}, {left} ta vazifa qoldi</p>
<form method="post" action="/logout"><button>Chiqish</button></form></header>
<form class="row" method="post" action="/add">
<input type="time" name="time" aria-label="Soat">
<input name="title" placeholder="Nima qilish kerak?" aria-label="Vazifa" required>
<label><input type="checkbox" name="daily"> har kuni</label>
<button>Qo‘shish</button>
</form>
{error}
<ul>{rows}</ul>
</main>"#
    )
}
