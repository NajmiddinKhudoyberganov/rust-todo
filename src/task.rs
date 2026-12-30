use chrono::{Local, NaiveDate, NaiveTime};

pub struct Task {
    pub title: String,
    pub time: Option<String>,
    pub done_at: Option<String>,
    pub daily: bool,
    pub streak: u32,
    pub last_day: Option<NaiveDate>,
}

impl Task {
    pub fn new(title: &str, time: Option<String>) -> Self {
        Task {
            title: title.replace(['\t', '\n'], " "),
            time,
            done_at: None,
            daily: false,
            streak: 0,
            last_day: None,
        }
    }

    pub fn parse_time(text: &str) -> Option<String> {
        NaiveTime::parse_from_str(text, "%H:%M")
            .ok()
            .map(|t| t.format("%H:%M").to_string())
    }

    pub fn complete(&mut self) {
        let now = Local::now();
        self.done_at = Some(now.format("%d.%m %H:%M").to_string());
        self.count_day(now.date_naive());
    }

    /// Tasodifan bosilgan "Bajarildi" ni bekor qiladi
    pub fn uncomplete(&mut self, today: NaiveDate) {
        self.done_at = None;
        if self.last_day == Some(today) {
            self.streak = self.streak.saturating_sub(1);
            self.last_day = today.pred_opt().filter(|_| self.streak > 0);
        }
    }

    /// Kecha ham bajarilgan bo'lsa +1, uzilish bo'lsa 1 dan boshlanadi
    fn count_day(&mut self, today: NaiveDate) {
        if self.last_day == Some(today) {
            return;
        }
        self.streak = self.current_streak(today) + 1;
        self.last_day = Some(today);
    }

    /// Oxirgi bajarilgan kun bugun yoki kecha bo'lmasa, zanjir uzilgan
    pub fn current_streak(&self, today: NaiveDate) -> u32 {
        let alive = self
            .last_day
            .is_some_and(|day| day == today || day.succ_opt() == Some(today));
        if alive { self.streak } else { 0 }
    }

    /// Kundalik vazifa boshqa kuni bajarilgan bo'lsa, yana bajarilmagan bo'ladi
    fn reset_if_new_day(&mut self, today: &str) {
        let old = self.done_at.as_ref().is_some_and(|at| !at.starts_with(today));
        if self.daily && old {
            self.done_at = None;
        }
    }

    /// Qator: done_at, time, title (TAB bilan).
    /// Kundalik vazifada yana: daily, streak, oxirgi bajarilgan kun
    pub fn to_line(&self) -> String {
        let mut line = format!(
            "{}\t{}\t{}",
            self.done_at.as_deref().unwrap_or(""),
            self.time.as_deref().unwrap_or(""),
            self.title
        );
        if self.daily {
            let day = self.last_day.map(|d| d.to_string()).unwrap_or_default();
            line.push_str(&format!("\tdaily\t{}\t{day}", self.streak));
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
            streak: parts.get(4).and_then(|s| s.parse().ok()).unwrap_or(0),
            last_day: parts.get(5).and_then(|s| s.parse().ok()),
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

    #[test]
    fn qaytarish_streakni_tiklaydi() {
        let day = |d| NaiveDate::from_ymd_opt(2027, 1, d).unwrap();
        let mut task = Task::new("Kitob", None);
        task.count_day(day(1));
        task.count_day(day(2));

        task.uncomplete(day(2));
        assert_eq!((task.streak, task.last_day), (1, Some(day(1))));

        task.count_day(day(2));
        assert_eq!(task.streak, 2);
    }

    #[test]
    fn ketma_ket_kunlarni_sanaydi() {
        let day = |d| NaiveDate::from_ymd_opt(2027, 1, d).unwrap();
        let mut task = Task::new("Kitob", None);
        task.daily = true;

        task.count_day(day(1));
        task.count_day(day(1));
        task.count_day(day(2));
        assert_eq!(task.streak, 2);
        assert_eq!(Task::from_line(&task.to_line()).last_day, Some(day(2)));
        assert_eq!(task.current_streak(day(3)), 2);
        assert_eq!(task.current_streak(day(4)), 0);

        task.count_day(day(5));
        assert_eq!(task.streak, 1);
    }
}
