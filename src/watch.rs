use crate::storage::{self, List};
use chrono::{Duration, Local, NaiveDateTime, NaiveTime};
use std::io;
use std::path::Path;
use std::process::Command;
use std::thread;

pub fn run(db: &Path) -> io::Result<()> {
    println!("Eslatma yoqildi");

    // bir daqiqa orqadan boshlaymiz: shu daqiqadagi vazifa ham eslatilsin
    let mut last = Local::now().naive_local() - Duration::minutes(1);

    loop {
        let now = Local::now().naive_local();

        // eslatmalar faqat kompyuter egasiga
        let tasks = match storage::owner(db)? {
            Some(user) => storage::load(&List { db: db.to_path_buf(), user })?,
            None => Vec::new(),
        };
        for task in tasks {
            let Some(time) = &task.time else { continue };
            if task.done_at.is_none() && is_due(time, last, now) {
                notify(time, &task.title);
            }
        }

        last = now;
        thread::sleep(std::time::Duration::from_secs(20));
    }
}

/// Vazifa soati (last, now] oralig'iga tushdimi?
/// Soat orqaga surilsa, oraliq bo'sh bo'ladi va eslatma chiqmaydi
fn is_due(time: &str, last: NaiveDateTime, now: NaiveDateTime) -> bool {
    let Ok(time) = NaiveTime::parse_from_str(time, "%H:%M") else {
        return false;
    };

    // shu soat oxirgi marta qachon kelgan: bugunmi yoki kecha
    let mut due = now.date().and_time(time);
    if due > now {
        due -= Duration::days(1);
    }
    due > last
}

fn notify(time: &str, title: &str) {
    println!("🔔 {time} — {title}");

    let sent = Command::new("notify-send")
        .arg("--urgency=critical")
        .arg(format!("Todo — {time}"))
        .arg(format!("Buni qiling: {title}"))
        .status();

    if !sent.is_ok_and(|status| status.success()) {
        println!("Bildirishnoma yuborilmadi (libnotify-bin o'rnatilganmi?)");
    }
}

#[cfg(test)]
mod tests {
    use super::is_due;
    use chrono::{NaiveDate, NaiveDateTime};

    fn at(day: u32, h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2027, 1, day)
            .unwrap()
            .and_hms_opt(h, m, 0)
            .unwrap()
    }

    #[test]
    fn faqat_bir_marta_eslatadi() {
        assert!(is_due("21:00", at(1, 20, 59), at(1, 21, 0)));
        assert!(!is_due("21:00", at(1, 21, 0), at(1, 21, 0)));
        assert!(!is_due("22:00", at(1, 20, 59), at(1, 21, 0)));
    }

    #[test]
    fn yarim_tundan_otganda_eslatadi() {
        assert!(is_due("00:00", at(1, 23, 59), at(2, 0, 0)));
        assert!(is_due("23:59", at(1, 23, 58), at(2, 0, 1)));
    }

    #[test]
    fn soat_orqaga_surilsa_jim_turadi() {
        for time in ["09:00", "20:59", "21:00", "22:00"] {
            assert!(!is_due(time, at(1, 21, 0), at(1, 20, 59)));
        }
    }
}
