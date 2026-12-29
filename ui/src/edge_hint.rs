//! Passive indication of edge panel gestures (System and Workspace switcher).
//! Only native edge events commit opening or closing.
use crate::{
    chrome, motif,
    motion::Transition,
    plate_shader::{Mode, PlateProgram},
    tokens::Design,
};
use iced::{
    Color, Element, Point, Rectangle, mouse,
    widget::{canvas, shader, stack},
};
use std::time::{Duration, Instant};

pub const SLIDE_SECONDS: f64 = 0.12;
pub const DEFAULT_TRIGGER_DELAY_MS: u64 = 280;
pub const RANGE: f32 = 64.;
pub const MIN_WIDTH: f32 = 200.;
pub const MAX_WIDTH: f32 = 340.;
pub const HEIGHT: f32 = 32.;
/// Passive layer-shell surface bounds (max frame width + 8 px skew/ink bleed).
pub const SIZE: (u32, u32) = (348, 32);

const PREFIX_SIZE: f32 = 12.;
const NAME_SIZE: f32 = 20.;
const HORIZONTAL_PADDING: f32 = 72.;
const MAX_CONTENT_WIDTH: f32 = MAX_WIDTH - 60.;
const SEP_WIDTH: f32 = 1.5;
const SEP_HEIGHT: f32 = 11.;
const SEP_GAP: f32 = 8.;
const ITALIC_OVERHANG: f32 = 4.;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Side {
    Top,
    Bottom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub prefix: Option<String>,
    pub name: String,
}

impl Label {
    pub fn plain(name: impl Into<String>) -> Self {
        Self {
            prefix: None,
            name: name.into(),
        }
    }

    pub fn prefixed(prefix: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            prefix: Some(prefix.into()),
            name: name.into(),
        }
    }

    /// Formats a Hyprland workspace identity according to `docs/design/workspace-edge-hint/handoff.md`.
    pub fn for_workspace(id: Option<i64>, raw_name: Option<&str>) -> Self {
        let clean = raw_name
            .map(|s| s.strip_prefix("name:").unwrap_or(s).trim())
            .filter(|s| !s.is_empty());
        match (id, clean) {
            (Some(n), Some(name)) => {
                if name == n.to_string() || name.parse::<i64>().ok() == Some(n) {
                    Self::plain(format!("ESPACE {n:02}"))
                } else {
                    Self::prefixed(format!("{n:02}"), name.to_uppercase())
                }
            }
            (Some(n), None) => Self::plain(format!("ESPACE {n:02}")),
            (None, Some(name)) => Self::prefixed("ESPACE", name.to_uppercase()),
            (None, None) => Self::plain("ESPACES"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Open {
        output: u32,
        side: Side,
        label: Label,
    },
    Close {
        output: u32,
        side: Side,
    },
}

impl Action {
    pub fn system_open(output: u32) -> Self {
        Self::Open {
            output,
            side: Side::Top,
            label: Label::plain("SYSTÈME"),
        }
    }

    pub fn system_close(output: u32) -> Self {
        Self::Close {
            output,
            side: Side::Bottom,
        }
    }

    pub fn workspace_open(output: u32, label: Label) -> Self {
        Self::Open {
            output,
            side: Side::Bottom,
            label,
        }
    }

    pub fn workspace_close(output: u32) -> Self {
        Self::Close {
            output,
            side: Side::Top,
        }
    }

    pub fn output(&self) -> u32 {
        match *self {
            Self::Open { output, .. } | Self::Close { output, .. } => output,
        }
    }

    pub fn side(&self) -> Side {
        match *self {
            Self::Open { side, .. } | Self::Close { side, .. } => side,
        }
    }

    pub fn is_close(&self) -> bool {
        matches!(self, Self::Close { .. })
    }

    pub fn label(&self) -> Label {
        match self {
            Self::Open { label, .. } => label.clone(),
            Self::Close { .. } => Label::plain("FERMER"),
        }
    }

    fn same_slot(&self, other: &Self) -> bool {
        self.output() == other.output()
            && self.side() == other.side()
            && self.is_close() == other.is_close()
    }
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

    pub fn update(&mut self, action: Option<Action>, touching: bool, now: Instant, reduced: bool) {
        if let Some(next) = action.as_ref() {
            let slot_changed = self.action.as_ref().is_none_or(|cur| !cur.same_slot(next));
            if slot_changed {
                self.slide = Transition::new(0.);
                self.contact = None;
            }
            self.action = Some(next.clone());
        }
        let target = if action.is_some() { 1. } else { 0. };
        if target != self.slide.target() || reduced {
            self.slide.retarget(
                target,
                now.duration_since(self.origin).as_secs_f64(),
                SLIDE_SECONDS,
                chrome::STANDARD,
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
            .as_ref()
            .filter(|_| self.slide.target() > 0. || self.slide.active(t))
            .cloned()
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
        let (side, label) = self.action.as_ref().map_or_else(
            || (Side::Top, Label::plain("SYSTÈME")),
            |action| (action.side(), action.label()),
        );
        if design.gpu_aa {
            if visibility <= 0. {
                return iced::widget::Space::new()
                    .width(iced::Fill)
                    .height(iced::Fill)
                    .into();
            }
            let measured = measure_label(&label, design);
            let sep_x = measured
                .prefix
                .as_ref()
                .map(|(_, pw)| -measured.content_width / 2. + pw + SEP_GAP + SEP_WIDTH * 0.5);
            let plate = shader(PlateProgram {
                color: design.accent,
                s: 1.,
                inset: 0.,
                line: 2.,
                alpha: visibility,
                border: design.frame_idle.r,
                slice: design.frame_idle.g,
                edge: design.frame_idle.b,
                brightness: 1.,
                active: false,
                mode: Mode::EdgeHint {
                    bottom: side == Side::Bottom,
                    frame_width: measured.frame_width,
                    visibility,
                    progress,
                    sep_x,
                },
            })
            .width(iced::Fill)
            .height(iced::Fill);
            let text_layer = canvas::Canvas::new(TextOverlay {
                design,
                side,
                measured,
                visibility,
            })
            .width(iced::Fill)
            .height(iced::Fill);
            return stack![plate, text_layer]
                .width(iced::Fill)
                .height(iced::Fill)
                .into();
        }
        canvas::Canvas::new(Signal {
            design,
            side,
            label,
            visibility,
            progress,
        })
        .width(iced::Fill)
        .height(iced::Fill)
        .into()
    }
}

struct MeasuredLabel {
    prefix: Option<(String, f32)>,
    name: String,
    content_width: f32,
    frame_width: f32,
}

fn measure_text(content: &str, font: iced::Font, size: f32) -> f32 {
    use iced::advanced::text::{self as layout, Paragraph, Renderer};

    <iced::Renderer as Renderer>::Paragraph::with_text(layout::Text {
        content,
        bounds: iced::Size::new(f32::INFINITY, size * 2.),
        size: iced::Pixels(size),
        line_height: layout::LineHeight::Relative(1.0),
        font,
        align_x: layout::Alignment::Left,
        align_y: iced::alignment::Vertical::Top,
        shaping: layout::Shaping::Advanced,
        wrapping: layout::Wrapping::None,
    })
    .min_width()
}

fn truncate_name(name: &str, font: iced::Font, max_width: f32) -> (String, f32) {
    let full_w = measure_text(name, font, NAME_SIZE) + ITALIC_OVERHANG;
    if full_w <= max_width {
        return (name.to_owned(), full_w);
    }
    let ends: Vec<usize> = name
        .char_indices()
        .skip(1)
        .map(|(i, _)| i)
        .chain(std::iter::once(name.len()))
        .collect();
    let count = ends.partition_point(|&i| {
        let candidate = format!("{}…", name[..i].trim_end());
        measure_text(&candidate, font, NAME_SIZE) + ITALIC_OVERHANG <= max_width
    });
    let truncated = if count == 0 {
        "…".to_owned()
    } else {
        format!("{}…", name[..ends[count - 1]].trim_end())
    };
    let width = measure_text(&truncated, font, NAME_SIZE) + ITALIC_OVERHANG;
    (truncated, width)
}

fn measure_label(label: &Label, design: &Design) -> MeasuredLabel {
    let prefix = label.prefix.as_deref().filter(|s| !s.is_empty()).map(|p| {
        let w = measure_text(p, design.mono_font, PREFIX_SIZE);
        (p.to_owned(), w)
    });
    let prefix_block = prefix
        .as_ref()
        .map_or(0., |(_, w)| w + SEP_GAP * 2. + SEP_WIDTH);
    let max_name_w = (MAX_CONTENT_WIDTH - prefix_block).max(24.);
    let (name, name_w) = truncate_name(&label.name, design.display_font, max_name_w);
    let content_width = prefix_block + name_w;
    let frame_width = (content_width + HORIZONTAL_PADDING)
        .ceil()
        .clamp(MIN_WIDTH, MAX_WIDTH);
    MeasuredLabel {
        prefix,
        name,
        content_width,
        frame_width,
    }
}

struct TextOverlay<'a> {
    design: &'a Design,
    side: Side,
    measured: MeasuredLabel,
    visibility: f32,
}

impl<M> canvas::Program<M> for TextOverlay<'_> {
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
        draw_label_text(
            &mut frame,
            self.design,
            self.side,
            &self.measured,
            self.visibility,
            bounds,
        );
        vec![frame.into_geometry()]
    }
}

fn edge_point(
    center: f32,
    edge: f32,
    mid_y: f32,
    direction: f32,
    visibility: f32,
    x: f32,
    y: f32,
) -> Point {
    let depth = y - (1. - visibility) * HEIGHT;
    let py = edge + direction * depth;
    let px = center + x - (py - mid_y) * chrome::LEAN;
    Point::new(px, py)
}

fn draw_label_text(
    frame: &mut canvas::Frame,
    design: &Design,
    side: Side,
    measured: &MeasuredLabel,
    visibility: f32,
    bounds: Rectangle,
) {
    let center = bounds.width / 2.;
    let direction = match side {
        Side::Top => 1.,
        Side::Bottom => -1.,
    };
    let edge = match side {
        Side::Top => 0.,
        Side::Bottom => bounds.height,
    };
    let mid_y = match side {
        Side::Top => HEIGHT / 2.,
        Side::Bottom => bounds.height - HEIGHT / 2.,
    };
    let cyan = design.accent.scale_alpha(visibility);
    let muted = design.muted.scale_alpha(visibility);
    let y_text = match side {
        Side::Top => 15.5,
        Side::Bottom => 14.0,
    };
    let y_prefix = y_text + direction * 0.75;
    if let Some((prefix, prefix_w)) = &measured.prefix {
        let left_x = -measured.content_width / 2.;
        frame.fill_text(canvas::Text {
            content: prefix.clone(),
            position: edge_point(center, edge, mid_y, direction, visibility, left_x, y_prefix),
            align_x: iced::advanced::text::Alignment::Left,
            align_y: iced::alignment::Vertical::Center,
            font: design.mono_font,
            size: iced::Pixels(PREFIX_SIZE),
            color: muted,
            ..Default::default()
        });
        frame.fill_text(canvas::Text {
            content: measured.name.clone(),
            position: edge_point(
                center,
                edge,
                mid_y,
                direction,
                visibility,
                left_x + prefix_w + SEP_GAP * 2. + SEP_WIDTH,
                y_text,
            ),
            align_x: iced::advanced::text::Alignment::Left,
            align_y: iced::alignment::Vertical::Center,
            font: design.display_font,
            size: iced::Pixels(NAME_SIZE),
            color: cyan,
            ..Default::default()
        });
    } else {
        frame.fill_text(canvas::Text {
            content: measured.name.clone(),
            position: edge_point(center, edge, mid_y, direction, visibility, 0., y_text),
            align_x: iced::advanced::text::Alignment::Center,
            align_y: iced::alignment::Vertical::Center,
            font: design.display_font,
            size: iced::Pixels(NAME_SIZE),
            color: cyan,
            ..Default::default()
        });
    }
}

struct Signal<'a> {
    design: &'a Design,
    side: Side,
    label: Label,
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
        let measured = measure_label(&self.label, self.design);
        let width = measured.frame_width;
        let half = width / 2.;
        let center = bounds.width / 2.;
        let direction = match self.side {
            Side::Top => 1.,
            Side::Bottom => -1.,
        };
        let edge = match self.side {
            Side::Top => 0.,
            Side::Bottom => bounds.height,
        };
        let mid_y = match self.side {
            Side::Top => HEIGHT / 2.,
            Side::Bottom => bounds.height - HEIGHT / 2.,
        };
        let ink = self.design.frame_ink.scale_alpha(self.visibility);
        let frame_idle = self.design.frame_idle.scale_alpha(self.visibility);
        let surface = self.design.surface.scale_alpha(self.visibility);
        let cyan = self.design.accent.scale_alpha(self.visibility);
        let muted = self.design.muted.scale_alpha(self.visibility);

        // Constant -7° screen-space slant (dx/dy = -LEAN) on both Top and Bottom edges.
        let point = |x: f32, y: f32| {
            let depth = y - (1. - self.visibility) * HEIGHT;
            let py = edge + direction * depth;
            let px = center + x - (py - mid_y) * chrome::LEAN;
            Point::new(px, py)
        };
        let mut band = |x: f32, y: f32, w: f32, h: f32, extra_world_slope: f32, color: Color| {
            let dx = direction * extra_world_slope * h;
            let path = canvas::Path::new(|p| {
                p.move_to(point(x, y));
                p.line_to(point(x + w, y));
                p.line_to(point(x + w - dx, y + h));
                p.line_to(point(x - dx, y + h));
                p.close();
            });
            frame.fill(&path, color);
        };

        // 1. Outer ink halo (#030B17, W + 4 × 32)
        band(-(half + 2.), 0., width + 4., 32., 0., ink);
        // 2. Idle steel frame (#7192AB, W × 30)
        band(-half, 0., width, 30., 0., frame_idle);
        // 3. Inner surface (#081623, W - 4 × 28)
        band(-(half - 2.), 0., width - 4., 28., 0., surface);

        // 4. Three -31° speed marks anchored ~10 px from the right inner border on both edges.
        let mark_start = half - 54. - if direction < 0. { 3. } else { 0. };
        let extra_slope = chrome::TAN_MARKS - chrome::LEAN;
        for (start, end) in motif::BANDS {
            band(
                mark_start + 44. * start,
                25.,
                44. * (end - start),
                5.,
                extra_slope,
                cyan,
            );
        }

        // 5. Symmetric 3 px cyan contact progress bar against the screen edge.
        if self.progress > 0. {
            let inner_half = half - 2.;
            band(
                -inner_half * self.progress,
                0.,
                (width - 4.) * self.progress,
                3.,
                0.,
                cyan,
            );
        }

        // 6. Centered content: optional muted mono prefix + -31° separator + cyan display name.
        // Top edge uses +1.5 px vertical clearance so uppercase diacritics (e.g. È in SYSTÈME)
        // never touch the 3 px contact gauge; prefix/separator shift +0.75 screen px to center
        // optically on Barlow Condensed capitals at both 1× and 2×.
        let y_text = match self.side {
            Side::Top => 15.5,
            Side::Bottom => 14.0,
        };
        let y_prefix = y_text + direction * 0.75;
        if let Some((prefix, prefix_w)) = &measured.prefix {
            let left_x = -measured.content_width / 2.;
            let sep_center_x = left_x + prefix_w + SEP_GAP + SEP_WIDTH * 0.5;
            let sep_x0 =
                sep_center_x - SEP_WIDTH * 0.5 + direction * extra_slope * (SEP_HEIGHT * 0.5);
            band(
                sep_x0,
                y_prefix - SEP_HEIGHT * 0.5,
                SEP_WIDTH,
                SEP_HEIGHT,
                extra_slope,
                self.design.frame_idle.scale_alpha(0.85 * self.visibility),
            );

            frame.fill_text(canvas::Text {
                content: prefix.clone(),
                position: point(left_x, y_prefix),
                align_x: iced::advanced::text::Alignment::Left,
                align_y: iced::alignment::Vertical::Center,
                font: self.design.mono_font,
                size: iced::Pixels(PREFIX_SIZE),
                color: muted,
                ..Default::default()
            });

            frame.fill_text(canvas::Text {
                content: measured.name,
                position: point(left_x + prefix_w + SEP_GAP * 2. + SEP_WIDTH, y_text),
                align_x: iced::advanced::text::Alignment::Left,
                align_y: iced::alignment::Vertical::Center,
                font: self.design.display_font,
                size: iced::Pixels(NAME_SIZE),
                color: cyan,
                ..Default::default()
            });
        } else {
            frame.fill_text(canvas::Text {
                content: measured.name,
                position: point(0., y_text),
                align_x: iced::advanced::text::Alignment::Center,
                align_y: iced::alignment::Vertical::Center,
                font: self.design.display_font,
                size: iced::Pixels(NAME_SIZE),
                color: cyan,
                ..Default::default()
            });
        }

        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_label_formatting_covers_all_cases() {
        assert_eq!(
            Label::for_workspace(Some(2), Some("greninja")),
            Label::prefixed("02", "GRENINJA")
        );
        assert_eq!(
            Label::for_workspace(Some(1), Some("name:web")),
            Label::prefixed("01", "WEB")
        );
        assert_eq!(
            Label::for_workspace(Some(3), Some("3")),
            Label::plain("ESPACE 03")
        );
        assert_eq!(
            Label::for_workspace(Some(3), Some("03")),
            Label::plain("ESPACE 03")
        );
        assert_eq!(
            Label::for_workspace(Some(4), None),
            Label::plain("ESPACE 04")
        );
        assert_eq!(
            Label::for_workspace(None, Some("name:milotic")),
            Label::prefixed("ESPACE", "MILOTIC")
        );
        assert_eq!(Label::for_workspace(None, None), Label::plain("ESPACES"));
    }

    #[test]
    fn label_change_in_same_slot_preserves_slide_and_contact() {
        let start = Instant::now();
        let mut hint = Hint::at(start);
        hint.update(
            Some(Action::workspace_open(1, Label::prefixed("01", "WEB"))),
            true,
            start,
            false,
        );
        let mid = start + Duration::from_millis(140);
        hint.update(
            Some(Action::workspace_open(1, Label::prefixed("02", "GRENINJA"))),
            true,
            mid,
            false,
        );
        assert_eq!(hint.contact(), Some(start));
        assert_eq!(
            hint.visible(mid),
            Some(Action::workspace_open(1, Label::prefixed("02", "GRENINJA")))
        );
    }
}
