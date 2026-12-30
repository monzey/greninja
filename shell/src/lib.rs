//! État et compositions testables du shell ; connexions natives dans les adaptateurs.
pub mod wayland;

pub mod accessibility;
pub use greninja_ui::chrome;
pub use greninja_ui::edge_hint;
pub mod focus;
pub use greninja_ui::motif;
pub use greninja_ui::motion;
pub use greninja_ui::tokens;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub key: u32,
    pub name: String,
    pub scale: i32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfacePhase {
    Pending,
    Ready,
    Closing,
}
#[derive(Debug, Clone)]
pub struct BarSurface {
    pub output: Output,
    pub phase: SurfacePhase,
    pub height: u32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConnectionState {
    #[default]
    Disconnected,
    Connecting,
    Syncing,
    Ready,
}
/// A stable compositor identity, never a synthesized numeric ID for a named workspace.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WorkspaceId {
    Number(i64),
    Named(String),
}
impl From<i64> for WorkspaceId {
    fn from(id: i64) -> Self {
        Self::Number(id)
    }
}
impl PartialEq<i64> for WorkspaceId {
    fn eq(&self, id: &i64) -> bool {
        matches!(self,Self::Number(value) if value==id)
    }
}
impl std::fmt::Display for WorkspaceId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Number(id) => id.fmt(f),
            Self::Named(address) => address.fmt(f),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workspace {
    pub id: WorkspaceId,
    pub name: String,
    pub output: String,
}
/// A mapped ordinary window. Live thumbnails stay out of this lot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub workspace: WorkspaceId,
    pub title: String,
    pub class: String,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub generation: u64,
    pub workspaces: Vec<Workspace>,
    pub active: BTreeMap<String, WorkspaceId>,
    pub focused_output: Option<String>,
    pub windows: Vec<Window>,
}
/// Top owns the system panel. Left owns the workspace selector.
/// Bottom owns the application/workspace launcher.
/// Right owns the generic external panel (`panels.json` / `picker`).
/// The top-left corner belongs to the top edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Edge {
    Top,
    Left,
    Bottom,
    Right,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arm {
    pub output: u32,
    pub edge: Edge,
    pub at: u64,
}
/// Pointer and command gestures. They stay outside `apply` so an Engage
/// without a panel keeps the keyboard contract of the bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gesture {
    Enter { output: u32, edge: Edge, at: u64 },
    Leave { output: u32, edge: Edge },
    Click { output: u32, edge: Edge },
    Due { at: u64 },
    Open { output: u32, edge: Edge },
    Dismiss,
    Select { output: u32, workspace: WorkspaceId },
}
pub const EDGE_DELAY_MS: u64 = 120;
pub use greninja_ui::edge_hint::DEFAULT_TRIGGER_DELAY_MS;
pub const DEFAULT_TRIGGER_STRIP_PX: u32 = 1;

/// Physical monitor edge used for a mouse-hover panel trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerEdge {
    Top,
    Bottom,
    Left,
    Right,
    None,
}

impl TriggerEdge {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "top" | "haut" => Some(Self::Top),
            "bottom" | "bas" => Some(Self::Bottom),
            "left" | "gauche" => Some(Self::Left),
            "right" | "droite" => Some(Self::Right),
            "none" | "off" | "disabled" | "aucun" => Some(Self::None),
            _ => None,
        }
    }
}

/// Configurable mouse-edge triggers loaded from `~/.config/greninja/config.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggerConfig {
    pub delay_ms: u64,
    pub strip_px: u32,
    pub system_edge: TriggerEdge,
    pub spaces_edge: TriggerEdge,
}

impl Default for TriggerConfig {
    fn default() -> Self {
        Self {
            delay_ms: DEFAULT_TRIGGER_DELAY_MS,
            strip_px: DEFAULT_TRIGGER_STRIP_PX,
            system_edge: TriggerEdge::Top,
            spaces_edge: TriggerEdge::Bottom,
        }
    }
}

impl TriggerConfig {
    pub fn default_config_path() -> Option<std::path::PathBuf> {
        if let Some(cfg) = std::env::var_os("XDG_CONFIG_HOME").filter(|s| !s.is_empty()) {
            return Some(std::path::PathBuf::from(cfg).join("greninja/config.json"));
        }
        std::env::var_os("HOME")
            .filter(|s| !s.is_empty())
            .map(|home| std::path::PathBuf::from(home).join(".config/greninja/config.json"))
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let value: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        let obj = value
            .get("triggers")
            .and_then(serde_json::Value::as_object)
            .or_else(|| value.as_object())
            .ok_or_else(|| "Objet JSON attendu pour config.json".to_string())?;
        let mut cfg = Self::default();
        if let Some(ms) = obj.get("delay_ms").and_then(serde_json::Value::as_u64) {
            cfg.delay_ms = ms.min(5000);
        }
        if let Some(px) = obj.get("strip_px").and_then(serde_json::Value::as_u64) {
            cfg.strip_px = (px as u32).clamp(1, 32);
        }
        if let Some(raw) = obj.get("system_edge").and_then(serde_json::Value::as_str) {
            cfg.system_edge = TriggerEdge::parse(raw)
                .ok_or_else(|| format!("Bord system_edge invalide : {raw}"))?;
        }
        if let Some(raw) = obj.get("spaces_edge").and_then(serde_json::Value::as_str) {
            cfg.spaces_edge = TriggerEdge::parse(raw)
                .ok_or_else(|| format!("Bord spaces_edge invalide : {raw}"))?;
        }
        Ok(cfg)
    }

    pub fn load() -> Self {
        let Some(path) = Self::default_config_path() else {
            return Self::default();
        };
        let Ok(bytes) = std::fs::read(&path) else {
            return Self::default();
        };
        match Self::parse(&bytes) {
            Ok(cfg) => cfg,
            Err(err) => {
                eprintln!(
                    "greninja: {} invalide ({err}), défauts appliqués",
                    path.display()
                );
                Self::default()
            }
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Create(Output),
    Remove(u32),
    Resize {
        output: u32,
        height: u32,
    },
    Keyboard {
        output: u32,
        engaged: bool,
    },
    Activate {
        output: u32,
        workspace: WorkspaceId,
        generation: u64,
    },
    Panel {
        output: u32,
        edge: Edge,
        open: bool,
    },
}
#[derive(Debug, Clone)]
pub enum Event {
    Outputs(Vec<Output>),
    SurfaceReady(u32),
    Snapshot(Snapshot),
    Syncing,
    Rejected(String),
    IpcLost(String),
    Activate { output: u32, workspace: WorkspaceId },
    Engage(u32),
    Release,
    Quit,
}
#[derive(Debug, Default)]
pub struct ShellState {
    pub surfaces: BTreeMap<u32, BarSurface>,
    pub connection: ConnectionState,
    pub generation: u64,
    pub snapshot: Snapshot,
    pub engaged: Option<u32>,
    pub focused_workspace: Option<(u32, WorkspaceId)>,
    pub diagnostic: Option<String>,
    pub pending: Option<(u32, WorkspaceId)>,
    pub arm: Option<Arm>,
    pub panel: Option<(u32, Edge)>,
    /// Suppresses a hover reopen until the pointer leaves that edge.
    pub hold: Option<(u32, Edge)>,
    pub pending_session: Option<(u32, system::SessionAction)>,
    pub session_error: Option<String>,
    pub spaces_query: String,
    pub spaces_scroll: f32,
    pub disks_scroll: f32,
    pub focused_disk: Option<usize>,
    pub focused_metric: Option<usize>,
}
impl ShellState {
    /// A second activation consumes the request, including for the lock action.
    pub fn activate_session(
        &mut self,
        output: u32,
        action: system::SessionAction,
        elapsed: std::time::Duration,
    ) -> bool {
        if self.panel != Some((output, Edge::Top)) {
            return false;
        }
        self.expire_session(elapsed);
        self.session_error = None;
        if self.pending_session.take() == Some((output, action)) {
            return true;
        }
        self.pending_session = Some((output, action));
        false
    }
    pub fn expire_session(&mut self, elapsed: std::time::Duration) -> bool {
        elapsed >= std::time::Duration::from_secs(4) && self.pending_session.take().is_some()
    }

    pub fn apply(&mut self, event: Event, height: u32) -> Vec<Effect> {
        let mut effects = vec![];
        match event {
            Event::Outputs(outputs) => {
                let incoming: BTreeMap<_, _> = outputs.into_iter().map(|o| (o.key, o)).collect();
                let removed: Vec<_> = self
                    .surfaces
                    .keys()
                    .filter(|key| !incoming.contains_key(key))
                    .copied()
                    .collect();
                for key in removed {
                    if self.engaged == Some(key) {
                        self.engaged = None;
                        effects.push(Effect::Keyboard {
                            output: key,
                            engaged: false,
                        });
                    }
                    if self
                        .pending
                        .as_ref()
                        .is_some_and(|(output, _)| *output == key)
                    {
                        self.pending = None;
                    }
                    if self
                        .focused_workspace
                        .as_ref()
                        .is_some_and(|(output, _)| *output == key)
                    {
                        self.focused_workspace = None;
                    }
                    if self.arm.is_some_and(|arm| arm.output == key) {
                        self.arm = None;
                    }
                    if self.hold.is_some_and(|(output, _)| output == key) {
                        self.hold = None;
                    }
                    if self.panel.is_some_and(|(output, _)| output == key) {
                        self.panel = None;
                    }
                    if self
                        .pending_session
                        .is_some_and(|(output, _)| output == key)
                    {
                        self.pending_session = None;
                        self.session_error = None;
                    }
                    self.surfaces.remove(&key);
                    effects.push(Effect::Remove(key));
                }
                for output in incoming.into_values() {
                    if let Some(surface) = self.surfaces.get_mut(&output.key)
                        && surface.output != output
                    {
                        surface.output = output.clone();
                        surface.height = height;
                        effects.push(Effect::Resize {
                            output: output.key,
                            height,
                        });
                    }
                    if let std::collections::btree_map::Entry::Vacant(entry) =
                        self.surfaces.entry(output.key)
                    {
                        entry.insert(BarSurface {
                            output: output.clone(),
                            height,
                            phase: SurfacePhase::Pending,
                        });
                        effects.push(Effect::Create(output));
                    }
                }
            }
            Event::SurfaceReady(key) => {
                if let Some(surface) = self.surfaces.get_mut(&key) {
                    surface.phase = SurfacePhase::Ready;
                }
            }
            Event::Quit => {
                for key in self.surfaces.keys() {
                    effects.push(Effect::Remove(*key));
                }
                self.surfaces.clear();
                self.engaged = None;
                self.panel = None;
                self.arm = None;
                self.hold = None;
                self.pending_session = None;
                self.session_error = None;
                self.spaces_query.clear();
                self.spaces_scroll = 0.0;
            }
            Event::Syncing => {
                if self.connection != ConnectionState::Ready {
                    self.connection = ConnectionState::Syncing;
                }
            }
            Event::Snapshot(snapshot) => {
                if snapshot.generation < self.generation {
                    return effects;
                }
                let previous_focus = self.focused_workspace.clone();
                let previous_index = previous_focus
                    .as_ref()
                    .and_then(|(_, id)| self.snapshot.workspaces.iter().position(|w| &w.id == id))
                    .unwrap_or(0);
                self.generation = snapshot.generation;
                self.snapshot = snapshot;
                self.connection = ConnectionState::Ready;
                self.diagnostic = None;
                if let Some((output, id)) = previous_focus
                    && self.surfaces.contains_key(&output)
                {
                    let ids: Vec<_> = self
                        .snapshot
                        .workspaces
                        .iter()
                        .map(|w| w.id.clone())
                        .collect();
                    if !ids.contains(&id) {
                        self.focused_workspace = ids
                            .get(previous_index.min(ids.len().saturating_sub(1)))
                            .map(|id| (output, id.clone()));
                        if ids.is_empty() && self.engaged == Some(output) {
                            let keeps_open = matches!(
                                self.panel,
                                Some((key, Edge::Top | Edge::Bottom | Edge::Right)) if key == output
                            );
                            if !keeps_open {
                                if let Some((key, edge)) =
                                    self.panel.take().filter(|(key, _)| *key == output)
                                {
                                    effects.push(Effect::Panel {
                                        output: key,
                                        edge,
                                        open: false,
                                    });
                                }
                                self.engaged = None;
                                effects.push(Effect::Keyboard {
                                    output,
                                    engaged: false,
                                });
                            }
                        }
                    }
                }
                if let Some((_, id)) = self.pending.as_ref()
                    && !self.snapshot.workspaces.iter().any(|w| &w.id == id)
                {
                    self.pending = None;
                    self.diagnostic = Some("Espace disparu avant confirmation".into());
                }
                if let Some((_, id)) = self.pending.as_ref()
                    && self.snapshot.active.values().any(|active| active == id)
                {
                    self.pending = None;
                }
            }
            Event::IpcLost(error) => {
                self.generation += 1;
                self.connection = ConnectionState::Disconnected;
                self.pending = None;
                self.diagnostic = Some(error);
            }
            Event::Rejected(error) => {
                self.pending = None;
                self.diagnostic = Some(error);
            }
            Event::Activate { output, workspace } => {
                if self.pending.is_none()
                    && self.available(output)
                    && self.snapshot.workspaces.iter().any(|w| w.id == workspace)
                {
                    self.pending = Some((output, workspace.clone()));
                    effects.push(Effect::Activate {
                        output,
                        workspace,
                        generation: self.generation,
                    });
                    if self.panel.is_some() {
                        effects.extend(self.close_panel());
                    }
                }
            }
            Event::Engage(output) => {
                if self.available(output) {
                    if let Some(previous) = self.engaged.take() {
                        effects.push(Effect::Keyboard {
                            output: previous,
                            engaged: false,
                        });
                    }
                    self.engaged = Some(output);
                    effects.push(Effect::Keyboard {
                        output,
                        engaged: true,
                    });
                }
            }
            Event::Release => {
                self.focused_workspace = None;
                if let Some(output) = self.engaged.take() {
                    effects.push(Effect::Keyboard {
                        output,
                        engaged: false,
                    });
                }
            }
        }
        effects
    }
    pub fn gesture(&mut self, gesture: Gesture) -> Vec<Effect> {
        match gesture {
            Gesture::Enter { output, edge, at } => {
                if self.panel.is_some()
                    || self.hold == Some((output, edge))
                    || !self.surfaces.contains_key(&output)
                {
                    return vec![];
                }
                self.arm = Some(Arm { output, edge, at });
                vec![]
            }
            Gesture::Leave { output, edge } => {
                if self.hold == Some((output, edge)) {
                    self.hold = None;
                }
                if self
                    .arm
                    .is_some_and(|arm| arm.output == output && arm.edge == edge)
                {
                    self.arm = None;
                }
                vec![]
            }
            Gesture::Click { output, edge } => {
                self.arm = None;
                if self.panel.is_some() || !self.surfaces.contains_key(&output) {
                    return vec![];
                }
                self.hold = None;
                self.open_panel(output, edge)
            }
            Gesture::Due { at } => {
                let Some(arm) = self.arm else {
                    return vec![];
                };
                if arm.at != at || self.panel.is_some() {
                    return vec![];
                }
                self.arm = None;
                self.open_panel(arm.output, arm.edge)
            }
            Gesture::Open { output, edge } => {
                self.arm = None;
                self.hold = None;
                if self.panel == Some((output, edge)) && self.engaged == Some(output) {
                    return vec![];
                }
                self.open_panel(output, edge)
            }
            Gesture::Dismiss => self.close_panel(),
            Gesture::Select { output, workspace } => {
                let known = self.surfaces.contains_key(&output)
                    && self
                        .snapshot
                        .workspaces
                        .iter()
                        .any(|workspace_item| workspace_item.id == workspace);
                if known {
                    self.focused_workspace = Some((output, workspace));
                }
                vec![]
            }
        }
    }
    fn open_panel(&mut self, output: u32, edge: Edge) -> Vec<Effect> {
        if !self.surfaces.contains_key(&output) {
            return vec![];
        }
        let mut effects = Vec::new();
        let switched = self
            .panel
            .take()
            .filter(|(previous, previous_edge)| (*previous, *previous_edge) != (output, edge));
        if let Some((previous, previous_edge)) = switched {
            effects.push(Effect::Panel {
                output: previous,
                edge: previous_edge,
                open: false,
            });
            if previous != output && self.engaged == Some(previous) {
                self.engaged = None;
                effects.push(Effect::Keyboard {
                    output: previous,
                    engaged: false,
                });
            }
        }
        self.panel = Some((output, edge));
        self.pending_session = None;
        self.session_error = None;
        self.spaces_query.clear();
        self.spaces_scroll = 0.0;
        self.disks_scroll = 0.0;
        self.focused_disk = None;
        self.focused_metric = None;
        self.hold = None;
        if edge == Edge::Left {
            let initial = self
                .surfaces
                .get(&output)
                .and_then(|s| self.snapshot.active.get(&s.output.name))
                .filter(|id| self.snapshot.workspaces.iter().any(|w| &w.id == *id))
                .cloned()
                .or_else(|| self.snapshot.workspaces.first().map(|w| w.id.clone()));
            self.focused_workspace = initial.map(|id| (output, id));
        }
        effects.push(Effect::Panel {
            output,
            edge,
            open: true,
        });
        if self.engaged != Some(output)
            && let Some(previous) = self.engaged.take()
        {
            effects.push(Effect::Keyboard {
                output: previous,
                engaged: false,
            });
        }
        self.engaged = Some(output);
        effects.push(Effect::Keyboard {
            output,
            engaged: true,
        });
        effects
    }
    fn close_panel(&mut self) -> Vec<Effect> {
        self.arm = None;
        self.pending_session = None;
        self.session_error = None;
        self.spaces_query.clear();
        self.spaces_scroll = 0.0;
        self.disks_scroll = 0.0;
        self.focused_disk = None;
        self.focused_metric = None;
        let mut effects = Vec::new();
        if let Some((output, edge)) = self.panel.take() {
            self.hold = Some((output, edge));
            effects.push(Effect::Panel {
                output,
                edge,
                open: false,
            });
        }
        self.focused_workspace = None;
        if let Some(output) = self.engaged.take() {
            effects.push(Effect::Keyboard {
                output,
                engaged: false,
            });
        }
        effects
    }
    pub fn available(&self, key: u32) -> bool {
        self.connection == ConnectionState::Ready
            && self.surfaces.get(&key).is_some_and(|s| {
                self.snapshot.active.contains_key(&s.output.name)
                    && self
                        .snapshot
                        .workspaces
                        .iter()
                        .any(|w| w.output == s.output.name)
            })
    }

    pub fn filtered_workspaces(&self, output: u32) -> Vec<&Workspace> {
        if !self.surfaces.contains_key(&output) {
            return Vec::new();
        }
        let needle = self.spaces_query.trim().to_lowercase();
        self.snapshot
            .workspaces
            .iter()
            .filter(|w| {
                if needle.is_empty() {
                    return true;
                }
                if w.name.to_lowercase().contains(&needle)
                    || w.id.to_string().to_lowercase().contains(&needle)
                {
                    return true;
                }
                self.snapshot.windows.iter().any(|win| {
                    win.workspace == w.id
                        && (win.title.to_lowercase().contains(&needle)
                            || win.class.to_lowercase().contains(&needle))
                })
            })
            .collect()
    }

    /// Scroll horizontal anticipé pour le switcher de workspaces (partagé avec le rail disques).
    pub fn ensure_spaces_look_ahead(&mut self, output: u32, track: &panel::SpacesTrack) {
        let items = self.filtered_workspaces(output);
        if items.is_empty() {
            self.spaces_scroll = 0.0;
            return;
        }
        let selected_idx = self
            .focused_workspace
            .as_ref()
            .filter(|(k, _)| *k == output)
            .and_then(|(_, id)| items.iter().position(|w| &w.id == id))
            .unwrap_or(0);
        self.spaces_scroll = greninja_ui::panel_motion::look_ahead_scroll(
            self.spaces_scroll,
            selected_idx,
            track.step,
            track.card_w,
            track.viewport,
            track.max_scroll(),
            1.65,
            1.15,
        );
    }

    /// Scroll horizontal anticipé pour le rail disques du panneau Système.
    pub fn ensure_disks_look_ahead(&mut self, track: &panel::DisksTrack) {
        let Some(selected_idx) = self.focused_disk else {
            return;
        };
        if track.count == 0 {
            self.disks_scroll = 0.0;
            return;
        }
        self.disks_scroll = greninja_ui::panel_motion::look_ahead_scroll(
            self.disks_scroll,
            selected_idx.min(track.count - 1),
            track.step,
            track.card_w,
            track.viewport,
            track.max_scroll(),
            0.78,
            0.65,
        );
    }
}
pub mod bar;
pub mod card_panel;
pub mod clock;
pub mod control;
pub mod hyprland;
pub use greninja_ui::icon_raster;
pub use greninja_ui::icons;
pub mod launcher;
pub use greninja_ui::ligne;
pub mod loader;
pub mod lock;
pub mod notifications;
pub use greninja_ui::osd;
pub mod panel;
pub use greninja_ui::plate_shader;
pub mod system;

pub mod media;

#[cfg(test)]
mod trigger_config_tests {
    use super::*;

    #[test]
    fn defaults_use_tight_edge_and_longer_dwell() {
        let cfg = TriggerConfig::default();
        assert_eq!(cfg.delay_ms, 280);
        assert_eq!(cfg.strip_px, 1);
        assert_eq!(cfg.system_edge, TriggerEdge::Top);
        assert_eq!(cfg.spaces_edge, TriggerEdge::Bottom);
    }

    #[test]
    fn parses_nested_triggers_and_clamps_values() {
        let cfg = TriggerConfig::parse(
            br#"{"triggers":{"delay_ms":450,"strip_px":0,"system_edge":"right","spaces_edge":"none"}}"#,
        )
        .unwrap();
        assert_eq!(cfg.delay_ms, 450);
        assert_eq!(cfg.strip_px, 1);
        assert_eq!(cfg.system_edge, TriggerEdge::Right);
        assert_eq!(cfg.spaces_edge, TriggerEdge::None);
    }
}
