use crate::{chrome::STANDARD as CURVE, motion::cubic};
use iced::Color;
use std::time::Instant;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockButton {
    Reveal,
    Submit,
}

// Durées (secondes) reprises de prototype-source.html.
pub const T_GLINT: f32 = 0.220;
pub const T_SLASH_IN: f32 = 0.180;
pub const T_ICON_TICK: f32 = 0.160;
pub const T_SHAKE: f32 = 0.260;
pub const T_FIELD_SLASH: f32 = 0.280;
pub const T_BANNER: f32 = 0.200;
pub const T_TONE: f32 = 0.180;
pub const T_GLYPH_TONE: f32 = 0.120;
pub const T_HOVER: f32 = 0.120;
pub const T_SWEEP: f32 = 0.900;
pub const T_DOT: f32 = 0.700;
pub const T_CARET: f32 = 1.1;
pub const T_ENTER_TOTAL: f32 = 0.320;
pub const T_EXIT_HOLD: f32 = 0.180;
pub const T_EXIT_FADE: f32 = 0.160;
pub const UNLOCK_EXIT_MS: u64 = 340;

#[derive(Debug, Clone, Copy, Default)]
struct HoverTrack {
    on: bool,
    from: f32,
    at: Option<Instant>,
}

#[derive(Debug, Clone, Default)]
pub struct LockMotion {
    pub now: Option<Instant>,
    pub enter_at: Option<Instant>,
    pub exit_at: Option<Instant>,
    pub typing_at: Option<Instant>,
    /// Index du premier glyphe ajouté par la dernière frappe (`pipSlashIn` / `charSlashIn`).
    pub typed_from: Option<usize>,
    pub shake_at: Option<Instant>,
    pub slash_at: Option<Instant>,
    pub verify_started_at: Option<Instant>,
    pub banner_at: Option<Instant>,
    /// Début de la transition de teinte (filet, deux-points, icônes, fond du champ, glyphes).
    pub tone_at: Option<Instant>,
    /// Valeurs affichées au début de la transition : (teinte, fond du champ, glyphes).
    pub tone_from: Option<(Color, Color, Color)>,
    reveal_hover: HoverTrack,
    submit_hover: HoverTrack,
}

impl LockMotion {
    pub fn progress(&self, at: Option<Instant>, secs: f32) -> Option<f32> {
        let (now, at) = (self.now?, at?);
        let t = now.saturating_duration_since(at).as_secs_f32() / secs;
        (t < 1.0).then_some(t.max(0.0))
    }

    fn elapsed_since(&self, at: Option<Instant>) -> Option<f32> {
        let (now, at) = (self.now?, at?);
        Some(now.saturating_duration_since(at).as_secs_f32())
    }

    fn enter_stage(&self, reduced: bool, delay: f32, dur: f32) -> f32 {
        if reduced {
            return 1.0;
        }
        let Some(dt) = self.elapsed_since(self.enter_at) else {
            return 1.0;
        };
        if dt <= delay {
            return 0.0;
        }
        let t = ((dt - delay) / dur).clamp(0.0, 1.0);
        cubic(CURVE, t)
    }

    fn exit_progress(&self, reduced: bool) -> f32 {
        if reduced {
            return 0.0;
        }
        let Some(dt) = self.elapsed_since(self.exit_at) else {
            return 0.0;
        };
        if dt <= T_EXIT_HOLD {
            return 0.0;
        }
        cubic(CURVE, ((dt - T_EXIT_HOLD) / T_EXIT_FADE).clamp(0.0, 1.0))
    }

    /// Opacité du fond illustré + voile (entrée 160 ms, sortie sur les 160 ms finaux).
    pub fn backdrop_alpha(&self, reduced: bool) -> f32 {
        let enter = self.enter_stage(reduced, 0.0, 0.160);
        let exit = (1.0 - self.exit_progress(reduced)).powf(0.75);
        (enter * exit).clamp(0.0, 1.0)
    }

    /// Entrée/sortie du bloc horloge : (opacité, décalage vertical en px logiques).
    pub fn clock_pose(&self, reduced: bool) -> (f32, f32) {
        let enter = self.enter_stage(reduced, 0.040, 0.220);
        let exit = self.exit_progress(reduced);
        let alpha = (enter * (1.0 - exit)).clamp(0.0, 1.0);
        let dy = -18.0 * (1.0 - enter) - 14.0 * exit;
        (alpha, dy)
    }

    /// Entrée/sortie de la dalle de saisie : (opacité, décalage vertical en px logiques).
    pub fn field_pose(&self, reduced: bool) -> (f32, f32) {
        let enter = self.enter_stage(reduced, 0.080, 0.240);
        let exit = self.exit_progress(reduced);
        let alpha = (enter * (1.0 - exit)).clamp(0.0, 1.0);
        let dy = 16.0 * (1.0 - enter) + 12.0 * exit;
        (alpha, dy)
    }

    /// Entrée/sortie du pied de page : (opacité, décalage vertical en px logiques).
    pub fn footer_pose(&self, reduced: bool) -> (f32, f32) {
        let enter = self.enter_stage(reduced, 0.120, 0.200);
        let exit = self.exit_progress(reduced);
        let alpha = (enter * (1.0 - exit)).clamp(0.0, 1.0);
        let dy = 10.0 * (1.0 - enter) + 8.0 * exit;
        (alpha, dy)
    }

    /// Opacité de sortie du bandeau de succès.
    pub fn exit_visibility(&self, reduced: bool) -> f32 {
        (1.0 - self.exit_progress(reduced)).clamp(0.0, 1.0)
    }

    pub fn active(&self, at: Option<Instant>, secs: f32) -> bool {
        self.progress(at, secs + 0.02).is_some()
    }

    /// `searchTypeGlint` : progression adoucie du reflet sur le filet.
    pub fn typing_glint(&self, reduced: bool) -> Option<f32> {
        if reduced {
            return None;
        }
        self.progress(self.typing_at, T_GLINT)
            .map(|t| cubic(CURVE, t))
    }

    /// `pipSlashIn` / `charSlashIn` : (premier index animé, progression brute, adoucie).
    pub fn slash_in(&self, reduced: bool) -> Option<(usize, f32, f32)> {
        if reduced {
            return None;
        }
        let from = self.typed_from?;
        let t = self.progress(self.typing_at, T_SLASH_IN)?;
        Some((from, t, cubic(CURVE, t)))
    }

    /// `iconTick` : (échelle, rotation en degrés).
    pub fn icon_tick(&self, reduced: bool) -> (f32, f32) {
        if reduced {
            return (1.0, 0.0);
        }
        match self.progress(self.typing_at, T_ICON_TICK) {
            Some(t) if t < 0.45 => {
                let f = cubic(CURVE, t / 0.45);
                (1.0 + 0.18 * f, -6.0 * f)
            }
            Some(t) => {
                let f = cubic(CURVE, (t - 0.45) / 0.55);
                (1.18 - 0.18 * f, -6.0 + 6.0 * f)
            }
            None => (1.0, 0.0),
        }
    }

    /// `lockShake` : 0 → -9 → +8 → -5 → 0 px, chaque segment adouci, sans rebond.
    pub fn shake_offset_px(&self, reduced: bool, s: f32) -> f32 {
        if reduced {
            return 0.0;
        }
        let Some(t) = self.progress(self.shake_at, T_SHAKE) else {
            return 0.0;
        };
        let seg =
            |a: f32, b: f32, t0: f32, t1: f32| a + (b - a) * cubic(CURVE, (t - t0) / (t1 - t0));
        let px = if t < 0.20 {
            seg(0.0, -9.0, 0.0, 0.20)
        } else if t < 0.45 {
            seg(-9.0, 8.0, 0.20, 0.45)
        } else if t < 0.70 {
            seg(8.0, -5.0, 0.45, 0.70)
        } else {
            seg(-5.0, 0.0, 0.70, 1.0)
        };
        px * s
    }

    /// `fieldSlash` : (translation en fraction de largeur, opacité).
    pub fn field_slash(&self, reduced: bool) -> Option<(f32, f32)> {
        if reduced {
            return None;
        }
        let e = cubic(CURVE, self.progress(self.slash_at, T_FIELD_SLASH)?);
        Some((-0.6 + 1.2 * e, 0.32 * (1.0 - e)))
    }

    /// `bannerIn` : (opacité, décalage vertical en px logiques avant échelle).
    pub fn banner_in(&self, reduced: bool) -> (f32, f32) {
        if reduced {
            return (1.0, 0.0);
        }
        match self.progress(self.banner_at, T_BANNER) {
            Some(t) => {
                let e = cubic(CURVE, t);
                (e, -8.0 * (1.0 - e))
            }
            None => (1.0, 0.0),
        }
    }

    /// `verifySweep` : progression linéaire en boucle (900 ms).
    pub fn verify_sweep(&self, reduced: bool) -> Option<f32> {
        if reduced {
            return None;
        }
        let (now, at) = (self.now?, self.verify_started_at?);
        Some((now.saturating_duration_since(at).as_secs_f32() / T_SWEEP).fract())
    }

    /// `dotPulse` : opacité 0.35 ↔ 1 en alternance (700 ms).
    pub fn dot_pulse(&self, reduced: bool) -> f32 {
        if reduced {
            return 1.0;
        }
        let (Some(now), Some(at)) = (self.now, self.verify_started_at) else {
            return 1.0;
        };
        let cycles = now.saturating_duration_since(at).as_secs_f32() / T_DOT;
        let f = cycles.fract();
        let x = if (cycles as u32).is_multiple_of(2) {
            cubic(CURVE, f)
        } else {
            1.0 - cubic(CURVE, f)
        };
        0.35 + 0.65 * x
    }

    /// `caretBlink` : opaque 55 % du cycle de 1,1 s puis 0.15, relancé à chaque frappe.
    pub fn caret_alpha(&self, reduced: bool) -> f32 {
        if reduced {
            return 1.0;
        }
        let (Some(now), Some(at)) = (self.now, self.typing_at) else {
            return 1.0;
        };
        let phase = (now.saturating_duration_since(at).as_secs_f32() / T_CARET).fract();
        if phase < 0.555 { 1.0 } else { 0.15 }
    }

    pub fn hovering(&self) -> bool {
        self.active(self.reveal_hover.at, T_HOVER) || self.active(self.submit_hover.at, T_HOVER)
    }

    fn hover_track(&self, button: LockButton) -> &HoverTrack {
        match button {
            LockButton::Reveal => &self.reveal_hover,
            LockButton::Submit => &self.submit_hover,
        }
    }

    /// Survol des boutons (120 ms).
    pub fn hover(&self, button: LockButton, reduced: bool) -> f32 {
        let track = self.hover_track(button);
        let target = f32::from(u8::from(track.on));
        if reduced {
            return target;
        }
        match self.progress(track.at, T_HOVER) {
            Some(t) => track.from + (target - track.from) * cubic(CURVE, t),
            None => target,
        }
    }

    pub fn set_hover(&mut self, button: LockButton, on: bool, now: Instant, reduced: bool) {
        let current = self.hover(button, reduced);
        let track = match button {
            LockButton::Reveal => &mut self.reveal_hover,
            LockButton::Submit => &mut self.submit_hover,
        };
        if track.on != on {
            *track = HoverTrack {
                on,
                from: current,
                at: Some(now),
            };
        }
    }
}
