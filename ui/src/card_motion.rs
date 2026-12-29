use crate::{
    chrome::STANDARD as CURVE,
    motion::{Transition, cubic},
};
use std::time::Instant;
pub const ACTIVATE_MS: u64 = 460;
pub const GLINT_DURATION: f64 = 0.340;
pub const CARD_SNAP_DURATION: f64 = 0.190;
pub const CARD_SLICE_DURATION: f64 = 0.280;
pub const TEXT_SLIDE_DURATION: f64 = 0.180;
pub const TILE_PUNCH_DURATION: f64 = 0.180;
pub const CTA_SLIDE_DURATION: f64 = 0.190;
pub const TYPING_DURATION: f64 = 0.220;
pub const ICON_TICK_DURATION: f64 = 0.160;
pub const COUNT_TICK_DURATION: f64 = 0.180;
pub const CHAR_SLASH_DURATION: f64 = 0.180;
pub const HL_POP_DURATION: f64 = 0.160;
pub const FILTER_IN_DURATION: f64 = 0.180;
pub const FILTER_IN_SEL_DURATION: f64 = 0.190;
pub const FILTER_STAGGER: f64 = 0.022;
pub const ACTIVATE_DURATION: f64 = ACTIVATE_MS as f64 / 1000.;
pub const CONFIRM_DURATION: f64 = 0.240;
pub const ACTIVATE_SLASH_DURATION: f64 = 0.260;
pub const RISE_DURATION: f64 = 0.240;
pub const SCROLL_DURATION: f64 = 0.200;
/// État d'animation du panneau générique (reproduit toutes les animations du prototype).
#[derive(Debug, Clone)]
pub struct CardMotion {
    opened_at: Option<Instant>,
    last_frame: Option<Instant>,
    elapsed: f64,
    glint_at: Option<f64>,
    filter_at: Option<f64>,
    typing_at: Option<f64>,
    char_times: Vec<f64>,
    activating_at: Option<f64>,
    activating_id: Option<String>,
    scroll_anim: Transition,
    pub rain_time: f32,
    pub pulse: f32,
}

impl Default for CardMotion {
    fn default() -> Self {
        Self {
            opened_at: None,
            last_frame: None,
            elapsed: 0.0,
            glint_at: None,
            filter_at: None,
            typing_at: None,
            char_times: Vec::new(),
            activating_at: None,
            activating_id: None,
            scroll_anim: Transition::new(0.0),
            rain_time: 0.0,
            pulse: 0.0,
        }
    }
}

impl CardMotion {
    pub fn open(&mut self, now: Instant, reduced: bool) {
        self.opened_at = Some(now);
        self.last_frame = Some(now);
        self.elapsed = 0.0;
        self.glint_at = None;
        self.filter_at = if reduced { None } else { Some(0.0) };
        self.typing_at = None;
        self.char_times.clear();
        self.activating_at = None;
        self.activating_id = None;
        self.scroll_anim = Transition::new(0.0);
        self.pulse = if reduced { 0.0 } else { 0.85 };
    }

    pub fn restart_opening(&mut self, now: Instant, reduced: bool) {
        if !reduced && self.opened_at.is_some() {
            self.opened_at = Some(now);
            self.last_frame = Some(now);
            self.elapsed = 0.0;
            self.filter_at = Some(0.0);
        }
    }

    pub fn trigger_glint(&mut self, reduced: bool) {
        if !reduced {
            self.glint_at = Some(self.elapsed);
        }
    }

    pub fn trigger_filter(&mut self, reduced: bool) {
        if !reduced {
            self.filter_at = Some(self.elapsed);
        }
    }

    pub fn trigger_typing(&mut self, query_char_len: usize, reduced: bool) {
        if reduced {
            self.char_times.resize(query_char_len, -10.0);
            return;
        }
        let prev_len = self.char_times.len();
        if query_char_len > prev_len {
            self.char_times.resize(query_char_len, self.elapsed);
        } else {
            self.char_times.truncate(query_char_len);
        }
        self.typing_at = Some(self.elapsed);
        self.filter_at = Some(self.elapsed);
        self.pulse = self.pulse.max(0.18);
    }

    pub fn trigger_activate(&mut self, id: String, reduced: bool) {
        self.activating_id = Some(id);
        if reduced {
            self.activating_at = None;
        } else {
            self.activating_at = Some(self.elapsed);
            self.glint_at = None;
            self.pulse = 1.0;
        }
    }

    pub fn retarget_scroll(&mut self, target: f32, reduced: bool) {
        self.scroll_anim
            .retarget(target, self.elapsed, SCROLL_DURATION, CURVE, reduced);
    }

    pub fn snap_scroll(&mut self, value: f32) {
        self.scroll_anim = Transition::new(value);
    }

    pub fn scroll_value(&self, reduced: bool) -> f32 {
        if reduced {
            self.scroll_anim.target()
        } else {
            self.scroll_anim.value(self.elapsed)
        }
    }

    pub fn tick(&mut self, now: Instant, reduced: bool) {
        let dt = self
            .last_frame
            .map(|prev| now.saturating_duration_since(prev).as_secs_f64())
            .unwrap_or(0.0);
        self.last_frame = Some(now);
        if let Some(opened) = self.opened_at {
            self.elapsed = self
                .elapsed
                .max(now.saturating_duration_since(opened).as_secs_f64());
        }
        if reduced {
            self.pulse = 0.0;
            self.glint_at = None;
            self.filter_at = None;
            self.typing_at = None;
            self.activating_at = None;
            return;
        }
        self.rain_time += dt as f32;
        self.pulse *= (-dt.max(0.0) * 6.0).exp() as f32;
        if self.pulse < 0.002 {
            self.pulse = 0.0;
        }
        if self
            .glint_at
            .is_some_and(|at| self.elapsed - at >= GLINT_DURATION)
        {
            self.glint_at = None;
        }
        let max_filter = FILTER_IN_SEL_DURATION + 5.0 * FILTER_STAGGER;
        if self
            .filter_at
            .is_some_and(|at| self.elapsed - at >= max_filter)
        {
            self.filter_at = None;
        }
        if self
            .typing_at
            .is_some_and(|at| self.elapsed - at >= TYPING_DURATION)
        {
            self.typing_at = None;
        }
        if self
            .activating_at
            .is_some_and(|at| self.elapsed - at >= ACTIVATE_DURATION)
        {
            self.activating_at = None;
            self.activating_id = None;
        }
    }

    pub fn needs_frames(&self, reduced: bool, open: bool) -> bool {
        open && !reduced
    }

    pub fn rise_progress(&self, reduced: bool) -> f32 {
        if reduced {
            return 1.0;
        }
        let t = (self.elapsed / RISE_DURATION).clamp(0.0, 1.0) as f32;
        cubic(CURVE, t)
    }

    fn sub_progress(
        &self,
        origin: Option<f64>,
        delay: f64,
        duration: f64,
        reduced: bool,
    ) -> Option<f32> {
        if reduced {
            return None;
        }
        let at = origin?;
        let dt = self.elapsed - at - delay;
        if dt < 0.0 {
            return Some(0.0);
        }
        if dt >= duration {
            return None;
        }
        Some(cubic(CURVE, (dt / duration).clamp(0.0, 1.0) as f32))
    }

    pub fn card_snap_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.glint_at, 0.0, CARD_SNAP_DURATION, reduced)
    }

    pub fn card_slice_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.glint_at, 0.0, CARD_SLICE_DURATION, reduced)
    }

    pub fn draw_edge_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.glint_at, 0.0, GLINT_DURATION, reduced)
    }

    pub fn text_slide_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.glint_at, 0.0, TEXT_SLIDE_DURATION, reduced)
    }

    pub fn tile_punch_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.glint_at, 0.0, TILE_PUNCH_DURATION, reduced)
    }

    pub fn cta_slide_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.glint_at, 0.0, CTA_SLIDE_DURATION, reduced)
    }

    pub fn typing_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.typing_at, 0.0, TYPING_DURATION, reduced)
    }

    pub fn icon_tick_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.typing_at, 0.0, ICON_TICK_DURATION, reduced)
    }

    pub fn count_tick_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.typing_at, 0.0, COUNT_TICK_DURATION, reduced)
    }

    pub fn hl_pop_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.typing_at, 0.0, HL_POP_DURATION, reduced)
    }

    pub fn char_slash_progress(&self, char_idx: usize, reduced: bool) -> Option<f32> {
        if reduced {
            return None;
        }
        let at = *self.char_times.get(char_idx)?;
        if at < 0.0 {
            return None;
        }
        let dt = self.elapsed - at;
        if !(0.0..CHAR_SLASH_DURATION).contains(&dt) {
            return None;
        }
        Some(cubic(CURVE, (dt / CHAR_SLASH_DURATION) as f32))
    }

    pub fn has_animating_chars(&self, reduced: bool) -> bool {
        if reduced {
            return false;
        }
        self.char_times
            .iter()
            .any(|&at| at >= 0.0 && (self.elapsed - at) < CHAR_SLASH_DURATION)
    }

    /// Retourne `(x_offset_px, alpha)` pour `cardFilterIn` (stagger 22 ms plafonné à 6 cartes).
    pub fn filter_in_pose(&self, idx: usize, selected: bool, reduced: bool) -> (f32, f32) {
        if reduced {
            return (0.0, 1.0);
        }
        let Some(at) = self.filter_at else {
            return (0.0, 1.0);
        };
        let delay = (idx.min(5) as f64) * FILTER_STAGGER;
        let dur = if selected {
            FILTER_IN_SEL_DURATION
        } else {
            FILTER_IN_DURATION
        };
        let dt = self.elapsed - at - delay;
        if dt <= 0.0 {
            return (if selected { -16.0 } else { -14.0 }, 0.0);
        }
        if dt >= dur {
            return (0.0, 1.0);
        }
        let p = cubic(CURVE, (dt / dur) as f32);
        let from_x = if selected { -16.0 } else { -14.0 };
        (from_x * (1.0 - p), p)
    }

    pub fn is_activating(&self, id: &str) -> bool {
        self.activating_id.as_deref() == Some(id)
    }

    pub fn confirm_x_offset(&self, id: &str, reduced: bool) -> f32 {
        if reduced || !self.is_activating(id) {
            return 0.0;
        }
        let Some(at) = self.activating_at else {
            return 0.0;
        };
        let dt = self.elapsed - at;
        if !(0.0..CONFIRM_DURATION).contains(&dt) {
            return 0.0;
        }
        let t = (dt / CONFIRM_DURATION) as f32;
        if t < 0.4 {
            8.0 * cubic(CURVE, t / 0.4)
        } else {
            8.0 * (1.0 - cubic(CURVE, (t - 0.4) / 0.6))
        }
    }

    pub fn activate_slash_progress(&self, id: &str, reduced: bool) -> Option<f32> {
        if !self.is_activating(id) {
            return None;
        }
        self.sub_progress(self.activating_at, 0.0, ACTIVATE_SLASH_DURATION, reduced)
    }

    pub fn set_settled_for_snapshot(&mut self) {
        self.elapsed = 10.0;
        self.glint_at = None;
        self.filter_at = None;
        self.typing_at = None;
        self.char_times.clear();
        self.pulse = 0.0;
    }

    pub fn set_activating_for_snapshot(&mut self, id: impl Into<String>) {
        self.elapsed = 10.0;
        self.activating_id = Some(id.into());
        self.activating_at = Some(9.9);
    }
}
