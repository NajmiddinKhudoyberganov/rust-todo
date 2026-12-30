mod auth;
mod google;
mod pages;
mod storage;
mod task;
mod watch;
mod web;

use std::env;
use std::io;
use std::path::PathBuf;
use task::Task;

fn main() -> io::Result<()> {
    web::run(data_file()?)
}

/// $XDG_DATA_HOME/todo/todo.txt, odatda ~/.local/share/todo/todo.txt
fn data_file() -> io::Result<PathBuf> {
    let dir = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .ok_or_else(|| io::Error::other("HOME topilmadi"))?;
    Ok(dir.join("todo/todo.txt"))
}

/// Soati borlar oldin (erta soatdan), soatsizlar oxirida
fn sort(tasks: &mut [Task]) {
    tasks.sort_by_key(|t| (t.time.is_none(), t.time.clone()));
}

fn new_task(words: &[String]) -> Result<Task, &'static str> {
    let daily = words.iter().any(|w| w == "--daily");
    let words: Vec<String> = words.iter().filter(|w| *w != "--daily").cloned().collect();

    let Some(first) = words.first() else {
        return Err("Vazifa matnini yozing");
    };

    let (time, rest) = match Task::parse_time(first) {
        Some(time) => (Some(time), &words[1..]),
        None if looks_like_time(first) => return Err("Noto'g'ri soat, masalan: 21:00"),
        None => (None, &words[..]),
    };

    let title = rest.join(" ");
    if title.trim().is_empty() {
        return Err("Vazifa matnini yozing");
    }

    let mut task = Task::new(&title, time);
    task.daily = daily;
    Ok(task)
}

fn looks_like_time(text: &str) -> bool {
    text.contains(':') && text.chars().all(|c| c.is_ascii_digit() || c == ':')
}
