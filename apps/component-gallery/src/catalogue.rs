#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Button,
    TextInput,
    Switch,
    Slider,
    Panel,
}
impl Kind {
    pub const ALL: [Self; 5] = [
        Self::Button,
        Self::TextInput,
        Self::Switch,
        Self::Slider,
        Self::Panel,
    ];
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Button => "Button",
            Self::TextInput => "Text Input",
            Self::Switch => "Switch",
            Self::Slider => "Slider",
            Self::Panel => "Panel",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Button => "Déclencher une action, avec un retour immédiatement observable.",
            Self::TextInput => "Saisir et modifier une valeur. Le libellé reste visible.",
            Self::Switch => "Activer ou désactiver une option, sans ambiguïté.",
            Self::Slider => "Ajuster une valeur bornée, à la souris ou au clavier.",
            Self::Panel => "Regrouper du contenu et des contrôles, avec une profondeur mesurée.",
        }
    }
    pub fn states(self) -> &'static str {
        match self {
            Self::TextInput => {
                "Vide · Rempli · Erreur · Hover · Focus · Disabled\nPressed : placement du curseur et sélection natifs."
            }
            Self::Panel => {
                "Conteneur composé · Surface standard / élevée\nHover, pressed, focus, disabled propres : non applicables."
            }
            _ => "Normal · Hover · Pressed · Focus · Disabled",
        }
    }
}
pub const SURFACES: [&str; 2] = ["color.surface.default", "color.surface.raised"];
pub const SPACES: [&str; 3] = ["space.compact", "space.standard", "space.ouvert"];
pub const FONTS: [&str; 2] = ["font.body", "font.label"];
pub const CONTOURS: [&str; 3] = [
    "Aucun contour",
    "color.contour.default",
    "color.contour.strong",
];
pub const DURATIONS: [&str; 3] = [
    "motion.duration.feedback",
    "motion.duration.transition",
    "motion.duration.travel",
];
pub const EASINGS: [&str; 2] = ["motion.easing.standard", "motion.easing.direct"];
