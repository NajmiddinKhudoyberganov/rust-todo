use crate::{new_task, sort, storage, task::Task, watch};
use axum::extract::{Form, Request, State};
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
type File = State<PathBuf>;
type Fields = Form<HashMap<String, String>>;

pub fn run(path: PathBuf) -> io::Result<()> {
    let reminders = path.clone();
    let app = Router::new()
        .route("/", get(index))
        .route("/add", post(add))
        .route("/done", post(done))
        .route("/remove", post(remove))
        .layer(middleware::from_fn(local_only))
        .with_state(path);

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

fn load(path: &PathBuf) -> Result<Vec<Task>, StatusCode> {
    let mut tasks = storage::load(path).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    sort(&mut tasks);
    Ok(tasks)
}

fn save(path: &PathBuf, tasks: &[Task]) -> Result<Redirect, StatusCode> {
    storage::save(path, tasks).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Redirect::to("/"))
}

async fn index(State(path): File) -> Result<Html<String>, StatusCode> {
    Ok(Html(page(&load(&path)?, None)))
}

async fn add(State(path): File, Form(f): Fields) -> Result<Response, StatusCode> {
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
    (tasks.get(i)?.title == *f.get("title")?).then_some(i)
}

async fn done(State(path): File, Form(f): Fields) -> Result<Redirect, StatusCode> {
    let mut tasks = load(&path)?;
    if let Some(i) = find(&tasks, &f) {
        tasks[i].complete();
    }
    save(&path, &tasks)
}

async fn remove(State(path): File, Form(f): Fields) -> Result<Redirect, StatusCode> {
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
    let today = Local::now().date_naive();
    let mut rows = String::new();
    let error = error
        .map(|m| format!(r#"<p class="error" role="alert">{}</p>"#, escape(m)))
        .unwrap_or_default();

    for (i, task) in tasks.iter().enumerate() {
        let title = escape(&task.title);
        let time = escape(task.time.as_deref().unwrap_or(""));
        let note = if task.daily {
            format!("<small>har kuni, {} kun ketma-ket</small>", task.current_streak(today))
        } else {
            String::new()
        };
        let hidden = format!(
            r#"<input type="hidden" name="i" value="{i}"><input type="hidden" name="title" value="{title}">"#
        );
        let (class, check) = if task.done_at.is_some() {
            ("done", r#"<span class="mark">✓</span>"#.to_string())
        } else {
            ("", format!(r#"<form method="post" action="/done">{hidden}<button>Bajarildi</button></form>"#))
        };
        rows.push_str(&format!(
            r#"<li class="{class}"><time>{time}</time><div><span>{title}</span>{note}</div>{check}<form method="post" action="/remove">{hidden}<button class="quiet">O‘chirish</button></form></li>"#
        ));
    }
    if rows.is_empty() {
        rows = "<li>Ro‘yxat bo‘sh. Birinchi vazifani yuqorida qo‘shing.</li>".to_string();
    }

    format!(
        r#"<!doctype html><html lang="uz"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Bugungi ishlar</title>
<style>
:root {{ color-scheme: light dark; --bg: light-dark(#f3f6fb, #121a2b); --ink: light-dark(#17233d, #e6ecf7); --line: light-dark(#c5d1e8, #34425f); --blue: light-dark(#1f55c4, #8fb0ff); }}
body {{ background: var(--bg); color: var(--ink); font: 1rem/1.5 system-ui, sans-serif; max-width: 40rem; margin: 2rem auto; padding: 0 1rem; }}
h1 {{ font: 600 2rem Georgia, serif; }}
input, button {{ font: inherit; color: inherit; background: transparent; border: 1px solid var(--line); border-radius: 4px; padding: .35rem .6rem; }}
button {{ color: var(--blue); cursor: pointer; }}
.add {{ display: flex; flex-wrap: wrap; gap: .5rem; align-items: center; }}
.add [name=title] {{ flex: 1; min-width: 12rem; }}
ul {{ list-style: none; padding: 0; }}
li {{ display: flex; gap: .75rem; align-items: center; padding: .7rem 0; border-bottom: 1px solid var(--line); }}
time {{ width: 3.5rem; color: var(--blue); font-variant-numeric: tabular-nums; }}
li div {{ flex: 1; min-width: 0; overflow-wrap: anywhere; }}
small {{ display: block; opacity: .7; }}
.done span {{ text-decoration: line-through; opacity: .6; }}
.quiet {{ border: 0; }}
.error {{ color: light-dark(#a11d2d, #ff9aa5); }}
</style>
<h1>Bugungi ishlar</h1>
<form class="add" method="post" action="/add">
<input type="time" name="time" aria-label="Soat">
<input name="title" placeholder="Nima qilish kerak?" aria-label="Vazifa" required>
<label><input type="checkbox" name="daily"> har kuni</label>
<button>Qo‘shish</button>
</form>
{error}
<ul>{rows}</ul>"#
    )
}
