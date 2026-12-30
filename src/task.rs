use chrono::{Local, NaiveTime};

pub struct Task {
    pub title: String,
    pub time: Option<String>,
    pub done_at: Option<String>,
    pub daily: bool,
}

impl Task {
    pub fn new(title: &str, time: Option<String>) -> Self {
        Task {
            title: title.replace(['\t', '\n'], " "),
            time,
            done_at: None,
            daily: false,
        }
    }

    pub fn parse_time(text: &str) -> Option<String> {
        NaiveTime::parse_from_str(text, "%H:%M")
            .ok()
            .map(|t| t.format("%H:%M").to_string())
    }

    pub fn complete(&mut self) {
        self.done_at = Some(Local::now().format("%d.%m %H:%M").to_string());
    }

    /// Kundalik vazifa boshqa kuni bajarilgan bo'lsa, yana bajarilmagan bo'ladi
    fn reset_if_new_day(&mut self, today: &str) {
        let old = self.done_at.as_ref().is_some_and(|at| !at.starts_with(today));
        if self.daily && old {
            self.done_at = None;
        }
    }

    /// Qator: done_at<TAB>time<TAB>title, kundalik bo'lsa oxirida <TAB>daily
    pub fn to_line(&self) -> String {
        let mut line = format!(
            "{}\t{}\t{}",
            self.done_at.as_deref().unwrap_or(""),
            self.time.as_deref().unwrap_or(""),
            self.title
        );
        if self.daily {
            line.push_str("\tdaily");
        }
        line
    }

    pub fn from_line(line: &str) -> Self {
        let parts: Vec<&str> = line.split('\t').collect();

        if parts.len() < 3 {
            return Task::new(line, None);
        }

        let mut task = Task {
            title: parts[2].to_string(),
            time: Some(parts[1].to_string()).filter(|s| !s.is_empty()),
            done_at: Some(parts[0].to_string()).filter(|s| !s.is_empty()),
            daily: parts.get(3) == Some(&"daily"),
        };
        task.reset_if_new_day(&Local::now().format("%d.%m").to_string());
        task
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kundalik_vazifa_yangi_kunda_qaytadi() {
        let mut task = Task::new("Kitob", None);
        task.daily = true;
        task.done_at = Some("30.12 21:00".to_string());

        task.reset_if_new_day("30.12");
        assert!(task.done_at.is_some());

        task.reset_if_new_day("31.12");
        assert!(task.done_at.is_none());
    }

    #[test]
    fn daily_belgisi_saqlanadi() {
        let mut task = Task::new("Kitob", Some("21:00".to_string()));
        task.daily = true;
        assert!(Task::from_line(&task.to_line()).daily);
        assert!(!Task::from_line("\t21:00\tKitob").daily);
    }
}
