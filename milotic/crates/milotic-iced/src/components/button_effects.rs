use crate::{
    motion::{Transition, cubic},
    tokens::Design,
};
use iced::{
    Border, Color, Point, Rectangle, Size,
    advanced::renderer::{self, Renderer},
    gradient,
};

#[derive(Debug)]
pub(crate) struct Effects {
    hover: Transition,
    diffusion: Diffusion,
    pointer: Option<Point>,
    pub(crate) now: f64,
}
impl Default for Effects {
    fn default() -> Self {
        Self {
            hover: Transition::new(0.),
            diffusion: Diffusion::default(),
            pointer: None,
            now: 0.,
        }
    }
}
impl Effects {
    pub(crate) fn activate(&mut self, now: f64, origin: Point, size: Size, d: &Design) {
        if !d.reduced && valid_size(size) {
            self.diffusion.trigger(now, origin, size, d);
        }
    }
    pub(crate) fn settle(&mut self, enabled: bool, reduced: bool) {
        if !enabled || reduced {
            self.diffusion = Diffusion::default();
            self.hover = Transition::new(if enabled && self.hover.target() > 0. {
                1.
            } else {
                0.
            });
        }
    }
    pub(crate) fn update(&mut self, now: f64, pointer: Option<Point>, d: &Design) -> bool {
        self.now = now;
        let target = if pointer.is_some() { 1. } else { 0. };
        // Retain the last position while the exit fades out.
        if pointer.is_some() {
            self.pointer = pointer;
        }
        if target != self.hover.target() || d.reduced {
            self.hover
                .retarget(target, now, d.motion_duration, d.motion_curve, d.reduced);
        }
        if d.reduced {
            self.diffusion = Diffusion::default();
        }
        let active = self.hover.active(now) || self.diffusion.active(now);
        if !self.diffusion.active(now) {
            self.diffusion = Diffusion::default();
        }
        if target == 0. && !self.hover.active(now) {
            self.pointer = None;
        }
        active
    }
    pub(crate) fn draw(
        &self,
        r: &mut impl Renderer,
        bounds: Rectangle,
        viewport: &Rectangle,
        d: &Design,
        enabled: bool,
        pressed: bool,
    ) {
        if !bounds.x.is_finite()
            || !bounds.y.is_finite()
            || !bounds.width.is_finite()
            || !bounds.height.is_finite()
            || bounds.width <= 0.
            || bounds.height <= 0.
        {
            return;
        }
        let radius = d
            .radius
            .min(bounds.width / 2.)
            .min(bounds.height / 2.)
            .max(0.);
        r.fill_quad(
            renderer::Quad {
                bounds,
                border: Border {
                    radius: radius.into(),
                    ..Default::default()
                },
                ..Default::default()
            },
            d.surface,
        );
        if !enabled {
            return;
        }
        let hover = if d.reduced {
            if self.hover.target() > 0. { 1. } else { 0. }
        } else {
            self.hover.value(self.now).clamp(0., 1.)
        };
        let pulse = if d.reduced {
            0.
        } else {
            if self.diffusion.active(self.now) {
                1.
            } else {
                0.
            }
        };
        if hover == 0. && pulse == 0. && !pressed {
            return;
        }
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        let alpha = light_alpha(d);
        let pointer = self
            .pointer
            .map(|p| Point::new(p.x * bounds.width, p.y * bounds.height));
        // Fixed tessellation, shared by software and GPU renderers.
        let bands = (bounds.height.ceil() as usize).clamp(1, 48);
        for band in 0..bands {
            let y0 = (bounds.height * band as f32 / bands as f32).floor();
            let y1 = if band + 1 == bands {
                bounds.height
            } else {
                (bounds.height * (band + 1) as f32 / bands as f32).floor()
            };
            let local = Rectangle {
                x: bounds.x,
                y: bounds.y + y0,
                width: bounds.width,
                height: y1 - y0,
            };
            if local.width <= 0. || local.height <= 0. || local.intersection(&clip).is_none() {
                continue;
            }
            for portion in 0..8 {
                let mut gradient = gradient::Linear::new(std::f32::consts::FRAC_PI_2);
                for stop in 0..8 {
                    let offset = (portion * 7 + stop) as f32 / 56.;
                    let q = Point::new(offset, (band as f32 + 0.5) / bands as f32);
                    let point = Point::new(bounds.width * q.x, bounds.height * q.y);
                    let glow = |center: Point| {
                        let dx = (point.x - center.x) / bounds.height.max(1.);
                        let dy = (point.y - center.y) / bounds.height.max(1.);
                        (-4. * (dx * dx + dy * dy)).exp()
                    };
                    let feedback = if d.reduced {
                        0.
                    } else {
                        self.diffusion.value(q, self.now, bounds.size())
                    };
                    let light = (pointer.map_or(0., |p| glow(p) * hover)
                        + feedback
                        + if pressed { 1. } else { 0. })
                    .clamp(0., 1.);
                    gradient = gradient.add_stop(
                        offset,
                        Color {
                            a: (alpha * light).clamp(0., 1.),
                            ..d.accent
                        },
                    );
                }
                let x0 = (bounds.width * portion as f32 / 8.).floor();
                let x1 = if portion == 7 {
                    bounds.width
                } else {
                    (bounds.width * (portion + 1) as f32 / 8.).floor()
                };
                let tile = Rectangle {
                    x: bounds.x + x0,
                    y: bounds.y + y0,
                    width: x1 - x0,
                    height: y1 - y0,
                };
                if let Some(tile_clip) = tile.intersection(&clip) {
                    r.with_layer(tile_clip, |r| {
                        r.fill_quad(
                            renderer::Quad {
                                bounds,
                                border: Border {
                                    radius: radius.into(),
                                    ..Default::default()
                                },
                                snap: false,
                                ..Default::default()
                            },
                            gradient,
                        )
                    });
                }
            }
        }
    }
}

fn lit_surface(d: &Design, alpha: f32, linear: bool) -> Color {
    let surface = if linear {
        d.surface.into_linear()
    } else {
        [d.surface.r, d.surface.g, d.surface.b, 1.]
    };
    let accent = if linear {
        d.accent.into_linear()
    } else {
        [d.accent.r, d.accent.g, d.accent.b, 1.]
    };
    let [r, g, b] = [0, 1, 2].map(|i| surface[i] * (1. - alpha) + accent[i] * alpha);
    if linear {
        Color::from_linear_rgba(r, g, b, 1.)
    } else {
        Color::from_rgb(r, g, b)
    }
}

fn light_alpha(d: &Design) -> f32 {
    // Keep label contrast when a gallery candidate uses a brighter surface.
    let (mut low, mut high) = (0., d.quiet.a.clamp(0., 1.));
    for _ in 0..16 {
        let alpha = (low + high) / 2.;
        if [false, true]
            .into_iter()
            .all(|linear| crate::tokens::contrast(d.text, lit_surface(d, alpha, linear)) >= 4.5)
        {
            low = alpha;
        } else {
            high = alpha;
        }
    }
    low
}

fn valid_size(size: Size) -> bool {
    size.width.is_finite() && size.height.is_finite() && size.width > 0. && size.height > 0.
}

#[derive(Debug)]
struct Snapshot {
    values: Vec<f32>,
    rows: usize,
}
impl Snapshot {
    fn value(&self, q: Point) -> f32 {
        let x = q.x.clamp(0., 1.) * 56.;
        let y = (q.y.clamp(0., 1.) * self.rows as f32 - 0.5).clamp(0., (self.rows - 1) as f32);
        let (ix, iy) = (x.floor() as usize, y.floor() as usize);
        let at = |cx: usize, cy: usize| self.values[cy.min(self.rows - 1) * 57 + cx.min(56)];
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        mix(
            mix(at(ix, iy), at(ix + 1, iy), x.fract()),
            mix(at(ix, iy + 1), at(ix + 1, iy + 1), x.fract()),
            y.fract(),
        )
    }
}

#[derive(Debug, Default)]
struct Diffusion {
    origin: Point,
    start: f64,
    duration: f64,
    curve: [f32; 4],
    previous: Option<Snapshot>,
}
impl Diffusion {
    fn active(&self, now: f64) -> bool {
        self.duration > 0. && now < self.start + self.duration
    }
    fn value(&self, q: Point, now: f64, size: Size) -> f32 {
        if !self.active(now) || !valid_size(size) {
            return 0.;
        }
        let u = ((now - self.start) / self.duration).clamp(0., 1.) as f32;
        let distance = |p: Point| {
            ((p.x - self.origin.x) * size.width).hypot((p.y - self.origin.y) * size.height)
        };
        let reach = [
            Point::ORIGIN,
            Point::new(1., 0.),
            Point::new(0., 1.),
            Point::new(1., 1.),
        ]
        .into_iter()
        .map(distance)
        .fold(0_f32, f32::max);
        // Candidate: spread over the first 70% of the token duration, then fade out.
        let spread = cubic(self.curve, (u / 0.7).min(1.)).clamp(0., 1.);
        let radius = size.height * 0.12 + reach * spread;
        let edge = (1. - distance(q) / radius.max(f32::EPSILON)).clamp(0., 1.);
        let gain = if u < 0.15 {
            u / 0.15
        } else if u > 0.7 {
            (1. - u) / 0.3
        } else {
            1.
        };
        let fresh = edge * edge * (3. - 2. * edge) * gain;
        if let Some(previous) = &self.previous {
            let weight = cubic(self.curve, u).clamp(0., 1.);
            previous.value(q) * (1. - weight) + fresh * weight
        } else {
            fresh
        }
    }
    fn trigger(&mut self, now: f64, origin: Point, size: Size, d: &Design) {
        let previous = if self.active(now) {
            let rows = (size.height.ceil() as usize).clamp(1, 48);
            let values = (0..rows)
                .flat_map(|y| (0..57).map(move |x| (x, y)))
                .map(|(x, y)| {
                    self.value(
                        Point::new(x as f32 / 56., (y as f32 + 0.5) / rows as f32),
                        now,
                        size,
                    )
                })
                .collect();
            Some(Snapshot { values, rows })
        } else {
            None
        };
        self.previous = previous;
        self.origin = Point::new(
            if origin.x.is_finite() {
                origin.x.clamp(0., 1.)
            } else {
                0.5
            },
            if origin.y.is_finite() {
                origin.y.clamp(0., 1.)
            } else {
                0.5
            },
        );
        self.start = now;
        self.duration = d.motion_duration;
        self.curve = d.motion_curve;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diffusion_is_spatial_continuous_bounded_and_expires() {
        let mut d = Design::brand().unwrap();
        let size = Size::new(320., 48.);
        for duration in [120., 180., 240.] {
            for curve in [[0.3, 0., 0.2, 1.], [0.22, 1.04, 0.36, 1.]] {
                d.motion_duration = duration;
                d.motion_curve = curve;
                let mut field = Diffusion::default();
                field.trigger(0., Point::new(0.1, 0.2), size, &d);
                // Fixed contribution threshold, same sampling and threshold at all times.
                let extent = |field: &Diffusion, time| {
                    (0..48)
                        .flat_map(|y| (0..57).map(move |x| (x, y)))
                        .filter(|&(x, y)| {
                            field.value(
                                Point::new(x as f32 / 56., (y as f32 + 0.5) / 48.),
                                time,
                                size,
                            ) > 0.05
                        })
                        .count()
                };
                let areas = [0.1, 0.3, 0.6].map(|u| extent(&field, duration * u));
                assert!(areas[0] < areas[1] && areas[1] < areas[2], "{areas:?}");
                for i in 1..=10 {
                    let now = i as f64 * duration / 12.;
                    let before: Vec<_> = (0..48)
                        .flat_map(|y| (0..57).map(move |x| (x, y)))
                        .map(|(x, y)| {
                            field.value(
                                Point::new(x as f32 / 56., (y as f32 + 0.5) / 48.),
                                now,
                                size,
                            )
                        })
                        .collect();
                    field.trigger(now, Point::new(i as f32 / 11., 0.8), size, &d);
                    for (n, expected) in before.into_iter().enumerate() {
                        let q = Point::new((n % 57) as f32 / 56., ((n / 57) as f32 + 0.5) / 48.);
                        assert!((field.value(q, now, size) - expected).abs() < 1e-5);
                    }
                    assert_eq!(field.previous.as_ref().unwrap().values.len(), 2736);
                    field.trigger(now, Point::new(0.5, 0.5), size, &d);
                    assert_eq!(field.previous.as_ref().unwrap().values.len(), 2736);
                }
                assert_eq!(
                    field.value(Point::new(0.5, 0.5), field.start + duration, size),
                    0.
                );
            }
        }
    }

    #[test]
    fn rendered_light_has_local_peaks_and_growing_extent_for_three_origins() {
        use iced::advanced::renderer::Headless;
        let mut renderer = iced_test::futures::futures::executor::block_on(iced::Renderer::new(
            iced::Font::DEFAULT,
            16.into(),
            Some("tiny-skia"),
        ))
        .unwrap();
        let mut d = Design::brand().unwrap();
        d.reduced = false;
        let bounds = Rectangle::with_size(Size::new(320., 48.));
        let mut render = |effects: &Effects| {
            renderer.reset(bounds);
            effects.draw(&mut renderer, bounds, &bounds, &d, true, false);
            renderer.screenshot(Size::new(320, 48), 1., d.canvas)
        };
        let base = render(&Effects::default());
        let contribution = |pixels: &[u8]| {
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .zip(base.as_chunks::<4>().0.iter())
                .map(|(a, b)| (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap())
                .collect::<Vec<_>>()
        };
        for origin in [
            Point::new(0.1, 0.2),
            Point::new(0.5, 0.5),
            Point::new(0.9, 0.8),
        ] {
            let mut effects = Effects::default();
            effects.activate(0., origin, bounds.size(), &d);
            let areas = [0.1, 0.3, 0.6].map(|u| {
                effects.now = d.motion_duration * u;
                // Fixed two-code-value RGB threshold, independent of time and origin.
                contribution(&render(&effects))
                    .into_iter()
                    .filter(|&v| v >= 2)
                    .count()
            });
            assert!(
                areas[0] < areas[1] && areas[1] < areas[2],
                "{origin:?}: {areas:?}"
            );
            effects.now = d.motion_duration;
            assert_eq!(render(&effects), base);
            let mut hover = Effects::default();
            hover.update(0., Some(origin), &d);
            hover.update(d.motion_duration, Some(origin), &d);
            let light = contribution(&render(&hover));
            // Check all interior horizontal joins, not only the location of a maximum.
            for y in 8..40 {
                for x in 8..311 {
                    assert!(
                        light[y * 320 + x].abs_diff(light[y * 320 + x + 1]) <= 3,
                        "Discontinuous horizontal light at {x},{y}"
                    );
                }
            }
            let peak = *light.iter().max().unwrap();
            assert!(peak >= 2);
            let expected = Point::new(origin.x * 320., origin.y * 48.);
            // Quantization can produce a plateau: at least one maximum must be local.
            assert!(light.iter().enumerate().any(|(i, &v)| v == peak
                && ((i % 320) as f32 + 0.5 - expected.x).abs() <= 320. / 56.
                && ((i / 320) as f32 + 0.5 - expected.y).abs() <= 1.));
            let far = if origin.x < 0.5 { 319 } else { 0 };
            assert!(light[24 * 320 + far] < peak);
        }
    }

    #[test]
    fn reduction_clears_the_interrupted_field_for_every_profile() {
        let mut d = Design::brand().unwrap();
        for duration in [120., 180., 240.] {
            for curve in [[0.3, 0., 0.2, 1.], [0.22, 1.04, 0.36, 1.]] {
                d.motion_duration = duration;
                d.motion_curve = curve;
                d.reduced = false;
                let mut e = Effects::default();
                let size = Size::new(320., 48.);
                e.activate(0., Point::new(0.1, 0.2), size, &d);
                e.activate(duration / 3., Point::new(0.9, 0.8), size, &d);
                assert!(e.diffusion.previous.is_some());
                d.reduced = true;
                e.settle(true, true);
                assert!(e.diffusion.previous.is_none());
                assert!(!e.update(duration / 3., None, &d));
                d.reduced = false;
                assert!(!e.update(duration * 2., None, &d));
            }
        }
    }

    #[test]
    fn effects_preserve_label_contrast_on_both_existing_surfaces() {
        let mut d = Design::brand().unwrap();
        for surface in [d.surface, d.raised] {
            d.surface = surface;
            let alpha = light_alpha(&d);
            assert!((0.0..=d.quiet.a).contains(&alpha));
            for linear in [false, true] {
                assert!(crate::tokens::contrast(d.text, lit_surface(&d, alpha, linear)) >= 4.5);
            }
        }
    }

    #[test]
    fn degenerate_layouts_leave_the_canvas_unchanged() {
        use iced::advanced::renderer::Headless;
        let mut renderer = iced_test::futures::futures::executor::block_on(iced::Renderer::new(
            iced::Font::DEFAULT,
            16.into(),
            Some("tiny-skia"),
        ))
        .unwrap();
        let d = Design::brand().unwrap();
        let viewport = Rectangle::with_size(iced::Size::new(32., 32.));
        renderer.reset(viewport);
        let before = renderer.screenshot(iced::Size::new(32, 32), 1., d.canvas);
        for (width, height) in [
            (0., 10.),
            (10., 0.),
            (-1., 10.),
            (f32::NAN, 10.),
            (10., f32::INFINITY),
        ] {
            Effects::default().draw(
                &mut renderer,
                Rectangle::with_size(iced::Size::new(width, height)),
                &viewport,
                &d,
                true,
                true,
            );
        }
        assert!(before == renderer.screenshot(iced::Size::new(32, 32), 1., d.canvas));
    }
}
