mod storage;
mod task;

use std::env;
use std::fs;

const FILE: &str = "todo.txt";

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut tasks: Vec<String> = fs::read_to_string(FILE)
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect();

    match args.first().map(String::as_str) {
        Some("add") if args.len() > 1 => {
            tasks.push(args[1..].join(" "));
            save(&tasks);
            println!("Qo'shildi");
        }
        Some("clear") => {
            tasks.clear();
            save(&tasks);
            println!("Hamma vazifalar o'chirildi");
        }
        Some("list") => {
            for (i, task) in tasks.iter().enumerate() {
                println!("{}. {}", i + 1, task);
            }
        }
        Some("done") => match args.get(1).and_then(|s| s.parse::<usize>().ok()) {
            Some(n) if n >= 1 && n <= tasks.len() => {
                let task = tasks.remove(n - 1);
                save(&tasks);
                println!("Bajarildi: {task}");
            }
            _ => println!("Noto'g'ri raqam"),
        },
        _ => println!("Ishlatish: todo add <matn> | list | done <raqam> | clear"),
    }
}

fn save(tasks: &[String]) {
    fs::write(FILE, tasks.join("\n")).expect("Faylga yozib bo'lmadi");
}