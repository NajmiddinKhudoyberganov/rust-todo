use crate::task::Task;
use std::fs;
use std::io;

pub fn load(path: &str) -> io::Result<Vec<Task>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(Task::from_line)
            .collect()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

pub fn save(path: &str, tasks: &[Task]) -> io::Result<()> {
    let lines: Vec<String> = tasks.iter().map(Task::to_line).collect();
    fs::write(path, lines.join("\n"))
}
