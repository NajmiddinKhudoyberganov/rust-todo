use crate::{auth, task::Task};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Bitta foydalanuvchining ro'yxati
#[derive(Clone)]
pub struct List {
    pub db: PathBuf,
    pub user: String,
}

/// Birinchi ro'yxatdan o'tgan odam: shu kompyuter egasi
pub fn owner(db: &Path) -> io::Result<Option<String>> {
    auth::open(db)
        .and_then(|c| {
            c.query_row("SELECT name FROM users ORDER BY rowid LIMIT 1", [], |r| r.get(0))
                .optional()
        })
        .map_err(io::Error::other)
}

pub fn load(list: &List) -> io::Result<Vec<Task>> {
    let mut db = auth::open(&list.db).map_err(io::Error::other)?;
    import_old_file(&mut db, list)?;

    let mut query = db
        .prepare("SELECT line FROM tasks WHERE user = ?1 ORDER BY rowid")
        .map_err(io::Error::other)?;
    let rows = query
        .query_map([&list.user], |r| r.get::<_, String>(0))
        .map_err(io::Error::other)?;
    rows.map(|line| line.map(|l| Task::from_line(&l)).map_err(io::Error::other))
        .collect()
}

pub fn save(list: &List, tasks: &[Task]) -> io::Result<()> {
    let mut db = auth::open(&list.db).map_err(io::Error::other)?;
    let write = |db: &mut Connection| -> rusqlite::Result<()> {
        // tranzaksiya: yo hammasi saqlanadi, yo hech narsa o'zgarmaydi
        let tx = db.transaction()?;
        tx.execute("DELETE FROM tasks WHERE user = ?1", [&list.user])?;
        for task in tasks {
            tx.execute("INSERT INTO tasks VALUES (?1, ?2)", [&list.user, &task.to_line()])?;
        }
        tx.commit()
    };
    write(&mut db).map_err(io::Error::other)
}

/// Eski todo.txt bir marta egasining ro'yxatiga ko'chiriladi
fn import_old_file(db: &mut Connection, list: &List) -> io::Result<()> {
    let old = list.db.with_file_name("todo.txt");
    if !old.exists() || owner(&list.db)?.as_ref() != Some(&list.user) {
        return Ok(());
    }
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(io::Error::other)?;
    // boshqa oqim ulgurgan bo'lishi mumkin
    if old.exists() {
        for line in fs::read_to_string(&old)?.lines().filter(|l| !l.trim().is_empty()) {
            tx.execute("INSERT INTO tasks VALUES (?1, ?2)", [list.user.as_str(), line])
                .map_err(io::Error::other)?;
        }
        fs::rename(&old, old.with_extension("txt.bak"))?;
    }
    tx.commit().map_err(io::Error::other)
}
