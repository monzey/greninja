//! Phases des cartes Espaces et de la cascade Système, en secondes.
use crate::{
    chrome::STANDARD as CURVE,
    motion::{Transition, cubic},
};
pub const BACKDROP_LEAD: f64 = 0.025;
pub const TILE_ENTER: f64 = 0.120;
pub const TILE_DELAY: f64 = 0.014;
pub const SYSTEM_ENTER: f64 = TILE_ENTER;
pub const SYSTEM_DELAY: f64 = TILE_DELAY;
pub const SYSTEM_LAST: usize = 9;
pub const CURVE_REVEAL_DELAY: f64 = 0.045;
pub const CURVE_REVEAL_STAGGER: f64 = 0.014;
pub const CURVE_REVEAL: f64 = 0.240;
pub const CURVE_UPDATE: f64 = 0.280;
pub const SYSTEM_SETTLE: f64 = 0.540;
pub const LIFT: f64 = 0.190;
pub const EASE: [f32; 4] = [0.25, 0.1, 0.25, 1.];
pub const EASE_OUT: [f32; 4] = [0., 0., 0.58, 1.];
pub const BORDER: f64 = 0.180;
pub const ZOOM: f64 = 0.320;
pub const FILTER: f64 = 0.240;
pub const CLOSE_DURATION: f64 = 0.120;
pub const CLOSE_FALLBACK_MS: u64 = 140;
pub const SLICE: f64 = 0.330;
pub const EDGE: f64 = 0.340;

#[derive(Clone, Copy, Default)]
pub struct Pose {
    pub lift: f32,
    pub border: f32,
    pub zoom: f32,
    pub filter: f32,
    pub slice: f32,
    pub edge: f32,
    pub brightness: f32,
}

pub fn retarget(tracks: &mut [Transition; 4], from: f32, elapsed: f64) {
    for (track, (duration, curve)) in
        tracks
            .iter_mut()
            .zip([(LIFT, CURVE), (BORDER, EASE), (ZOOM, CURVE), (FILTER, EASE)])
    {
        track.retarget(1. - from, elapsed, duration, curve, false);
    }
}
pub fn entrance(_system: bool, elapsed: f64, index: usize) -> f32 {
    cubic(
        CURVE,
        ((elapsed - BACKDROP_LEAD - index as f64 * TILE_DELAY) / TILE_ENTER).clamp(0., 1.) as f32,
    )
}

/// Révélation horizontale synchronisée (tracé + aire) des courbes CPU / RAM / GPU.
pub fn curve_reveal(elapsed: f64, index: usize) -> f32 {
    let delay = CURVE_REVEAL_DELAY + index as f64 * CURVE_REVEAL_STAGGER;
    cubic(
        CURVE,
        ((elapsed - delay) / CURVE_REVEAL).clamp(0., 1.) as f32,
    )
}

/// Progression lissée d'une mise à jour en direct d'une courbe métrique (0 → 1).
pub fn curve_update(elapsed: f64) -> f32 {
    cubic(CURVE, (elapsed / CURVE_UPDATE).clamp(0., 1.) as f32)
}

/// Remplissage progressif d'un segment de jauge disque à l'ouverture.
pub fn disk_segment_reveal(elapsed: f64, disk_idx: usize, seg_idx: usize) -> f32 {
    let enter_delay = BACKDROP_LEAD + (3 + disk_idx) as f64 * TILE_DELAY;
    let delay = enter_delay + seg_idx as f64 * 0.004;
    cubic(CURVE, ((elapsed - delay) / 0.200).clamp(0., 1.) as f32)
}

/// Calcul pur de défilement horizontal anticipé (look-ahead), partagé entre
/// le sélecteur d'espaces (`SpacesTrack`) et le rail disques (`DisksTrack`).
#[allow(clippy::too_many_arguments)]
pub fn look_ahead_scroll(
    current_scroll: f32,
    selected_idx: usize,
    step: f32,
    card_w: f32,
    viewport: f32,
    max_scroll: f32,
    buffer_right_ratio: f32,
    buffer_left_ratio: f32,
) -> f32 {
    let el_left = selected_idx as f32 * step;
    let el_right = el_left + card_w;
    let buffer_right = (step * buffer_right_ratio).round();
    let buffer_left = (step * buffer_left_ratio).round();

    let mut target = current_scroll;
    if el_right + buffer_right > target + viewport {
        target = (el_right + buffer_right) - viewport;
    } else if el_left - buffer_left < target {
        target = el_left - buffer_left;
    }
    target.clamp(0.0, max_scroll.max(0.0))
}
pub fn close_visibility(elapsed: f64) -> f32 {
    1. - cubic(CURVE, (elapsed / CLOSE_DURATION).clamp(0., 1.) as f32)
}
pub fn pose(
    tracks: Option<&[Transition; 4]>,
    changed: Option<f64>,
    elapsed: f64,
    selected: bool,
) -> Pose {
    let [lift, border, zoom, filter] = tracks.map_or([f32::from(selected); 4], |tracks| {
        tracks.each_ref().map(|track| track.value(elapsed))
    });
    let progress = |duration: f64| {
        changed
            .filter(|_| selected)
            .map_or(1., |at| ((elapsed - at) / duration).clamp(0., 1.) as f32)
    };
    let edge = progress(EDGE);
    // CSS applies the timing function independently on both sides of 55%.
    let brightness = if edge < 0.55 {
        cubic(CURVE, edge / 0.55)
    } else {
        1. - cubic(CURVE, (edge - 0.55) / 0.45)
    };
    Pose {
        lift,
        border,
        zoom,
        filter,
        slice: cubic(EASE_OUT, progress(SLICE)),
        edge: cubic(CURVE, edge),
        brightness,
    }
}

pub fn pulse_scale(t: f32) -> f32 {
    if t >= 1. {
        1.
    } else if t < 0.65 {
        0.65 + 0.49 * cubic(CURVE, t / 0.65)
    } else {
        1.14 - 0.14 * cubic(CURVE, (t - 0.65) / 0.35)
    }
}
pub const PANEL_FADE: f64 = 0.245;
pub const HIGHLIGHT: f64 = 0.180;
pub const LOCK_ICON: f64 = 0.280;
pub const POWER_ICON: f64 = 0.340;
pub const TICK: f64 = 0.24;
pub const TYPING_GLYPHS: f64 = 0.18;
pub const TYPING: f64 = 0.22;
pub const SLOT: f64 = 0.210;
pub const HIDE: f64 = 0.160;
pub const SCROLL: f64 = 0.200;

pub fn fade_at(elapsed: f64) -> f32 {
    cubic(CURVE, (elapsed / PANEL_FADE).clamp(0., 1.) as f32)
}
pub fn opening_pulse(elapsed: f64) -> f32 {
    (-6. * elapsed).exp() as f32
}
pub fn tick_at(elapsed: f64) -> f32 {
    (elapsed / TICK).clamp(0., 1.) as f32
}
pub fn track_at(elapsed: f64) -> f32 {
    1. - cubic(CURVE, tick_at(elapsed))
}
pub fn typing_at(elapsed: f64) -> Option<f32> {
    if !(0.0..TYPING).contains(&elapsed) {
        return None;
    }
    Some(cubic(CURVE, (elapsed / TYPING) as f32))
}

pub fn glyph_time(typing: f32) -> Option<f32> {
    (typing < TYPING_GLYPHS as f32 / TYPING as f32)
        .then_some(typing * TYPING as f32 / TYPING_GLYPHS as f32)
}

pub fn track_shift(offset: f32, scale: f32, previous: bool) -> f32 {
    18. * scale * offset * if previous { -1. } else { 1. }
}
