use crate::tokens::Design;
use iced::{Border, Element, widget::container};
pub fn panel<'a, M: 'a>(content: impl Into<Element<'a, M>>, d: &Design) -> Element<'a, M> {
    let (bg, radius) = (d.surface, d.panel_radius);
    container(content)
        .padding(d.space)
        .style(move |_| container::Style {
            background: Some(bg.into()),
            border: Border {
                radius: radius.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
}
