use crate::task::Task;
use std::fs;
use std::io;
use std::path::Path;

pub fn load(path: &Path) -> io::Result<Vec<Task>> {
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

pub fn save(path: &Path, tasks: &[Task]) -> io::Result<()> {
    let lines: Vec<String> = tasks.iter().map(Task::to_line).collect();
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    // avval vaqtinchalik faylga yozamiz, keyin almashtiramiz
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, lines.join("\n"))?;
    fs::rename(&tmp, path)
}
