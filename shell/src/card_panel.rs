//! Panneau générique de palette/picker vertical incliné à -7° (« Ligne de nuit »).
//! Réutilisable indifféremment par le lanceur d'applications, la CLI `picker` et tout
//! panneau externe configuré via `panels.json`. Aucune logique métier spécifique ici.
use crate::{
    ligne,
    motion::{Transition, cubic},
    tokens::Design,
};
use iced::{
    Alignment, Background, Border, Color, Element,
    Length::Fill,
    Padding, Point, Rectangle, Size, Vector,
    widget::{
        Canvas, Space, canvas, column, container, mouse_area, pin, responsive, rich_text, row,
        span, stack, text,
    },
};
use serde_json::{Value, json};
use std::time::Instant;

const CURVE: [f32; 4] = [0.15, 0.82, 0.22, 1.0];
const LEAN: f32 = 0.122_784_56; // tan(7 deg)
const TAN31: f32 = 0.600_860_6; // tan(31 deg)
const CARD_BLEED: f32 = 12.0;

pub const CARD_HEIGHT: f32 = 78.0;
pub const CARD_GAP: f32 = 12.0;
pub const CARD_STRIDE: f32 = CARD_HEIGHT + CARD_GAP;
pub const LIST_BOTTOM_PAD: f32 = 120.0;
pub const ACTIVATE_MS: u64 = 460;
const GLINT_DURATION: f64 = 0.340;
const CARD_SNAP_DURATION: f64 = 0.190;
const CARD_SLICE_DURATION: f64 = 0.280;
const TEXT_SLIDE_DURATION: f64 = 0.180;
const TILE_PUNCH_DURATION: f64 = 0.180;
const CTA_SLIDE_DURATION: f64 = 0.190;
const TYPING_DURATION: f64 = 0.220;
const ICON_TICK_DURATION: f64 = 0.160;
const COUNT_TICK_DURATION: f64 = 0.180;
const CHAR_SLASH_DURATION: f64 = 0.180;
const HL_POP_DURATION: f64 = 0.160;
const FILTER_IN_DURATION: f64 = 0.180;
const FILTER_IN_SEL_DURATION: f64 = 0.190;
const FILTER_STAGGER: f64 = 0.022;
const ACTIVATE_DURATION: f64 = 0.460;
const CONFIRM_DURATION: f64 = 0.240;
const ACTIVATE_SLASH_DURATION: f64 = 0.260;
const RISE_DURATION: f64 = 0.240;
const SCROLL_DURATION: f64 = 0.200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PanelIcon {
    #[default]
    Box,
    Globe,
    CodeXml,
    FlaskConical,
    MessagesSquare,
    SquareTerminal,
    Terminal,
    Folder,
    SlidersHorizontal,
    Music,
    Image,
    BookOpen,
    Cpu,
    GitBranch,
    Layers,
    FolderGit2,
    Command,
    Search,
    SearchX,
    RotateCcw,
    Close,
    CornerDownLeft,
    ArrowUp,
    ArrowDown,
    AppWindow,
}

impl PanelIcon {
    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "globe" | "web" | "browser" | "firefox" => Self::Globe,
            "code-xml" | "code" | "editor" | "dev" | "ide" => Self::CodeXml,
            "flask-conical" | "flask" | "test" | "chromium" => Self::FlaskConical,
            "messages-square" | "messages" | "chat" | "mail" => Self::MessagesSquare,
            "square-terminal" | "cli" => Self::SquareTerminal,
            "terminal" | "console" | "kitty" | "foot" | "alacritty" => Self::Terminal,
            "folder" | "files" | "file-manager" => Self::Folder,
            "sliders-horizontal" | "settings" | "preferences" | "system" => Self::SlidersHorizontal,
            "music" | "audio" | "media" => Self::Music,
            "image" | "photo" | "graphics" | "loupe" => Self::Image,
            "book-open" | "notes" | "docs" | "office" => Self::BookOpen,
            "cpu" | "monitor" | "btop" | "htop" => Self::Cpu,
            "git-branch" | "branch" | "worktree" => Self::GitBranch,
            "layers" | "workspace" | "workspaces" => Self::Layers,
            "folder-git-2" | "repo" | "git" => Self::FolderGit2,
            "command" => Self::Command,
            "search" => Self::Search,
            "search-x" => Self::SearchX,
            "rotate-ccw" => Self::RotateCcw,
            "x" | "close" => Self::Close,
            "corner-down-left" => Self::CornerDownLeft,
            "arrow-up" => Self::ArrowUp,
            "arrow-down" => Self::ArrowDown,
            "window" | "app-window" => Self::AppWindow,
            _ => Self::Box,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Box => "box",
            Self::Globe => "globe",
            Self::CodeXml => "code-xml",
            Self::FlaskConical => "flask-conical",
            Self::MessagesSquare => "messages-square",
            Self::SquareTerminal => "square-terminal",
            Self::Terminal => "terminal",
            Self::Folder => "folder",
            Self::SlidersHorizontal => "sliders-horizontal",
            Self::Music => "music",
            Self::Image => "image",
            Self::BookOpen => "book-open",
            Self::Cpu => "cpu",
            Self::GitBranch => "git-branch",
            Self::Layers => "layers",
            Self::FolderGit2 => "folder-git-2",
            Self::Command => "command",
            Self::Search => "search",
            Self::SearchX => "search-x",
            Self::RotateCcw => "rotate-ccw",
            Self::Close => "x",
            Self::CornerDownLeft => "corner-down-left",
            Self::ArrowUp => "arrow-up",
            Self::ArrowDown => "arrow-down",
            Self::AppWindow => "app-window",
        }
    }
}

/// Onglet/filtre optionnel pour la palette générique (`Tab` pour basculer).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabSpec {
    pub id: String,
    pub label: String,
}

/// Élément structuré affiché dans le panneau générique.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardItem {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub badge: String,
    pub group: String,
    pub icon: PanelIcon,
    pub meta: String,
    pub is_active: bool,
    pub live: bool,
}

/// Spécification déclarative d'un panneau générique (alimenté par le lanceur,
/// la CLI `picker` ou un outil externe configuré dans `panels.json`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardPanelSpec {
    pub id: String,
    pub host_label: String,
    pub eyebrow: String,
    pub title_main: String,
    pub title_accent: String,
    pub placeholder: String,
    pub unit_singular: String,
    pub unit_plural: String,
    pub cta_label: String,
    pub cta_busy: String,
    pub empty_title: String,
    pub empty_message: Option<String>,
    pub allow_custom_input: bool,
    pub tabs: Vec<TabSpec>,
    pub items: Vec<CardItem>,
}

impl Default for CardPanelSpec {
    fn default() -> Self {
        Self {
            id: "picker".into(),
            host_label: "GRENINJA".into(),
            eyebrow: "SÉLECTEUR GÉNÉRIQUE".into(),
            title_main: "Sélection".into(),
            title_accent: String::new(),
            placeholder: "Rechercher un élément…".into(),
            unit_singular: "élément".into(),
            unit_plural: "éléments".into(),
            cta_label: "Ouvrir".into(),
            cta_busy: "Ouverture…".into(),
            empty_title: "Aucun résultat".into(),
            empty_message: None,
            allow_custom_input: false,
            tabs: Vec::new(),
            items: Vec::new(),
        }
    }
}

impl CardPanelSpec {
    /// Parse une spécification JSON de panneau/picker.
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        let value: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        Self::from_value(&value)
    }

    pub fn from_value(value: &Value) -> Result<Self, String> {
        let obj = value
            .as_object()
            .ok_or_else(|| "Objet JSON attendu pour le picker".to_string())?;
        let mut spec = Self::default();
        if let Some(id) = obj
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            spec.id = id.to_owned();
        }
        if let Some(host) = obj
            .get("host_label")
            .or_else(|| obj.get("host"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            spec.host_label = host.to_owned();
        }
        if let Some(eyebrow) = obj
            .get("eyebrow")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            spec.eyebrow = eyebrow.to_owned();
        }
        if let Some(title) = obj
            .get("title")
            .or_else(|| obj.get("title_main"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            spec.title_main = title.to_owned();
        }
        if let Some(accent) = obj
            .get("title_accent")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            spec.title_accent = accent.to_owned();
        }
        if let Some(placeholder) = obj
            .get("placeholder")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            spec.placeholder = placeholder.to_owned();
        }
        if let Some(singular) = obj
            .get("unit_singular")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            spec.unit_singular = singular.to_owned();
        }
        if let Some(plural) = obj
            .get("unit_plural")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            spec.unit_plural = plural.to_owned();
        }
        if let Some(cta) = obj
            .get("cta_label")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            spec.cta_label = cta.to_owned();
        }
        if let Some(busy) = obj
            .get("cta_busy")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            spec.cta_busy = busy.to_owned();
        }
        if let Some(empty_title) = obj
            .get("empty_title")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            spec.empty_title = empty_title.to_owned();
        }
        if let Some(empty_message) = obj
            .get("empty_message")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            spec.empty_message = Some(empty_message.to_owned());
        }
        if let Some(allow) = obj.get("allow_custom_input").and_then(Value::as_bool) {
            spec.allow_custom_input = allow;
        }
        if let Some(tabs) = obj.get("tabs").and_then(Value::as_array) {
            for tab in tabs {
                let id = tab
                    .get("id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| "Onglet sans identifiant".to_string())?;
                let label = tab
                    .get("label")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(id);
                spec.tabs.push(TabSpec {
                    id: id.to_owned(),
                    label: label.to_owned(),
                });
            }
        }
        let items = obj
            .get("items")
            .and_then(Value::as_array)
            .ok_or_else(|| "Tableau `items` attendu pour le picker".to_string())?;
        for item in items {
            let id = item
                .get("id")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Item sans `id`".to_string())?;
            let title = item
                .get("title")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| format!("Item `{id}` sans `title`"))?;
            let subtitle = item
                .get("subtitle")
                .or_else(|| item.get("desc"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let meta = item
                .get("meta")
                .or_else(|| item.get("cmd"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let badge = item
                .get("badge")
                .or_else(|| item.get("tag"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let group = item
                .get("group")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let icon = item
                .get("icon")
                .and_then(Value::as_str)
                .map(PanelIcon::from_name)
                .unwrap_or(PanelIcon::Box);
            let is_active = item
                .get("is_active")
                .or_else(|| item.get("isActif"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let live = item.get("live").and_then(Value::as_bool).unwrap_or(false);
            spec.items.push(CardItem {
                id: id.to_owned(),
                title: title.to_owned(),
                subtitle,
                badge,
                group,
                icon,
                meta,
                is_active,
                live,
            });
        }
        Ok(spec)
    }

    pub fn to_value(&self) -> Value {
        json!({
            "id": self.id,
            "host_label": self.host_label,
            "eyebrow": self.eyebrow,
            "title": self.title_main,
            "title_accent": self.title_accent,
            "placeholder": self.placeholder,
            "unit_singular": self.unit_singular,
            "unit_plural": self.unit_plural,
            "cta_label": self.cta_label,
            "cta_busy": self.cta_busy,
            "empty_title": self.empty_title,
            "empty_message": self.empty_message,
            "tabs": self.tabs.iter().map(|t| json!({"id": t.id, "label": t.label})).collect::<Vec<_>>(),
            "items": self.items.iter().map(|i| json!({
                "id": i.id,
                "title": i.title,
                "subtitle": i.subtitle,
                "badge": i.badge,
                "group": i.group,
                "icon": i.icon.as_str(),
                "meta": i.meta,
                "is_active": i.is_active,
                "live": i.live,
            })).collect::<Vec<_>>(),
        })
    }
}

/// Résultat contractuel renvoyé par `greninja picker`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickerResult {
    Selected(String),
    Cancelled,
}

impl PickerResult {
    pub fn to_json(&self) -> Value {
        match self {
            Self::Selected(id) => json!({ "selected": id }),
            Self::Cancelled => json!({ "cancelled": true }),
        }
    }

    pub fn from_json(value: &Value) -> Result<Self, String> {
        if let Some(id) = value.get("selected").and_then(Value::as_str) {
            return Ok(Self::Selected(id.to_owned()));
        }
        if value.get("cancelled").and_then(Value::as_bool) == Some(true) {
            return Ok(Self::Cancelled);
        }
        Err("Réponse picker invalide".into())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    QueryChanged(String),
    ClearQuery,
    SelectIndex(usize),
    HoverIndex(usize),
    ActivateIndex(usize),
    ActivateSelected,
    CycleTab(bool),
    SelectTab(usize),
    ScrollDelta(f32),
    Back,
    HoverBack(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    None,
    Activated(CardItem),
    Dismissed,
}

/// État d'animation du panneau générique (reproduit toutes les animations du prototype).
#[derive(Debug, Clone)]
pub struct CardMotion {
    opened_at: Option<Instant>,
    last_frame: Option<Instant>,
    elapsed: f64,
    glint_at: Option<f64>,
    filter_at: Option<f64>,
    typing_at: Option<f64>,
    char_times: Vec<f64>,
    activating_at: Option<f64>,
    activating_id: Option<String>,
    scroll_anim: Transition,
    rain_time: f32,
    pulse: f32,
}

impl Default for CardMotion {
    fn default() -> Self {
        Self {
            opened_at: None,
            last_frame: None,
            elapsed: 0.0,
            glint_at: None,
            filter_at: None,
            typing_at: None,
            char_times: Vec::new(),
            activating_at: None,
            activating_id: None,
            scroll_anim: Transition::new(0.0),
            rain_time: 0.0,
            pulse: 0.0,
        }
    }
}

impl CardMotion {
    pub fn open(&mut self, now: Instant, reduced: bool) {
        self.opened_at = Some(now);
        self.last_frame = Some(now);
        self.elapsed = 0.0;
        self.glint_at = None;
        self.filter_at = if reduced { None } else { Some(0.0) };
        self.typing_at = None;
        self.char_times.clear();
        self.activating_at = None;
        self.activating_id = None;
        self.scroll_anim = Transition::new(0.0);
        self.pulse = if reduced { 0.0 } else { 0.85 };
    }

    pub fn restart_opening(&mut self, now: Instant, reduced: bool) {
        if !reduced && self.opened_at.is_some() {
            self.opened_at = Some(now);
            self.last_frame = Some(now);
            self.elapsed = 0.0;
            self.filter_at = Some(0.0);
        }
    }

    pub fn trigger_glint(&mut self, reduced: bool) {
        if !reduced {
            self.glint_at = Some(self.elapsed);
        }
    }

    pub fn trigger_filter(&mut self, reduced: bool) {
        if !reduced {
            self.filter_at = Some(self.elapsed);
        }
    }

    pub fn trigger_typing(&mut self, query_char_len: usize, reduced: bool) {
        if reduced {
            self.char_times.resize(query_char_len, -10.0);
            return;
        }
        let prev_len = self.char_times.len();
        if query_char_len > prev_len {
            self.char_times.resize(query_char_len, self.elapsed);
        } else {
            self.char_times.truncate(query_char_len);
        }
        self.typing_at = Some(self.elapsed);
        self.filter_at = Some(self.elapsed);
        self.pulse = self.pulse.max(0.18);
    }

    pub fn trigger_activate(&mut self, id: String, reduced: bool) {
        self.activating_id = Some(id);
        if reduced {
            self.activating_at = None;
        } else {
            self.activating_at = Some(self.elapsed);
            self.glint_at = None;
            self.pulse = 1.0;
        }
    }

    pub fn retarget_scroll(&mut self, target: f32, reduced: bool) {
        self.scroll_anim
            .retarget(target, self.elapsed, SCROLL_DURATION, CURVE, reduced);
    }

    pub fn snap_scroll(&mut self, value: f32) {
        self.scroll_anim = Transition::new(value);
    }

    pub fn scroll_value(&self, reduced: bool) -> f32 {
        if reduced {
            self.scroll_anim.target()
        } else {
            self.scroll_anim.value(self.elapsed)
        }
    }

    pub fn tick(&mut self, now: Instant, reduced: bool) {
        let dt = self
            .last_frame
            .map(|prev| now.saturating_duration_since(prev).as_secs_f64())
            .unwrap_or(0.0);
        self.last_frame = Some(now);
        if let Some(opened) = self.opened_at {
            self.elapsed = self
                .elapsed
                .max(now.saturating_duration_since(opened).as_secs_f64());
        }
        if reduced {
            self.pulse = 0.0;
            self.glint_at = None;
            self.filter_at = None;
            self.typing_at = None;
            self.activating_at = None;
            return;
        }
        self.rain_time += dt as f32;
        self.pulse *= (-dt.max(0.0) * 6.0).exp() as f32;
        if self.pulse < 0.002 {
            self.pulse = 0.0;
        }
        if self
            .glint_at
            .is_some_and(|at| self.elapsed - at >= GLINT_DURATION)
        {
            self.glint_at = None;
        }
        let max_filter = FILTER_IN_SEL_DURATION + 5.0 * FILTER_STAGGER;
        if self
            .filter_at
            .is_some_and(|at| self.elapsed - at >= max_filter)
        {
            self.filter_at = None;
        }
        if self
            .typing_at
            .is_some_and(|at| self.elapsed - at >= TYPING_DURATION)
        {
            self.typing_at = None;
        }
        if self
            .activating_at
            .is_some_and(|at| self.elapsed - at >= ACTIVATE_DURATION)
        {
            self.activating_at = None;
            self.activating_id = None;
        }
    }

    pub fn needs_frames(&self, reduced: bool, open: bool) -> bool {
        open && !reduced
    }

    pub fn rise_progress(&self, reduced: bool) -> f32 {
        if reduced {
            return 1.0;
        }
        let t = (self.elapsed / RISE_DURATION).clamp(0.0, 1.0) as f32;
        cubic(CURVE, t)
    }

    fn sub_progress(
        &self,
        origin: Option<f64>,
        delay: f64,
        duration: f64,
        reduced: bool,
    ) -> Option<f32> {
        if reduced {
            return None;
        }
        let at = origin?;
        let dt = self.elapsed - at - delay;
        if dt < 0.0 {
            return Some(0.0);
        }
        if dt >= duration {
            return None;
        }
        Some(cubic(CURVE, (dt / duration).clamp(0.0, 1.0) as f32))
    }

    pub fn card_snap_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.glint_at, 0.0, CARD_SNAP_DURATION, reduced)
    }

    pub fn card_slice_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.glint_at, 0.0, CARD_SLICE_DURATION, reduced)
    }

    pub fn draw_edge_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.glint_at, 0.0, GLINT_DURATION, reduced)
    }

    pub fn text_slide_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.glint_at, 0.0, TEXT_SLIDE_DURATION, reduced)
    }

    pub fn tile_punch_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.glint_at, 0.0, TILE_PUNCH_DURATION, reduced)
    }

    pub fn cta_slide_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.glint_at, 0.0, CTA_SLIDE_DURATION, reduced)
    }

    pub fn typing_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.typing_at, 0.0, TYPING_DURATION, reduced)
    }

    pub fn icon_tick_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.typing_at, 0.0, ICON_TICK_DURATION, reduced)
    }

    pub fn count_tick_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.typing_at, 0.0, COUNT_TICK_DURATION, reduced)
    }

    pub fn hl_pop_progress(&self, reduced: bool) -> Option<f32> {
        self.sub_progress(self.typing_at, 0.0, HL_POP_DURATION, reduced)
    }

    pub fn char_slash_progress(&self, char_idx: usize, reduced: bool) -> Option<f32> {
        if reduced {
            return None;
        }
        let at = *self.char_times.get(char_idx)?;
        if at < 0.0 {
            return None;
        }
        let dt = self.elapsed - at;
        if !(0.0..CHAR_SLASH_DURATION).contains(&dt) {
            return None;
        }
        Some(cubic(CURVE, (dt / CHAR_SLASH_DURATION) as f32))
    }

    pub fn has_animating_chars(&self, reduced: bool) -> bool {
        if reduced {
            return false;
        }
        self.char_times
            .iter()
            .any(|&at| at >= 0.0 && (self.elapsed - at) < CHAR_SLASH_DURATION)
    }

    /// Retourne `(x_offset_px, alpha)` pour `cardFilterIn` (stagger 22 ms plafonné à 6 cartes).
    pub fn filter_in_pose(&self, idx: usize, selected: bool, reduced: bool) -> (f32, f32) {
        if reduced {
            return (0.0, 1.0);
        }
        let Some(at) = self.filter_at else {
            return (0.0, 1.0);
        };
        let delay = (idx.min(5) as f64) * FILTER_STAGGER;
        let dur = if selected {
            FILTER_IN_SEL_DURATION
        } else {
            FILTER_IN_DURATION
        };
        let dt = self.elapsed - at - delay;
        if dt <= 0.0 {
            return (if selected { -16.0 } else { -14.0 }, 0.0);
        }
        if dt >= dur {
            return (0.0, 1.0);
        }
        let p = cubic(CURVE, (dt / dur) as f32);
        let from_x = if selected { -16.0 } else { -14.0 };
        (from_x * (1.0 - p), p)
    }

    pub fn is_activating(&self, id: &str) -> bool {
        self.activating_id.as_deref() == Some(id)
    }

    pub fn confirm_x_offset(&self, id: &str, reduced: bool) -> f32 {
        if reduced || !self.is_activating(id) {
            return 0.0;
        }
        let Some(at) = self.activating_at else {
            return 0.0;
        };
        let dt = self.elapsed - at;
        if !(0.0..CONFIRM_DURATION).contains(&dt) {
            return 0.0;
        }
        let t = (dt / CONFIRM_DURATION) as f32;
        if t < 0.4 {
            8.0 * cubic(CURVE, t / 0.4)
        } else {
            8.0 * (1.0 - cubic(CURVE, (t - 0.4) / 0.6))
        }
    }

    pub fn activate_slash_progress(&self, id: &str, reduced: bool) -> Option<f32> {
        if !self.is_activating(id) {
            return None;
        }
        self.sub_progress(self.activating_at, 0.0, ACTIVATE_SLASH_DURATION, reduced)
    }

    pub fn set_settled_for_snapshot(&mut self) {
        self.elapsed = 10.0;
        self.glint_at = None;
        self.filter_at = None;
        self.typing_at = None;
        self.char_times.clear();
        self.pulse = 0.0;
    }

    pub fn set_activating_for_snapshot(&mut self, id: impl Into<String>) {
        self.elapsed = 10.0;
        self.activating_id = Some(id.into());
        self.activating_at = Some(9.9);
    }
}

/// État interactif du panneau générique.
#[derive(Debug, Clone)]
pub struct CardPanelState {
    pub spec: CardPanelSpec,
    pub query: String,
    pub active_tab: usize,
    pub selected: usize,
    pub scroll_offset: f32,
    pub viewport_height: f32,
    pub toast: Option<String>,
    pub back_hovered: bool,
    pub motion: CardMotion,
}

impl CardPanelState {
    pub fn new(spec: CardPanelSpec) -> Self {
        Self {
            spec,
            query: String::new(),
            active_tab: 0,
            selected: 0,
            scroll_offset: 0.0,
            viewport_height: 760.0,
            toast: None,
            back_hovered: false,
            motion: CardMotion::default(),
        }
    }

    pub fn open(&mut self, spec: CardPanelSpec, now: Instant, reduced: bool) {
        self.spec = spec;
        self.query.clear();
        self.active_tab = 0;
        self.selected = 0;
        self.scroll_offset = 0.0;
        self.toast = None;
        self.back_hovered = false;
        self.motion.open(now, reduced);
    }

    pub fn active_tab_id(&self) -> Option<&str> {
        self.spec.tabs.get(self.active_tab).map(|t| t.id.as_str())
    }

    pub fn visible_items(&self) -> Vec<&CardItem> {
        let tab_filter = self.active_tab_id().filter(|id| *id != "all");
        let needle = self.query.trim().to_lowercase();
        self.spec
            .items
            .iter()
            .filter(|item| {
                if let Some(group) = tab_filter
                    && !item.group.eq_ignore_ascii_case(group)
                {
                    return false;
                }
                if needle.is_empty() {
                    return true;
                }
                item.title.to_lowercase().contains(&needle)
                    || item.subtitle.to_lowercase().contains(&needle)
                    || item.meta.to_lowercase().contains(&needle)
                    || item.badge.to_lowercase().contains(&needle)
                    || item.group.to_lowercase().contains(&needle)
            })
            .collect()
    }

    pub fn selected_item(&self) -> Option<&CardItem> {
        let items = self.visible_items();
        items.get(self.selected).copied()
    }

    /// Scroll vertical anticipé (offset 2,65 items avant le bas, 2,1 items avant le haut).
    pub fn ensure_look_ahead_scroll(&mut self, viewport_height: f32) {
        self.ensure_look_ahead_scroll_animated(viewport_height, true);
    }

    pub fn ensure_look_ahead_scroll_animated(&mut self, viewport_height: f32, reduced: bool) {
        self.viewport_height = viewport_height.max(CARD_STRIDE);
        let count = self.visible_items().len();
        if count == 0 {
            self.scroll_offset = 0.0;
            self.motion.snap_scroll(0.0);
            return;
        }
        let el_top = self.selected as f32 * CARD_STRIDE;
        let el_bottom = el_top + CARD_HEIGHT;
        let buffer_bottom = (CARD_STRIDE * 2.65).round();
        let buffer_top = (CARD_STRIDE * 2.1).round();

        let mut target = self.scroll_offset;
        if el_bottom + buffer_bottom > target + self.viewport_height {
            target = (el_bottom + buffer_bottom) - self.viewport_height;
        } else if el_top - buffer_top < target {
            target = el_top - buffer_top;
        }

        let content_height = (count as f32 * CARD_STRIDE - CARD_GAP).max(0.0) + LIST_BOTTOM_PAD;
        let max_scroll = (content_height - self.viewport_height).max(0.0);
        let clamped = target.clamp(0.0, max_scroll);
        self.scroll_offset = clamped;
        if reduced {
            self.motion.snap_scroll(clamped);
        } else {
            self.motion.retarget_scroll(clamped, false);
        }
    }

    pub fn move_selection(&mut self, delta: isize, reduced: bool) {
        let count = self.visible_items().len();
        if count == 0 {
            self.selected = 0;
            self.scroll_offset = 0.0;
            self.motion.snap_scroll(0.0);
            return;
        }
        let next = (self.selected as isize + delta).rem_euclid(count as isize) as usize;
        if next != self.selected {
            self.selected = next;
            self.motion.trigger_glint(reduced);
        }
        self.ensure_look_ahead_scroll_animated(self.viewport_height, reduced);
    }

    pub fn set_query(&mut self, query: String, reduced: bool) {
        let len = query.chars().count();
        self.query = query;
        self.selected = 0;
        self.scroll_offset = 0.0;
        self.motion.snap_scroll(0.0);
        self.motion.trigger_typing(len, reduced);
    }

    pub fn push_char(&mut self, ch: char, reduced: bool) {
        self.query.push(ch);
        let len = self.query.chars().count();
        self.selected = 0;
        self.scroll_offset = 0.0;
        self.motion.snap_scroll(0.0);
        self.motion.trigger_typing(len, reduced);
    }

    pub fn backspace(&mut self, reduced: bool) {
        if self.query.pop().is_some() {
            let len = self.query.chars().count();
            self.selected = 0;
            self.scroll_offset = 0.0;
            self.motion.snap_scroll(0.0);
            self.motion.trigger_typing(len, reduced);
        }
    }

    pub fn cycle_tab(&mut self, forward: bool, reduced: bool) {
        let len = self.spec.tabs.len();
        if len <= 1 {
            return;
        }
        self.active_tab = if forward {
            (self.active_tab + 1) % len
        } else {
            (self.active_tab + len - 1) % len
        };
        self.selected = 0;
        self.scroll_offset = 0.0;
        self.motion.snap_scroll(0.0);
        self.motion.trigger_filter(reduced);
        self.motion.trigger_glint(reduced);
    }

    pub fn update(&mut self, message: Message, reduced: bool) -> Outcome {
        match message {
            Message::QueryChanged(q) => {
                self.set_query(q, reduced);
                Outcome::None
            }
            Message::ClearQuery => {
                self.set_query(String::new(), reduced);
                Outcome::None
            }
            Message::SelectIndex(idx) | Message::HoverIndex(idx) => {
                let count = self.visible_items().len();
                if idx < count && self.selected != idx {
                    self.selected = idx;
                    self.motion.trigger_glint(reduced);
                    self.ensure_look_ahead_scroll_animated(self.viewport_height, reduced);
                }
                Outcome::None
            }
            Message::ActivateIndex(idx) => {
                let items = self.visible_items();
                if let Some(item) = items.get(idx).cloned().cloned() {
                    self.selected = idx;
                    self.motion.trigger_activate(item.id.clone(), reduced);
                    self.toast = Some(format!(
                        "{} : {}{}",
                        self.spec.cta_label,
                        item.title,
                        if item.meta.is_empty() {
                            String::new()
                        } else {
                            format!(" · {}", item.meta)
                        }
                    ));
                    Outcome::Activated(item)
                } else {
                    Outcome::None
                }
            }
            Message::ActivateSelected => {
                let items = self.visible_items();
                if items.is_empty() {
                    let trimmed = self.query.trim().to_owned();
                    if self.spec.allow_custom_input && !trimmed.is_empty() {
                        let item = CardItem {
                            id: trimmed.clone(),
                            title: trimmed,
                            subtitle: String::new(),
                            badge: String::new(),
                            group: String::new(),
                            icon: PanelIcon::Command,
                            meta: String::new(),
                            is_active: false,
                            live: false,
                        };
                        self.motion.trigger_activate(item.id.clone(), reduced);
                        return Outcome::Activated(item);
                    }
                    if !trimmed.is_empty() {
                        self.set_query(String::new(), reduced);
                    }
                    return Outcome::None;
                }
                let idx = self.selected.min(items.len() - 1);
                let item = items[idx].clone();
                self.motion.trigger_activate(item.id.clone(), reduced);
                self.toast = Some(format!(
                    "{} : {}{}",
                    self.spec.cta_label,
                    item.title,
                    if item.meta.is_empty() {
                        String::new()
                    } else {
                        format!(" · {}", item.meta)
                    }
                ));
                Outcome::Activated(item)
            }
            Message::CycleTab(forward) => {
                self.cycle_tab(forward, reduced);
                Outcome::None
            }
            Message::SelectTab(idx) => {
                if idx < self.spec.tabs.len() && idx != self.active_tab {
                    self.active_tab = idx;
                    self.selected = 0;
                    self.scroll_offset = 0.0;
                    self.motion.snap_scroll(0.0);
                    self.motion.trigger_filter(reduced);
                    self.motion.trigger_glint(reduced);
                }
                Outcome::None
            }
            Message::ScrollDelta(delta_y) => {
                let count = self.visible_items().len();
                let content_height =
                    (count as f32 * CARD_STRIDE - CARD_GAP).max(0.0) + LIST_BOTTOM_PAD;
                let max_scroll = (content_height - self.viewport_height).max(0.0);
                self.scroll_offset = (self.scroll_offset - delta_y).clamp(0.0, max_scroll);
                self.motion.snap_scroll(self.scroll_offset);
                Outcome::None
            }
            Message::Back => Outcome::Dismissed,
            Message::HoverBack(over) => {
                self.back_hovered = over;
                Outcome::None
            }
        }
    }

    /// Gère un événement clavier complet (Ctrl+J/Ctrl+K, Tab, Entrée, Échap, saisie de texte, Backspace).
    pub fn handle_key(
        &mut self,
        key: &iced::keyboard::Key,
        modifiers: iced::keyboard::Modifiers,
        text_input: Option<&str>,
        reduced: bool,
    ) -> Outcome {
        use iced::keyboard::{Key, key::Named};
        if modifiers.alt() || modifiers.logo() {
            return Outcome::None;
        }
        if modifiers.control() {
            return match key.as_ref() {
                Key::Character("j" | "J") => {
                    self.move_selection(1, reduced);
                    Outcome::None
                }
                Key::Character("k" | "K") => {
                    self.move_selection(-1, reduced);
                    Outcome::None
                }
                _ => Outcome::None,
            };
        }
        match key {
            Key::Named(Named::Tab) => {
                self.cycle_tab(!modifiers.shift(), reduced);
                Outcome::None
            }
            Key::Named(Named::Enter) => self.update(Message::ActivateSelected, reduced),
            Key::Named(Named::Escape) => {
                if !self.query.trim().is_empty() {
                    self.set_query(String::new(), reduced);
                    Outcome::None
                } else {
                    Outcome::Dismissed
                }
            }
            Key::Named(Named::Backspace) => {
                self.backspace(reduced);
                Outcome::None
            }
            Key::Named(Named::Space) => {
                self.push_char(' ', reduced);
                Outcome::None
            }
            _ => {
                if let Some(txt) = text_input {
                    let mut pushed = false;
                    for ch in txt.chars() {
                        if !ch.is_control() {
                            self.query.push(ch);
                            pushed = true;
                        }
                    }
                    if pushed {
                        let len = self.query.chars().count();
                        self.selected = 0;
                        self.scroll_offset = 0.0;
                        self.motion.snap_scroll(0.0);
                        self.motion.trigger_typing(len, reduced);
                    }
                }
                Outcome::None
            }
        }
    }
}

// ============================================================================
// RENDU VISUEL « LIGNE DE NUIT » (fidèle à docs/design/launcher/sheet.png)
// ============================================================================

pub fn view<'a>(state: &'a CardPanelState, design: &Design) -> Element<'a, Message> {
    view_with_fade(state, design, 1.0)
}

pub fn view_with_fade<'a>(
    state: &'a CardPanelState,
    design: &Design,
    fade: f32,
) -> Element<'a, Message> {
    let design = design.clone();
    let fade = fade.clamp(0.0, 1.0);
    responsive(move |size| render_panel(state, &design, size, fade)).into()
}

fn render_panel<'a>(
    state: &'a CardPanelState,
    d: &Design,
    size: Size,
    fade: f32,
) -> Element<'a, Message> {
    let s = (size.width / 1920.0).min(size.height / 1080.0).max(0.5);
    let raw_rise = state.motion.rise_progress(d.reduced);
    let backdrop_vis = if fade < 1.0 {
        fade.powf(0.75).clamp(0.0, 1.0)
    } else {
        1.0
    };
    if backdrop_vis <= 0.01 {
        return crate::panel::idle_layer();
    }
    let content_vis = if fade < 1.0 {
        ((fade - 0.35) / 0.65).clamp(0.0, 1.0)
    } else {
        raw_rise
    };
    let rise = content_vis;
    let rise_y = (1.0 - rise) * size.height * 0.04;

    let wall = iced::widget::image(ligne::city())
        .content_fit(iced::ContentFit::Cover)
        .opacity(backdrop_vis)
        .width(Fill)
        .height(Fill);

    let mut scene = stack![wall].width(Fill).height(Fill);
    if ligne::shown(d.reduced) && fade >= 1.0 {
        let rain = ligne::Rain::from_design(d, state.motion.rain_time, state.motion.pulse);
        scene = scene.push(
            iced::widget::shader::Shader::new(rain)
                .width(Fill)
                .height(Fill),
        );
    }

    let veil_widget: Element<'a, Message> = if d.gpu_aa {
        iced::widget::shader::Shader::new(crate::plate_shader::PlateProgram {
            color: Color::TRANSPARENT,
            s: 1.0,
            inset: 0.0,
            line: 0.0,
            alpha: backdrop_vis,
            border: 0.0,
            slice: 0.0,
            edge: 0.0,
            brightness: 1.0,
            active: false,
            mode: crate::plate_shader::Mode::Veil { variant: 2 },
        })
        .width(Fill)
        .height(Fill)
        .into()
    } else {
        Canvas::new(LauncherVeil(backdrop_vis))
            .width(Fill)
            .height(Fill)
            .into()
    };
    let veil = mouse_area(veil_widget).interaction(iced::mouse::Interaction::None);
    if fade < 1.0 && content_vis <= 0.02 {
        return scene.push(veil).into();
    }

    let shell_left = size.width * 0.054;
    let shell_top = size.height * 0.042 + rise_y;
    let shell_width = (1060.0 * s).min(size.width * 0.58);
    let shell_height = (size.height - shell_top).max(200.0);

    let visible = state.visible_items();
    let count = visible.len();
    let selected_idx = state.selected.min(count.saturating_sub(1));

    // Header (eyebrow + display title)
    let eyebrow_row = row![
        icon_widget(PanelIcon::Command, d.accent, 16.0 * s, d.gpu_aa),
        text(state.spec.host_label.to_uppercase())
            .font(d.control_font)
            .size(14.0 * s)
            .color(d.accent),
        text("//")
            .font(d.control_font)
            .size(14.0 * s)
            .color(d.frame_idle),
        text(state.spec.eyebrow.to_uppercase())
            .font(d.control_font)
            .size(14.0 * s)
            .color(d.frame_idle),
    ]
    .spacing(10.0 * s)
    .align_y(Alignment::Center);

    let title_main_up = state.spec.title_main.to_uppercase();
    let title_accent_up = state.spec.title_accent.to_uppercase();
    let title_size = 56.0 * s;

    let title_shadow = row![
        text(title_main_up.clone())
            .font(d.display_font)
            .size(title_size)
            .line_height(0.92)
            .color(d.canvas),
        if title_accent_up.is_empty() {
            Element::from(Space::new())
        } else {
            text(format!(" {title_accent_up}"))
                .font(d.display_font)
                .size(title_size)
                .line_height(0.92)
                .color(d.canvas)
                .into()
        },
    ];
    let title_fg = row![
        text(title_main_up)
            .font(d.display_font)
            .size(title_size)
            .line_height(0.92)
            .color(d.text),
        if title_accent_up.is_empty() {
            Element::from(Space::new())
        } else {
            text(format!(" {title_accent_up}"))
                .font(d.display_font)
                .size(title_size)
                .line_height(0.92)
                .color(d.accent)
                .into()
        },
    ];
    let title_stack = stack![
        container(title_shadow).padding(Padding {
            top: 4.0 * s,
            right: 0.0,
            bottom: 0.0,
            left: 4.0 * s,
        }),
        title_fg,
    ];

    let header = column![eyebrow_row, title_stack].spacing(4.0 * s);

    // Optional Tabs row (only when spec.tabs is non-empty)
    let tabs_bar: Option<Element<'a, Message>> = if state.spec.tabs.is_empty() {
        None
    } else {
        let mut r = row![].spacing(10.0 * s).align_y(Alignment::Center);
        for (idx, tab) in state.spec.tabs.iter().enumerate() {
            let active = idx == state.active_tab;
            let pill = skewed_pill(
                tab.label.to_uppercase(),
                if active { d.control_font } else { d.mono_font },
                12.5 * s,
                if active { d.canvas } else { d.muted },
                if active { d.accent } else { d.raised },
                if active {
                    d.accent
                } else {
                    iced::color!(0x3a5970)
                },
                active,
                s,
                d.gpu_aa,
            );
            r = r.push(
                mouse_area(pill)
                    .interaction(iced::mouse::Interaction::Pointer)
                    .on_press(Message::SelectTab(idx)),
            );
        }
        Some(r.into())
    };

    // Open Search Bar (sans conteneur, filet bas 3px cyan + 3 traits 31°)
    let search_bar = render_search_bar(state, d, s, count);

    // Open Card List or Empty State
    let header_h = 84.0 * s + if tabs_bar.is_some() { 42.0 * s } else { 0.0 } + 58.0 * s + 32.0 * s;
    let list_vp_height = (shell_height - header_h).max(120.0);

    let list_section: Element<'a, Message> = if count == 0 {
        render_empty_state(state, d, s, shell_width)
    } else {
        render_card_list(
            state,
            &visible,
            selected_idx,
            d,
            s,
            shell_width,
            list_vp_height,
        )
    };

    let mut shell_col = column![header].spacing(16.0 * s);
    if let Some(tabs) = tabs_bar {
        shell_col = shell_col.push(tabs);
    }
    shell_col = shell_col.push(search_bar).push(list_section);

    let shell_area = pin(container(shell_col).width(shell_width).height(shell_height))
        .position(Point::new(shell_left, shell_top));

    // Floating containerless keyboard help bottom-right
    let help = render_help_bare(state, &visible, selected_idx, d, s);
    let help_pin = container(help)
        .width(Fill)
        .height(Fill)
        .align_x(Alignment::End)
        .align_y(Alignment::End)
        .padding(Padding {
            top: 0.0,
            right: size.width * 0.048,
            bottom: size.height * 0.036,
            left: 0.0,
        });

    let overlay = stack![veil, help_pin, shell_area].width(Fill).height(Fill);

    scene.push(overlay).into()
}

fn render_search_bar<'a>(
    state: &'a CardPanelState,
    d: &Design,
    s: f32,
    count: usize,
) -> Element<'a, Message> {
    let height = 58.0 * s;
    let q = state.query.trim();
    let unit = if count <= 1 {
        &state.spec.unit_singular
    } else {
        &state.spec.unit_plural
    };
    let count_text = format!("{count} {unit}");

    let query_el: Element<'a, Message> = if state.query.is_empty() {
        text(state.spec.placeholder.to_uppercase())
            .font(d.display_font)
            .size(34.0 * s)
            .line_height(1.1)
            .color(d.frame_idle.scale_alpha(0.72))
            .into()
    } else if state.motion.has_animating_chars(d.reduced) {
        let mut chars_row = row![].align_y(Alignment::Center);
        for (idx, ch) in state.query.chars().enumerate() {
            let up = ch.to_uppercase().to_string();
            if let Some(p) = state.motion.char_slash_progress(idx, d.reduced) {
                let scale = 1.0 + 0.22 * (1.0 - p);
                let dx = (8.0 * (1.0 - p) * s).max(0.0);
                let dy_bottom = (7.0 * (1.0 - p) * s).max(0.0);
                let fg = if p < 0.45 {
                    let t = p / 0.45;
                    lerp_color(Color::WHITE, d.accent, t).scale_alpha(p.max(0.05) / 0.45)
                } else {
                    let t = (p - 0.45) / 0.55;
                    lerp_color(d.accent, d.text, t)
                };
                chars_row = chars_row.push(
                    container(
                        text(up)
                            .font(d.display_font)
                            .size(34.0 * s * scale)
                            .line_height(1.1)
                            .color(fg),
                    )
                    .padding(Padding {
                        top: 0.0,
                        right: 0.0,
                        bottom: dy_bottom,
                        left: dx,
                    }),
                );
            } else {
                chars_row = chars_row.push(
                    text(up)
                        .font(d.display_font)
                        .size(34.0 * s)
                        .line_height(1.1)
                        .color(d.text),
                );
            }
        }
        chars_row.into()
    } else {
        let up = state.query.to_uppercase();
        stack![
            container(
                text(up.clone())
                    .font(d.display_font)
                    .size(34.0 * s)
                    .line_height(1.1)
                    .color(iced::color!(0x030b17))
            )
            .padding(Padding {
                top: 3.0 * s,
                right: 0.0,
                bottom: 0.0,
                left: 3.0 * s,
            }),
            text(up)
                .font(d.display_font)
                .size(34.0 * s)
                .line_height(1.1)
                .color(d.text),
        ]
        .into()
    };

    let icon_tick = state.motion.icon_tick_progress(d.reduced);
    let icon_scale = match icon_tick {
        Some(p) if p < 0.45 => 1.0 + 0.2 * (p / 0.45),
        Some(p) => 1.2 - 0.2 * ((p - 0.45) / 0.55),
        None => 1.0,
    };

    let mut bar_row = row![
        container(icon_widget(
            PanelIcon::Search,
            d.accent,
            24.0 * s * icon_scale,
            d.gpu_aa,
        ))
        .width(26.0 * s)
        .height(26.0 * s)
        .center_x(26.0 * s)
        .center_y(26.0 * s),
        container(query_el).width(Fill).align_y(Alignment::Center),
    ]
    .spacing(14.0 * s)
    .align_y(Alignment::Center);

    if !q.is_empty() {
        let clear_w = 34.0 * s;
        let clear_h = 34.0 * s;
        let clear_box = stack![
            skew_plate(
                d.raised,
                d.frame_idle,
                1.0 * s,
                0.0,
                1.0,
                s,
                d.gpu_aa,
                clear_w,
                clear_h,
            ),
            container(icon_widget(PanelIcon::Close, d.muted, 16.0 * s, d.gpu_aa))
                .width(clear_w)
                .height(clear_h)
                .center_x(clear_w)
                .center_y(clear_h),
        ];
        bar_row = bar_row.push(
            mouse_area(clear_box)
                .interaction(iced::mouse::Interaction::Pointer)
                .on_press(Message::ClearQuery),
        );
    }

    let typing_t = state.motion.typing_progress(d.reduced);
    let count_tick = state.motion.count_tick_progress(d.reduced);
    let count_lift = count_tick.map(|p| 3.0 * s * (1.0 - p)).unwrap_or(0.0);
    let count_pill = container(skewed_pill(
        count_text,
        d.mono_font,
        13.0 * s,
        if count_tick.is_some() {
            d.accent
        } else {
            d.muted
        },
        d.raised,
        if count_tick.is_some() {
            d.accent
        } else {
            iced::color!(0x3c5970)
        },
        false,
        s,
        d.gpu_aa,
    ))
    .padding(Padding {
        top: 0.0,
        right: 0.0,
        bottom: count_lift,
        left: 0.0,
    });
    bar_row = bar_row.push(count_pill);

    let rule = search_rule_widget(d.accent, typing_t, s, d.gpu_aa, height);

    stack![
        rule,
        container(bar_row)
            .width(Fill)
            .height(height)
            .padding(Padding {
                top: 0.0,
                right: 4.0 * s,
                bottom: 6.0 * s,
                left: 0.0,
            })
            .align_y(Alignment::Center),
    ]
    .width(Fill)
    .height(height + 6.0 * s)
    .into()
}

fn render_card_list<'a>(
    state: &'a CardPanelState,
    visible: &[&'a CardItem],
    selected_idx: usize,
    d: &Design,
    s: f32,
    shell_width: f32,
    viewport_height: f32,
) -> Element<'a, Message> {
    let stride = CARD_STRIDE * s;
    let card_h = CARD_HEIGHT * s;
    let bleed = CARD_BLEED * s;
    let scroll = state.motion.scroll_value(d.reduced) * s;
    let q = state.query.trim();

    // Align visual card left edge with search bar while giving full bleed room for
    // -7deg shadow, 2px outer ink halo, cyan echo, and 31deg speed marks.
    let pad_left = bleed;
    let pad_right = 28.0 * s + bleed;
    let total_w = shell_width + pad_left + pad_right;

    // Give the inner stack extra vertical room so the bottommost pinned card
    // keeps its full fixed height instead of being squashed against viewport_height,
    // and let the outer clipped container cleanly crop it at the screen bottom edge.
    let inner_h = viewport_height + card_h + 2.0 * bleed + 32.0 * s;
    let mut layer = stack![Space::new().width(total_w).height(inner_h)];

    for (idx, item) in visible.iter().enumerate() {
        let y = 10.0 * s + idx as f32 * stride - scroll;
        if y + card_h + bleed < -20.0 * s || y - bleed > viewport_height + 20.0 * s {
            continue;
        }
        let is_sel = idx == selected_idx;
        let is_act = state.motion.is_activating(&item.id);
        let (filter_dx, filter_alpha) = state.motion.filter_in_pose(idx, is_sel, d.reduced);
        if filter_alpha <= 0.01 {
            continue;
        }
        let base_sel_x = if is_sel {
            if let Some(p) = state.motion.card_snap_progress(d.reduced) {
                (3.0 + 9.0 * p) * s
            } else {
                12.0 * s
            }
        } else {
            0.0
        };
        let confirm_dx = state.motion.confirm_x_offset(&item.id, d.reduced) * s;
        let shift_x = base_sel_x + filter_dx * s + confirm_dx;
        let card = render_card(
            state,
            item,
            idx,
            is_sel,
            is_act,
            filter_alpha,
            q,
            d,
            s,
            shell_width,
        );
        layer = layer.push(pin(card).position(Point::new(pad_left - bleed + shift_x, y - bleed)));
    }

    iced::widget::scrollable(layer)
        .direction(iced::widget::scrollable::Direction::Vertical(
            iced::widget::scrollable::Scrollbar::hidden(),
        ))
        .width(total_w)
        .height(viewport_height)
        .into()
}

#[allow(clippy::too_many_arguments)]
fn render_card<'a>(
    state: &'a CardPanelState,
    item: &'a CardItem,
    idx: usize,
    selected: bool,
    activating: bool,
    card_alpha: f32,
    query: &str,
    d: &Design,
    s: f32,
    width: f32,
) -> Element<'a, Message> {
    let height = CARD_HEIGHT * s;
    let bleed = CARD_BLEED * s;
    let outer_w = width + 2.0 * bleed;
    let outer_h = height + 2.0 * bleed;
    let border_color = if activating {
        d.cool
    } else if selected {
        d.accent
    } else {
        d.frame_idle
    };
    let fill = if activating {
        iced::color!(0x0c2b35, 0.98)
    } else if selected {
        iced::color!(0x0d2538, 0.98)
    } else {
        iced::color!(0x081623, 0.95)
    };
    let echo = if activating {
        Some(d.cool)
    } else if selected {
        Some(d.accent)
    } else {
        None
    };
    let border_w = if selected || activating {
        3.0 * s
    } else {
        2.0 * s
    };
    let slice_t = if activating {
        state
            .motion
            .activate_slash_progress(&item.id, d.reduced)
            .unwrap_or(0.0)
    } else if selected {
        state.motion.card_slice_progress(d.reduced).unwrap_or(0.0)
    } else {
        0.0
    };
    let edge_t = if selected && !activating {
        state.motion.draw_edge_progress(d.reduced).unwrap_or(0.0)
    } else {
        0.0
    };

    let bg: Element<'a, Message> = if d.gpu_aa {
        iced::widget::shader::Shader::new(crate::plate_shader::PlateProgram {
            color: border_color,
            s,
            inset: bleed,
            line: border_w,
            alpha: card_alpha,
            border: if selected || activating { 1.0 } else { 0.0 },
            slice: slice_t,
            edge: edge_t,
            brightness: 1.0,
            active: selected,
            mode: crate::plate_shader::Mode::LauncherCard {
                selected,
                activating,
                slot: idx,
            },
        })
        .width(outer_w)
        .height(outer_h)
        .into()
    } else {
        Canvas::new(SkewBox {
            inset: bleed,
            fill,
            border: border_color,
            border_width: border_w,
            top_accent: None,
            shadow_offset: if selected || activating {
                Vector::new(-7.0 * s, 7.0 * s)
            } else {
                Vector::new(-5.0 * s, 5.0 * s)
            },
            shadow_color: iced::color!(0x030b17),
            echo_color: echo,
            ink_outline: true,
            speed_marks: selected || activating,
            speed_color: if activating { d.cool } else { d.accent },
            glint: if selected && !activating {
                state.motion.card_slice_progress(d.reduced)
            } else {
                None
            },
            edge_glint: if selected && !activating {
                state.motion.draw_edge_progress(d.reduced)
            } else {
                None
            },
            activating: state.motion.activate_slash_progress(&item.id, d.reduced),
            alpha: card_alpha,
        })
        .width(outer_w)
        .height(outer_h)
        .into()
    };

    // Icon tile (50x50 skewed -7deg, with tilePunch 0.94 -> 1.0 on selection)
    let tile_punch = if selected && !activating {
        state
            .motion
            .tile_punch_progress(d.reduced)
            .map(|p| 0.94 + 0.06 * p)
            .unwrap_or(1.0)
    } else {
        1.0
    };
    let tile_side = 50.0 * s;
    let drawn_tile = tile_side * tile_punch;
    let tile_border = if activating {
        d.cool
    } else if selected {
        d.accent
    } else {
        iced::color!(0x486880)
    };
    let tile_fill = if selected || activating {
        iced::color!(0x082334)
    } else {
        d.raised
    };
    let tile_icon_color = if activating {
        d.cool
    } else if selected {
        d.accent
    } else {
        d.text
    };
    let tile = container(
        stack![
            skew_plate(
                tile_fill,
                tile_border,
                2.0 * s,
                0.0,
                card_alpha,
                s,
                d.gpu_aa,
                drawn_tile,
                drawn_tile,
            ),
            container(icon_widget(
                item.icon,
                tile_icon_color.scale_alpha(card_alpha),
                23.0 * s * tile_punch,
                d.gpu_aa,
            ))
            .width(drawn_tile)
            .height(drawn_tile)
            .center_x(drawn_tile)
            .center_y(drawn_tile),
        ]
        .width(drawn_tile)
        .height(drawn_tile),
    )
    .width(tile_side)
    .height(tile_side)
    .center_x(tile_side)
    .center_y(tile_side);

    // Main text (title + cmd/meta + desc, with textSlide +6px -> 0 & hlPop)
    let text_slide = if selected && !activating {
        state.motion.text_slide_progress(d.reduced)
    } else {
        None
    };
    let text_dx = text_slide.map(|p| 6.0 * s * (1.0 - p)).unwrap_or(0.0);
    let text_alpha = card_alpha * text_slide.map(|p| 0.72 + 0.28 * p).unwrap_or(1.0);
    let hl_pop = state.motion.hl_pop_progress(d.reduced);

    let title_color = if selected && !activating {
        d.accent
    } else if activating {
        d.cool
    } else {
        d.text
    }
    .scale_alpha(text_alpha);
    let title_rich = highlighted_text(
        &item.title.to_uppercase(),
        query,
        d.display_font,
        26.0 * s,
        title_color,
        d.accent.scale_alpha(text_alpha),
        hl_pop,
    );
    let mut title_row = row![title_rich].spacing(12.0 * s).align_y(Alignment::End);
    if !item.meta.is_empty() {
        title_row = title_row.push(highlighted_text(
            &item.meta,
            query,
            d.mono_font,
            12.5 * s,
            d.frame_idle.scale_alpha(text_alpha),
            d.accent.scale_alpha(text_alpha),
            hl_pop,
        ));
    }

    let desc_row: Element<'a, Message> = if item.live {
        row![
            text("●")
                .font(d.mono_font)
                .size(13.5 * s)
                .color(d.cool.scale_alpha(text_alpha)),
            highlighted_text(
                &item.subtitle,
                query,
                d.mono_font,
                13.5 * s,
                d.muted.scale_alpha(text_alpha),
                d.accent.scale_alpha(text_alpha),
                hl_pop,
            ),
        ]
        .spacing(6.0 * s)
        .align_y(Alignment::Center)
        .into()
    } else {
        highlighted_text(
            &item.subtitle,
            query,
            d.mono_font,
            13.5 * s,
            d.muted.scale_alpha(text_alpha),
            d.accent.scale_alpha(text_alpha),
            hl_pop,
        )
    };

    let main_col = container(column![title_row, desc_row].spacing(3.0 * s))
        .width(Fill)
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: text_dx,
        });

    // Right zone: optional badge pill + CTA button (with ctaSlide +10px -> 0)
    let mut right_row = row![].spacing(10.0 * s).align_y(Alignment::Center);
    if !item.badge.is_empty() {
        let tag_fill = if item.is_active { d.accent } else { d.raised };
        let tag_border = if item.is_active {
            d.accent
        } else {
            iced::color!(0x3a5970)
        };
        let tag_text_color = if item.is_active { d.canvas } else { d.muted };
        let tag_font = if item.is_active {
            d.control_font
        } else {
            d.mono_font
        };
        right_row = right_row.push(skewed_pill(
            item.badge.to_uppercase(),
            tag_font,
            11.5 * s,
            tag_text_color.scale_alpha(card_alpha),
            tag_fill.scale_alpha(card_alpha),
            tag_border.scale_alpha(card_alpha),
            false,
            s,
            d.gpu_aa,
        ));
    }

    let cta_slide = if selected && !activating {
        state.motion.cta_slide_progress(d.reduced)
    } else {
        None
    };
    let cta_dx = cta_slide.map(|p| 10.0 * s * (1.0 - p)).unwrap_or(0.0);
    let cta_alpha = card_alpha * cta_slide.map(|p| 0.3 + 0.7 * p).unwrap_or(1.0);

    let cta_text = if activating {
        state.spec.cta_busy.to_uppercase()
    } else {
        state.spec.cta_label.to_uppercase()
    };
    let cta_fill = if activating {
        d.cool
    } else if selected {
        d.accent
    } else {
        Color::TRANSPARENT
    };
    let cta_border = if activating {
        d.cool
    } else if selected {
        d.accent
    } else {
        iced::color!(0x3c5970)
    };
    let cta_fg = if selected || activating {
        d.canvas
    } else {
        d.muted
    }
    .scale_alpha(cta_alpha);
    let cta_w = (cta_text.chars().count() as f32 * 8.4 + 46.0) * s;
    let cta_h = 34.0 * s;
    let cta_shadow = if selected || activating { 3.0 } else { 0.0 };
    let cta_box = container(
        stack![
            skew_plate(
                cta_fill,
                cta_border,
                2.0 * s,
                cta_shadow,
                cta_alpha,
                s,
                d.gpu_aa,
                cta_w,
                cta_h,
            ),
            container(
                row![
                    text(cta_text)
                        .font(d.control_font)
                        .size(13.0 * s)
                        .color(cta_fg),
                    icon_widget(PanelIcon::CornerDownLeft, cta_fg, 14.0 * s, d.gpu_aa),
                ]
                .spacing(7.0 * s)
                .align_y(Alignment::Center)
            )
            .width(cta_w)
            .height(cta_h)
            .center_x(cta_w)
            .center_y(cta_h),
        ]
        .width(cta_w)
        .height(cta_h),
    )
    .padding(Padding {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: cta_dx,
    });
    right_row = right_row.push(cta_box);

    let inner = row![tile, main_col, right_row]
        .spacing(16.0 * s)
        .align_y(Alignment::Center);

    let card_stack = stack![
        bg,
        container(inner)
            .width(outer_w)
            .height(outer_h)
            .padding(Padding {
                top: bleed + 10.0 * s,
                right: bleed + 22.0 * s,
                bottom: bleed + 10.0 * s,
                left: bleed + 22.0 * s,
            })
            .align_y(Alignment::Center),
    ]
    .width(outer_w)
    .height(outer_h);

    mouse_area(card_stack)
        .interaction(iced::mouse::Interaction::Pointer)
        .on_enter(Message::HoverIndex(idx))
        .on_press(Message::ActivateIndex(idx))
        .into()
}

fn render_empty_state<'a>(
    state: &'a CardPanelState,
    d: &Design,
    s: f32,
    _shell_width: f32,
) -> Element<'a, Message> {
    let q = state.query.trim();
    let is_search = !q.is_empty();
    let kicker = if is_search {
        "00 // AUCUNE CORRESPONDANCE"
    } else {
        "00 // SOURCE NON CONFIGURÉE"
    };
    let (title_main, title_accent) = split_empty_title(&state.spec.empty_title);
    let fallback_msg = state
        .spec
        .empty_message
        .as_deref()
        .unwrap_or("Aucun élément disponible dans ce panneau.");

    open_empty_state(
        d,
        s,
        is_search,
        kicker,
        title_main,
        title_accent,
        if is_search { Some(q) } else { None },
        fallback_msg,
        Message::ClearQuery,
    )
}

fn split_empty_title(title: &str) -> (&str, &str) {
    if let Some((first, rest)) = title.split_once(' ') {
        (first, rest)
    } else {
        (title, "")
    }
}

/// État vide sans conteneur validé par Smeargle (« Ligne de nuit »), partagé par
/// `CardPanel` et le switcher de workspaces (`panel.rs`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn open_empty_state<'a, M: Clone + 'static>(
    d: &Design,
    s: f32,
    is_search: bool,
    kicker: &str,
    title_main: &str,
    title_accent: &str,
    query: Option<&str>,
    fallback_msg: &str,
    on_clear: M,
) -> Element<'a, M> {
    let signal = if is_search { d.error } else { d.accent };

    let marks: Element<'a, M> = if d.gpu_aa {
        iced::widget::shader::Shader::new(crate::plate_shader::PlateProgram {
            color: signal,
            s,
            inset: 0.0,
            line: 0.0,
            alpha: 1.0,
            border: 0.0,
            slice: 0.0,
            edge: 0.0,
            brightness: 1.0,
            active: false,
            mode: crate::plate_shader::Mode::EmptyMarks,
        })
        .width(52.0 * s)
        .height(9.0 * s)
        .into()
    } else {
        Canvas::new(EmptyMarks { color: signal, s })
            .width(52.0 * s)
            .height(9.0 * s)
            .into()
    };

    let kicker_row = row![
        marks,
        text(kicker.to_uppercase())
            .font(d.mono_font)
            .size(13.0 * s)
            .color(signal),
    ]
    .spacing(12.0 * s)
    .align_y(Alignment::Center);

    let main_up = title_main.to_uppercase();
    let accent_up = title_accent.to_uppercase();
    let title_size = 48.0 * s;
    let title_shadow = row![
        text(main_up.clone())
            .font(d.display_font)
            .size(title_size)
            .line_height(0.94)
            .color(d.canvas),
        if accent_up.is_empty() {
            Element::from(Space::new())
        } else {
            text(format!(" {accent_up}"))
                .font(d.display_font)
                .size(title_size)
                .line_height(0.94)
                .color(d.canvas)
                .into()
        },
    ];
    let title_fg = row![
        text(main_up)
            .font(d.display_font)
            .size(title_size)
            .line_height(0.94)
            .color(d.text),
        if accent_up.is_empty() {
            Element::from(Space::new())
        } else {
            text(format!(" {accent_up}"))
                .font(d.display_font)
                .size(title_size)
                .line_height(0.94)
                .color(signal)
                .into()
        },
    ];
    let title_stack = stack![
        container(title_shadow).padding(Padding {
            top: 4.0 * s,
            right: 0.0,
            bottom: 0.0,
            left: 4.0 * s,
        }),
        title_fg,
    ];

    let q_bg = Background::Color(Color {
        a: 0.16,
        ..d.accent
    });
    let copy: Element<'a, M> = if let Some(q) = query {
        rich_text::<(), M, iced::Theme, iced::Renderer>([
            span("Aucun élément ne correspond à ")
                .font(d.mono_font)
                .size(15.5 * s)
                .color(d.muted),
            span(format!(" « {q} » "))
                .font(d.mono_font)
                .size(15.5 * s)
                .color(d.accent)
                .background(q_bg)
                .underline(true),
            span(" dans cette liste.")
                .font(d.mono_font)
                .size(15.5 * s)
                .color(d.muted),
        ])
        .into()
    } else {
        text(fallback_msg.to_owned())
            .font(d.mono_font)
            .size(15.5 * s)
            .color(d.muted)
            .into()
    };

    let mut body = column![kicker_row, title_stack, copy].spacing(16.0 * s);

    if is_search {
        let btn_w = 304.0 * s;
        let btn_h = 44.0 * s;
        let reset_btn = stack![
            skew_plate(
                d.raised,
                d.accent,
                2.0 * s,
                4.0,
                1.0,
                s,
                d.gpu_aa,
                btn_w,
                btn_h
            ),
            container(
                row![
                    icon_widget(PanelIcon::RotateCcw, d.text, 16.0 * s, d.gpu_aa),
                    text("EFFACER LA RECHERCHE")
                        .font(d.control_font)
                        .size(14.5 * s)
                        .color(d.text),
                    kbd_badge_generic("Échap", d, s),
                ]
                .spacing(10.0 * s)
                .align_y(Alignment::Center)
            )
            .width(btn_w)
            .height(btn_h)
            .center_x(btn_w)
            .center_y(btn_h),
        ]
        .width(btn_w)
        .height(btn_h);

        let action_row = row![
            mouse_area(reset_btn)
                .interaction(iced::mouse::Interaction::Pointer)
                .on_press(on_clear),
            row![
                text("ou").font(d.mono_font).size(13.5 * s).color(d.muted),
                kbd_badge_generic("Échap", d, s),
                text("deux fois pour fermer")
                    .font(d.mono_font)
                    .size(13.5 * s)
                    .color(d.muted),
            ]
            .spacing(8.0 * s)
            .align_y(Alignment::Center),
        ]
        .spacing(18.0 * s)
        .align_y(Alignment::Center);

        body = body.push(container(action_row).padding(Padding {
            top: 6.0 * s,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        }));
    } else {
        let hint = row![
            text("Appuyez sur")
                .font(d.mono_font)
                .size(13.5 * s)
                .color(d.muted),
            kbd_badge_generic("Échap", d, s),
            text("pour fermer ce panneau")
                .font(d.mono_font)
                .size(13.5 * s)
                .color(d.muted),
        ]
        .spacing(8.0 * s)
        .align_y(Alignment::Center);
        body = body.push(container(hint).padding(Padding {
            top: 6.0 * s,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        }));
    }

    let rail_h = if is_search { 210.0 * s } else { 184.0 * s };
    let rail: Element<'a, M> = if d.gpu_aa {
        iced::widget::shader::Shader::new(crate::plate_shader::PlateProgram {
            color: signal,
            s,
            inset: 0.0,
            line: 0.0,
            alpha: 1.0,
            border: 0.0,
            slice: 0.0,
            edge: 0.0,
            brightness: 1.0,
            active: false,
            mode: crate::plate_shader::Mode::EmptyRail,
        })
        .width(24.0 * s)
        .height(rail_h)
        .into()
    } else {
        Canvas::new(EmptyRail { color: signal, s })
            .width(24.0 * s)
            .height(rail_h)
            .into()
    };

    container(row![rail, body].spacing(12.0 * s).align_y(Alignment::Start))
        .padding(Padding {
            top: 64.0 * s,
            right: 0.0,
            bottom: 0.0,
            left: 4.0 * s,
        })
        .into()
}

fn kbd_badge_generic<'a, M: 'static>(label: &str, d: &Design, s: f32) -> Element<'a, M> {
    let text_color = d.text;
    container(
        text(label.to_owned())
            .font(d.mono_font)
            .size(12.0 * s)
            .color(text_color),
    )
    .padding(Padding::from([4.0 * s, 8.0 * s]))
    .style(move |_| container::Style {
        background: Some(Background::Color(iced::color!(0x0b1c2a))),
        border: Border {
            color: iced::color!(0x7d98ac),
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    })
    .into()
}

fn render_help_bare<'a>(
    state: &'a CardPanelState,
    visible: &[&'a CardItem],
    selected_idx: usize,
    d: &Design,
    s: f32,
) -> Element<'a, Message> {
    let mut col = column![].spacing(10.0 * s).align_x(Alignment::End);

    if let Some(toast) = &state.toast {
        col = col.push(
            text(toast.as_str())
                .font(d.mono_font)
                .size(13.5 * s)
                .color(d.cool),
        );
    }

    let status_el: Element<'a, Message> = if let Some(item) = visible.get(selected_idx) {
        rich_text::<(), Message, iced::Theme, iced::Renderer>([
            span(item.title.clone())
                .font(d.control_font)
                .size(13.0 * s)
                .color(d.text),
            span(format!(" · {} / {}", selected_idx + 1, visible.len()))
                .font(d.mono_font)
                .size(13.0 * s)
                .color(d.muted),
        ])
        .into()
    } else {
        text("0 / 0")
            .font(d.mono_font)
            .size(13.0 * s)
            .color(d.muted)
            .into()
    };
    col = col.push(status_el);

    let enter_color = if visible.is_empty() {
        d.frame_idle.scale_alpha(0.55)
    } else {
        d.accent
    };

    let mut keys = row![
        row![
            kbd_badge("Ctrl+J", d, s),
            kbd_badge("Ctrl+K", d, s),
            text("Naviguer")
                .font(d.control_font)
                .size(14.0 * s)
                .color(iced::color!(0xc1d6e8)),
        ]
        .spacing(6.0 * s)
        .align_y(Alignment::Center),
    ]
    .spacing(20.0 * s)
    .align_y(Alignment::Center);

    if state.spec.tabs.len() > 1 {
        keys = keys.push(
            row![
                kbd_badge("Tab", d, s),
                text("Filtre")
                    .font(d.control_font)
                    .size(14.0 * s)
                    .color(iced::color!(0xc1d6e8)),
            ]
            .spacing(6.0 * s)
            .align_y(Alignment::Center),
        );
    }

    keys = keys.push(
        row![
            kbd_badge("Échap", d, s),
            text(if state.query.trim().is_empty() {
                "Fermer"
            } else {
                "Effacer · Fermer"
            })
            .font(d.control_font)
            .size(14.0 * s)
            .color(iced::color!(0xc1d6e8)),
        ]
        .spacing(6.0 * s)
        .align_y(Alignment::Center),
    );

    keys = keys.push(
        row![
            kbd_badge("Entrée", d, s),
            text(state.spec.cta_label.as_str())
                .font(d.control_font)
                .size(14.0 * s)
                .color(enter_color),
        ]
        .spacing(6.0 * s)
        .align_y(Alignment::Center),
    );

    col.push(keys).into()
}

fn kbd_badge<'a>(label: &str, d: &Design, s: f32) -> Element<'a, Message> {
    kbd_badge_generic(label, d, s)
}

#[allow(clippy::too_many_arguments)]
fn skew_plate<'a, M: 'static>(
    fill: Color,
    border: Color,
    border_width: f32,
    shadow_px: f32,
    alpha: f32,
    s: f32,
    gpu_aa: bool,
    w: f32,
    h: f32,
) -> Element<'a, M> {
    let inset = if shadow_px > 0.1 {
        (shadow_px + 2.0) * s
    } else {
        1.5 * s
    };
    if gpu_aa {
        iced::widget::shader::Shader::new(crate::plate_shader::PlateProgram {
            color: border,
            s,
            inset,
            line: border_width,
            alpha,
            border: fill.r,
            slice: fill.g,
            edge: fill.b,
            brightness: fill.a,
            active: false,
            mode: crate::plate_shader::Mode::SkewPill { shadow_px },
        })
        .width(w)
        .height(h)
        .into()
    } else {
        Canvas::new(SkewBox {
            inset,
            fill,
            border,
            border_width,
            top_accent: None,
            shadow_offset: if shadow_px > 0.1 {
                Vector::new(-shadow_px * s, shadow_px * s)
            } else {
                Vector::ZERO
            },
            shadow_color: iced::color!(0x030b17),
            echo_color: None,
            ink_outline: false,
            speed_marks: false,
            speed_color: border,
            glint: None,
            edge_glint: None,
            activating: None,
            alpha,
        })
        .width(w)
        .height(h)
        .into()
    }
}

#[allow(clippy::too_many_arguments)]
fn skewed_pill<'a>(
    label: String,
    font: iced::Font,
    size: f32,
    fg: Color,
    fill: Color,
    border: Color,
    shadow: bool,
    s: f32,
    gpu_aa: bool,
) -> Element<'a, Message> {
    let char_w = size * 0.62;
    let w = (label.chars().count() as f32 * char_w + 26.0 * s).max(48.0 * s);
    let h = size + 14.0 * s;
    let sh = if shadow { 3.0 } else { 0.0 };
    stack![
        skew_plate(fill, border, 1.0 * s, sh, 1.0, s, gpu_aa, w, h),
        container(text(label).font(font).size(size).color(fg))
            .width(w)
            .height(h)
            .center_x(w)
            .center_y(h),
    ]
    .width(w)
    .height(h)
    .into()
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

fn highlighted_text<'a>(
    content: &str,
    query: &str,
    font: iced::Font,
    size: f32,
    base_color: Color,
    accent: Color,
    hl_pop: Option<f32>,
) -> Element<'a, Message> {
    if query.is_empty() {
        return text(content.to_owned())
            .font(font)
            .size(size)
            .color(base_color)
            .into();
    }
    let needle = query.to_lowercase();
    let lower = content.to_lowercase();
    if !lower.contains(&needle) {
        return text(content.to_owned())
            .font(font)
            .size(size)
            .color(base_color)
            .into();
    }
    let (bg_alpha, fg_color) = match hl_pop {
        Some(p) => (
            0.45 - 0.29 * p,
            lerp_color(Color::WHITE.scale_alpha(accent.a), accent, p),
        ),
        None => (0.16, accent),
    };
    let hl_bg = Background::Color(Color {
        a: bg_alpha * accent.a,
        ..accent
    });
    let mut spans: Vec<iced::widget::text::Span<'a, (), iced::Font>> = Vec::new();
    let mut cursor = 0;
    // Iterate safely on matching slices (fallback to plain text if case-folding changes byte length).
    if lower.len() == content.len() {
        while let Some(rel) = lower[cursor..].find(&needle) {
            let start = cursor + rel;
            let end = start + needle.len();
            if start > cursor {
                spans.push(
                    span(content[cursor..start].to_owned())
                        .font(font)
                        .size(size)
                        .color(base_color),
                );
            }
            spans.push(
                span(content[start..end].to_owned())
                    .font(font)
                    .size(size)
                    .color(fg_color)
                    .background(hl_bg)
                    .underline(true),
            );
            cursor = end;
        }
        if cursor < content.len() {
            spans.push(
                span(content[cursor..].to_owned())
                    .font(font)
                    .size(size)
                    .color(base_color),
            );
        }
        return rich_text(spans).into();
    }
    text(content.to_owned())
        .font(font)
        .size(size)
        .color(base_color)
        .into()
}

// ============================================================================
// CANVAS PRIMITIVES : VOILE + HALFTONE, FILET DE RECHERCHE, CARTES -7°, ICÔNES
// ============================================================================

struct LauncherVeil(f32);

#[derive(Default)]
struct LauncherVeilCache {
    cache: canvas::Cache,
    vis: std::cell::Cell<u32>,
}

impl canvas::Program<Message> for LauncherVeil {
    type State = LauncherVeilCache;

    fn draw(
        &self,
        state: &LauncherVeilCache,
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let vis = self.0.clamp(0.0, 1.0);
        if vis <= 0.01 {
            return vec![];
        }
        let bits = vis.to_bits();
        if state.vis.get() != bits {
            state.cache.clear();
            state.vis.set(bits);
        }
        let geom = state.cache.draw(renderer, bounds.size(), |frame| {
            let w = bounds.width;
            let h = bounds.height;
            let linear = canvas::gradient::Linear::new;
            // linear-gradient(90deg, #030d1bfa 0%, #041121f2 46%, #071729b5 68%, #010a1626 89%)
            let horizontal = linear(Point::ORIGIN, Point::new(w, 0.0))
                .add_stop(0.0, iced::color!(0x030d1b, 250.0 / 255.0 * vis))
                .add_stop(0.46, iced::color!(0x041121, 242.0 / 255.0 * vis))
                .add_stop(0.68, iced::color!(0x071729, 181.0 / 255.0 * vis))
                .add_stop(0.89, iced::color!(0x010a16, 38.0 / 255.0 * vis))
                .add_stop(1.0, iced::color!(0x010a16, 38.0 / 255.0 * vis));
            // linear-gradient(0deg, #020b19d6 0%, transparent 40%)
            let vertical = linear(Point::new(0.0, h), Point::new(0.0, h * 0.60))
                .add_stop(0.0, iced::color!(0x020b19, 214.0 / 255.0 * vis))
                .add_stop(1.0, iced::color!(0x020b19, 0.0));
            frame.fill_rectangle(Point::ORIGIN, bounds.size(), horizontal);
            frame.fill_rectangle(Point::ORIGIN, bounds.size(), vertical);
            frame.draw_image(
                Rectangle::with_size(bounds.size()),
                iced::advanced::image::Image::new(crate::panel::halftone_dots(bounds.size()))
                    .opacity(vis),
            );
        });
        vec![geom]
    }
}

pub(crate) fn search_rule_widget<'a, M: 'static>(
    accent: Color,
    typing: Option<f32>,
    s: f32,
    gpu_aa: bool,
    height: f32,
) -> Element<'a, M> {
    if gpu_aa {
        iced::widget::shader::Shader::new(crate::plate_shader::PlateProgram {
            color: accent,
            s,
            inset: 0.0,
            line: 3.0 * s,
            alpha: accent.a,
            border: 0.0,
            slice: typing.unwrap_or(0.0),
            edge: 0.0,
            brightness: 1.0,
            active: false,
            mode: crate::plate_shader::Mode::SearchRule,
        })
        .width(Fill)
        .height(height + 6.0 * s)
        .into()
    } else {
        Canvas::new(SearchRule { accent, typing, s })
            .width(Fill)
            .height(height + 6.0 * s)
            .into()
    }
}

struct SearchRule {
    accent: Color,
    typing: Option<f32>,
    s: f32,
}

impl<M> canvas::Program<M> for SearchRule {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let line_h = 3.0 * self.s;
        let rule_y = h - 6.0 * self.s - line_h;

        // Bottom 3px cyan rule
        frame.fill_rectangle(Point::new(0.0, rule_y), Size::new(w, line_h), self.accent);

        // Typing glint along bottom rule
        if let Some(t) = self.typing {
            let glint_w = w * 0.36;
            let gx = t * (w * 0.9);
            let alpha = (1.0 - t) * 0.95;
            let grad =
                canvas::gradient::Linear::new(Point::new(gx, 0.0), Point::new(gx + glint_w, 0.0))
                    .add_stop(0.0, Color::TRANSPARENT)
                    .add_stop(
                        0.5,
                        Color {
                            a: alpha,
                            ..Color::WHITE
                        },
                    )
                    .add_stop(1.0, Color::TRANSPARENT);
            frame.fill_rectangle(Point::new(gx, rule_y), Size::new(glint_w, line_h), grad);
        }

        // 3 oblique speed marks at 31° on right end of the rule
        draw_speed_marks(
            &mut frame,
            w - 72.0 * self.s,
            rule_y + line_h - 3.0 * self.s,
            72.0 * self.s,
            8.0 * self.s,
            self.accent,
            self.s,
        );

        vec![frame.into_geometry()]
    }
}

struct SkewBox {
    inset: f32,
    fill: Color,
    border: Color,
    border_width: f32,
    top_accent: Option<Color>,
    shadow_offset: Vector,
    shadow_color: Color,
    echo_color: Option<Color>,
    ink_outline: bool,
    speed_marks: bool,
    speed_color: Color,
    glint: Option<f32>,
    edge_glint: Option<f32>,
    activating: Option<f32>,
    alpha: f32,
}

fn para_path(x: f32, y: f32, w: f32, h: f32) -> canvas::Path {
    let lean = h * LEAN;
    canvas::Path::new(|b| {
        b.move_to(Point::new(x + lean, y));
        b.line_to(Point::new(x + w, y));
        b.line_to(Point::new(x + w - lean, y + h));
        b.line_to(Point::new(x, y + h));
        b.close();
    })
}

fn draw_speed_marks(
    frame: &mut canvas::Frame,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: Color,
    s: f32,
) {
    let ink = iced::color!(0x030b17);
    let lean = h * TAN31;
    let band = |x0: f32, x1: f32, dx: f32, dy: f32| {
        canvas::Path::new(|b| {
            b.move_to(Point::new(x + x0 * w + lean + dx, y + dy));
            b.line_to(Point::new(x + x1 * w + lean + dx, y + dy));
            b.line_to(Point::new(x + x1 * w + dx, y + h + dy));
            b.line_to(Point::new(x + x0 * w + dx, y + h + dy));
            b.close();
        })
    };
    // Ink shadow + gaps
    frame.fill(&band(0.07, 1.0, 2.0 * s, 2.0 * s), ink);
    frame.fill(&band(0.11, 0.15, 0.0, 0.0), ink);
    frame.fill(&band(0.23, 0.27, 0.0, 0.0), ink);
    for (a, b) in crate::motif::BANDS {
        frame.fill(&band(a, b, 0.0, 0.0), color);
    }
}

impl<M> canvas::Program<M> for SkewBox {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let inset = self.inset;
        let w = (bounds.width - 2.0 * inset).max(1.0);
        let h = (bounds.height - 2.0 * inset).max(1.0);
        let a = self.alpha.clamp(0.0, 1.0);
        if a <= 0.01 {
            return vec![];
        }
        let ink = iced::color!(0x030b17).scale_alpha(a);

        // Hard offset shadow
        if self.shadow_color.a > 0.0 && (self.shadow_offset.x != 0.0 || self.shadow_offset.y != 0.0)
        {
            frame.fill(
                &para_path(
                    inset + self.shadow_offset.x,
                    inset + self.shadow_offset.y,
                    w,
                    h,
                ),
                self.shadow_color.scale_alpha(a),
            );
        }

        // Cyan / green offset echo for selected / activating card
        if let Some(echo) = self.echo_color {
            let ex = self.shadow_offset.x * 0.57;
            let ey = self.shadow_offset.y * 0.57;
            frame.fill(
                &para_path(inset + ex, inset + ey, w, h),
                echo.scale_alpha(a),
            );
        }

        // 2px outer ink outline
        if self.ink_outline {
            frame.stroke(
                &para_path(inset, inset, w, h),
                canvas::Stroke::default()
                    .with_width(self.border_width + 4.0)
                    .with_color(ink),
            );
        }

        let main = para_path(inset, inset, w, h);
        if self.fill.a > 0.0 {
            frame.fill(&main, self.fill.scale_alpha(a));
        }

        // cardSlice (110deg cyan/white) & activateSlash (108deg green/white)
        if let Some(t) = self.activating {
            let sweep_x = inset - w * 0.35 + t * (w * 1.55);
            let sweep_w = w * 0.42;
            let lean = h * 0.325;
            let sheen = canvas::Path::new(|b| {
                b.move_to(Point::new(sweep_x + lean, inset));
                b.line_to(Point::new(sweep_x + sweep_w + lean, inset));
                b.line_to(Point::new(sweep_x + sweep_w, inset + h));
                b.line_to(Point::new(sweep_x, inset + h));
                b.close();
            });
            let fade = (1.0 - t) * a;
            let grad = canvas::gradient::Linear::new(
                Point::new(sweep_x, inset),
                Point::new(sweep_x + sweep_w, inset),
            )
            .add_stop(0.0, Color::TRANSPARENT)
            .add_stop(0.45, iced::color!(0x73f9bc, 0.44 * fade))
            .add_stop(0.56, iced::color!(0xeefaff, 0.56 * fade))
            .add_stop(1.0, Color::TRANSPARENT);
            frame.fill(&sheen, grad);
        } else if let Some(t) = self.glint {
            let sweep_x = inset - w * 0.35 + t * (w * 1.55);
            let sweep_w = w * 0.36;
            let lean = h * 0.364;
            let sheen = canvas::Path::new(|b| {
                b.move_to(Point::new(sweep_x + lean, inset));
                b.line_to(Point::new(sweep_x + sweep_w + lean, inset));
                b.line_to(Point::new(sweep_x + sweep_w, inset + h));
                b.line_to(Point::new(sweep_x, inset + h));
                b.close();
            });
            let fade = (1.0 - 0.8 * t) * a;
            let grad = canvas::gradient::Linear::new(
                Point::new(sweep_x, inset),
                Point::new(sweep_x + sweep_w, inset),
            )
            .add_stop(0.0, Color::TRANSPARENT)
            .add_stop(0.46, iced::color!(0x45faff, 0.24 * fade))
            .add_stop(0.55, iced::color!(0xeefaff, 0.32 * fade))
            .add_stop(1.0, Color::TRANSPARENT);
            frame.fill(&sheen, grad);
        }

        if self.border_width > 0.0 && self.border.a > 0.0 {
            frame.stroke(
                &main,
                canvas::Stroke::default()
                    .with_width(self.border_width)
                    .with_color(self.border.scale_alpha(a)),
            );
        }

        // drawEdge: 40% white top-edge glint sweeping 0 -> 185% (340ms)
        if let Some(t) = self.edge_glint {
            let lean = h * LEAN;
            let gw = w * 0.40;
            let gx = inset + lean + t * (w * 0.85);
            let peak = if t < 0.55 {
                t / 0.55
            } else {
                1.0 - (t - 0.55) / 0.45
            };
            let grad =
                canvas::gradient::Linear::new(Point::new(gx, inset), Point::new(gx + gw, inset))
                    .add_stop(0.0, Color::TRANSPARENT)
                    .add_stop(
                        0.5,
                        Color {
                            a: peak * a,
                            ..Color::WHITE
                        },
                    )
                    .add_stop(1.0, Color::TRANSPARENT);
            frame.fill_rectangle(Point::new(gx, inset), Size::new(gw, 3.0), grad);
        }

        if let Some(top_color) = self.top_accent {
            let lean = h * LEAN;
            let top_line = canvas::Path::line(
                Point::new(inset + lean, inset + 1.0),
                Point::new(inset + w, inset + 1.0),
            );
            frame.stroke(
                &top_line,
                canvas::Stroke::default()
                    .with_width(2.5)
                    .with_color(top_color.scale_alpha(a)),
            );
        }

        if self.speed_marks {
            let s = (h / CARD_HEIGHT).max(0.5);
            draw_speed_marks(
                &mut frame,
                inset + w - 86.0 * s,
                inset - 5.0 * s,
                66.0 * s,
                8.0 * s,
                self.speed_color.scale_alpha(a),
                s,
            );
        }

        vec![frame.into_geometry()]
    }
}

struct VectorIcon {
    kind: PanelIcon,
    color: Color,
}

fn icon_widget<'a, M: 'a>(
    kind: PanelIcon,
    color: Color,
    side: f32,
    gpu_aa: bool,
) -> Element<'a, M> {
    if gpu_aa {
        let key = 0x504E_4C49_0000_0000_u64 | (kind as u64);
        return crate::icon_raster::icon_widget(key, side, color, |pm, px| {
            draw_panel_icon_tiny_skia(pm, kind, px);
        });
    }
    Canvas::new(VectorIcon { kind, color })
        .width(side)
        .height(side)
        .into()
}

fn draw_panel_icon_tiny_skia(pm: &mut tiny_skia::Pixmap, kind: PanelIcon, px: f32) {
    use tiny_skia::{LineCap, LineJoin, PathBuilder, Transform};

    match kind {
        PanelIcon::Globe => return crate::motif::draw_tiny_skia(pm, crate::motif::Icon::Globe, px),
        PanelIcon::CodeXml => {
            return crate::motif::draw_tiny_skia(pm, crate::motif::Icon::Code, px);
        }
        PanelIcon::FlaskConical => {
            return crate::motif::draw_tiny_skia(pm, crate::motif::Icon::Flask, px);
        }
        PanelIcon::MessagesSquare => {
            return crate::motif::draw_tiny_skia(pm, crate::motif::Icon::Messages, px);
        }
        PanelIcon::SquareTerminal => {
            return crate::motif::draw_tiny_skia(pm, crate::motif::Icon::Terminal, px);
        }
        _ => {}
    }

    let u = px / 24.0;
    let mut pb = PathBuilder::new();
    match kind {
        PanelIcon::Terminal => {
            pb.move_to(4.0 * u, 17.0 * u);
            pb.line_to(10.0 * u, 11.0 * u);
            pb.line_to(4.0 * u, 5.0 * u);
            crate::icon_raster::push_line(&mut pb, 12.0 * u, 19.0 * u, 20.0 * u, 19.0 * u);
        }
        PanelIcon::Folder => {
            crate::icon_raster::push_polygon(
                &mut pb,
                &[
                    (2.0 * u, 5.0 * u),
                    (9.0 * u, 5.0 * u),
                    (11.0 * u, 7.5 * u),
                    (22.0 * u, 7.5 * u),
                    (22.0 * u, 19.5 * u),
                    (2.0 * u, 19.5 * u),
                ],
            );
        }
        PanelIcon::SlidersHorizontal => {
            for (x0, y0, x1, y1) in [
                (3.0, 5.0, 10.0, 5.0),
                (14.0, 5.0, 21.0, 5.0),
                (14.0, 3.0, 14.0, 7.0),
                (3.0, 12.0, 8.0, 12.0),
                (12.0, 12.0, 21.0, 12.0),
                (8.0, 10.0, 8.0, 14.0),
                (3.0, 19.0, 12.0, 19.0),
                (16.0, 19.0, 21.0, 19.0),
                (16.0, 17.0, 16.0, 21.0),
            ] {
                crate::icon_raster::push_line(&mut pb, x0 * u, y0 * u, x1 * u, y1 * u);
            }
        }
        PanelIcon::Music => {
            pb.move_to(9.0 * u, 18.0 * u);
            pb.line_to(9.0 * u, 6.0 * u);
            pb.line_to(21.0 * u, 3.0 * u);
            pb.line_to(21.0 * u, 15.0 * u);
            pb.push_circle(6.5 * u, 18.5 * u, 2.5 * u);
            pb.push_circle(18.5 * u, 15.5 * u, 2.5 * u);
        }
        PanelIcon::Image => {
            crate::icon_raster::push_rect(&mut pb, 3.0 * u, 3.0 * u, 18.0 * u, 18.0 * u);
            pb.push_circle(9.0 * u, 9.0 * u, 2.0 * u);
            pb.move_to(21.0 * u, 15.0 * u);
            pb.line_to(16.0 * u, 10.0 * u);
            pb.line_to(6.0 * u, 21.0 * u);
        }
        PanelIcon::BookOpen => {
            crate::icon_raster::push_line(&mut pb, 12.0 * u, 5.0 * u, 12.0 * u, 20.0 * u);
            crate::icon_raster::push_polygon(
                &mut pb,
                &[
                    (2.0 * u, 4.0 * u),
                    (9.0 * u, 4.0 * u),
                    (12.0 * u, 6.0 * u),
                    (15.0 * u, 4.0 * u),
                    (22.0 * u, 4.0 * u),
                    (22.0 * u, 18.0 * u),
                    (15.0 * u, 18.0 * u),
                    (12.0 * u, 20.0 * u),
                    (9.0 * u, 18.0 * u),
                    (2.0 * u, 18.0 * u),
                ],
            );
        }
        PanelIcon::Cpu => {
            crate::icon_raster::push_rect(&mut pb, 5.0 * u, 5.0 * u, 14.0 * u, 14.0 * u);
            crate::icon_raster::push_rect(&mut pb, 9.0 * u, 9.0 * u, 6.0 * u, 6.0 * u);
            for v in [8.0, 12.0, 16.0] {
                crate::icon_raster::push_line(&mut pb, v * u, 2.0 * u, v * u, 5.0 * u);
                crate::icon_raster::push_line(&mut pb, v * u, 19.0 * u, v * u, 22.0 * u);
                crate::icon_raster::push_line(&mut pb, 2.0 * u, v * u, 5.0 * u, v * u);
                crate::icon_raster::push_line(&mut pb, 19.0 * u, v * u, 22.0 * u, v * u);
            }
        }
        PanelIcon::GitBranch => {
            crate::icon_raster::push_line(&mut pb, 6.0 * u, 3.0 * u, 6.0 * u, 15.0 * u);
            pb.push_circle(18.0 * u, 6.0 * u, 3.0 * u);
            pb.push_circle(6.0 * u, 18.0 * u, 3.0 * u);
            pb.move_to(18.0 * u, 9.0 * u);
            pb.quad_to(18.0 * u, 15.0 * u, 9.0 * u, 18.0 * u);
        }
        PanelIcon::Layers => {
            crate::icon_raster::push_polygon(
                &mut pb,
                &[
                    (12.0 * u, 3.0 * u),
                    (21.0 * u, 7.5 * u),
                    (12.0 * u, 12.0 * u),
                    (3.0 * u, 7.5 * u),
                ],
            );
            pb.move_to(3.0 * u, 12.5 * u);
            pb.line_to(12.0 * u, 17.0 * u);
            pb.line_to(21.0 * u, 12.5 * u);
            pb.move_to(3.0 * u, 17.0 * u);
            pb.line_to(12.0 * u, 21.5 * u);
            pb.line_to(21.0 * u, 17.0 * u);
        }
        PanelIcon::FolderGit2 => {
            pb.move_to(9.0 * u, 20.0 * u);
            pb.line_to(3.0 * u, 20.0 * u);
            pb.line_to(3.0 * u, 5.0 * u);
            pb.line_to(9.0 * u, 5.0 * u);
            pb.line_to(11.0 * u, 7.5 * u);
            pb.line_to(21.0 * u, 7.5 * u);
            pb.line_to(21.0 * u, 13.0 * u);
            pb.push_circle(13.0 * u, 13.0 * u, 2.0 * u);
            pb.push_circle(19.0 * u, 19.0 * u, 2.0 * u);
            crate::icon_raster::push_line(&mut pb, 13.0 * u, 15.0 * u, 13.0 * u, 21.0 * u);
            pb.move_to(13.0 * u, 15.0 * u);
            pb.quad_to(13.0 * u, 19.0 * u, 17.0 * u, 19.0 * u);
        }
        PanelIcon::Command => {
            crate::icon_raster::push_rect(&mut pb, 9.0 * u, 9.0 * u, 6.0 * u, 6.0 * u);
            pb.push_circle(6.5 * u, 6.5 * u, 2.5 * u);
            pb.push_circle(17.5 * u, 6.5 * u, 2.5 * u);
            pb.push_circle(6.5 * u, 17.5 * u, 2.5 * u);
            pb.push_circle(17.5 * u, 17.5 * u, 2.5 * u);
        }
        PanelIcon::Search => {
            pb.push_circle(11.0 * u, 11.0 * u, 7.5 * u);
            crate::icon_raster::push_line(&mut pb, 16.5 * u, 16.5 * u, 21.0 * u, 21.0 * u);
        }
        PanelIcon::SearchX => {
            pb.push_circle(11.0 * u, 11.0 * u, 7.5 * u);
            crate::icon_raster::push_line(&mut pb, 16.5 * u, 16.5 * u, 21.0 * u, 21.0 * u);
            crate::icon_raster::push_line(&mut pb, 8.5 * u, 8.5 * u, 13.5 * u, 13.5 * u);
            crate::icon_raster::push_line(&mut pb, 13.5 * u, 8.5 * u, 8.5 * u, 13.5 * u);
        }
        PanelIcon::RotateCcw => {
            pb.move_to(3.0 * u, 4.0 * u);
            pb.line_to(3.0 * u, 9.0 * u);
            pb.line_to(8.0 * u, 9.0 * u);
            pb.move_to(3.5 * u, 9.0 * u);
            pb.quad_to(7.0 * u, 3.0 * u, 14.0 * u, 4.0 * u);
            pb.quad_to(21.0 * u, 6.0 * u, 20.0 * u, 14.0 * u);
            pb.quad_to(18.0 * u, 21.0 * u, 11.0 * u, 20.5 * u);
            pb.quad_to(5.0 * u, 20.0 * u, 4.0 * u, 14.5 * u);
        }
        PanelIcon::Close => {
            crate::icon_raster::push_line(&mut pb, 6.0 * u, 6.0 * u, 18.0 * u, 18.0 * u);
            crate::icon_raster::push_line(&mut pb, 18.0 * u, 6.0 * u, 6.0 * u, 18.0 * u);
        }
        PanelIcon::CornerDownLeft => {
            pb.move_to(20.0 * u, 4.0 * u);
            pb.line_to(20.0 * u, 13.0 * u);
            pb.line_to(5.0 * u, 13.0 * u);
            pb.move_to(10.0 * u, 8.0 * u);
            pb.line_to(5.0 * u, 13.0 * u);
            pb.line_to(10.0 * u, 18.0 * u);
        }
        PanelIcon::ArrowUp => {
            crate::icon_raster::push_line(&mut pb, 12.0 * u, 19.0 * u, 12.0 * u, 5.0 * u);
            pb.move_to(6.0 * u, 11.0 * u);
            pb.line_to(12.0 * u, 5.0 * u);
            pb.line_to(18.0 * u, 11.0 * u);
        }
        PanelIcon::ArrowDown => {
            crate::icon_raster::push_line(&mut pb, 12.0 * u, 5.0 * u, 12.0 * u, 19.0 * u);
            pb.move_to(6.0 * u, 13.0 * u);
            pb.line_to(12.0 * u, 19.0 * u);
            pb.line_to(18.0 * u, 13.0 * u);
        }
        PanelIcon::AppWindow => {
            crate::icon_raster::push_rect(&mut pb, 2.0 * u, 4.0 * u, 20.0 * u, 16.0 * u);
            crate::icon_raster::push_line(&mut pb, 2.0 * u, 9.0 * u, 22.0 * u, 9.0 * u);
            crate::icon_raster::push_line(&mut pb, 6.0 * u, 6.5 * u, 7.0 * u, 6.5 * u);
            crate::icon_raster::push_line(&mut pb, 10.0 * u, 6.5 * u, 11.0 * u, 6.5 * u);
        }
        PanelIcon::Box => {
            crate::icon_raster::push_polygon(
                &mut pb,
                &[
                    (12.0 * u, 2.5 * u),
                    (21.0 * u, 7.0 * u),
                    (21.0 * u, 17.0 * u),
                    (12.0 * u, 21.5 * u),
                    (3.0 * u, 17.0 * u),
                    (3.0 * u, 7.0 * u),
                ],
            );
            pb.move_to(3.0 * u, 7.0 * u);
            pb.line_to(12.0 * u, 12.0 * u);
            pb.line_to(21.0 * u, 7.0 * u);
            crate::icon_raster::push_line(&mut pb, 12.0 * u, 12.0 * u, 12.0 * u, 21.5 * u);
        }
        PanelIcon::Globe
        | PanelIcon::CodeXml
        | PanelIcon::FlaskConical
        | PanelIcon::MessagesSquare
        | PanelIcon::SquareTerminal => {}
    }
    if let Some(path) = pb.finish() {
        crate::icon_raster::stroke_path(
            pm,
            &path,
            2.0 * u,
            LineCap::Butt,
            LineJoin::Miter,
            Transform::identity(),
        );
    }
}

impl<M> canvas::Program<M> for VectorIcon {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        draw_panel_icon(&mut frame, self.kind, self.color);
        vec![frame.into_geometry()]
    }
}

fn draw_panel_icon(frame: &mut canvas::Frame, kind: PanelIcon, color: Color) {
    let side = frame.width().min(frame.height()).max(1.0);
    let u = side / 24.0;
    let p = |x: f32, y: f32| Point::new(x * u, y * u);
    let stroke = canvas::Stroke::default()
        .with_width(2.0 * u)
        .with_color(color);

    match kind {
        PanelIcon::Globe => crate::motif::icon(frame, crate::motif::Icon::Globe, color),
        PanelIcon::CodeXml => crate::motif::icon(frame, crate::motif::Icon::Code, color),
        PanelIcon::FlaskConical => crate::motif::icon(frame, crate::motif::Icon::Flask, color),
        PanelIcon::MessagesSquare => crate::motif::icon(frame, crate::motif::Icon::Messages, color),
        PanelIcon::SquareTerminal => crate::motif::icon(frame, crate::motif::Icon::Terminal, color),
        _ => {
            let path = canvas::Path::new(|b| match kind {
                PanelIcon::Terminal => {
                    b.move_to(p(4.0, 17.0));
                    b.line_to(p(10.0, 11.0));
                    b.line_to(p(4.0, 5.0));
                    b.move_to(p(12.0, 19.0));
                    b.line_to(p(20.0, 19.0));
                }
                PanelIcon::Folder => {
                    b.move_to(p(2.0, 5.0));
                    b.line_to(p(9.0, 5.0));
                    b.line_to(p(11.0, 7.5));
                    b.line_to(p(22.0, 7.5));
                    b.line_to(p(22.0, 19.5));
                    b.line_to(p(2.0, 19.5));
                    b.close();
                }
                PanelIcon::SlidersHorizontal => {
                    b.move_to(p(3.0, 5.0));
                    b.line_to(p(10.0, 5.0));
                    b.move_to(p(14.0, 5.0));
                    b.line_to(p(21.0, 5.0));
                    b.move_to(p(14.0, 3.0));
                    b.line_to(p(14.0, 7.0));
                    b.move_to(p(3.0, 12.0));
                    b.line_to(p(8.0, 12.0));
                    b.move_to(p(12.0, 12.0));
                    b.line_to(p(21.0, 12.0));
                    b.move_to(p(8.0, 10.0));
                    b.line_to(p(8.0, 14.0));
                    b.move_to(p(3.0, 19.0));
                    b.line_to(p(12.0, 19.0));
                    b.move_to(p(16.0, 19.0));
                    b.line_to(p(21.0, 19.0));
                    b.move_to(p(16.0, 17.0));
                    b.line_to(p(16.0, 21.0));
                }
                PanelIcon::Music => {
                    b.move_to(p(9.0, 18.0));
                    b.line_to(p(9.0, 6.0));
                    b.line_to(p(21.0, 3.0));
                    b.line_to(p(21.0, 15.0));
                    b.circle(p(6.5, 18.5), 2.5 * u);
                    b.circle(p(18.5, 15.5), 2.5 * u);
                }
                PanelIcon::Image => {
                    b.rectangle(p(3.0, 3.0), Size::new(18.0 * u, 18.0 * u));
                    b.circle(p(9.0, 9.0), 2.0 * u);
                    b.move_to(p(21.0, 15.0));
                    b.line_to(p(16.0, 10.0));
                    b.line_to(p(6.0, 21.0));
                }
                PanelIcon::BookOpen => {
                    b.move_to(p(12.0, 5.0));
                    b.line_to(p(12.0, 20.0));
                    b.move_to(p(2.0, 4.0));
                    b.line_to(p(9.0, 4.0));
                    b.line_to(p(12.0, 6.0));
                    b.line_to(p(15.0, 4.0));
                    b.line_to(p(22.0, 4.0));
                    b.line_to(p(22.0, 18.0));
                    b.line_to(p(15.0, 18.0));
                    b.line_to(p(12.0, 20.0));
                    b.line_to(p(9.0, 18.0));
                    b.line_to(p(2.0, 18.0));
                    b.close();
                }
                PanelIcon::Cpu => {
                    b.rectangle(p(5.0, 5.0), Size::new(14.0 * u, 14.0 * u));
                    b.rectangle(p(9.0, 9.0), Size::new(6.0 * u, 6.0 * u));
                    for v in [8.0, 12.0, 16.0] {
                        b.move_to(p(v, 2.0));
                        b.line_to(p(v, 5.0));
                        b.move_to(p(v, 19.0));
                        b.line_to(p(v, 22.0));
                        b.move_to(p(2.0, v));
                        b.line_to(p(5.0, v));
                        b.move_to(p(19.0, v));
                        b.line_to(p(22.0, v));
                    }
                }
                PanelIcon::GitBranch => {
                    b.move_to(p(6.0, 3.0));
                    b.line_to(p(6.0, 15.0));
                    b.circle(p(18.0, 6.0), 3.0 * u);
                    b.circle(p(6.0, 18.0), 3.0 * u);
                    b.move_to(p(18.0, 9.0));
                    b.quadratic_curve_to(p(18.0, 15.0), p(9.0, 18.0));
                }
                PanelIcon::Layers => {
                    b.move_to(p(12.0, 3.0));
                    b.line_to(p(21.0, 7.5));
                    b.line_to(p(12.0, 12.0));
                    b.line_to(p(3.0, 7.5));
                    b.close();
                    b.move_to(p(3.0, 12.5));
                    b.line_to(p(12.0, 17.0));
                    b.line_to(p(21.0, 12.5));
                    b.move_to(p(3.0, 17.0));
                    b.line_to(p(12.0, 21.5));
                    b.line_to(p(21.0, 17.0));
                }
                PanelIcon::FolderGit2 => {
                    b.move_to(p(9.0, 20.0));
                    b.line_to(p(3.0, 20.0));
                    b.line_to(p(3.0, 5.0));
                    b.line_to(p(9.0, 5.0));
                    b.line_to(p(11.0, 7.5));
                    b.line_to(p(21.0, 7.5));
                    b.line_to(p(21.0, 13.0));
                    b.circle(p(13.0, 13.0), 2.0 * u);
                    b.circle(p(19.0, 19.0), 2.0 * u);
                    b.move_to(p(13.0, 15.0));
                    b.line_to(p(13.0, 21.0));
                    b.move_to(p(13.0, 15.0));
                    b.quadratic_curve_to(p(13.0, 19.0), p(17.0, 19.0));
                }
                PanelIcon::Command => {
                    b.rectangle(p(9.0, 9.0), Size::new(6.0 * u, 6.0 * u));
                    b.circle(p(6.5, 6.5), 2.5 * u);
                    b.circle(p(17.5, 6.5), 2.5 * u);
                    b.circle(p(6.5, 17.5), 2.5 * u);
                    b.circle(p(17.5, 17.5), 2.5 * u);
                }
                PanelIcon::Search => {
                    b.circle(p(11.0, 11.0), 7.5 * u);
                    b.move_to(p(16.5, 16.5));
                    b.line_to(p(21.0, 21.0));
                }
                PanelIcon::SearchX => {
                    b.circle(p(11.0, 11.0), 7.5 * u);
                    b.move_to(p(16.5, 16.5));
                    b.line_to(p(21.0, 21.0));
                    b.move_to(p(8.5, 8.5));
                    b.line_to(p(13.5, 13.5));
                    b.move_to(p(13.5, 8.5));
                    b.line_to(p(8.5, 13.5));
                }
                PanelIcon::RotateCcw => {
                    b.move_to(p(3.0, 4.0));
                    b.line_to(p(3.0, 9.0));
                    b.line_to(p(8.0, 9.0));
                    b.move_to(p(3.5, 9.0));
                    b.quadratic_curve_to(p(7.0, 3.0), p(14.0, 4.0));
                    b.quadratic_curve_to(p(21.0, 6.0), p(20.0, 14.0));
                    b.quadratic_curve_to(p(18.0, 21.0), p(11.0, 20.5));
                    b.quadratic_curve_to(p(5.0, 20.0), p(4.0, 14.5));
                }
                PanelIcon::Close => {
                    b.move_to(p(6.0, 6.0));
                    b.line_to(p(18.0, 18.0));
                    b.move_to(p(18.0, 6.0));
                    b.line_to(p(6.0, 18.0));
                }
                PanelIcon::CornerDownLeft => {
                    b.move_to(p(20.0, 4.0));
                    b.line_to(p(20.0, 13.0));
                    b.line_to(p(5.0, 13.0));
                    b.move_to(p(10.0, 8.0));
                    b.line_to(p(5.0, 13.0));
                    b.line_to(p(10.0, 18.0));
                }
                PanelIcon::ArrowUp => {
                    b.move_to(p(12.0, 19.0));
                    b.line_to(p(12.0, 5.0));
                    b.move_to(p(6.0, 11.0));
                    b.line_to(p(12.0, 5.0));
                    b.line_to(p(18.0, 11.0));
                }
                PanelIcon::ArrowDown => {
                    b.move_to(p(12.0, 5.0));
                    b.line_to(p(12.0, 19.0));
                    b.move_to(p(6.0, 13.0));
                    b.line_to(p(12.0, 19.0));
                    b.line_to(p(18.0, 13.0));
                }
                PanelIcon::AppWindow => {
                    b.rectangle(p(2.0, 4.0), Size::new(20.0 * u, 16.0 * u));
                    b.move_to(p(2.0, 9.0));
                    b.line_to(p(22.0, 9.0));
                    b.move_to(p(6.0, 6.5));
                    b.line_to(p(7.0, 6.5));
                    b.move_to(p(10.0, 6.5));
                    b.line_to(p(11.0, 6.5));
                }
                PanelIcon::Box => {
                    b.move_to(p(12.0, 2.5));
                    b.line_to(p(21.0, 7.0));
                    b.line_to(p(21.0, 17.0));
                    b.line_to(p(12.0, 21.5));
                    b.line_to(p(3.0, 17.0));
                    b.line_to(p(3.0, 7.0));
                    b.close();
                    b.move_to(p(3.0, 7.0));
                    b.line_to(p(12.0, 12.0));
                    b.line_to(p(21.0, 7.0));
                    b.move_to(p(12.0, 12.0));
                    b.line_to(p(12.0, 21.5));
                }
                _ => {}
            });
            frame.stroke(&path, stroke);
        }
    }
}

struct EmptyRail {
    color: Color,
    s: f32,
}

impl<M> canvas::Program<M> for EmptyRail {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let h = bounds.height;
        let w = 4.0 * self.s;
        let x0 = bounds.width - w - 2.0 * self.s;
        let lean = h * LEAN;
        let shadow_path = canvas::Path::new(|b| {
            b.move_to(Point::new(x0 - 3.0 * self.s, 3.0 * self.s));
            b.line_to(Point::new(x0 + w - 3.0 * self.s, 3.0 * self.s));
            b.line_to(Point::new(x0 + w - lean - 3.0 * self.s, h + 3.0 * self.s));
            b.line_to(Point::new(x0 - lean - 3.0 * self.s, h + 3.0 * self.s));
            b.close();
        });
        frame.fill(&shadow_path, iced::color!(0x030b17, 0.85));

        let rail_path = canvas::Path::new(|b| {
            b.move_to(Point::new(x0, 0.0));
            b.line_to(Point::new(x0 + w, 0.0));
            b.line_to(Point::new(x0 + w - lean, h));
            b.line_to(Point::new(x0 - lean, h));
            b.close();
        });
        let grad = canvas::gradient::Linear::new(Point::ORIGIN, Point::new(0.0, h))
            .add_stop(0.0, self.color)
            .add_stop(0.75, iced::color!(0x7192ab, 0.35))
            .add_stop(1.0, Color::TRANSPARENT);
        frame.fill(&rail_path, grad);
        vec![frame.into_geometry()]
    }
}

struct EmptyMarks {
    color: Color,
    s: f32,
}

impl<M> canvas::Program<M> for EmptyMarks {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        draw_speed_marks(
            &mut frame,
            0.0,
            0.0,
            bounds.width,
            7.0 * self.s,
            self.color,
            self.s,
        );
        vec![frame.into_geometry()]
    }
}

/// Barre de recherche ouverte sans conteneur, partagée avec le switcher de workspaces.
#[allow(clippy::too_many_arguments)]
pub(crate) fn open_search_bar<'a, M: Clone + 'static>(
    query: &str,
    placeholder: &str,
    count_label: String,
    typing_t: Option<f32>,
    d: &Design,
    s: f32,
    on_clear: M,
) -> Element<'a, M> {
    let height = 54.0 * s;
    let q = query.trim();

    let query_el: Element<'a, M> = if query.is_empty() {
        text(placeholder.to_uppercase())
            .font(d.display_font)
            .size(30.0 * s)
            .line_height(1.1)
            .color(d.frame_idle.scale_alpha(0.72))
            .into()
    } else {
        let up = query.to_uppercase();
        stack![
            container(
                text(up.clone())
                    .font(d.display_font)
                    .size(30.0 * s)
                    .line_height(1.1)
                    .color(iced::color!(0x030b17))
            )
            .padding(Padding {
                top: 3.0 * s,
                right: 0.0,
                bottom: 0.0,
                left: 3.0 * s,
            }),
            text(up)
                .font(d.display_font)
                .size(30.0 * s)
                .line_height(1.1)
                .color(d.text),
        ]
        .into()
    };

    let icon_scale = match typing_t {
        Some(p) if p < 0.45 => 1.0 + 0.2 * (p / 0.45),
        Some(p) => 1.2 - 0.2 * ((p - 0.45) / 0.55),
        None => 1.0,
    };

    let mut bar_row = row![
        container(icon_widget(
            PanelIcon::Search,
            d.accent,
            22.0 * s * icon_scale,
            d.gpu_aa,
        ))
        .width(24.0 * s)
        .height(24.0 * s)
        .center_x(24.0 * s)
        .center_y(24.0 * s),
        container(query_el).width(Fill).align_y(Alignment::Center),
    ]
    .spacing(12.0 * s)
    .align_y(Alignment::Center);

    if !q.is_empty() {
        let clear_w = 32.0 * s;
        let clear_h = 32.0 * s;
        let clear_box = stack![
            skew_plate(
                d.raised,
                d.frame_idle,
                1.0 * s,
                0.0,
                1.0,
                s,
                d.gpu_aa,
                clear_w,
                clear_h,
            ),
            container(icon_widget(PanelIcon::Close, d.muted, 15.0 * s, d.gpu_aa))
                .width(clear_w)
                .height(clear_h)
                .center_x(clear_w)
                .center_y(clear_h),
        ];
        bar_row = bar_row.push(
            mouse_area(clear_box)
                .interaction(iced::mouse::Interaction::Pointer)
                .on_press(on_clear),
        );
    }

    let char_w = 13.0 * s * 0.62;
    let pill_w = (count_label.chars().count() as f32 * char_w + 26.0 * s).max(48.0 * s);
    let pill_h = 13.0 * s + 14.0 * s;
    let pill_lift = typing_t.map(|p| 3.0 * s * (1.0 - p)).unwrap_or(0.0);
    let pill_border = if typing_t.is_some() {
        d.accent
    } else {
        iced::color!(0x3c5970)
    };
    let pill_fg = if typing_t.is_some() {
        d.accent
    } else {
        d.muted
    };
    let pill = container(
        stack![
            skew_plate(
                d.raised,
                pill_border,
                1.0 * s,
                0.0,
                1.0,
                s,
                d.gpu_aa,
                pill_w,
                pill_h,
            ),
            container(
                text(count_label)
                    .font(d.mono_font)
                    .size(13.0 * s)
                    .color(pill_fg)
            )
            .width(pill_w)
            .height(pill_h)
            .center_x(pill_w)
            .center_y(pill_h),
        ]
        .width(pill_w)
        .height(pill_h),
    )
    .padding(Padding {
        top: 0.0,
        right: 0.0,
        bottom: pill_lift,
        left: 0.0,
    });
    bar_row = bar_row.push(pill);

    let rule = search_rule_widget(d.accent, typing_t, s, d.gpu_aa, height);

    stack![
        rule,
        container(bar_row)
            .width(Fill)
            .height(height)
            .padding(Padding {
                top: 0.0,
                right: 4.0 * s,
                bottom: 6.0 * s,
                left: 0.0,
            })
            .align_y(Alignment::Center),
    ]
    .width(Fill)
    .height(height + 6.0 * s)
    .into()
}
