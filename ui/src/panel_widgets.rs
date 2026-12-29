//! Composants communs des panneaux de recherche et de session.
use crate::{
    chrome::STANDARD as CURVE, icons::Icon as Glyph, motion::cubic, panel_motion::pulse_scale,
    tokens::Design,
};
use iced::{
    Color, Element, Point, Size,
    widget::{canvas, container, pin, text},
};

/// Translate without growing the row or moving its siblings. A pin reserves
/// the positive x offset during layout, so give that width back to the tile.
pub fn shifted<'a, M: 'a>(body: impl Into<Element<'a, M>>, x: f32, y: f32) -> Element<'a, M> {
    let body = body.into();
    let hint = body.as_widget().size();
    pin(container(body).padding(iced::Padding::default().right(-x)))
        .x(x)
        .y(y)
        .width(hint.width)
        .height(hint.height)
        .into()
}
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let blend = |a: f32, b: f32| a + (b - a) * t;
    Color::from_rgba(
        blend(a.r, b.r),
        blend(a.g, b.g),
        blend(a.b, b.b),
        blend(a.a, b.a),
    )
}
// Use the same grapheme boundaries as the native editor for insertion,
// composition commits and paste. The unchanged suffix never animates.
pub fn inserted_graphemes(before: &str, after: &str) -> std::ops::Range<usize> {
    use iced::widget::text_input::Value;
    if after.is_empty() || after.len() > 2048 || before.len() > 2048 {
        return 0..0;
    }
    let old = Value::new(before);
    let new = Value::new(after);
    let len = old.len().min(new.len());
    let prefix = (0..len)
        .take_while(|i| old.select(*i, *i + 1).to_string() == new.select(*i, *i + 1).to_string())
        .count();
    let suffix = (1..=len - prefix)
        .take_while(|i| {
            let a = old.len() - i;
            let b = new.len() - i;
            old.select(a, a + 1).to_string() == new.select(b, b + 1).to_string()
        })
        .count();
    prefix..new.len() - suffix
}

pub struct TypedLetters {
    pub text: String,
    pub range: std::ops::Range<usize>,
    pub t: f32,
    pub design: Design,
    pub s: f32,
}
impl<Message> canvas::Program<Message> for TypedLetters {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        use iced::advanced::text::{self as layout_text, Paragraph, Renderer as TextRenderer};
        let size = iced::Pixels(34. * self.s);
        let font = self.design.display_font;
        let line_height = text::LineHeight::default();
        let paragraph = <iced::Renderer as TextRenderer>::Paragraph::with_text(layout_text::Text {
            content: self.text.as_str(),
            size,
            font,
            line_height,
            bounds: Size::new(f32::INFINITY, line_height.to_absolute(size).0),
            align_x: layout_text::Alignment::Default,
            align_y: iced::alignment::Vertical::Center,
            shaping: layout_text::Shaping::Advanced,
            wrapping: Default::default(),
        });
        // On a horizontally scrolled field, the native editor knows the
        // scroll offset and caret. Leave those pixels entirely to it.
        if paragraph.min_width() + 5. >= bounds.width {
            return vec![];
        }
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let t = self.t;
        let k = 1. - cubic(CURVE, t);
        let color = if t < 0.45 {
            mix(Color::WHITE, self.design.accent, cubic(CURVE, t / 0.45))
        } else {
            mix(
                self.design.accent,
                iced::color!(0xeefaff),
                cubic(CURVE, (t - 0.45) / 0.55),
            )
        };
        let value = iced::widget::text_input::Value::new(&self.text);
        for i in self.range.clone() {
            let (Some(left), Some(right)) = (
                paragraph.grapheme_position(0, i),
                paragraph.grapheme_position(0, i + 1),
            ) else {
                continue;
            };
            if right.x <= left.x {
                continue;
            }
            frame.fill_rectangle(
                Point::new(left.x, 0.),
                Size::new(right.x - left.x, bounds.height),
                iced::color!(0x081623),
            );
            frame.fill_text(canvas::Text {
                content: value.select(i, i + 1).to_string(),
                position: Point::new(
                    left.x + k * 8. * self.s,
                    bounds.height * 0.5 - k * 7. * self.s,
                ),
                font,
                size: iced::Pixels(size.0 * (1. + 0.22 * k)),
                align_y: iced::alignment::Vertical::Center,
                shaping: layout_text::Shaping::Advanced,
                line_height,
                color: color.scale_alpha(cubic(CURVE, (t / 0.45).min(1.))),
                ..Default::default()
            });
        }
        vec![frame.into_geometry()]
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ActionIcon {
    Lock,
    Reboot,
    PowerOff,
}

impl ActionIcon {
    pub fn duration(self) -> f64 {
        match self {
            Self::Lock => crate::panel_motion::LOCK_ICON,
            Self::Reboot | Self::PowerOff => crate::panel_motion::POWER_ICON,
        }
    }

    /// La rotation du redémarrage est réversible. Les autres pictos
    /// reprennent à zéro à la prochaine entrée du pointeur.
    pub fn retarget(
        self,
        icon: &mut crate::motion::Transition,
        on: bool,
        elapsed: f64,
        reduced: bool,
    ) {
        if on && !matches!(self, Self::Reboot) {
            *icon = crate::motion::Transition::new(0.);
        }
        icon.retarget(
            f32::from(on),
            elapsed,
            self.duration(),
            CURVE,
            reduced || (!on && !matches!(self, Self::Reboot)),
        );
    }
}

pub fn action_icon<'a, M: 'a>(
    action: ActionIcon,
    s: f32,
    lit: f32,
    progress: f32,
    alpha: f32,
    d: &Design,
) -> Element<'a, M> {
    let side = 38. * s;
    let (glyph, side, opacity) = match action {
        ActionIcon::Lock => (Glyph::Lock, side, 1.),
        ActionIcon::Reboot => (Glyph::Reboot, side, 1.),
        ActionIcon::PowerOff if progress > 0. => (
            Glyph::PowerOff,
            side * pulse_scale(progress),
            0.5 + 0.5 * progress,
        ),
        ActionIcon::PowerOff => (Glyph::PowerOff, side, 1.),
    };
    let image = if lit >= 0.5 {
        glyph.tinted(side, d.canvas)
    } else {
        glyph.image(side)
    }
    .opacity(alpha * opacity);
    let icon: Element<M> = match action {
        ActionIcon::Lock => {
            let lift = if progress < 0.45 {
                progress / 0.45
            } else {
                (1. - progress) / 0.55
            };
            shifted(image, 0., -3. * s * lift)
        }
        ActionIcon::Reboot => image.rotation(progress * std::f32::consts::TAU).into(),
        ActionIcon::PowerOff => image.into(),
    };

    icon
}
