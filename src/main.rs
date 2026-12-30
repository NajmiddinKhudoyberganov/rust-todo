mod storage;
mod watch;
mod task;

use chrono::Local;
use std::env;
use std::io;
use std::path::PathBuf;
use task::Task;

const HELP: &str = "Ishlatish: todo add [soat] <matn> [--daily] | list | streak | done <raqam> | remove <raqam> | clear | watch";

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let file = data_file()?;
    let mut tasks = storage::load(&file)?;
    sort(&mut tasks);

    match args.first().map(String::as_str) {
        Some("add") => match new_task(&args[1..]) {
            Ok(task) => {
                tasks.push(task);
                sort(&mut tasks);
                storage::save(&file, &tasks)?;
                println!("Qo'shildi");
            }
            Err(message) => println!("{message}"),
        },
        Some("list") => list(&tasks),
        Some("streak") => streak(&tasks),
        Some("watch") => watch::run(&file)?,
        Some("done") => match index(args.get(1), tasks.len()) {
            Some(i) => {
                tasks[i].complete();
                storage::save(&file, &tasks)?;
                println!("Bajarildi: {}", tasks[i].title);
            }
            None => println!("Noto'g'ri raqam"),
        },
        Some("remove") => match index(args.get(1), tasks.len()) {
            Some(i) => {
                let task = tasks.remove(i);
                storage::save(&file, &tasks)?;
                println!("O'chirildi: {}", task.title);
            }
            None => println!("Noto'g'ri raqam"),
        },
        Some("clear") => {
            storage::save(&file, &[])?;
            println!("Hamma vazifalar o'chirildi");
        }
        _ => println!("{HELP}"),
    }

    Ok(())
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
        return Err(HELP);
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

/// "1" -> Some(0), mavjud bo'lmagan raqam -> None
fn index(arg: Option<&String>, len: usize) -> Option<usize> {
    let n: usize = arg?.parse().ok()?;
    (1..=len).contains(&n).then(|| n - 1)
}

fn list(tasks: &[Task]) {
    if tasks.is_empty() {
        println!("Ro'yxat bo'sh");
    }

    for (i, task) in tasks.iter().enumerate() {
        let mark = if task.done_at.is_some() { "x" } else { " " };
        let time = task.time.as_deref().unwrap_or("  -  ");
        let done = match &task.done_at {
            Some(at) => format!(" (bajarildi: {at})"),
            None => String::new(),
        };
        let repeat = if task.daily { " (har kuni)" } else { "" };
        println!("{}. [{mark}] {time}  {}{repeat}{done}", i + 1, task.title);
    }
}

fn streak(tasks: &[Task]) {
    let today = Local::now().date_naive();
    for task in tasks.iter().filter(|t| t.daily) {
        println!("{}: {} kun", task.title, task.current_streak(today));
    }
}
