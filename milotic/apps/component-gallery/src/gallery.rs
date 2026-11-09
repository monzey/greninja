use crate::{catalogue, session, settings};
use catalogue::{CONTOURS, DURATIONS, EASINGS, FONTS, Kind, SPACES, SURFACES};
use iced::{
    Element, Event, Length, Task,
    keyboard::{self, key::Named},
    widget::{Space, column, container, row, scrollable, text},
};
use milotic_iced::{
    components::{
        button::button, panel::panel, slider::slider, switch::switch, text_input::text_input,
    },
    tokens::{Design, contrast},
};
use session::Session;

pub struct Gallery {
    #[cfg(target_os = "linux")]
    accessibility: Option<crate::accessibility::Bridge>,
    session: Session,
    design: Design,
    diagnostics: String,
    cursor: iced::Point,
    width: f32,
    system: settings::SystemMotion,
    local_reduced: bool,
    duration: usize,
    easing: usize,
    retry: u64,
    scale: f32,
    native_scale: f32,
    portal_diagnostic: String,
    focused_index: Option<usize>,
    graphics: String,
}
#[derive(Debug, Clone)]
pub enum Message {
    #[cfg(target_os = "linux")]
    AccessibleAction(accesskit::ActionRequest),
    #[cfg(target_os = "linux")]
    AccessibleSnapshot(Vec<milotic_iced::accessibility::ButtonNode>),
    Select(Kind),
    Activate(usize),
    Input(usize, String),
    Toggle(usize),
    Slide(usize, f32),
    Enable(usize),
    Error(usize),
    Reset,
    Event(Event),
    FocusDone,
    Graphics(iced::system::Information),
    FocusIndex(Option<usize>),
    System((settings::SystemMotion, String)),
    Duration,
    Easing,
    Reduce,
    Retry,
    Scale,
    Replay,
    Compare,
    Candidate(usize, usize),
}
impl Default for Gallery {
    fn default() -> Self {
        Self {
            #[cfg(target_os = "linux")]
            accessibility: None,
            session: Session::default(),
            design: Design::brand().expect("Tokens Milotic invalides"),
            diagnostics: String::new(),
            cursor: iced::Point::ORIGIN,
            width: 1024.,
            system: settings::SystemMotion::Unknown,
            local_reduced: false,
            duration: 0,
            easing: 0,
            retry: 0,
            scale: 1.,
            native_scale: 1.,
            portal_diagnostic: String::new(),
            focused_index: None,
            graphics: String::new(),
        }
    }
}
impl Gallery {
    pub fn with_diagnostics(diagnostics: String) -> Self {
        Self {
            diagnostics,
            #[cfg(target_os = "linux")]
            accessibility: Some(crate::accessibility::Bridge::new()),
            ..Self::default()
        }
    }

    pub fn accessibility_subscription(&self) -> iced::Subscription<Message> {
        #[cfg(target_os = "linux")]
        if let Some(bridge) = &self.accessibility {
            return bridge.subscription().map(Message::AccessibleAction);
        }
        iced::Subscription::none()
    }
    pub fn update(&mut self, message: Message) -> Task<Message> {
        #[cfg(target_os = "linux")]
        match message {
            Message::AccessibleSnapshot(mut nodes) => {
                let scale = self.scale * self.native_scale;
                for node in &mut nodes {
                    node.bounds.x *= scale;
                    node.bounds.y *= scale;
                    node.bounds.width *= scale;
                    node.bounds.height *= scale;
                }
                if let Some(bridge) = &self.accessibility {
                    bridge.update(nodes);
                }
                return Task::none();
            }
            Message::AccessibleAction(request) => {
                return self
                    .accessibility
                    .as_ref()
                    .map_or_else(Task::none, |bridge| {
                        bridge.request(request).map(|_| Message::FocusDone)
                    });
            }
            _ => {}
        }
        let task = self.update_inner(message);
        #[cfg(target_os = "linux")]
        if self.accessibility.is_some() {
            return Task::batch([
                task,
                milotic_iced::accessibility::buttons().map(Message::AccessibleSnapshot),
            ]);
        }
        task
    }
    fn update_inner(&mut self, message: Message) -> Task<Message> {
        let k = self.session.selected.index();
        match message {
            #[cfg(target_os = "linux")]
            Message::AccessibleSnapshot(_) | Message::AccessibleAction(_) => {
                unreachable!("Handled before update_inner")
            }
            Message::Graphics(info) => {
                self.graphics = format!("{} · {}", info.graphics_backend, info.graphics_adapter);
                eprintln!("Milotic renderer: {}", self.graphics);
            }
            Message::Select(kind) => self.session.selected = kind,
            Message::Activate(i) => self.session.examples[k][i].count += 1,
            Message::Input(i, s) => self.session.examples[k][i].text = s,
            Message::Toggle(i) => {
                self.session.examples[k][i].checked = !self.session.examples[k][i].checked
            }
            Message::Slide(i, v) => self.session.examples[k][i].value = v,
            Message::Enable(i) => {
                self.session.examples[k][i].enabled = !self.session.examples[k][i].enabled;
                return milotic_iced::focus::repair(self.focused_index.unwrap_or(0))
                    .map(|_| Message::FocusDone);
            }
            Message::Error(i) => {
                self.session.examples[k][i].error = !self.session.examples[k][i].error
            }
            Message::Reset => {
                self.session.reset();
                self.local_reduced = false;
                self.duration = 0;
                self.easing = 0;
                self.design.generation += 1;
                self.design.reduced = settings::reduced(self.system, false);
                self.design.motion_duration =
                    self.design.tokens.resolve(DURATIONS[0]).unwrap()["value"]
                        .as_f64()
                        .unwrap();
                self.design.motion_curve = serde_curve(&self.design, EASINGS[0]);
            }
            Message::Compare => self.session.compare = !self.session.compare,
            Message::Candidate(i, axis) => {
                let e = &mut self.session.examples[k][i];
                match axis {
                    0 => e.surface = (e.surface + 1) % SURFACES.len(),
                    1 => e.contour = (e.contour + 1) % CONTOURS.len(),
                    2 => e.spacing = (e.spacing + 1) % SPACES.len(),
                    _ => e.typography = (e.typography + 1) % FONTS.len(),
                }
            }
            Message::System((preference, diagnostic)) => {
                self.system = preference;
                self.portal_diagnostic = diagnostic;
                self.design.reduced = settings::reduced(self.system, self.local_reduced);
            }
            Message::Duration => {
                self.duration = (self.duration + 1) % DURATIONS.len();
                self.design.motion_duration = self
                    .design
                    .tokens
                    .resolve(DURATIONS[self.duration])
                    .unwrap()["value"]
                    .as_f64()
                    .unwrap();
            }
            Message::Easing => {
                self.easing = (self.easing + 1) % EASINGS.len();
                self.design.motion_curve = serde_curve(&self.design, EASINGS[self.easing]);
            }
            Message::Reduce => {
                self.local_reduced = !self.local_reduced;
                self.design.reduced = settings::reduced(self.system, self.local_reduced);
            }
            Message::Retry => self.retry += 1,
            Message::Scale => {
                self.scale = if self.scale == 1. { 2. } else { 1. };
                self.design.hairline = self
                    .design
                    .tokens
                    .dimension("border.width.hairline", self.scale * self.native_scale)
                    .unwrap();
            }
            Message::Replay => self.design.replay += 1,
            Message::Event(Event::Window(iced::window::Event::Unfocused)) => {
                self.focused_index = None;
                #[cfg(target_os = "linux")]
                if let Some(bridge) = &self.accessibility {
                    bridge.focus(false);
                }
            }
            Message::Event(Event::Window(iced::window::Event::Focused)) => {
                #[cfg(target_os = "linux")]
                if let Some(bridge) = &self.accessibility {
                    bridge.focus(true);
                }
            }
            Message::Event(Event::Window(iced::window::Event::Rescaled(scale))) => {
                self.native_scale = scale;
                self.design.hairline = self
                    .design
                    .tokens
                    .dimension("border.width.hairline", self.scale * scale)
                    .unwrap();
            }
            Message::Event(Event::Window(iced::window::Event::Resized(size))) => {
                self.width = size.width
            }
            Message::Event(Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(Named::Tab),
                modifiers,
                ..
            })) => {
                return milotic_iced::focus::navigate(!modifiers.shift())
                    .map(|_| Message::FocusDone);
            }
            Message::Event(Event::Mouse(iced::mouse::Event::CursorMoved { position })) => {
                self.cursor = position
            }
            Message::Event(Event::Mouse(iced::mouse::Event::ButtonPressed(
                iced::mouse::Button::Left,
            ))) => return milotic_iced::focus::at(self.cursor).map(|_| Message::FocusDone),
            Message::FocusDone => {
                return milotic_iced::focus::focused_index().map(Message::FocusIndex);
            }
            Message::FocusIndex(index) => self.focused_index = index,
            Message::Event(_) => {}
        }
        Task::none()
    }
    pub fn retry(&self) -> u64 {
        self.retry
    }
    pub fn session(&self) -> &Session {
        &self.session
    }
    pub fn theme(&self) -> iced::Theme {
        self.design.theme()
    }
    pub fn scale_factor(&self) -> f32 {
        self.scale
    }
    pub fn view(&self) -> Element<'_, Message> {
        let d = &self.design;
        let kind = self.session.selected;
        let navigation = row(Kind::ALL.into_iter().map(|k| {
            button(
                format!("nav-{}", k.index()),
                if k == kind {
                    format!("• {}", k.name())
                } else {
                    k.name().into()
                },
                true,
                Message::Select(k),
                d,
            )
        }))
        .spacing(d.compact)
        .wrap();
        let heading = column![
            text("Milotic").size(d.tokens.dimension("font.scale.4", 1.).unwrap()),
            text("Component Gallery").size(d.body),
            text("Laboratoire natif · décisions ouvertes")
                .size(d.label)
                .color(d.muted)
        ]
        .spacing(d.compact);
        let commands = row![
            button("reset", "Réinitialiser", true, Message::Reset, d),
            button(
                "compare",
                if self.session.compare {
                    "Une seule vue"
                } else {
                    "Comparer deux exemples"
                },
                true,
                Message::Compare,
                d
            ),
            button(
                "scale",
                format!("Échelle : {} %", self.scale * 100.),
                true,
                Message::Scale,
                d
            )
        ]
        .spacing(d.compact)
        .wrap();
        let examples: Element<'_, Message> =
            if self.session.compare && self.width / self.scale >= 900. {
                row![
                    container(self.example(0)).width(Length::FillPortion(1)),
                    container(self.example(1)).width(Length::FillPortion(1))
                ]
                .spacing(d.space)
                .into()
            } else if self.session.compare {
                column![self.example(0), self.example(1)]
                    .spacing(d.space)
                    .into()
            } else {
                self.example(0)
            };
        let motion = column![
            text("Mouvement").size(d.body),
            button(
                "duration",
                DURATIONS[self.duration],
                true,
                Message::Duration,
                d
            ),
            button("easing", EASINGS[self.easing], true, Message::Easing, d),
            row![
                button(
                    "reduce",
                    format!(
                        "Réduction locale : {}",
                        if self.local_reduced {
                            "activée"
                        } else {
                            "désactivée"
                        }
                    ),
                    true,
                    Message::Reduce,
                    d
                ),
                button(
                    "replay",
                    "Rejouer le retour visuel",
                    true,
                    Message::Replay,
                    d
                ),
                button(
                    "retry",
                    "Relire la préférence système",
                    true,
                    Message::Retry,
                    d
                )
            ]
            .spacing(d.compact)
            .wrap(),
            text(format!(
                "Système : {:?} · réduction effective : {}",
                self.system, d.reduced
            ))
            .size(d.label)
        ]
        .spacing(d.compact);
        let content=column![heading,navigation,Space::new().height(d.compact),text(kind.name()).size(d.tokens.dimension("font.scale.4",1.).unwrap()),text(kind.description()).size(d.body).color(d.muted),commands,examples,motion,text("États à inspecter").size(d.body),text(kind.states()).size(d.label),text("Tab / Maj+Tab : naviguer · Entrée / Espace : activer · Flèches / Début / Fin : ajuster").size(d.label).color(d.muted),text(format!("{}\n{}",self.diagnostics,self.portal_diagnostic)).size(d.label).color(d.error),text(&self.graphics).size(d.label).color(d.muted),text("Lecteurs d’écran et technologies d’assistance : reportés pour cette première version.").size(d.label).color(d.muted)].spacing(d.space).padding(d.space);
        scrollable(content).id("gallery-scroll").into()
    }
    fn example(&self, i: usize) -> Element<'_, Message> {
        let kind = self.session.selected;
        let e = &self.session.examples[kind.index()][i];
        let base = &self.design;
        let mut d = base.clone();
        d.surface = d.tokens.color(SURFACES[e.surface]).unwrap();
        d.compact = d.tokens.dimension(SPACES[e.spacing], 1.).unwrap();
        d.body = d.tokens.resolve(FONTS[e.typography]).unwrap()["fontSize"]["value"]
            .as_f64()
            .unwrap() as f32
            * 16.;
        d.label = d.body;
        let typography = d.tokens.resolve(FONTS[e.typography]).unwrap();
        d.control_font.weight = match typography["fontWeight"].as_u64() {
            Some(500) => iced::font::Weight::Medium,
            Some(600) => iced::font::Weight::Semibold,
            _ => iced::font::Weight::Normal,
        };
        d.control_line_height = typography["lineHeight"].as_f64().unwrap() as f32;
        let id = format!("example-{}-{i}", kind.index());
        let sample:Element<'_,Message>=match kind {
            Kind::Button=>column![button(id,"Action de démonstration",e.enabled,Message::Activate(i),&d),text(format!("Activations : {}",e.count)).size(d.body).font(d.control_font).line_height(iced::widget::text::LineHeight::Relative(d.control_line_height))].spacing(d.compact).into(),
            Kind::TextInput=>column![text("Nom du composant").size(d.label).font(d.control_font).line_height(iced::widget::text::LineHeight::Relative(d.control_line_height)),text_input(id,&e.text,e.enabled,move |s|Message::Input(i,s),&d),text(if e.error {"Erreur de démonstration : cette valeur doit être vérifiée."}else {"Texte libre · accents, sélection et presse-papiers"}).size(d.label).font(d.control_font).line_height(iced::widget::text::LineHeight::Relative(d.control_line_height)).color(if e.error {d.error}else {d.muted}),button(format!("error-{i}"),"Afficher / masquer l’erreur",true,Message::Error(i),base)].spacing(d.compact).into(),
            Kind::Switch=>switch(id,"Option de démonstration",e.checked,e.enabled,Message::Toggle(i),&d),
            Kind::Slider=>column![text(format!("Valeur : {:.0} · minimum 0 · maximum 100 · pas 1",e.value)).size(d.label).font(d.control_font).line_height(iced::widget::text::LineHeight::Relative(d.control_line_height)),slider(id,e.value,0.0..=100.0,1.,e.enabled,move |v|Message::Slide(i,v),&d)].spacing(d.compact).into(),
            Kind::Panel=>panel(column![text("Un espace pour l’essentiel").size(d.body).font(d.control_font).line_height(iced::widget::text::LineHeight::Relative(d.control_line_height)),text("Une surface calme. Des contrôles réels, composés sans focus propre au panneau.").size(d.body).font(d.control_font).line_height(iced::widget::text::LineHeight::Relative(d.control_line_height)),button(id,"Action dans le panneau",e.enabled,Message::Activate(i),&d),text(format!("Activations : {}",e.count)).size(d.label).font(d.control_font).line_height(iced::widget::text::LineHeight::Relative(d.control_line_height))].spacing(d.compact),&d),
        };
        let ratio = contrast(d.text, d.surface);
        let stroke = match e.contour {
            1 => base.contour,
            2 => base.accent,
            _ => iced::Color::TRANSPARENT,
        };
        let preview = container(sample)
            .padding(d.space)
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(d.surface.into()),
                border: iced::Border {
                    color: stroke,
                    width: if e.contour == 0 { 0. } else { base.hairline },
                    radius: base.panel_radius.into(),
                },
                ..Default::default()
            });
        let mut card = column![
            text(format!("Exemple {} · Expérimental", i + 1)).size(base.label),
            button(
                format!("enabled-{i}"),
                if e.enabled {
                    "Désactiver le contrôle"
                } else {
                    "Réactiver le contrôle"
                },
                true,
                Message::Enable(i),
                base
            ),
            preview
        ]
        .spacing(base.compact);
        if self.session.compare {
            for (axis, (name, path)) in [
                ("Surface", SURFACES[e.surface]),
                ("Contour", CONTOURS[e.contour]),
                ("Espacement", SPACES[e.spacing]),
                ("Typographie", FONTS[e.typography]),
            ]
            .into_iter()
            .enumerate()
            {
                card = card.push(button(
                    format!("candidate-{i}-{axis}"),
                    format!("{name} : {path} →"),
                    true,
                    Message::Candidate(i, axis),
                    base,
                ));
                let value = base
                    .tokens
                    .resolve(path)
                    .ok()
                    .map(|v| {
                        if let Some(hex) = v["hex"].as_str() {
                            format!("{hex} · alpha {}", v["alpha"])
                        } else if v.get("fontFamily").is_some() {
                            format!(
                                "{} · {} rem · graisse {}",
                                v["fontFamily"], v["fontSize"]["value"], v["fontWeight"]
                            )
                        } else {
                            format!("{} {}", v["value"], v["unit"])
                        }
                    })
                    .unwrap_or_else(|| "Contour absent".into());
                if let Ok(chain) = base.tokens.alias_chain(path) {
                    card = card.push(text(chain.join(" → ")).size(base.label).color(base.muted));
                }
                card = card.push(
                    text(value)
                        .size(base.label)
                        .font(iced::Font::with_name("IBM Plex Mono"))
                        .color(base.muted),
                );
            }
            card=card.push(text("Décisions ouvertes — aucune adoption automatique.\nCouleur / Forme : quels états et contours ? Impact : identification de la cible et du focus.\nEspace / Typographie : quelle densité ? Impact : lisibilité et hiérarchie.\nMouvement : quelle durée et courbe ? Impact : continuité et réactivité.\nSources : direction artistique Milotic et tokens/brand.tokens.json.").size(base.label).color(base.muted));
        }
        card.push(
            text(format!(
                "Texte / surface : {ratio:.2}:1 — {} (seuil 4,5:1)",
                if ratio >= 4.5 {
                    "réussi"
                } else {
                    "écart à examiner"
                }
            ))
            .size(base.label),
        )
        .into()
    }
}
fn serde_curve(d: &Design, path: &str) -> [f32; 4] {
    let v = d.tokens.resolve(path).unwrap();
    std::array::from_fn(|i| v[i].as_f64().unwrap() as f32)
}
