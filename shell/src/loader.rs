pub use greninja_ui::loader::*;
use std::{collections::BTreeMap, time::Instant};

/// Chargements d’une sortie, ordonnés par numéro de connexion au socket de contrôle.
#[derive(Default)]
pub struct Sessions {
    active: BTreeMap<u64, String>,
    loader: Loader,
}

impl Sessions {
    pub fn loader(&self) -> &Loader {
        &self.loader
    }

    pub fn start(&mut self, serial: u64, label: String, now: Instant) {
        self.active.insert(serial, label);
        if let Some((&latest, text)) = self.active.last_key_value()
            && latest == serial
        {
            self.loader.show(text, now);
        }
    }

    pub fn end(&mut self, serial: u64, now: Instant) {
        let current = self
            .active
            .last_key_value()
            .is_some_and(|(&id, _)| id == serial);
        self.active.remove(&serial);
        if current {
            if let Some((_, label)) = self.active.last_key_value() {
                self.loader.show(label, now);
            } else {
                self.loader.finish(now);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn sessions_can_close_in_either_order() {
        let now = Instant::now();
        let mut sessions = Sessions::default();
        for first in [1, 2] {
            sessions.start(1, "A".into(), now);
            sessions.start(2, "B".into(), now);
            assert_eq!(sessions.loader.label(), "B");
            sessions.end(first, now);
            assert_eq!(sessions.loader.label(), if first == 1 { "B" } else { "A" });
            assert!(sessions.loader.visible(now, true));
            sessions.end(3 - first, now);
            assert!(sessions.loader.visible(now, false));
            assert!(!sessions.loader.visible(now + Duration::from_secs(1), false));
        }
    }
}
