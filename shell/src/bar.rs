//! Product composition only; no native connections are made here.
use crate::tokens::Design;
use iced::{
    Element, Length,
    widget::{Space, container, row, text},
};

pub fn height(design: &Design) -> u32 {
    (design.label * design.control_line_height + 4.0 * design.compact).ceil() as u32
}
fn clock<'a, M: 'a>(design: &Design, time: &str) -> Element<'a, M> {
    let surface = design.surface;
    let value = container(
        text(time.to_owned())
            .font(design.control_font)
            .size(design.label)
            .color(design.text),
    )
    .padding([0., design.compact])
    .style(move |_| container::Style {
        background: Some(surface.into()),
        ..Default::default()
    });
    // Paint the protected clock region after the nested scrolling layers.
    container(value).clip(true).into()
}
pub fn view<'a, M: Clone + 'a>(design: &Design, time: &str) -> Element<'a, M> {
    let surface = design.surface;
    let content = row![
        text("Espaces indisponibles")
            .color(design.muted)
            .size(design.label)
            .font(design.control_font),
        Space::new().width(Length::Fill),
        clock(design, time)
    ]
    .spacing(design.compact)
    .align_y(iced::Alignment::Center);
    container(content)
        .padding(design.compact)
        .width(Length::Fill)
        .height(height(design) as f32)
        .style(move |_| container::Style {
            background: Some(surface.into()),
            ..Default::default()
        })
        .into()
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Activate {
        output: u32,
        workspace: crate::WorkspaceId,
    },
}
pub fn control_id(output: u32, workspace: &crate::WorkspaceId) -> String {
    format!("workspace-{output}-{workspace}")
}
pub fn view_for<'a>(
    state: &crate::ShellState,
    output: u32,
    design: &Design,
    time: &str,
) -> Element<'a, Message> {
    use iced::widget::{scrollable, tooltip};

    let Some(surface) = state.surfaces.get(&output) else {
        return view(design, time);
    };
    let enabled = state.available(output);
    if !enabled {
        return view(design, time);
    }
    let mut controls = row![]
        .spacing(design.compact)
        .align_y(iced::Alignment::Center);
    for workspace in state
        .snapshot
        .workspaces
        .iter()
        .filter(|w| w.output == surface.output.name)
    {
        let active = state.snapshot.active.get(&workspace.output) == Some(&workspace.id);
        let label = format!("{}{}", workspace.name, if active { " · actif" } else { "" });
        let shortened = workspace.name.chars().count() > 24
            && state.focused_workspace.as_ref() != Some(&(output, workspace.id.clone()));
        let visual = if shortened {
            format!(
                "{}…{}",
                workspace.name.chars().take(24).collect::<String>(),
                if active { " · actif" } else { "" }
            )
        } else {
            label.clone()
        };
        let content = container(
            text(visual)
                .font(design.control_font)
                .size(design.label)
                .line_height(text::LineHeight::Relative(design.control_line_height))
                .color(design.text),
        )
        .padding(design.compact);
        let control = crate::focus::target(
            content,
            control_id(output, &workspace.id),
            label,
            enabled,
            Message::Activate {
                output,
                workspace: workspace.id.clone(),
            },
        );
        controls = controls.push(
            tooltip(
                control,
                text(workspace.name.clone())
                    .font(design.control_font)
                    .size(design.label),
                tooltip::Position::Bottom,
            )
            .style({
                let raised = design.raised;
                let foreground = design.text;
                let radius = design.radius;
                move |_| container::Style {
                    background: Some(raised.into()),
                    text_color: Some(foreground),
                    border: iced::Border {
                        radius: radius.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }),
        );
    }
    let navigation = scrollable(controls)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new()
                .width(design.tokens.dimension("space.micro", 1.).unwrap())
                .scroller_width(design.tokens.dimension("space.micro", 1.).unwrap()),
        ))
        .id(scroll_id(output))
        .width(Length::Fill)
        .style({
            let surface = design.surface;
            let foreground = design.text;
            let accent = design.accent;
            let radius = design.radius;
            let hairline = design.hairline;
            move |_, _| {
                let rail = scrollable::Rail {
                    background: None,
                    border: Default::default(),
                    scroller: scrollable::Scroller {
                        background: accent.into(),
                        border: iced::Border {
                            radius: radius.into(),
                            ..Default::default()
                        },
                    },
                };
                scrollable::Style {
                    container: Default::default(),
                    vertical_rail: rail,
                    horizontal_rail: rail,
                    gap: None,
                    auto_scroll: scrollable::AutoScroll {
                        background: surface.into(),
                        border: iced::Border {
                            color: accent,
                            width: hairline,
                            radius: radius.into(),
                        },
                        shadow: Default::default(),
                        icon: foreground,
                    },
                }
            }
        });
    let mut content = row![navigation]
        .spacing(design.compact)
        .align_y(iced::Alignment::Center);
    if state.diagnostic.is_some() {
        content = content.push(
            text("Action refusée")
                .font(design.control_font)
                .size(design.label)
                .color(design.error),
        );
    }
    let content = content.push(clock(design, time));
    let surface_color = design.surface;
    container(content)
        .padding(design.compact)
        .width(Length::Fill)
        .height(height(design) as f32)
        .style(move |_| container::Style {
            background: Some(surface_color.into()),
            ..Default::default()
        })
        .into()
}
pub fn scroll_id(output: u32) -> iced::widget::Id {
    iced::widget::Id::from(format!("workspace-scroll-{output}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Navigation {
    Next(bool),
    Release,
    /// Strict match on a workspace id or name. Not a prefix.
    Direct(char),
}
pub fn navigation(
    key: &iced::keyboard::Key,
    modifiers: iced::keyboard::Modifiers,
    repeat: bool,
) -> Option<Navigation> {
    if repeat {
        return None;
    }
    match key.as_ref() {
        iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape) => Some(Navigation::Release),
        iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab) => {
            Some(Navigation::Next(!modifiers.shift()))
        }
        iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowDown)
        | iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowRight) => {
            Some(Navigation::Next(true))
        }
        iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowUp)
        | iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowLeft) => {
            Some(Navigation::Next(false))
        }
        iced::keyboard::Key::Character(text) => {
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                (Some(character), None) if !character.is_control() => {
                    Some(Navigation::Direct(character))
                }
                _ => None,
            }
        }
        _ => None,
    }
}
