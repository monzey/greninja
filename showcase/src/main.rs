const LOADER_WIDTH: f32 = 520.;
mod materials;
mod preview;

use greninja_ui::{
    card_motion as cards, graphics, graphics::tokens::loader, lock_motion::*, osd, panel_motion,
    tokens::Design,
};
use iced::{
    Element, Fill, Subscription,
    time::{Duration, Instant},
    widget::{Space, button, container, row, scrollable, slider, text},
};
use std::time::Instant as Epoch;

fn main() -> iced::Result {
    let settings = app_settings()?;
    iced::application(Catalog::default, Catalog::update, Catalog::view)
        .settings(settings)
        .title("Greninja • Showcase")
        .theme(|c: &Catalog| c.design.theme())
        .subscription(Catalog::subscription)
        .run()
}

fn app_settings() -> Result<iced::Settings, iced::Error> {
    let mut settings = iced::Settings {
        default_font: iced::Font::with_name("Chakra Petch"),
        ..Default::default()
    };
    if let Some(dir) = std::env::var_os("GRENINJA_SANS_DIR") {
        greninja_ui::tokens::fonts(std::path::Path::new(&dir), &mut settings.fonts)
            .map_err(|e| iced::Error::WindowCreationFailed(Box::new(std::io::Error::other(e))))?;
    }
    Ok(settings)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Story {
    Tokens,
    Type,
    Icons,
    Geometry,
    Surface,
    Plate,
    Rain,
    Source,
    Curve,
    Loader,
    Hint,
    Osd,
    Toast,
    Card,
    Panel,
    Lock,
    Dots,
    Opening,
    Gallery,
}
use Story::*;

struct Section {
    name: &'static str,
    entries: &'static [(Story, &'static str)],
}
const SECTIONS: &[Section] = &[
    Section {
        name: "Fondations",
        entries: &[
            (Tokens, "Tokens"),
            (Type, "Typographie"),
            (Icons, "Icônes et motifs"),
            (Geometry, "Distance signée"),
            (Dots, "Trame"),
            (Gallery, "Icônes de palette"),
        ],
    },
    Section {
        name: "Surfaces",
        entries: &[
            (Surface, "Carte et cadre"),
            (Plate, "Matériaux"),
            (Rain, "Pluie"),
            (Source, "Sources WGSL"),
        ],
    },
    Section {
        name: "Mouvement",
        entries: &[
            (Curve, "Courbes"),
            (Opening, "Fenêtre"),
            (Loader, "Chargement"),
            (Hint, "Bord d’écran"),
            (Osd, "OSD"),
            (Toast, "Notifications"),
            (Card, "Lanceur"),
            (Panel, "Espaces et système"),
            (Lock, "Verrouillage"),
        ],
    },
];

impl Story {
    fn variants(self) -> &'static [&'static str] {
        match self {
            Tokens => &[],
            Gallery => &["Palette", "Saisie"],
            Dots => &["Panneaux"],
            Opening => &["Ouverture"],
            Type => &["Affichage", "Contrôle", "Mono"],
            Icons => &["Palette", "Teinte"],
            Geometry => &["Segment", "Contour"],
            Surface => &["Repos", "Sélection", "Activation", "SkewBox", "Fond"],
            Plate => materials::NAMES,
            Rain => &["Pluie", "Impulsion", "Ville"],
            Source => preview::SOURCES,
            Curve => &["standard", "direct"],
            Loader => &["Cycle", "Texte long", "Changement", "Sortie"],
            Hint => &[
                "Système · Ouverture",
                "Système · Fermeture",
                "Retrait",
                "Espace · Standard",
                "Espace · Nom long",
                "Espace · Tronqué",
                "Espace · Nommé",
                "Espace · Numérique",
                "Espace · Repli",
                "Espace · Fermeture",
            ],
            Osd => &[
                "Volume",
                "Luminosité",
                "Muet",
                "Mise à jour",
                "Retrait",
                "Masqué",
            ],
            Toast => &[
                "Entrée",
                "Survol",
                "Fermeture",
                "Action",
                "Retour",
                "Balayage",
                "Pile",
                "Déplier",
                "Expiration",
                "Critique",
                "Silence",
                "Fin du survol",
            ],
            Card => &[
                "Entrée",
                "Sélection",
                "Filtrage",
                "Frappe",
                "Activation",
                "Défilement",
            ],
            Panel => &[
                "Espaces",
                "Système",
                "Sélection",
                "Fermeture",
                "Survol",
                "Verrou",
                "Redémarrage",
                "Arrêt",
                "Média",
                "Piste",
                "Saisie",
                "Position",
                "Filtre",
                "Défilement",
                "Retour",
                "Courbes",
                "Disques",
                "Mise à jour",
            ],
            Lock => &[
                "Entrée",
                "Sortie",
                "Frappe",
                "Erreur",
                "Vérification",
                "Bandeau",
                "Survol",
                "Curseur",
                "Teinte",
                "Révéler",
                "Envoi",
                "Blocage",
                "Majuscule",
                "Secondaire",
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Message {
    Select(Story),
    Variant(usize),
    Search(String),
    Inspect(String),
    Set(Knob, f32),
    Toggle,
    Renderer,
    Reset,
    Reduced,
    Play,
    Replay,
    Loop,
    Seek(f64),
    Rate(f64),
    Tick(Instant),
    PanelEvent(greninja_ui::card_panel::Message),
    Reveal,
    Ignore,
}
#[derive(Debug, Clone, Copy, PartialEq)]
enum Knob {
    Intensity,
    Index,
    Alpha,
    Line,
    Inset,
    Scale,
}

#[derive(Clone, Copy)]
struct Settings {
    intensity: f32,
    index: f32,
    alpha: f32,
    line: f32,
    inset: f32,
    scale: f32,
    active: bool,
    reveal: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            intensity: 0.65,
            index: 0.,
            alpha: 1.,
            line: 2.,
            inset: 12.,
            scale: 1.,
            active: true,
            reveal: false,
        }
    }
}

#[derive(Default)]
struct Player {
    position: f64,
    last: Option<Instant>,
    looping: bool,
    speed: f64,
}

impl Player {
    fn advance(&mut self, now: Instant, end: f64) {
        let Some(last) = self.last else { return };
        if now <= last {
            return;
        }
        self.position += now.duration_since(last).as_secs_f64() * self.speed;
        self.last = Some(now);
        if self.position >= end {
            if self.looping {
                self.position %= end
            } else {
                self.position = end;
                self.last = None;
            }
        }
    }
}

struct Catalog {
    design: Design,
    story: Story,
    variant: usize,
    settings: Settings,
    player: Player,
    panel: greninja_ui::card_panel::CardPanelState,
    epoch: Epoch,
    loader: greninja_ui::loader::Loader,
    marquee_duration: f64,
    query: String,
    path: String,
    paths: Vec<String>,
    glyphs: Vec<(String, Option<iced::Color>)>,
    example: greninja_ui::card_panel::CardPanelSpec,
}
impl Default for Catalog {
    fn default() -> Self {
        let mut design = Design::brand().expect("Thème intégré");
        design.gpu_aa = true;
        design.reduced = false;
        let paths = design
            .tokens
            .entries()
            .into_iter()
            .map(|(path, _)| path)
            .collect::<Vec<_>>();
        let glyphs = paths
            .iter()
            .map(|p| (p.to_lowercase(), design.tokens.color(p).ok()))
            .collect();
        Self {
            path: paths[0].clone(),
            example: preview::examples(),
            paths,
            glyphs,
            design,
            story: Tokens,
            variant: 0,
            settings: Settings::default(),
            player: Player {
                speed: 1.,
                ..Default::default()
            },
            panel: greninja_ui::card_panel::CardPanelState::new(Default::default()),
            epoch: Epoch::now(),
            loader: Default::default(),
            marquee_duration: 0.,
            query: String::new(),
        }
    }
}
impl Catalog {
    fn duration(&self) -> f64 {
        use greninja_ui::notifications::*;
        let v = self.variant;
        match self.story {
            Tokens | Icons | Geometry | Source | Type | Dots | Gallery => 0.,
            Opening => graphics::motion::opening_duration(&self.design.tokens).unwrap() / 1000.,
            Surface => [
                0.,
                cards::GLINT_DURATION,
                cards::ACTIVATE_SLASH_DURATION,
                0.,
                0.,
            ][v],
            Plate => match v {
                20 => greninja_ui::edge_hint::DEFAULT_TRIGGER_DELAY_MS as f64 / 1000.,
                19 => T_SLASH_IN as f64,
                18 => T_SWEEP as f64,
                _ => 0.,
            },
            Rain => {
                if v == 2 {
                    0.
                } else {
                    8.
                }
            }
            Curve => self.design.tokens.duration_ms(&self.path).unwrap() / 1000.,
            Loader => match v {
                3 => loader::EXIT as f64,
                1 => self.marquee_duration,
                2 => greninja_ui::loader::ENTER as f64,
                _ => loader::CYCLE as f64,
            },
            Hint => {
                if v == 2 {
                    greninja_ui::edge_hint::SLIDE_SECONDS
                } else {
                    greninja_ui::edge_hint::DEFAULT_TRIGGER_DELAY_MS as f64 / 1000.
                }
            }
            Osd => match v {
                4 => osd::LEAVE_DURATION,
                5 => 0.,
                _ => osd::OSD_TIMEOUT_MS as f64 / 1000. + osd::LEAVE_DURATION,
            },
            Toast => [
                TOAST_SLICE_DURATION,
                TOAST_HOVER_DURATION,
                TOAST_LEAVE_DURATION,
                TOAST_CONFIRM_DURATION + TOAST_LEAVE_DURATION,
                TOAST_SWIPE_RETURN_DURATION,
                TOAST_SWIPE_LEAVE_DURATION,
                TOAST_FLIP_DURATION.max(TOAST_SLICE_DURATION),
                0.,
                DEFAULT_TIMEOUT_MS as f64 / 1000. + TOAST_LEAVE_DURATION,
                TOAST_SLICE_DURATION,
                0.,
                TOAST_HOVER_DURATION,
            ][v],
            Card => [
                cards::RISE_DURATION
                    .max(cards::FILTER_IN_SEL_DURATION + 5. * cards::FILTER_STAGGER),
                cards::GLINT_DURATION,
                cards::FILTER_IN_SEL_DURATION + 5. * cards::FILTER_STAGGER,
                cards::TYPING_DURATION
                    .max(cards::FILTER_IN_SEL_DURATION + 5. * cards::FILTER_STAGGER),
                cards::ACTIVATE_DURATION,
                cards::SCROLL_DURATION,
            ][v],
            Panel => match v {
                0 => {
                    panel_motion::BACKDROP_LEAD
                        + 4. * panel_motion::TILE_DELAY
                        + panel_motion::TILE_ENTER
                }
                1 => panel_motion::SYSTEM_SETTLE,
                2 => panel_motion::EDGE,
                3 => panel_motion::CLOSE_DURATION,
                4 => panel_motion::HIGHLIGHT,
                5..=7 => {
                    use greninja_ui::panel_widgets::ActionIcon;
                    [ActionIcon::Lock, ActionIcon::Reboot, ActionIcon::PowerOff][v - 5].duration()
                }
                8 | 9 => panel_motion::TICK,
                10 => panel_motion::TYPING,
                11 => panel_motion::SLOT,
                12 => panel_motion::HIGHLIGHT,
                13 => panel_motion::SCROLL,
                14 => panel_motion::HIDE,
                15 => {
                    panel_motion::CURVE_REVEAL_DELAY
                        + 2. * panel_motion::CURVE_REVEAL_STAGGER
                        + panel_motion::CURVE_REVEAL
                }
                17 => panel_motion::CURVE_UPDATE,
                _ => panel_motion::SYSTEM_SETTLE,
            },
            Lock => [
                T_ENTER_TOTAL,
                T_EXIT_HOLD + T_EXIT_FADE,
                T_GLINT.max(T_CARET),
                T_FIELD_SLASH,
                T_SWEEP.max(2. * T_DOT),
                T_BANNER,
                T_HOVER,
                T_CARET,
                T_TONE,
                T_GLINT,
                T_HOVER,
                T_FIELD_SLASH,
                0.,
                0.,
            ][v] as f64,
        }
    }
    fn sample(&mut self) {
        if self.story == Card {
            let time = if self.design.reduced {
                self.duration()
            } else {
                self.player.position
            };
            self.sample_cards(self.origin(), self.origin() + Duration::from_secs_f64(time));
        }
        if self.story == Loader {
            self.loader = Default::default();
            let label = if self.variant == 1 {
                "Synchronisation des paramètres et téléchargement des nouvelles applications du système"
            } else {
                "Chargement"
            };
            self.loader.show(label, self.epoch);
            if self.variant == 1 {
                self.marquee_duration =
                    self.loader.marquee_period(&self.design, LOADER_WIDTH) as f64;
            }
            if self.variant == 2 {
                self.loader.show(
                    "Synchronisation",
                    self.epoch + Duration::from_secs_f32(loader::CYCLE),
                );
            }
            if self.variant == 3 {
                self.loader.finish(self.origin());
            }
        }
    }
    fn origin(&self) -> Epoch {
        if self.story == Osd && self.variant == 4 {
            self.epoch + Duration::from_millis(osd::OSD_TIMEOUT_MS)
        } else if self.story == Toast {
            self.epoch + Duration::from_secs_f64(greninja_ui::notifications::TOAST_SLICE_DURATION)
        } else if matches!(self.story, Card | Surface)
            && (self.variant > 0 || self.story == Surface)
        {
            self.epoch
                + Duration::from_secs_f64(
                    cards::RISE_DURATION
                        .max(cards::FILTER_IN_SEL_DURATION + 5. * cards::FILTER_STAGGER),
                )
        } else if self.story == Hint && self.variant == 2 {
            self.epoch + Duration::from_secs_f64(greninja_ui::edge_hint::SLIDE_SECONDS)
        } else if self.story == Loader && self.variant >= 2 {
            self.epoch + Duration::from_secs_f32(loader::CYCLE)
        } else {
            self.epoch
        }
    }
    fn update(&mut self, msg: Message) {
        let end = self.duration();
        match msg {
            Message::Select(story) => {
                self.path = self.paths[0].clone();
                self.story = story;
                self.variant = 0;
                if story == Curve {
                    self.path = "motion.duration.reveal".into();
                }
                return self.update(Message::Reset);
            }
            Message::Variant(v) if v < self.story.variants().len().max(1) => {
                self.variant = v;
                return self.update(Message::Reset);
            }
            Message::Reset => {
                self.query.clear();
                self.settings = Settings::default();
                self.design.gpu_aa = true;
                self.player = Player {
                    speed: 1.,
                    ..Default::default()
                };
                if self.story == Loader {
                    self.sample();
                }
                self.player.position = self.duration()
                    * if self.story == Toast && self.variant == 8 {
                        0.96
                    } else if self.story == Card && self.variant == 4 {
                        0.25
                    } else if matches!(self.story, Osd | Toast | Card) {
                        0.6
                    } else {
                        0.35
                    };
            }
            Message::Ignore => return,
            Message::Reveal if self.story == Lock => {
                self.settings.reveal = !self.settings.reveal;
                return;
            }
            Message::PanelEvent(action) if self.story == Card => {
                self.player.last = None;
                self.panel.update(action, self.design.reduced);
                return;
            }
            Message::Toggle => self.settings.active = !self.settings.active,
            Message::Renderer => {
                self.design.gpu_aa = !self.design.gpu_aa;
                return;
            }
            Message::Reduced => {
                self.design.reduced = !self.design.reduced;
                self.player.last = None;
                if self.story == Loader {
                    self.sample();
                }
            }
            Message::Set(key, value) => match key {
                Knob::Intensity => self.settings.intensity = value,
                Knob::Index => self.settings.index = value,
                Knob::Alpha => self.settings.alpha = value,
                Knob::Line => self.settings.line = value,
                Knob::Inset => self.settings.inset = value,
                Knob::Scale => self.settings.scale = value,
            },
            Message::Search(s) => {
                self.query = s;
                return;
            }
            Message::Inspect(ref path)
                if self.paths.contains(path)
                    && (self.story == Tokens
                        || (self.story == Curve && path.starts_with("motion.duration."))) =>
            {
                self.path = path.clone();
                self.player.position = 0.;
                self.player.last = None;
            }
            Message::Play | Message::Replay if end > 0. && !self.design.reduced => {
                let now = Instant::now();
                if msg == Message::Play && self.player.last.is_some() {
                    self.player.advance(now, end);
                    self.player.last = None;
                } else {
                    if msg == Message::Replay || self.player.position >= end {
                        self.player.position = 0.;
                    }
                    self.player.last = Some(now);
                }
            }
            Message::Loop => self.player.looping = !self.player.looping,
            Message::Seek(t) if t.is_finite() && !self.design.reduced => {
                self.player.last = None;
                self.player.position = t.clamp(0., end);
            }
            Message::Rate(rate) if rate.is_finite() && rate > 0. => {
                self.player.advance(Instant::now(), end);
                self.player.speed = rate;
            }
            Message::Tick(now) if !self.design.reduced && self.player.last.is_some() => {
                self.player.advance(now, end)
            }
            _ => {}
        }
        if self.story == Card
            && matches!(
                msg,
                Message::Reset
                    | Message::Tick(_)
                    | Message::Seek(_)
                    | Message::Play
                    | Message::Replay
                    | Message::Reduced
                    | Message::Rate(_)
            )
        {
            self.sample();
        }
    }
    fn subscription(&self) -> Subscription<Message> {
        if self.player.last.is_some() {
            iced::window::frames().map(Message::Tick)
        } else {
            Subscription::none()
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let d = &self.design;
        let mut nav =
            iced::widget::column![text("Greninja").font(d.display_font).size(28)].spacing(4);
        let mut title = "";
        for section in SECTIONS {
            nav = nav.push(container(text(section.name).color(d.muted).size(14)).padding([8, 0]));
            for &(story, label) in section.entries {
                let selected = self.story == story;
                if selected {
                    title = label;
                }
                nav = nav.push(
                    button(label)
                        .width(Fill)
                        .on_press(Message::Select(story))
                        .style(if selected {
                            button::primary
                        } else {
                            button::text
                        }),
                );
            }
        }
        let mut content = iced::widget::column![
            row![
                text(title).font(d.display_font).size(30),
                Space::new().width(Fill),
                button("Réinitialiser")
                    .on_press(Message::Reset)
                    .style(button::secondary)
            ]
            .align_y(iced::Center)
        ]
        .spacing(16);
        let mut variants = row![].spacing(5);
        for (i, &label) in self.story.variants().iter().enumerate() {
            variants = variants.push(
                button(text(label).size(14))
                    .on_press(Message::Variant(i))
                    .style(if i == self.variant {
                        button::primary
                    } else {
                        button::secondary
                    }),
            );
        }
        content = content.push(variants.wrap());
        let end = self.duration();
        if end > 0. {
            let p = &self.player;
            let position = if d.reduced { end } else { p.position };
            let controls = row![
                button(if p.last.is_some() { "Pause" } else { "Lecture" })
                    .on_press_maybe((!d.reduced).then_some(Message::Play)),
                button("Rejouer").on_press_maybe((!d.reduced).then_some(Message::Replay)),
                button(if p.looping { "Boucle ✓" } else { "Boucle" }).on_press(Message::Loop),
                iced::widget::pick_list(
                    [0.1, 0.25, 0.5, 1.0, 1.5, 2.0],
                    Some(p.speed),
                    Message::Rate
                ),
                iced::widget::checkbox(d.reduced)
                    .label("Mouvement réduit")
                    .on_toggle(|_| Message::Reduced)
            ]
            .spacing(10)
            .align_y(iced::Center);
            content = content.push(controls).push(
                row![
                    slider(0.0..=end, position, Message::Seek).step(0.0001),
                    text(format!("{:.1} / {:.1} ms", position * 1000., end * 1000.))
                        .font(d.mono_font)
                ]
                .spacing(16),
            );
        }
        let event = self.trigger();
        if !event.is_empty() {
            content = content.push(text(event).size(14).color(d.muted));
        }
        content = content.push(self.preview());
        if matches!(
            self.story,
            Surface
                | Loader
                | Osd
                | Toast
                | Plate
                | Rain
                | Icons
                | Panel
                | Lock
                | Card
                | Type
                | Gallery
        ) {
            content = content.push(self.inspector());
        }
        row![
            scrollable(container(nav).padding(16))
                .width(220)
                .height(Fill),
            scrollable(container(content).padding(24).width(Fill))
                .width(Fill)
                .height(Fill)
        ]
        .height(Fill)
        .into()
    }
    fn trigger(&self) -> &'static str {
        match self.story {
            Card => match self.variant {
                0 => "Ouverture du panneau",
                1 => "Changement de sélection",
                2 => "Modification des résultats",
                3 => "Insertion dans la recherche",
                4 => "Validation de la carte",
                _ => "Changement de position",
            },
            Toast => match self.variant {
                0 | 9 => "Réception d’une notification",
                1 | 11 => "Entrée ou sortie du pointeur",
                2 => "Fermeture de la carte",
                3 => "Activation de l’action principale",
                4 | 5 => "Relâchement du geste de balayage",
                6 => "Ajout en tête de pile",
                7 => "Développement du corps",
                8 => "Expiration du délai par défaut",
                _ => "Notification reçue pendant le mode silencieux",
            },
            Lock => match self.variant {
                0 => "Présentation de la surface",
                1 => "Déverrouillage réussi",
                2 | 7 | 9 => "Frappe d’un caractère",
                3 | 5 | 8 | 11 => "Réponse d’authentification simulée",
                4 => "Vérification en cours",
                6 | 10 => "Survol du bouton",
                _ => "État simulé du verrouillage",
            },
            Loader => match self.variant {
                0 => "Début de tâche et cycle",
                1 => "Débordement du libellé · aller-retour mesuré",
                2 => "Changement de libellé pendant le cycle",
                _ => "Fin de tâche",
            },
            Hint => "Contact du bord et délai de déclenchement",
            Osd => "Événement simulé sur une sortie locale",
            Panel => "Ouverture, sélection ou interaction sur la primitive du panneau",
            Surface => "Sélection et activation de la carte native",
            Rain => "Temps du shader en secondes · fenêtre d’observation de 8 s",
            Plate => "Inspection des paramètres bruts du matériau",
            Opening => "Création d’une surface de fenêtre",
            Curve => "Choisir la durée et la courbe",
            _ => "",
        }
    }

    fn inspector(&self) -> Element<'_, Message> {
        use Knob::*;
        let s = self.settings;
        let mut list = iced::widget::column![].spacing(9);
        let mut props = vec![];
        match self.story {
            Plate => props.extend([
                (Inset, "Retrait", s.inset, 30.),
                (Line, "Trait", s.line, 8.),
                (Alpha, "Opacité", s.alpha, 1.),
                (Index, "Variante", s.index, 4.),
                (Scale, "Échelle", s.scale, 2.),
            ]),
            Surface => props.extend([
                (Alpha, "Opacité", s.alpha, 1.),
                (Index, "Position", s.index, 4.),
            ]),
            Icons | Type => props.push((Scale, "Échelle", s.scale, 2.)),
            _ => {}
        }
        if matches!(self.story, Plate | Osd) || (self.story == Rain && self.variant == 1) {
            props.push((Intensity, "Niveau", s.intensity, 1.));
        }
        for (key, name, value, max) in props {
            let min = if key == Scale { 0.5 } else { 0. };
            list =
                list.push(
                    row![
                        text(name).width(120),
                        slider(min..=max, value, move |v| Message::Set(key, v))
                            .step(if key == Index { 1. } else { 0.01_f32 }),
                        text(format!("{value:.2}")).width(65)
                    ]
                    .spacing(12),
                );
        }
        if matches!(self.story, Plate | Panel | Icons | Surface) {
            list = list.push(
                iced::widget::checkbox(s.active)
                    .label("Actif")
                    .on_toggle(|_| Message::Toggle),
            );
        }
        if matches!(
            self.story,
            Surface | Loader | Osd | Toast | Card | Lock | Gallery
        ) {
            list = list.push(
                button(if self.design.gpu_aa {
                    "GPU · passer au repli logiciel"
                } else {
                    "Repli logiciel · passer au GPU"
                })
                .on_press(Message::Renderer),
            );
        }
        list.into()
    }
}

#[cfg(test)]
mod tests;
