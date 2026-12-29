//! Wall-clock sampling is injected in tests; no elapsed-minute arithmetic.
use chrono::{DateTime, Datelike, FixedOffset, Local, Timelike};
use std::time::Duration;

/// Durée restante jusqu'au changement de minute suivant (avec une marge de 20 ms
/// pour éviter de se réveiller juste avant la bascule de l'horloge locale).
pub fn until_next_minute<Tz: chrono::TimeZone>(now: DateTime<Tz>) -> Duration {
    let sec = now.second().min(59);
    let nanos = now.nanosecond().min(999_999_999);
    let remaining_ns =
        (60_u64 - u64::from(sec)) * 1_000_000_000_u64 - u64::from(nanos) + 20_000_000;
    Duration::from_nanos(remaining_ns)
}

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
