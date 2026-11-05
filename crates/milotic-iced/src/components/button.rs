use super::Control;
use crate::tokens::Design;
use iced::{
    Border, Element,
    widget::{container, text},
};
pub fn button<'a, M: Clone + 'a>(
    id: impl Into<String>,
    label: impl Into<String>,
    enabled: bool,
    message: M,
    d: &Design,
) -> Element<'a, M> {
    let (bg, fg, radius, padding) = (
        d.surface,
        if enabled { d.text } else { d.muted },
        d.radius,
        d.compact,
    );
    let content = container(
        text(label.into())
            .size(d.label)
            .font(d.control_font)
            .line_height(iced::widget::text::LineHeight::Relative(
                d.control_line_height,
            ))
            .color(fg),
    )
    .padding(padding)
    .style(move |_| container::Style {
        background: Some(bg.into()),
        border: Border {
            radius: radius.into(),
            ..Default::default()
        },
        ..Default::default()
    });
    Control::new(
        content.into(),
        iced::advanced::widget::Id::from(id.into()),
        enabled,
        Some(message),
        d.clone(),
    )
    .into()
}
