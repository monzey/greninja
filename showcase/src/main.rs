use greninja_ui::{
    chrome::{STANDARD, SkewPill},
    ligne::Rain,
    loader::Loader,
    motif, motion,
    plate_shader::{Mode, PlateProgram},
    tokens::Design,
};
use iced::{
    Element, Length, Subscription,
    time::Instant,
    widget::{button, column, container, row, shader, slider, text},
};

fn main() -> iced::Result {
    iced::application(Catalog::default, Catalog::update, Catalog::view)
        .title("Greninja • Showcase")
        .theme(|catalog: &Catalog| catalog.design.theme())
        .subscription(Catalog::subscription)
        .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Story {
    Palette,
    Components,
    Material,
    Rain,
    Motion,
}

const STORIES: [(Story, &str); 5] = [
    (Story::Palette, "Tokens"),
    (Story::Components, "Composants"),
    (Story::Material, "Matériaux"),
    (Story::Rain, "Pluie WGSL"),
    (Story::Motion, "Animation"),
];

#[derive(Debug, Clone, PartialEq)]
enum Message {
    Select(Story),
    Progress(f32),
    Toggle,
    Renderer,
    Replay,
    Tick(Instant),
}

struct Catalog {
    design: Design,
    story: Story,
    loader: Loader,
    progress: f32,
    active: bool,
    started: Option<Instant>,
    duration: f32,
}

impl Default for Catalog {
    fn default() -> Self {
        let mut design = Design::brand().expect("Thème intégré");
        design.gpu_aa = true;
        let duration = design
            .tokens
            .duration_ms("motion.duration.reveal")
            .expect("Durée de révélation") as f32
            / 1000.;
        let mut loader = Loader::default();
        loader.show("Chargement", Instant::now());
        Self {
            design,
            loader,
            duration,
            story: Story::Palette,
            progress: 0.5,
            active: false,
            started: None,
        }
    }
}

impl Catalog {
    fn update(&mut self, message: Message) {
        match message {
            Message::Select(story) => {
                self.story = story;
                self.started = None;
            }
            Message::Renderer => self.design.gpu_aa = !self.design.gpu_aa,
            Message::Toggle => self.active = !self.active,
            Message::Progress(t) => {
                self.progress = t;
                self.started = None;
            }
            Message::Replay => {
                self.progress = 0.;
                self.started = Some(Instant::now());
            }
            Message::Tick(now) => {
                if let Some(start) = self.started {
                    self.progress = (now.saturating_duration_since(start).as_secs_f32()
                        / self.duration)
                        .min(1.);
                    if self.progress >= 1. {
                        self.started = None;
                    }
                }
            }
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        if self.started.is_some() {
            iced::window::frames().map(Message::Tick)
        } else {
            Subscription::none()
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let d = &self.design;
        let mut nav = row![].spacing(d.compact);
        for (story, label) in STORIES {
            nav = nav.push(button(label).on_press(Message::Select(story)).style(
                if self.story == story {
                    button::primary
                } else {
                    button::secondary
                },
            ));
        }
        let mut page = column![nav].spacing(24);
        match self.story {
            Story::Palette => {
                for (key, color) in [
                    ("color.canvas.default", d.canvas),
                    ("color.surface.default", d.surface),
                    ("color.text.primary", d.text),
                    ("color.accent.default", d.accent),
                    ("color.etat.erreur", d.error),
                    ("color.etat.succes", d.cool),
                ] {
                    page = page.push(
                        row![
                            container(iced::widget::Space::new())
                                .width(80)
                                .height(32)
                                .style(move |_| container::Style::default().background(color)),
                            text(key).font(d.mono_font)
                        ]
                        .spacing(16),
                    );
                }
                page = page.push(text("Greninja").font(d.display_font)).push(
                    text(format!(
                        "Espacement compact {} px · Rayon {} px",
                        d.compact, d.radius
                    ))
                    .font(d.control_font),
                );
            }
            Story::Components => {
                page = page
                    .push(
                        row((0..5).map(|i| motif::raster_icon(motif::icon_for(i), d.accent, 36.)))
                            .spacing(16),
                    )
                    .push(
                        shader(
                            SkewPill {
                                fill: d.surface,
                                border: d.accent,
                                s: 1.,
                                inset: 8.,
                                line: 2.,
                                alpha: 1.,
                                shadow_px: 3.,
                            }
                            .program(),
                        )
                        .width(220)
                        .height(64),
                    )
                    .push(self.loader.view(d));
            }
            Story::Material | Story::Motion | Story::Rain => {
                let t = self.progress;
                let eased = motion::cubic(STANDARD, t);
                if self.story == Story::Material {
                    page = page.push(
                        button(if d.gpu_aa {
                            "Voir le rendu logiciel"
                        } else {
                            "Voir le rendu GPU"
                        })
                        .on_press(Message::Renderer),
                    );
                }
                let preview: Element<'_, Message> = match self.story {
                    Story::Rain => {
                        shader(Rain::from_design(d, t * 8., f32::from(self.active))).into()
                    }
                    Story::Motion => plate(d, Mode::SweepRule { sweep: eased }, self.active),
                    _ => greninja_ui::surfaces::SelectableCard {
                        selected: self.active,
                        activating: false,
                        slot: 0,
                        alpha: 1.,
                        glint: self.active.then_some(t),
                        edge_glint: self.active.then_some(eased),
                        slash: None,
                    }
                    .background(d, 1., 460.),
                };
                page = page.push(container(preview).width(520).height(180)).push(
                    row![
                        if self.story == Story::Motion {
                            button("Rejouer").on_press(Message::Replay)
                        } else {
                            button(if self.active {
                                "Désactiver"
                            } else {
                                "Activer"
                            })
                            .on_press(Message::Toggle)
                        },
                        slider(0.0..=1., t, Message::Progress)
                            .step(0.01_f32)
                            .width(240),
                        text(format!("{:.0} %", 100. * t))
                    ]
                    .spacing(12),
                );
            }
        }
        container(page)
            .padding(32)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

fn plate(d: &Design, mode: Mode, active: bool) -> iced::Element<'static, Message> {
    shader(PlateProgram {
        color: d.accent,
        s: 1.,
        inset: 18.,
        line: 3.,
        alpha: 1.,
        border: f32::from(active),
        slice: 0.,
        edge: 0.,
        brightness: 1.,
        active,
        mode,
    })
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced_test::Simulator;

    #[test]
    fn catalog_navigation_and_replay() {
        let mut catalog = Catalog::default();
        for (story, label) in STORIES {
            let mut ui = Simulator::with_size(
                iced::Settings::default(),
                iced::Size::new(960., 640.),
                catalog.view(),
            );
            ui.click(label).unwrap();
            let message = ui.into_messages().next().unwrap();
            catalog.update(message);
            assert_eq!(catalog.story, story);
        }
        catalog.update(Message::Replay);
        let start = catalog.started.unwrap();
        catalog.update(Message::Tick(start + std::time::Duration::from_secs(2)));
        assert_eq!(catalog.progress, 1.);
        assert!(catalog.started.is_none());
        catalog.update(Message::Replay);
        catalog.update(Message::Progress(0.25));
        assert!(catalog.started.is_none());
        assert_eq!(catalog.progress, 0.25);
    }
}
