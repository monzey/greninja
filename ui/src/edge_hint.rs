//! Passive indication of the system panel gesture. Only native edge events commit it.
use crate::{motif, motion::Transition, tokens::Design};
use iced::{Color, Element, Point, Rectangle, mouse, widget::canvas};
use std::time::{Duration, Instant};

pub const SLIDE_SECONDS: f64 = 0.12;
pub const DEFAULT_TRIGGER_DELAY_MS: u64 = 280;
pub const RANGE: f32 = 64.;
pub const SIZE: (u32, u32) = (208, 32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Open(u32),
    Close(u32),
}

pub struct Hint {
    action: Option<Action>,
    origin: Instant,
    slide: Transition,
    contact: Option<Instant>,
}

impl Default for Hint {
    fn default() -> Self {
        Self::at(Instant::now())
    }
}
impl Hint {
    pub fn at(origin: Instant) -> Self {
        Self {
            action: None,
            origin,
            slide: Transition::new(0.),
            contact: None,
        }
    }
}

impl Hint {
    pub fn update(&mut self, action: Option<Action>, touching: bool, now: Instant, reduced: bool) {
        if action.is_some() && self.action != action {
            self.slide = Transition::new(0.);
            self.action = action;
            self.contact = None;
        }
        let target = if action.is_some() { 1. } else { 0. };
        if target != self.slide.target() || reduced {
            self.slide.retarget(
                target,
                now.duration_since(self.origin).as_secs_f64(),
                SLIDE_SECONDS,
                [0.15, 0.82, 0.22, 1.],
                reduced,
            );
        }
        if touching && action.is_some() {
            self.contact.get_or_insert(now);
        } else {
            self.contact = None;
        }
    }

    pub fn contact(&self) -> Option<Instant> {
        self.contact
    }

    pub fn visible(&self, now: Instant) -> Option<Action> {
        let t = now.duration_since(self.origin).as_secs_f64();
        self.action
            .filter(|_| self.slide.target() > 0. || self.slide.active(t))
    }

    pub fn needs_frames(&self, now: Instant, reduced: bool) -> bool {
        !reduced
            && (self.contact.is_some()
                || self
                    .slide
                    .active(now.duration_since(self.origin).as_secs_f64()))
    }

    pub fn view<'a, M: 'a>(
        &self,
        design: &'a Design,
        now: Instant,
        delay: Duration,
    ) -> Element<'a, M> {
        let visibility = self
            .slide
            .value(now.duration_since(self.origin).as_secs_f64());
        let progress = self.contact.map_or(0., |start| {
            if delay.is_zero() || design.reduced {
                1.
            } else {
                (now.duration_since(start).as_secs_f32() / delay.as_secs_f32()).min(1.)
            }
        });
        canvas::Canvas::new(Signal {
            design,
            closing: matches!(self.action, Some(Action::Close(_))),
            visibility,
            progress,
        })
        .width(iced::Fill)
        .height(iced::Fill)
        .into()
    }
}

struct Signal<'a> {
    design: &'a Design,
    closing: bool,
    visibility: f32,
    progress: f32,
}

impl<M> canvas::Program<M> for Signal<'_> {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        if self.visibility <= 0. {
            return vec![];
        }
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let center = bounds.width / 2.;
        let direction = if self.closing { -1. } else { 1. };
        let edge = if self.closing { bounds.height } else { 0. };
        let ink = self.design.canvas.scale_alpha(self.visibility);
        let cyan = self.design.accent.scale_alpha(self.visibility);
        // Distances are measured from the screen edge. Only the plate is mirrored.
        let point = |x: f32, y: f32| {
            let depth = y - (1. - self.visibility) * 32.;
            Point::new(
                center + x - direction * (y - 15.) * 0.123,
                edge + direction * depth,
            )
        };
        let mut band = |x: f32, y: f32, width: f32, height: f32, slope: f32, color: Color| {
            let path = canvas::Path::new(|p| {
                p.move_to(point(x, y));
                p.line_to(point(x + width, y));
                p.line_to(point(x + width - slope * height, y + height));
                p.line_to(point(x - slope * height, y + height));
                p.close();
            });
            frame.fill(&path, color);
        };
        band(-102., 0., 204., 32., 0., ink);
        band(
            -100.,
            0.,
            200.,
            30.,
            0.,
            self.design.frame_idle.scale_alpha(self.visibility),
        );
        band(
            -98.,
            0.,
            196.,
            28.,
            0.,
            self.design.surface.scale_alpha(self.visibility),
        );
        for (start, end) in motif::BANDS {
            band(
                46. + 44. * start,
                25.,
                44. * (end - start),
                5.,
                0.6 - direction * 0.123,
                cyan,
            );
        }
        band(-98. * self.progress, 0., 196. * self.progress, 3., 0., cyan);
        frame.fill_text(canvas::Text {
            content: if self.closing { "FERMER" } else { "SYSTÈME" }.into(),
            position: point(0., 14.),
            align_x: iced::advanced::text::Alignment::Center,
            align_y: iced::alignment::Vertical::Center,
            font: self.design.display_font,
            size: iced::Pixels(20.),
            color: cyan,
            ..Default::default()
        });
        vec![frame.into_geometry()]
    }
}
