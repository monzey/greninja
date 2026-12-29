#[derive(Debug, Clone)]
pub struct Transition {
    from: f32,
    to: f32,
    start: f64,
    duration: f64,
    curve: [f32; 4],
}
impl Transition {
    pub fn new(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            start: 0.,
            duration: 0.,
            curve: [0., 0., 1., 1.],
        }
    }
    pub fn target(&self) -> f32 {
        self.to
    }
    pub fn value(&self, now: f64) -> f32 {
        if self.duration <= 0. || now >= self.start + self.duration {
            return self.to;
        }
        let progress = ((now - self.start) / self.duration).clamp(0., 1.) as f32;
        self.from + (self.to - self.from) * cubic(self.curve, progress)
    }
    pub fn active(&self, now: f64) -> bool {
        self.from != self.to && now < self.start + self.duration
    }
    pub fn retarget(
        &mut self,
        target: f32,
        now: f64,
        duration: f64,
        curve: [f32; 4],
        reduced: bool,
    ) {
        self.from = if reduced { target } else { self.value(now) };
        self.to = target;
        self.start = now;
        self.duration = if reduced { 0. } else { duration.max(0.) };
        self.curve = curve;
    }
}
pub fn cubic(c: [f32; 4], progress: f32) -> f32 {
    if progress <= 0. {
        return 0.;
    }
    if progress >= 1. {
        return 1.;
    }
    let bezier = |t: f32, a: f32, b: f32| {
        3. * (1. - t).powi(2) * t * a + 3. * (1. - t) * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..24 {
        let t = (lo + hi) / 2.;
        if bezier(t, c[0], c[2]) < progress {
            lo = t;
        } else {
            hi = t;
        }
    }
    bezier((lo + hi) / 2., c[1], c[3])
}

use crate::tokens::Tokens;
pub fn opening_duration(tokens: &Tokens) -> Result<f64, String> {
    Ok(2. * tokens.duration_ms("motion.duration.travel")?)
}

pub fn opening(start: f64, duration: f64) -> Transition {
    let mut transition = Transition::new(0.);
    // Keep the full movement legible even while the parent window is appearing.
    let x = crate::tokens::STANDARD[2];
    transition.retarget(1., start, duration, [x, 0., 1. - x, 1.], false);
    transition
}

/// Transformation de la surface au centre de la fenêtre lors de son apparition.
pub fn opening_scale(progress: f32) -> f64 {
    0.82 + 0.18 * f64::from(progress)
}
