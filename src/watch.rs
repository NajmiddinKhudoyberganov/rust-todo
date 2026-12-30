use crate::storage;
use chrono::{Duration, Local};
use std::io;
use std::path::Path;
use std::process::Command;
use std::thread;

pub fn run(path: &Path) -> io::Result<()> {
    println!("Eslatma yoqildi. To'xtatish uchun Ctrl+C");

    // bir daqiqa orqadan boshlaymiz: shu daqiqadagi vazifa ham eslatilsin
    let mut last = (Local::now() - Duration::minutes(1)).format("%H:%M").to_string();

    loop {
        let now = Local::now().format("%H:%M").to_string();

        for task in storage::load(path)? {
            let Some(time) = &task.time else { continue };
            if task.done_at.is_none() && is_due(time, &last, &now) {
                notify(time, &task.title);
            }
        }

        last = now;
        thread::sleep(std::time::Duration::from_secs(20));
    }
}

/// Vazifa soati oxirgi tekshiruvdan keyin keldimi?
fn is_due(time: &str, last: &str, now: &str) -> bool {
    if last <= now {
        time > last && time <= now
    } else {
        // yarim tundan o'tildi
        time > last || time <= now
    }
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

    #[test]
    fn faqat_bir_marta_eslatadi() {
        assert!(is_due("21:00", "20:59", "21:00"));
        assert!(!is_due("21:00", "21:00", "21:00"));
        assert!(!is_due("22:00", "20:59", "21:00"));
        assert!(is_due("00:00", "23:59", "00:00"));
    }
}
