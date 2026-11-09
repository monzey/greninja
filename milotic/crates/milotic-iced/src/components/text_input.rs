use super::Control;
use crate::tokens::Design;
use iced::{Element, widget::text_input as native_input};
pub fn text_input<'a, M: Clone + 'a>(
    id: impl Into<String>,
    value: &str,
    enabled: bool,
    on_change: impl Fn(String) -> M + 'a,
    d: &Design,
) -> Element<'a, M> {
    let id = id.into();
    let style = d.clone();
    let mut field = native_input("Saisir du texte", value)
        .id(iced::widget::Id::from(id.clone()))
        .size(d.body)
        .font(d.control_font)
        .padding(d.compact)
        .style(move |_, status| iced::widget::text_input::Style {
            background: style.canvas.into(),
            border: iced::Border {
                color: if matches!(status, iced::widget::text_input::Status::Focused { .. }) {
                    style.accent
                } else {
                    style.contour
                },
                width: style.hairline,
                radius: style.radius.into(),
            },
            icon: style.muted,
            placeholder: style.muted,
            value: if enabled { style.text } else { style.muted },
            selection: style.quiet,
        });
    if enabled {
        field = field.on_input(on_change);
    }
    Control::new(
        field.into(),
        iced::advanced::widget::Id::from(id),
        enabled,
        None,
        d.clone(),
    )
    .editor()
    .into()
}
