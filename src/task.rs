use chrono::{Local, NaiveTime};

pub struct Task {
    pub title: String,
    pub time: Option<String>,
    pub done_at: Option<String>,
}

impl Task {
    pub fn new(title: &str, time: Option<String>) -> Self {
        Task {
            title: title.replace(['\t', '\n'], " "),
            time,
            done_at: None,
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

    pub fn to_line(&self) -> String {
        format!(
            "{}\t{}\t{}",
            self.done_at.as_deref().unwrap_or(""),
            self.time.as_deref().unwrap_or(""),
            self.title
        )
    }

    pub fn from_line(line: &str) -> Self {
        let parts: Vec<&str> = line.splitn(3, '\t').collect();

        if let [done_at, time, title] = parts[..] {
            Task {
                title: title.to_string(),
                time: Some(time.to_string()).filter(|s| !s.is_empty()),
                done_at: Some(done_at.to_string()).filter(|s| !s.is_empty()),
            }
        } else {
            Task::new(line, None)
        }
    }
}
