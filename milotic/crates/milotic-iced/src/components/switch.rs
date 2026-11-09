use super::Control;
use crate::tokens::Design;
use iced::{
    Border, Element, Length,
    widget::{Space, container, row, text},
};
pub fn switch<'a, M: Clone + 'a>(
    id: impl Into<String>,
    label: impl Into<String>,
    value: bool,
    enabled: bool,
    message: M,
    d: &Design,
) -> Element<'a, M> {
    let (bg, fg, radius, padding) = (
        if !enabled {
            d.contour
        } else if value {
            d.accent
        } else {
            d.canvas
        },
        if enabled && !value {
            d.accent
        } else {
            d.canvas
        },
        d.radius,
        d.compact,
    );
    let thumb = container(Space::new().width(padding * 2.).height(padding * 2.)).style(move |_| {
        container::Style {
            background: Some(fg.into()),
            border: Border {
                radius: radius.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    });
    let track = container(if value {
        row![Space::new().width(padding * 2.), thumb]
    } else {
        row![thumb, Space::new().width(padding * 2.)]
    })
    .padding(padding / 2.)
    .style(move |_| container::Style {
        background: Some(bg.into()),
        border: Border {
            radius: radius.into(),
            ..Default::default()
        },
        ..Default::default()
    });
    let content = container(
        row![
            track,
            text(format!(
                "{} : {}",
                label.into(),
                if value { "Activé" } else { "Désactivé" }
            ))
            .size(d.body)
            .font(d.control_font)
            .line_height(iced::widget::text::LineHeight::Relative(
                d.control_line_height
            ))
            .color(if enabled { d.text } else { d.muted })
        ]
        .spacing(padding)
        .align_y(iced::Alignment::Center),
    )
    .padding(padding)
    .width(Length::Shrink);
    Control::new(
        content.into(),
        iced::advanced::widget::Id::from(id.into()),
        enabled,
        Some(message),
        d.clone(),
    )
    .into()
}
