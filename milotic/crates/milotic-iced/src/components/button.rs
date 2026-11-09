use super::Control;
use crate::tokens::Design;
use iced::{
    Element,
    widget::{container, text},
};
pub fn button<'a, M: Clone + 'a>(
    id: impl Into<String>,
    label: impl Into<String>,
    enabled: bool,
    message: M,
    d: &Design,
) -> Element<'a, M> {
    let label = label.into();
    let fg = if enabled { d.text } else { d.muted };
    let padding = d.compact;
    let content = container(
        text(label.clone())
            .size(d.label)
            .font(d.control_font)
            .line_height(iced::widget::text::LineHeight::Relative(
                d.control_line_height,
            ))
            .color(fg),
    )
    .padding(padding);
    Control::new(
        content.into(),
        iced::advanced::widget::Id::from(id.into()),
        enabled,
        Some(message),
        d.clone(),
    )
    .button_effects(label)
    .into()
}
