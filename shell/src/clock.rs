//! Wall-clock sampling is injected in tests; no elapsed-minute arithmetic.
use chrono::{DateTime, Datelike, FixedOffset, Local};
#[derive(Debug, Default)]
pub struct Clock {
    pub label: String,
    pub date: String,
}
impl Clock {
    pub fn sample(&mut self, now: DateTime<FixedOffset>) -> bool {
        let label = now.format("%H:%M").to_string();
        let date = french_date(&now);
        let changed = label != self.label;
        self.label = label;
        self.date = date;
        changed
    }
    pub fn now(&mut self) -> bool {
        self.sample(Local::now().fixed_offset())
    }
}

fn french_date(now: &DateTime<FixedOffset>) -> String {
    const DAYS: [&str; 7] = [
        "Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche",
    ];
    const MONTHS: [&str; 12] = [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ];
    format!(
        "{} {} {} {}",
        DAYS[now.weekday().num_days_from_monday() as usize],
        now.day(),
        MONTHS[now.month() as usize - 1],
        now.year()
    )
}
