use super::{Control, validate_range};
use crate::tokens::Design;
use iced::{
    Element,
    widget::{container, slider as native_slider},
};
pub fn slider<'a, M: Clone + 'a>(
    id: impl Into<String>,
    value: f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    enabled: bool,
    on_change: impl Fn(f32) -> M + Clone + 'a,
    d: &Design,
) -> Element<'a, M> {
    let (min, max) = (*range.start(), *range.end());
    assert!(
        validate_range(min, max, step).is_ok(),
        "Contrat Slider invalide"
    );
    assert!(
        value.is_finite() && (min..=max).contains(&value),
        "Valeur Slider invalide"
    );
    let (active, inactive, radius, rail_width) = (
        if enabled { d.accent } else { d.muted },
        d.tokens
            .color("color.contour.strong")
            .expect("color.contour.strong"),
        d.radius,
        d.tokens.dimension("space.micro", 1.).expect("space.micro"),
    );
    let native = native_slider(min..=max, value, on_change.clone())
        .step(step)
        .style(move |_, _| iced::widget::slider::Style {
            rail: iced::widget::slider::Rail {
                backgrounds: (active.into(), inactive.into()),
                width: rail_width,
                border: iced::Border {
                    radius: radius.into(),
                    ..Default::default()
                },
            },
            handle: iced::widget::slider::Handle {
                shape: iced::widget::slider::HandleShape::Circle { radius },
                background: active.into(),
                border_width: 0.,
                border_color: active,
            },
        });
    let content = container(native).padding(d.compact);
    Control::new(
        content.into(),
        iced::advanced::widget::Id::from(id.into()),
        enabled,
        None,
        d.clone(),
    )
    .slider(value, min, max, step, on_change)
    .into()
}
