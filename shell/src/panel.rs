//! System panel and workspace selector. No live thumbnails.
pub(crate) use crate::chrome::LEAN;
use crate::chrome::{STANDARD as CURVE, TAN_MARKS};
use crate::icons::Icon as Glyph;
use crate::media::{Player, Transport};
use crate::motion::{Transition, cubic};
use crate::system::{DiskStatus, HISTORY_LEN, SessionAction, SystemMetrics};
use crate::{Edge, ShellState, WorkspaceId, bar, clock::Clock, ligne};
use crate::{
    focus::{action as button, target},
    motif::{self, Icon},
    tokens::Design,
};
use greninja_ui::panel_widgets::{
    ActionIcon, TypedLetters, action_icon, inserted_graphemes, mix, shifted,
};
use iced::{
    Alignment::Center,
    Color, Element,
    Length::Fill,
    Point, Size, Vector,
    widget::{
        Canvas, Space, canvas, column, container, mouse_area, pin, responsive, row, scrollable,
        slider, stack, text,
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
    time::Instant,
};
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Select { output: u32, workspace: WorkspaceId },
    Activate { output: u32, workspace: WorkspaceId },
    SelectMetric(Option<usize>),
    SelectDisk(Option<usize>),
    MountDisk(String),
    ClearSpacesQuery,
    Session(SessionAction),
    SessionCancel,
    Transport(Transport),
    InputChanged(String),
    Submit,
    SetVolume(u8),
    ToggleMute,
    Hover { action: Action, over: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    Lock,
    Reboot,
    PowerOff,

    Mute,
    Volume,
    Player,
    MediaPrevious,
    MediaToggle,
    MediaNext,
}

fn hover<'a>(content: impl Into<View<'a>>, action: Action) -> View<'a> {
    mouse_area(content)
        .on_enter(Message::Hover { action, over: true })
        .on_exit(Message::Hover {
            action,
            over: false,
        })
        .into()
}

pub use greninja_ui::panel_motion::CLOSE_FALLBACK_MS;
use greninja_ui::panel_motion::*;
#[derive(Clone, Copy, Debug)]
struct Closing {
    output: u32,
    edge: Edge,
    start: Instant,
    elapsed: f64,
}

/// Pistes de focus factorisées (`lift`, `border`, `zoom`, `filter`, `edge`)
/// partagées entre cartes Espaces, cartes Stats (CPU/RAM/GPU) et cartes Disques.
#[derive(Clone)]
struct FocusTracks<K> {
    focus: Option<K>,
    changed: Option<f64>,
    lifts: BTreeMap<K, [Transition; 4]>,
}

impl<K> Default for FocusTracks<K> {
    fn default() -> Self {
        Self {
            focus: None,
            changed: None,
            lifts: BTreeMap::new(),
        }
    }
}

impl<K: Ord + Clone> FocusTracks<K> {
    fn retain(&mut self, elapsed: f64) {
        self.lifts
            .retain(|_, tracks| tracks.iter().any(|t| t.active(elapsed)));
    }

    fn sync_target(&mut self, target: Option<&K>, elapsed: f64) {
        if self.focus.as_ref() != target {
            for (id, from) in [(self.focus.as_ref(), 1.), (target, 0.)] {
                let Some(id) = id else { continue };
                let tracks = self
                    .lifts
                    .entry(id.clone())
                    .or_insert_with(|| std::array::from_fn(|_| Transition::new(from)));
                retarget(tracks, from, elapsed);
            }
            self.focus = target.cloned();
            self.changed = target.map(|_| elapsed);
        }
    }

    fn pose(&self, id: &K, selected: bool, elapsed: f64) -> Pose {
        pose(self.lifts.get(id), self.changed, elapsed, selected)
    }

    fn active(&self, elapsed: f64) -> bool {
        !self.lifts.is_empty()
            || self
                .changed
                .is_some_and(|at| elapsed < at + EDGE.max(SLICE))
    }
}

#[derive(Clone, Copy)]
struct MetricUpdate {
    start: f64,
    prev_percent: f32,
    dropped: Option<f32>,
}

#[derive(Clone)]
pub struct Motion {
    open: Option<(u32, Edge)>,
    closing: Option<Closing>,
    start: Option<Instant>,
    elapsed: f64,
    entering_until: f64,
    workspace_focus: FocusTracks<WorkspaceId>,
    metric_focus: FocusTracks<usize>,
    metric_updates: [Option<MetricUpdate>; 3],
    disk_focus: FocusTracks<usize>,
    player_focus: FocusTracks<u8>,
    volume_focus: FocusTracks<u8>,
    spaces_scroll: Transition,
    disks_scroll: Transition,
    spaces_query: String,
    spaces_typing_at: Option<f64>,
    card_slot: BTreeMap<WorkspaceId, Transition>,
    card_vis: BTreeMap<WorkspaceId, Transition>,
    epoch: Option<Instant>,
    rain_time: f32,
    track_start: Option<f64>,
    focused_control: Option<Action>,
    hovered: BTreeSet<Action>,
    icons: BTreeMap<Action, Transition>,
    previous_track: bool,
    ticks: BTreeMap<Action, f64>,
    typed: std::ops::Range<usize>,
    typing_start: Option<f64>,
    buttons: BTreeMap<Action, Transition>,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            open: None,
            closing: None,
            start: None,
            elapsed: 0.,
            entering_until: 0.,
            workspace_focus: FocusTracks::default(),
            metric_focus: FocusTracks::default(),
            metric_updates: [None; 3],
            disk_focus: FocusTracks::default(),
            player_focus: FocusTracks::default(),
            volume_focus: FocusTracks::default(),
            spaces_scroll: Transition::new(0.),
            disks_scroll: Transition::new(0.),
            spaces_query: String::new(),
            spaces_typing_at: None,
            card_slot: BTreeMap::new(),
            card_vis: BTreeMap::new(),
            epoch: None,
            rain_time: 0.,
            focused_control: None,
            hovered: BTreeSet::new(),
            icons: BTreeMap::new(),
            previous_track: false,
            ticks: BTreeMap::new(),
            track_start: None,
            typed: 0..0,
            typing_start: None,
            buttons: BTreeMap::new(),
        }
    }
}

impl Motion {
    pub fn sync(&mut self, state: &ShellState, reduced: bool, now: Instant) {
        let epoch = *self.epoch.get_or_insert(now);
        if let Some(start) = self.start {
            self.elapsed = self
                .elapsed
                .max(now.saturating_duration_since(start).as_secs_f64());
        }
        let now = now.max(epoch);
        self.rain_time = self
            .rain_time
            .max(now.saturating_duration_since(epoch).as_secs_f32());
        if reduced {
            // Turning motion back on mid-panel must not replay its opening.
            if self.start.is_some() || self.closing.is_some() || self.open != state.panel {
                *self = Self {
                    open: state.panel,
                    epoch: Some(epoch),
                    rain_time: self.rain_time,
                    spaces_scroll: Transition::new(state.spaces_scroll),
                    disks_scroll: Transition::new(state.disks_scroll),
                    metric_focus: FocusTracks {
                        focus: state.focused_metric,
                        ..Default::default()
                    },
                    disk_focus: FocusTracks {
                        focus: state.focused_disk,
                        ..Default::default()
                    },
                    ..Self::default()
                };
            } else {
                self.spaces_scroll = Transition::new(state.spaces_scroll);
                self.disks_scroll = Transition::new(state.disks_scroll);
                self.metric_focus.focus = state.focused_metric;
                self.disk_focus.focus = state.focused_disk;
            }
            return;
        }
        let Some((output, edge)) = state.panel else {
            if let Some(mut closing) = self.closing {
                closing.elapsed = closing
                    .elapsed
                    .max(now.saturating_duration_since(closing.start).as_secs_f64());
                if closing.elapsed >= CLOSE_DURATION
                    || !state.surfaces.contains_key(&closing.output)
                {
                    *self = Self {
                        epoch: Some(epoch),
                        rain_time: self.rain_time,
                        ..Self::default()
                    };
                } else {
                    self.closing = Some(closing);
                }
            } else if let Some((output, edge)) = self.open.take() {
                if state.surfaces.contains_key(&output) {
                    self.closing = Some(Closing {
                        output,
                        edge,
                        start: now,
                        elapsed: 0.,
                    });
                } else {
                    *self = Self {
                        epoch: Some(epoch),
                        rain_time: self.rain_time,
                        ..Self::default()
                    };
                }
            }
            return;
        };
        self.closing = None;
        let target = state
            .focused_workspace
            .as_ref()
            .filter(|(key, _)| *key == output && edge == Edge::Left)
            .map(|(_, id)| id);
        let metric_target = (edge == Edge::Top)
            .then_some(state.focused_metric)
            .flatten();
        let disk_target = (edge == Edge::Top).then_some(state.focused_disk).flatten();

        if self.start.is_none() && self.open == state.panel {
            self.workspace_focus.focus = target.cloned();
            self.metric_focus.focus = metric_target;
            self.disk_focus.focus = disk_target;
            self.start = Some(now);
            return;
        }
        if self.open != state.panel {
            let entering_until = match edge {
                Edge::Left => {
                    let count = state.snapshot.workspaces.len();
                    BACKDROP_LEAD + TILE_ENTER + count.saturating_sub(1) as f64 * TILE_DELAY
                }
                Edge::Top => SYSTEM_SETTLE,
                Edge::Bottom | Edge::Right => BACKDROP_LEAD + TILE_ENTER,
            };
            *self = Self {
                open: state.panel,
                epoch: Some(epoch),
                rain_time: self.rain_time,
                workspace_focus: FocusTracks {
                    focus: target.cloned(),
                    changed: target.map(|_| 0.),
                    lifts: BTreeMap::new(),
                },
                metric_focus: FocusTracks {
                    focus: metric_target,
                    changed: metric_target.map(|_| 0.),
                    lifts: BTreeMap::new(),
                },
                disk_focus: FocusTracks {
                    focus: disk_target,
                    changed: disk_target.map(|_| 0.),
                    lifts: BTreeMap::new(),
                },
                spaces_scroll: Transition::new(state.spaces_scroll),
                disks_scroll: Transition::new(state.disks_scroll),
                start: Some(now),
                entering_until,
                ..Self::default()
            };
            return;
        }
        self.workspace_focus.retain(self.elapsed);
        self.metric_focus.retain(self.elapsed);
        for slot in &mut self.metric_updates {
            if slot.is_some_and(|u| self.elapsed >= u.start + CURVE_UPDATE) {
                *slot = None;
            }
        }
        self.disk_focus.retain(self.elapsed);
        self.player_focus.retain(self.elapsed);
        self.volume_focus.retain(self.elapsed);
        self.buttons
            .retain(|_, track| track.active(self.elapsed) || track.target() != 0.);
        if (self.spaces_scroll.target() - state.spaces_scroll).abs() > 0.5 {
            self.spaces_scroll
                .retarget(state.spaces_scroll, self.elapsed, SCROLL, CURVE, false);
        }
        if (self.disks_scroll.target() - state.disks_scroll).abs() > 0.5 {
            self.disks_scroll
                .retarget(state.disks_scroll, self.elapsed, SCROLL, CURVE, false);
        }
        if edge == Edge::Left {
            if self
                .spaces_typing_at
                .is_some_and(|at| self.elapsed - at >= TYPING)
            {
                self.spaces_typing_at = None;
            }
            if self.spaces_query != state.spaces_query {
                self.spaces_query = state.spaces_query.clone();
                self.spaces_typing_at = Some(self.elapsed);
                if state.surfaces.contains_key(&output) {
                    let matched: Vec<WorkspaceId> = state
                        .filtered_workspaces(output)
                        .into_iter()
                        .map(|w| w.id.clone())
                        .collect();
                    for (orig_idx, w) in state.snapshot.workspaces.iter().enumerate() {
                        if let Some(new_idx) = matched.iter().position(|id| id == &w.id) {
                            let slot = self
                                .card_slot
                                .entry(w.id.clone())
                                .or_insert_with(|| Transition::new(orig_idx as f32));
                            slot.retarget(new_idx as f32, self.elapsed, SLOT, CURVE, false);

                            let vis = self
                                .card_vis
                                .entry(w.id.clone())
                                .or_insert_with(|| Transition::new(1.0));
                            vis.retarget(1.0, self.elapsed, HIGHLIGHT, CURVE, false);
                        } else {
                            self.card_slot
                                .entry(w.id.clone())
                                .or_insert_with(|| Transition::new(orig_idx as f32));
                            let vis = self
                                .card_vis
                                .entry(w.id.clone())
                                .or_insert_with(|| Transition::new(1.0));
                            vis.retarget(0.0, self.elapsed, HIDE, CURVE, false);
                        }
                    }
                }
            }
        }
        self.workspace_focus.sync_target(target, self.elapsed);
        self.metric_focus
            .sync_target(metric_target.as_ref(), self.elapsed);
        self.disk_focus
            .sync_target(disk_target.as_ref(), self.elapsed);
    }

    pub fn visible(&self) -> Option<(u32, Edge)> {
        self.open
            .or_else(|| self.closing.map(|c| (c.output, c.edge)))
    }

    pub fn is_closing(&self) -> bool {
        self.closing.is_some()
    }

    /// Re-anchor the opening clock when Wayland finishes expanding a 4 px
    /// strip to full size, so every open plays the exact same animation from t=0.
    pub fn restart_opening(&mut self, now: Instant) {
        if self.open.is_some() && self.closing.is_none() && self.entering_until > 0. {
            self.start = Some(now);
            self.elapsed = 0.;
            if self.workspace_focus.changed.is_some() {
                self.workspace_focus.changed = Some(0.);
            }
            if self.metric_focus.changed.is_some() {
                self.metric_focus.changed = Some(0.);
            }
            if self.disk_focus.changed.is_some() {
                self.disk_focus.changed = Some(0.);
            }
            if self.player_focus.changed.is_some() {
                self.player_focus.changed = Some(0.);
            }
            if self.volume_focus.changed.is_some() {
                self.volume_focus.changed = Some(0.);
            }
        }
    }

    pub fn finish_close(&mut self) {
        if self.closing.is_some() {
            let epoch = self.epoch;
            let rain_time = self.rain_time;
            *self = Self {
                epoch,
                rain_time,
                ..Self::default()
            };
        }
    }

    pub fn close_visibility(&self) -> f32 {
        match self.closing {
            Some(c) => close_visibility(c.elapsed),
            None => 1.,
        }
    }

    pub fn backdrop_close_visibility(&self) -> f32 {
        self.close_visibility().powf(0.75)
    }

    pub fn content_close_visibility(&self) -> f32 {
        if self.closing.is_some() {
            ((self.close_visibility() - 0.35) / 0.65).clamp(0., 1.)
        } else {
            1.
        }
    }

    pub fn hover(&mut self, action: Action, over: bool, reduced: bool) {
        if over {
            self.hovered.insert(action);
        } else {
            self.hovered.remove(&action);
        }
        self.update_highlights(reduced);
    }

    pub fn focus_control(&mut self, control: Option<Action>, reduced: bool) {
        self.focused_control = control;
        self.update_highlights(reduced);
    }

    fn update_highlights(&mut self, reduced: bool) {
        for action in self.hovered.iter().copied().chain(self.focused_control) {
            self.buttons
                .entry(action)
                .or_insert_with(|| Transition::new(0.));
        }
        for (&action, fill) in &mut self.buttons {
            let on = self.hovered.contains(&action) || self.focused_control == Some(action);
            let goal = f32::from(on);
            if fill.target() == goal {
                continue;
            }
            fill.retarget(goal, self.elapsed, HIGHLIGHT, CURVE, reduced);
            let glyph = match action {
                Action::Lock => ActionIcon::Lock,
                Action::Reboot => ActionIcon::Reboot,
                Action::PowerOff => ActionIcon::PowerOff,
                _ => continue,
            };
            let icon = self
                .icons
                .entry(action)
                .or_insert_with(|| Transition::new(0.));
            glyph.retarget(icon, on, self.elapsed, reduced);
        }
        let player_on = self.hovered.contains(&Action::Player)
            || self.hovered.contains(&Action::MediaPrevious)
            || self.hovered.contains(&Action::MediaToggle)
            || self.hovered.contains(&Action::MediaNext)
            || matches!(
                self.focused_control,
                Some(
                    Action::Player
                        | Action::MediaPrevious
                        | Action::MediaToggle
                        | Action::MediaNext
                )
            );
        if reduced {
            self.player_focus.focus = player_on.then_some(0);
            self.player_focus.lifts.clear();
            self.player_focus.changed = None;
        } else {
            let target = player_on.then_some(0u8);
            self.player_focus.sync_target(target.as_ref(), self.elapsed);
        }
        let volume_on = self.hovered.contains(&Action::Volume)
            || self.hovered.contains(&Action::Mute)
            || matches!(self.focused_control, Some(Action::Volume | Action::Mute));
        if reduced {
            self.volume_focus.focus = volume_on.then_some(0);
            self.volume_focus.lifts.clear();
            self.volume_focus.changed = None;
        } else {
            let target = volume_on.then_some(0u8);
            self.volume_focus.sync_target(target.as_ref(), self.elapsed);
        }
    }

    fn icon_progress(&self, action: Action) -> f32 {
        self.icons
            .get(&action)
            .map_or(0., |t| t.value(self.elapsed))
    }

    pub fn tick_icon(&mut self, action: Action) {
        self.ticks.insert(action, self.elapsed);
    }

    fn tick_progress(&self, action: Action) -> f32 {
        self.ticks
            .get(&action)
            .map_or(1., |start| tick_at(self.elapsed - start))
    }

    pub fn transport_requested(&mut self, action: Transport) {
        self.previous_track = action == Transport::Previous;
    }

    pub fn track_changed(&mut self) {
        self.track_start = Some(self.elapsed);
    }
    fn track_offset(&self) -> f32 {
        self.track_start
            .map_or(0., |start| track_at(self.elapsed - start))
    }
    fn highlight(&self, action: Action) -> f32 {
        self.buttons
            .get(&action)
            .map_or(0., |t| t.value(self.elapsed))
    }

    pub fn mark_input(&mut self, old: &str, new: &str) {
        self.typed = inserted_graphemes(old, new);

        self.typing_start = Some(self.elapsed);
    }

    pub fn mark_metrics_update(&mut self, updates: [Option<(f32, Option<f32>)>; 3], reduced: bool) {
        if reduced {
            self.metric_updates = [None; 3];
            return;
        }
        for (slot, update) in self.metric_updates.iter_mut().zip(updates) {
            if let Some((prev_percent, dropped)) = update {
                *slot = Some(MetricUpdate {
                    start: self.elapsed,
                    prev_percent,
                    dropped,
                });
            }
        }
    }

    fn metric_curve_update(&self, index: usize, reduced: bool) -> (f32, Option<f32>) {
        if reduced {
            return (1.0, None);
        }
        let Some(update) = self.metric_updates.get(index).copied().flatten() else {
            return (1.0, None);
        };
        let t = curve_update(self.elapsed - update.start);
        if t >= 1.0 {
            (1.0, None)
        } else {
            (t, update.dropped)
        }
    }

    fn metric_display_percent(
        &self,
        index: usize,
        current: Option<f32>,
        reduced: bool,
    ) -> Option<f32> {
        let curr = current?;
        if reduced {
            return Some(curr);
        }
        let Some(update) = self.metric_updates.get(index).copied().flatten() else {
            return Some(curr);
        };
        let t = curve_update(self.elapsed - update.start);
        Some(update.prev_percent + (curr - update.prev_percent) * t)
    }
    fn typing(&self) -> Option<f32> {
        self.typing_start
            .map(|at| ((self.elapsed - at) / TYPING) as f32)
            .filter(|t| *t < 1.)
    }
    pub fn needs_frames(&self, reduced: bool) -> bool {
        !reduced
            && (self.closing.is_some()
                || (self.open.is_some() && (self.running() || ligne::shown(reduced))))
    }

    pub fn running(&self) -> bool {
        self.closing.is_some()
            || self.elapsed < self.entering_until
            || self.workspace_focus.active(self.elapsed)
            || self.metric_focus.active(self.elapsed)
            || self
                .metric_updates
                .iter()
                .flatten()
                .any(|u| self.elapsed < u.start + CURVE_UPDATE)
            || self.disk_focus.active(self.elapsed)
            || self.player_focus.active(self.elapsed)
            || self.volume_focus.active(self.elapsed)
            || self.spaces_scroll.active(self.elapsed)
            || self.disks_scroll.active(self.elapsed)
            || self.spaces_typing_at.is_some()
            || self.card_slot.values().any(|t| t.active(self.elapsed))
            || self.card_vis.values().any(|t| t.active(self.elapsed))
            || self.track_offset() > 0.
            || self.ticks.values().any(|at| self.elapsed < at + TICK)
            || self.typing().is_some()
            || self.icons.values().any(|t| t.active(self.elapsed))
            || self.buttons.values().any(|t| t.active(self.elapsed))
    }

    fn spaces_scroll_value(&self, reduced: bool) -> f32 {
        if reduced {
            self.spaces_scroll.target()
        } else {
            self.spaces_scroll.value(self.elapsed)
        }
    }

    fn disks_scroll_value(&self, reduced: bool) -> f32 {
        if reduced {
            self.disks_scroll.target()
        } else {
            self.disks_scroll.value(self.elapsed)
        }
    }

    fn curve_reveal(&self, index: usize, reduced: bool) -> f32 {
        if reduced || self.entering_until == 0. {
            1.
        } else {
            curve_reveal(self.elapsed, index)
        }
    }

    fn disk_bar_reveal(&self, disk_idx: usize, reduced: bool) -> f32 {
        if reduced || self.entering_until == 0. {
            1.
        } else {
            disk_segment_reveal(self.elapsed, disk_idx, 0)
        }
    }

    fn spaces_typing_progress(&self, reduced: bool) -> Option<f32> {
        if reduced {
            return None;
        }
        let at = self.spaces_typing_at?;
        typing_at(self.elapsed - at)
    }

    fn card_slot_value(&self, id: &WorkspaceId, fallback: usize, reduced: bool) -> f32 {
        if reduced {
            return fallback as f32;
        }
        self.card_slot
            .get(id)
            .map_or(fallback as f32, |t| t.value(self.elapsed))
    }

    fn card_vis_value(&self, id: &WorkspaceId, matched: bool, reduced: bool) -> f32 {
        if reduced {
            return if matched { 1.0 } else { 0.0 };
        }
        self.card_vis
            .get(id)
            .map_or(if matched { 1.0 } else { 0.0 }, |t| t.value(self.elapsed))
    }

    fn panel_fade(&self) -> f32 {
        if self.entering_until > 0.
            && self.closing.is_none()
            && matches!(self.open, Some((_, Edge::Top)))
        {
            fade_at(self.elapsed)
        } else {
            1.
        }
    }

    fn entrance(&self, index: usize) -> f32 {
        if self.entering_until == 0. {
            return 1.;
        }
        entrance(
            matches!(self.open, Some((_, Edge::Top))),
            self.elapsed,
            index,
        )
    }

    fn pulse(&self) -> f32 {
        // The global scan is never coupled to the workspace selection.
        if self.closing.is_some()
            || self.entering_until == 0.
            || !matches!(self.open, Some((_, Edge::Top)))
        {
            return 0.;
        }
        opening_pulse(self.elapsed)
    }

    fn pose(&self, id: &WorkspaceId, selected: bool) -> Pose {
        self.workspace_focus.pose(id, selected, self.elapsed)
    }

    fn metric_pose(&self, index: usize) -> Pose {
        let selected = self.metric_focus.focus == Some(index);
        let mut p = self.metric_focus.pose(&index, selected, self.elapsed);
        p.slice = 0.; // Pas de reflet diagonal sur les cartes Système
        p
    }

    fn disk_pose(&self, index: usize) -> Pose {
        let selected = self.disk_focus.focus == Some(index);
        let mut p = self.disk_focus.pose(&index, selected, self.elapsed);
        p.slice = 0.; // Pas de reflet diagonal sur les cartes Disques
        p
    }

    fn player_pose(&self) -> Pose {
        let selected = self.player_focus.focus == Some(0);
        let mut p = self.player_focus.pose(&0, selected, self.elapsed);
        p.slice = 0.; // Pas de reflet diagonal sur le lecteur média
        p
    }

    fn volume_pose(&self) -> Pose {
        let selected = self.volume_focus.focus == Some(0);
        let mut p = self.volume_focus.pose(&0, selected, self.elapsed);
        p.slice = 0.;
        p
    }
}

type View<'a> = Element<'a, Message>;

fn label(
    value: impl Into<String>,
    font: iced::Font,
    size: f32,
    color: Color,
) -> text::Text<'static> {
    text(value.into())
        .font(font)
        .size(size)
        .color(color)
        .line_height(text::LineHeight::Relative(1.1))
}

fn key(value: &str, d: &Design, s: f32) -> View<'static> {
    key_color(value, d.mono_font, s, d.text)
}
fn key_color(value: &str, font: iced::Font, s: f32, color: Color) -> View<'static> {
    let alpha = color.a;
    container(label(value, font, 17. * s, color))
        .padding([4. * s, 9. * s])
        .style(move |_| container::Style {
            background: Some(iced::color!(0x0b1c2a).scale_alpha(alpha).into()),
            border: iced::border::width(1).color(iced::color!(0x7d98ac).scale_alpha(alpha)),
            ..Default::default()
        })
        .into()
}

fn stroked_number(
    value: &str,
    font: iced::Font,
    size: f32,
    color: Color,
    stroke: Color,
    s: f32,
) -> View<'static> {
    let r = 2.6 * s;
    let mut layers = stack![];
    for (ox, oy) in [(3. * s, 4. * s), (-r, 0.), (r, 0.), (0., -r), (0., r)] {
        layers = layers.push(shifted(
            label(value, font, size, stroke).wrapping(text::Wrapping::None),
            ox,
            oy,
        ));
    }
    layers
        .push(label(value, font, size, color).wrapping(text::Wrapping::None))
        .into()
}

fn top_rule<'a>(body: impl Into<View<'a>>, background: Color, top: Color) -> View<'a> {
    stack![
        container(body).style(move |_| container::background(background)),
        container(Space::new())
            .width(Fill)
            .height(2.)
            .style(move |_| container::background(top))
    ]
    .into()
}

fn page<'a>(body: View<'a>, size: Size, d: &Design, motion: &Motion) -> View<'a> {
    let backdrop_vis = motion.backdrop_close_visibility() * motion.panel_fade();
    let content_vis = motion.content_close_visibility();
    if backdrop_vis <= 0.01 {
        return idle_layer();
    }
    let rain = (!motion.is_closing()).then(|| (motion.rain_time, motion.pulse()));
    let scene = greninja_ui::surfaces::panel_backdrop(d, backdrop_vis, rain);
    if content_vis <= 0.02 {
        return scene.into();
    }
    scene
        .push(
            container(body)
                .center_x(size.width)
                .height(size.height)
                .center_y(Fill),
        )
        .into()
}

/// The daemon clears its layer to zero alpha. Draw no quad in an armed strip
/// or during the configure between a strip and its full-size surface.
pub fn idle_layer<M: 'static>() -> Element<'static, M> {
    Space::new().width(Fill).height(Fill).into()
}

pub fn spaces<'a>(state: &'a ShellState, output: u32, design: &Design) -> View<'a> {
    animated_spaces(state, output, design, &Motion::default())
}

pub fn animated_spaces<'a>(
    state: &'a ShellState,
    output: u32,
    design: &Design,
    motion: &Motion,
) -> View<'a> {
    let motion = motion.clone();
    let d = design.clone();
    responsive(move |size| {
        if size.width.min(size.height) <= crate::wayland::strip_px(1) as f32 {
            return idle_layer();
        }
        if motion.backdrop_close_visibility() <= 0.01 {
            return idle_layer();
        }
        let vis = motion.content_close_visibility() * motion.panel_fade();
        let s = (size.width / 1920.).min(size.height / 1080.).max(0.36);
        if !state.available(output) {
            return page(
                label(
                    "Espaces indisponibles",
                    d.control_font,
                    28. * s,
                    d.muted.scale_alpha(vis),
                )
                .into(),
                size,
                &d,
                &motion,
            );
        }
        let all_workspaces: Vec<_> = state.snapshot.workspaces.iter().collect();
        let items = state.filtered_workspaces(output);
        let width = size.width;
        let track = SpacesTrack::new(width, size.height, items.len());
        let SpacesTrack {
            side_pad,
            h,
            lean,
            pad,
            step,
            card_w,
            total_w,
            ..
        } = track;
        let card_h = h + 2. * pad;
        let scroll_x = motion
            .spaces_scroll_value(d.reduced)
            .clamp(0., track.max_scroll());
        let origin = card_w.ceil();
        let track_w = (total_w.max(width) + origin * 2.0).ceil();
        let mut hits = Vec::with_capacity(items.len());
        let mut cards = stack![Space::new().width(track_w).height(card_h + 28. * s)];
        let mut any_visible_card = false;
        for (index, w) in all_workspaces.iter().enumerate() {
            let matched_pos = items.iter().position(|m| m.id == w.id);
            let is_matched = matched_pos.is_some();
            let filter_vis = motion.card_vis_value(&w.id, is_matched, d.reduced);
            if filter_vis <= 0.01 {
                continue;
            }
            any_visible_card = true;
            let active = state.snapshot.active.get(&w.output) == Some(&w.id);
            let selected = if motion.is_closing() {
                motion.workspace_focus.focus.as_ref() == Some(&w.id)
            } else {
                is_matched
                    && state
                        .focused_workspace
                        .as_ref()
                        .is_some_and(|(key, id)| *key == output && id == &w.id)
            };
            let pose = motion.pose(&w.id, selected);
            let enter = motion.entrance(index);
            let alpha = enter * vis * filter_vis;
            let color = mix(d.text, iced::color!(0x45faff), pose.border).scale_alpha(alpha);
            let number = match &w.id {
                WorkspaceId::Number(n) => format!("{n:02}"),
                WorkspaceId::Named(_) => format!("{:02}", index + 1),
            };
            let top = container(stroked_number(
                &number,
                d.display_font,
                62. * s,
                d.text.scale_alpha(alpha),
                d.canvas.scale_alpha(alpha),
                s,
            ))
            .width(Fill)
            .clip(true);
            let mut titles = state
                .snapshot
                .windows
                .iter()
                .filter(|window| window.workspace == w.id)
                .map(|window| {
                    if window.title.is_empty() {
                        &window.class
                    } else {
                        &window.title
                    }
                })
                .filter(|title| !title.is_empty())
                .peekable();
            let mut windows = column![].spacing(6. * s);
            let win_color = mix(d.muted, d.text, pose.border).scale_alpha(alpha);
            if titles.peek().is_none() {
                windows = windows.push(label(
                    "Aucune fenêtre",
                    d.control_font,
                    16. * s,
                    d.muted.scale_alpha(0.65 * alpha),
                ));
            }
            for title in titles {
                windows = windows.push(
                    container(
                        label(title, d.control_font, 16.5 * s, win_color)
                            .wrapping(text::Wrapping::None),
                    )
                    .width(Fill)
                    .clip(true),
                );
            }
            let upper_name = w
                .name
                .strip_prefix("name:")
                .unwrap_or(&w.name)
                .to_uppercase();
            let caption = stack![
                shifted(
                    label(
                        &upper_name,
                        d.display_font,
                        46. * s,
                        iced::color!(0x030b17).scale_alpha(0.95 * alpha),
                    )
                    .wrapping(text::Wrapping::None),
                    -2. * s,
                    3. * s,
                ),
                label(&upper_name, d.display_font, 46. * s, color).wrapping(text::Wrapping::None)
            ];
            let info_color = mix(d.muted, iced::color!(0x45faff), pose.border).scale_alpha(alpha);
            let mark: View<'static> = if d.gpu_aa {
                motif::raster_icon(motif::icon_for(index), info_color, 18. * s)
            } else {
                Canvas::new(Mark {
                    icon: motif::icon_for(index),
                    color: info_color,
                })
                .width(18. * s)
                .height(18. * s)
                .into()
            };
            let tile_bg = mix(
                iced::color!(0x030b17).scale_alpha(0.88),
                iced::color!(0x45faff).scale_alpha(0.12),
                pose.border,
            )
            .scale_alpha(alpha);
            let tile_border = mix(
                iced::color!(0x7192ab).scale_alpha(0.60),
                iced::color!(0x45faff),
                pose.border,
            )
            .scale_alpha(alpha);
            let icon_tile = container(mark)
                .center(Fill)
                .width(30. * s)
                .height(30. * s)
                .style(move |_| container::Style {
                    background: Some(iced::Background::Color(tile_bg)),
                    border: iced::Border {
                        color: tile_border,
                        width: 1. * s,
                        radius: 0.into(),
                    },
                    ..Default::default()
                });
            let info_row =
                row![icon_tile, scrollable(windows).height(Fill).width(Fill)].spacing(10. * s);
            let contents = column![
                container(top).padding(
                    iced::Padding::new(pad + 14. * s)
                        .left(pad + lean + 14. * s)
                        .right(pad + 16. * s)
                ),
                Space::new().height(Fill),
                container(caption).clip(true).width(Fill).padding(
                    iced::Padding::default()
                        .left(pad + lean * 0.34 + 18. * s)
                        .bottom(36. * s)
                        .right(pad + 12. * s)
                ),
                container(info_row).height(h * 0.215).padding(
                    iced::Padding::new(12. * s)
                        .left(pad + lean * 0.22 + 16. * s)
                        .right(pad + 20. * s)
                        .bottom(pad + 12. * s)
                )
            ];
            let mut face = stack![
                plate(
                    mix(iced::color!(0x7192ab), iced::color!(0x45faff), pose.border),
                    s,
                    PlateKind::Card(index, pose, active),
                    alpha,
                    d.gpu_aa,
                ),
                contents
            ]
            .width(card_w)
            .height(card_h);
            if active {
                let inset = pad + (2. + 2. * pose.border) * 0.5;
                let b_pad = (4. + 4. * pose.border) * s;
                let badge_w = 82. * s;
                let badge_h = 30. * s;
                let badge_y = inset + 24. * s + b_pad;
                let right_mid = card_w - inset - (24. * s + b_pad + badge_h * 0.5) * LEAN - b_pad;
                let badge_label = container(label(
                    "ACTIF",
                    d.control_font,
                    15. * s,
                    d.canvas.scale_alpha(alpha),
                ))
                .center(Fill)
                .width(badge_w)
                .height(badge_h);
                face = face.push(pin(badge_label).x(right_mid - badge_w).y(badge_y));
            }
            let keys = CardKeys {
                id: bar::control_id(output, &w.id).into(),
                activate: Message::Activate {
                    output,
                    workspace: w.id.clone(),
                },
            };
            let card = stack![face, Element::new(keys)];
            let slot = motion.card_slot_value(&w.id, matched_pos.unwrap_or(index), d.reduced);
            let x = side_pad + slot * step - scroll_x - size.width * 0.04 * (1. - enter);
            let y = 19. * s
                + size.height * (0.01 * (1. - enter) - 0.013 * pose.lift)
                + 22. * s * (1. - filter_vis);
            if x + card_w < -40. * s || x > width + 40. * s {
                continue;
            }
            if is_matched && alpha > 0. && !motion.is_closing() {
                hits.push((
                    w.id.clone(),
                    Outline::new(
                        iced::Rectangle {
                            x,
                            y,
                            width: card_w,
                            height: card_h,
                        },
                        pad,
                    ),
                ));
            }
            cards = cards.push(pin(card).x(origin + x).y(y));
        }
        // Last child is topmost. Only Rail handles the overlapping cards' pointer events.
        // Using a hidden horizontal scrollable passes infinite max-width limits to `cards`,
        // preventing Iced from squishing cards that extend past the viewport edges.
        let clipped_cards = scrollable(pin(cards).x(-origin))
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::hidden(),
            ))
            .width(width)
            .height(card_h + 28. * s);
        let cards_layer = stack![
            clipped_cards,
            Canvas::new(Rail { output, hits })
                .width(width)
                .height(card_h + 28. * s)
        ];
        let rail: View = if items.is_empty() && !any_visible_card {
            let q = state.spaces_query.trim();
            container(crate::card_panel::open_empty_state(
                &d,
                s,
                !q.is_empty(),
                if !q.is_empty() {
                    "00 // AUCUNE CORRESPONDANCE"
                } else {
                    "00 // AUCUN ESPACE"
                },
                "Aucun",
                "espace trouvé",
                if !q.is_empty() { Some(q) } else { None },
                "Aucun espace de travail disponible sur cet écran.",
                Message::ClearSpacesQuery,
            ))
            .padding(iced::Padding::default().left(side_pad).right(side_pad))
            .width(width)
            .height(card_h + 28. * s)
            .into()
        } else {
            cards_layer.into()
        };
        let title = container(row![
            label("ESPACES ", d.display_font, 80. * s, d.text.scale_alpha(vis)),
            label(
                "DE TRAVAIL",
                d.display_font,
                80. * s,
                d.accent.scale_alpha(vis)
            )
        ])
        .padding(iced::Padding::default().left(side_pad));
        let count_label = if items.len() <= 1 {
            format!("{} espace", items.len())
        } else {
            format!("{} espaces", items.len())
        };
        let search_bar = container(
            container(crate::card_panel::open_search_bar(
                &state.spaces_query,
                "Rechercher un espace ou une fenêtre…",
                count_label,
                motion.spaces_typing_progress(d.reduced),
                &d,
                s,
                Message::ClearSpacesQuery,
            ))
            .width((1060. * s).min(width - side_pad * 2.)),
        )
        .padding(iced::Padding::default().left(side_pad));
        let mut d_vis = d.clone();
        d_vis.text = d.text.scale_alpha(vis);
        let footer = row![
            key("Ctrl+J", &d_vis, s),
            key("Ctrl+K", &d_vis, s),
            label(
                "Parcourir",
                d.control_font,
                18. * s,
                d.muted.scale_alpha(vis)
            ),
            Space::new().width(24. * s),
            key("Échap", &d_vis, s),
            label(
                if state.spaces_query.trim().is_empty() {
                    "Fermer"
                } else {
                    "Effacer · Fermer"
                },
                d.control_font,
                18. * s,
                d.muted.scale_alpha(vis)
            ),
            Space::new().width(24. * s),
            key("Entrée", &d_vis, s),
            label(
                "Activer",
                d.control_font,
                18. * s,
                d.accent.scale_alpha(vis)
            )
        ]
        .spacing(9. * s)
        .align_y(Center);
        page(
            column![title, search_bar, rail, container(footer).center_x(width)]
                .spacing(18. * s)
                .into(),
            size,
            &d,
            &motion,
        )
    })
    .into()
}

pub fn system<'a>(
    output_name: &str,
    clock: &Clock,
    design: &Design,
    metrics: &SystemMetrics,
    pending_session: Option<SessionAction>,
    session_error: Option<&str>,
) -> View<'a> {
    animated_system(
        output_name,
        clock,
        design,
        metrics,
        pending_session,
        session_error,
        &Motion::default(),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn animated_system<'a>(
    output_name: &str,
    clock: &Clock,
    design: &Design,
    metrics: &SystemMetrics,
    pending_session: Option<SessionAction>,
    session_error: Option<&str>,
    motion: &Motion,
) -> View<'a> {
    system_view(
        output_name,
        clock,
        design,
        metrics,
        pending_session,
        session_error,
        motion,
        None,
        1.,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn system_view<'a>(
    output_name: &str,
    clock: &Clock,
    design: &Design,
    metrics: &SystemMetrics,
    pending_session: Option<SessionAction>,
    session_error: Option<&str>,
    motion: &Motion,
    player: Option<&Player>,
    remaining: f32,
) -> View<'a> {
    let player = player.cloned();
    let motion = motion.clone();
    let d = design.clone();
    let output = output_name.to_owned();
    let time = clock.label.clone();
    let date = clock.date.clone();
    let metrics = metrics.clone();
    let session_error = session_error.map(str::to_owned);
    responsive(move |size| {
        if size.width.min(size.height) <= crate::wayland::strip_px(1) as f32 {
            return idle_layer();
        }
        if motion.backdrop_close_visibility() <= 0.01 {
            return idle_layer();
        }
        let vis = motion.content_close_visibility() * motion.panel_fade();
        let s = (size.width / 1920.).min(size.height / 1080.).max(0.36);
        let side_margin = 96. * s;
        let inner_w = (size.width - 2. * side_margin).max(320. * s);
        let pad = card_inset(s);

        // ── 1. Topbar : pilule hôte GARDEVOIR // NIXOS | UP ... (aucun bouton fermer) ──
        let chrome_enter = motion.entrance(0);
        let chrome_alpha = chrome_enter * vis;
        let mut host_items = row![
            Glyph::Cpu.image(16. * s).opacity(chrome_alpha),
            label(
                output.to_uppercase(),
                d.control_font,
                14. * s,
                d.text.scale_alpha(chrome_alpha)
            ),
            label(
                "//",
                d.mono_font,
                13. * s,
                d.frame_idle.scale_alpha(chrome_alpha)
            ),
            label(
                "NIXOS",
                d.control_font,
                14. * s,
                d.accent.scale_alpha(chrome_alpha)
            ),
        ]
        .align_y(Center)
        .spacing(10. * s);
        if let Some(up) = metrics.uptime.as_deref() {
            host_items = host_items
                .push(
                    container(Space::new().width(1.).height(13. * s)).style(move |_| {
                        container::background(d.frame_idle.scale_alpha(0.38 * chrome_alpha))
                    }),
                )
                .push(label(
                    up.to_uppercase(),
                    d.mono_font,
                    13. * s,
                    d.muted.scale_alpha(chrome_alpha),
                ));
        }
        let host_pill_w = 342. * s + 2. * pad;
        let host_pill_h = 30. * s + 2. * pad;
        let host_pill = system_chrome_entry(
            stack![
                plate(
                    d.accent,
                    s,
                    PlateKind::Strip(StripRole::Network, Pose::default()),
                    chrome_alpha,
                    d.gpu_aa,
                ),
                container(host_items)
                    .padding([pad, pad + 20. * s])
                    .center_y(Fill)
                    .width(Fill),
            ]
            .width(host_pill_w)
            .height(host_pill_h),
            size,
            chrome_enter,
        );

        // ── 2. En-tête : PANNEAU SYSTÈME + Date / Slash oblique / Horloge + Lecteur Média ──
        let head_enter = motion.entrance(0);
        let head_alpha = head_enter * vis;
        let title_col = column![
            row![
                label(
                    "PANNEAU ",
                    d.display_font,
                    76. * s,
                    d.text.scale_alpha(head_alpha)
                )
                .line_height(text::LineHeight::Relative(0.86)),
                label(
                    "SYSTÈME",
                    d.display_font,
                    76. * s,
                    d.accent.scale_alpha(head_alpha)
                )
                .line_height(text::LineHeight::Relative(0.86)),
            ]
            .align_y(iced::Alignment::End),
            label(
                &date,
                d.control_font,
                18. * s,
                d.muted.scale_alpha(head_alpha)
            ),
        ]
        .spacing(8. * s);
        let slash = Canvas::new(ObliqueSlash {
            accent: d.accent.scale_alpha(head_alpha),
            steel: d.frame_idle.scale_alpha(0.45 * head_alpha),
            ink: d.frame_ink.scale_alpha(head_alpha),
            s,
        })
        .width(26. * s)
        .height(84. * s);
        let clock_col = column![
            compact_clock_face(&time, &d, s, head_alpha),
            label(
                "HEURE LOCALE · CET",
                d.mono_font,
                13. * s,
                d.muted.scale_alpha(head_alpha)
            ),
        ]
        .spacing(8. * s);
        let identity = system_chrome_entry(
            row![title_col, slash, clock_col]
                .align_y(iced::Alignment::End)
                .spacing(22. * s),
            size,
            head_enter,
        );
        let media = player_card(
            player.as_ref(),
            &motion,
            &d,
            s,
            size,
            head_alpha,
            head_enter,
        );
        let header_band = container(
            row![container(identity).width(Fill), media]
                .align_y(Center)
                .spacing(24. * s),
        )
        .width(size.width)
        .padding(iced::Padding::new(0.).left(side_margin).right(side_margin));

        // ── 3. Rangée 1 : 3 cartes stats All-Out Cutout (CPU / RAM / GPU, zéro glow, zéro reflet) ──
        let m_gap = 24. * s;
        let m_h = 318. * s;
        let m_lean = m_h * LEAN;
        let m_row_w = inner_w - 46. * s;
        let m_step = (m_row_w - m_lean + m_gap) / 3.;
        let m_card_w = m_step - m_gap + m_lean + 2. * pad;
        let m_top_room = 18. * s;
        let mut metric_cards = stack![
            Space::new()
                .width(m_row_w + 2. * pad)
                .height(m_h + 2. * pad + m_top_room)
        ];
        let mut metric_hits = Vec::with_capacity(3);
        let metric_specs = [
            (
                "CPU",
                d.accent,
                Glyph::Cpu,
                metrics.cpu.as_ref().map(|c| c.percent),
                &metrics.cpu_history,
                metrics.cpu_subtitle(),
            ),
            (
                "RAM",
                d.text,
                Glyph::Ram,
                metrics.ram.as_ref().map(|r| r.percent),
                &metrics.ram_history,
                metrics.ram_subtitle(),
            ),
            (
                "GPU",
                d.cool,
                Glyph::Gpu,
                metrics.gpu.as_ref().map(|g| g.percent),
                &metrics.gpu_history,
                metrics.gpu_subtitle(),
            ),
        ];
        for (i, (name, series_color, kind, percent, history, subtitle)) in
            metric_specs.into_iter().enumerate()
        {
            let enter = motion.entrance(i);
            let alpha = enter * vis;
            let pose = motion.metric_pose(i);
            let title_col = mix(series_color, d.accent, pose.border).scale_alpha(alpha);
            let shown_percent = motion.metric_display_percent(i, percent, d.reduced);
            let readout: View = match shown_percent {
                Some(pct) => row![
                    label(
                        format!("{}", pct.round().clamp(0., 100.) as u8),
                        d.display_font,
                        66. * s,
                        d.text.scale_alpha(alpha),
                    )
                    .line_height(text::LineHeight::Relative(0.84)),
                    label(
                        "%",
                        d.display_font,
                        36. * s,
                        series_color.scale_alpha(alpha)
                    )
                    .line_height(text::LineHeight::Relative(0.90)),
                ]
                .spacing(5. * s)
                .align_y(iced::Alignment::End)
                .into(),
                None => label("—", d.display_font, 50. * s, d.text.scale_alpha(alpha)).into(),
            };
            let left_at = |y: f32| pad + 24. * s + (m_h - y) * LEAN;
            let graph_h = 98. * s;
            let graph_y = 74. * s;
            let axis_w = 24. * s;
            let graph_w = (m_card_w - 2. * pad - m_lean - 56. * s - axis_w).max(60. * s);
            let reveal = motion.curve_reveal(i, d.reduced);
            let (update, dropped) = motion.metric_curve_update(i, d.reduced);
            let axis_color = d.muted.scale_alpha(0.90 * alpha);
            let axis_label = |lvl: f32, txt: &'static str| {
                let y = (crate::icon_raster::metric_graph_y(graph_h, s, lvl) - 6. * s).max(0.);
                pin(label(txt, d.mono_font, 10. * s, axis_color)).x(0.).y(y)
            };
            let axis_labels = stack![
                Space::new().width(axis_w).height(graph_h),
                axis_label(75., "75"),
                axis_label(50., "50"),
                axis_label(25., "25"),
            ]
            .width(axis_w)
            .height(graph_h);
            let graph_row = row![
                axis_labels,
                crate::icon_raster::metric_graph_animated(
                    history,
                    series_color,
                    s,
                    graph_w,
                    graph_h,
                    alpha,
                    HISTORY_LEN,
                    crate::icon_raster::CurveState {
                        reveal,
                        zoom: pose.zoom,
                        filter: pose.filter,
                        update,
                        dropped,
                        focus: pose.border,
                    },
                ),
            ]
            .spacing(2. * s)
            .align_y(Center);
            let heading = row![
                kind.image(32. * s).opacity(alpha),
                label(name, d.display_font, 42. * s, title_col)
                    .line_height(text::LineHeight::Relative(0.88)),
            ]
            .spacing(12. * s)
            .align_y(Center);
            let sub_y = m_h - 40. * s;
            let card_face = stack![
                plate(series_color, s, PlateKind::Metric(pose), alpha, d.gpu_aa),
                pin(heading).x(left_at(38. * s)).y(pad + 18. * s),
                container(readout).align_right(Fill).padding(
                    iced::Padding::default()
                        .top(pad + 14. * s)
                        .right(pad + 26. * s + 34. * s * LEAN)
                ),
                pin(graph_row)
                    .x(left_at(graph_y + graph_h * 0.5))
                    .y(pad + graph_y),
                pin(
                    label(subtitle, d.mono_font, 16. * s, d.text.scale_alpha(alpha))
                        .wrapping(text::Wrapping::None)
                )
                .x(left_at(sub_y))
                .y(pad + sub_y),
            ]
            .width(m_card_w)
            .height(m_h + 2. * pad);
            let x = i as f32 * m_step - size.width * 0.04 * (1. - enter);
            let y = m_top_room + size.height * (0.01 * (1. - enter) - 0.013 * pose.lift);
            if alpha > 0. && !motion.is_closing() {
                metric_hits.push((
                    i,
                    Outline::new(
                        iced::Rectangle {
                            x,
                            y,
                            width: m_card_w,
                            height: m_h + 2. * pad,
                        },
                        pad,
                    ),
                ));
            }
            metric_cards = metric_cards.push(pin(card_face).x(x).y(y));
        }
        metric_cards = metric_cards.push(
            Canvas::new(MetricRail { hits: metric_hits })
                .width(m_row_w + 2. * pad)
                .height(m_h + 2. * pad + m_top_room),
        );

        // ── 4. Rangée 2 : Rail disques plein bord 100vw (sans titre, look-ahead exact SpacesTrack) ──
        let disk_track = DisksTrack::new(size.width, size.height, metrics.disks.len());
        let disk_scroll_x = motion
            .disks_scroll_value(d.reduced)
            .clamp(0., disk_track.max_scroll());
        let rail_origin = size.width;
        let disk_top_room = 28. * s;
        let disk_stage_h = disk_track.card_h + 2. * disk_track.pad + disk_top_room + 14. * s;
        let mut disk_cards = stack![
            Space::new()
                .width(disk_track.total_w + rail_origin * 2.)
                .height(disk_stage_h)
        ];
        let mut disk_hits = Vec::with_capacity(metrics.disks.len());
        for (idx, disk) in metrics.disks.iter().enumerate() {
            let enter = motion.entrance(3 + idx);
            let alpha = enter * vis;
            let pose = motion.disk_pose(idx);
            let status = disk.status();
            let tone = disk_status_color(status, &d);
            let critical = status == DiskStatus::Critical;
            let card_w = disk_track.card_w;
            let card_h = disk_track.card_h;
            let d_pad = disk_track.pad;
            let d_lean = card_h * LEAN;
            let x = disk_track.side_pad + idx as f32 * disk_track.step
                - disk_scroll_x
                - size.width * 0.04 * (1. - enter);
            let y = disk_top_room + size.height * (0.01 * (1. - enter) - 0.011 * pose.lift);
            if x + card_w < -60. * s || x > size.width + 60. * s {
                continue;
            }
            if alpha > 0. && !motion.is_closing() {
                disk_hits.push((
                    idx,
                    Outline::new(
                        iced::Rectangle {
                            x,
                            y,
                            width: card_w,
                            height: card_h + 2. * d_pad,
                        },
                        d_pad,
                    ),
                    (!disk.mounted).then(|| disk.mount.clone()),
                ));
            }
            let mount_color = if disk.primary { d.accent } else { d.text }.scale_alpha(alpha);
            let mount_border = if disk.primary {
                d.accent.scale_alpha(0.55 * alpha)
            } else {
                d.frame_idle.scale_alpha(0.52 * alpha)
            };
            let mount_pill = container(label(&disk.mount, d.mono_font, 14. * s, mount_color))
                .padding([3. * s, 8. * s])
                .style(move |_| container::Style {
                    background: Some(d.frame_ink.scale_alpha(0.90 * alpha).into()),
                    border: iced::border::width(1).color(mount_border),
                    ..Default::default()
                });
            let state_pill = container(label(
                status.label(),
                d.control_font,
                11. * s,
                d.canvas.scale_alpha(alpha),
            ))
            .padding([4. * s, 9. * s])
            .style(move |_| container::background(tone.scale_alpha(alpha)));
            let top_row = row![
                row![
                    Glyph::Disk.image(22. * s).opacity(alpha),
                    mount_pill,
                    label(
                        &disk.label,
                        d.control_font,
                        14. * s,
                        d.muted.scale_alpha(alpha)
                    )
                    .wrapping(text::Wrapping::None),
                ]
                .align_y(Center)
                .spacing(9. * s)
                .width(Fill),
                row![
                    state_pill,
                    if disk.mounted {
                        row![
                            label(
                                format!("{}", disk.percent.round().clamp(0., 100.) as u8),
                                d.display_font,
                                38. * s,
                                d.text.scale_alpha(alpha)
                            )
                            .line_height(text::LineHeight::Relative(0.86)),
                            label("%", d.display_font, 22. * s, tone.scale_alpha(alpha))
                                .line_height(text::LineHeight::Relative(0.86)),
                        ]
                        .align_y(iced::Alignment::End)
                        .spacing(1. * s)
                    } else {
                        row![
                            label("—", d.display_font, 36. * s, d.muted.scale_alpha(alpha))
                                .line_height(text::LineHeight::Relative(0.86))
                        ]
                        .align_y(iced::Alignment::End)
                    },
                ]
                .align_y(Center)
                .spacing(10. * s),
            ]
            .align_y(Center)
            .spacing(8. * s);
            let filled_segs = disk.filled_segments(22);
            let bar_reveal = motion.disk_bar_reveal(idx, d.reduced);
            let bar_widget: View<'static> = if d.gpu_aa {
                iced::widget::shader(crate::plate_shader::PlateProgram {
                    color: tone,
                    s,
                    inset: 0.,
                    line: 0.,
                    alpha,
                    border: bar_reveal,
                    slice: 0.,
                    edge: 0.,
                    brightness: 1.,
                    active: false,
                    mode: crate::plate_shader::Mode::DiskBar {
                        filled: filled_segs,
                        total: 22,
                    },
                })
                .width(Fill)
                .height(18. * s)
                .into()
            } else {
                Canvas::new(DiskBarCanvas {
                    filled: filled_segs,
                    total: 22,
                    tone: tone.scale_alpha(alpha),
                    steel: d.frame_idle.scale_alpha(alpha),
                    ink: d.frame_ink.scale_alpha(alpha),
                    reveal: bar_reveal,
                    s,
                })
                .width(Fill)
                .height(18. * s)
                .into()
            };
            let meta_row = row![
                label(
                    disk.summary_line(),
                    d.mono_font,
                    12. * s,
                    d.text.scale_alpha(alpha)
                )
                .wrapping(text::Wrapping::None),
                Space::new().width(Fill),
                label(
                    disk.fs_line(),
                    d.mono_font,
                    12. * s,
                    d.muted.scale_alpha(alpha)
                )
                .wrapping(text::Wrapping::None),
            ]
            .align_y(Center)
            .padding(iced::Padding::new(0.).right(96. * s));
            let body = container(
                column![top_row, bar_widget, meta_row]
                    .spacing(10. * s)
                    .width(Fill)
                    .height(Fill),
            )
            .padding(
                iced::Padding::default()
                    .top(d_pad + 13. * s)
                    .bottom(d_pad + 13. * s)
                    .left(d_pad + d_lean + 18. * s)
                    .right(d_pad + 20. * s),
            )
            .width(Fill)
            .height(Fill);
            let card_view = stack![
                plate(
                    tone,
                    s,
                    PlateKind::Disk {
                        pose,
                        critical,
                        left_bar: true,
                    },
                    alpha,
                    d.gpu_aa,
                ),
                body,
            ]
            .width(card_w)
            .height(card_h + 2. * d_pad);
            disk_cards = disk_cards.push(pin(card_view).x(rail_origin + x).y(y));
        }
        let clipped_disks = scrollable(pin(disk_cards).x(-rail_origin))
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::hidden(),
            ))
            .width(size.width)
            .height(disk_stage_h);
        let disks_layer: View = if metrics.disks.is_empty() {
            Space::new().width(size.width).height(0.).into()
        } else {
            stack![
                clipped_disks,
                Canvas::new(DiskRail { hits: disk_hits })
                    .width(size.width)
                    .height(disk_stage_h),
            ]
            .into()
        };

        // ── 5. Rangée 3 : Réseau, Volume PipeWire & Actions Session ──
        let ctrl_enter = motion.entrance(2);
        let ctrl_alpha = ctrl_enter * vis;
        let s_h = 102. * s;
        let s_lean = s_h * LEAN;
        let c_gap = 16. * s;
        let c_row_w = m_row_w;
        let avail = c_row_w - 5. * c_gap - s_lean;
        let weights = [0.96_f32, 0.86, 1.78, 0.63, 0.63, 0.63];
        let total_weight: f32 = weights.iter().sum();
        let col_w = |idx: usize| avail * (weights[idx] / total_weight);
        let col_x = |idx: usize| -> f32 { (0..idx).map(|k| col_w(k) + c_gap).sum() };
        let c_top_room = 10. * s;
        let mut strip = stack![
            Space::new()
                .width(c_row_w + 2. * pad)
                .height(s_h + 2. * pad + c_top_room)
        ];

        for (i, (name, icon, link)) in [
            ("ETHERNET", Glyph::Ethernet, &metrics.network.ethernet),
            (
                "WI-FI",
                if metrics.network.wifi.connected {
                    Glyph::Wifi
                } else {
                    Glyph::WifiOff
                },
                &metrics.network.wifi,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let color = if link.connected {
                d.accent
            } else {
                d.frame_idle
            };
            let detail = if link.detail.to_lowercase().contains("connecté") {
                link.detail.clone()
            } else {
                format!(
                    "{} · {}",
                    if link.connected {
                        "Connecté"
                    } else {
                        "Déconnecté"
                    },
                    link.detail
                )
            };
            let body = row![
                icon.image(30. * s).opacity(ctrl_alpha),
                column![
                    label(
                        name,
                        d.display_font,
                        28. * s,
                        d.text.scale_alpha(ctrl_alpha)
                    )
                    .line_height(text::LineHeight::Relative(0.92)),
                    label(
                        detail,
                        d.mono_font,
                        13. * s,
                        d.muted.scale_alpha(ctrl_alpha)
                    )
                    .wrapping(text::Wrapping::None),
                ]
                .spacing(3. * s),
            ]
            .align_y(Center)
            .spacing(14. * s);
            let card = stack![
                plate(
                    color,
                    s,
                    PlateKind::Strip(StripRole::Network, Pose::default()),
                    ctrl_alpha,
                    d.gpu_aa,
                ),
                container(body)
                    .padding([pad + 8. * s, pad + s_lean + 18. * s])
                    .center_y(Fill)
                    .width(Fill),
            ]
            .width(col_w(i) + s_lean + 2. * pad)
            .height(s_h + 2. * pad);
            strip = strip.push(
                pin(system_chrome_entry(card, size, ctrl_enter))
                    .x(col_x(i))
                    .y(c_top_room),
            );
        }

        // Volume PipeWire
        let audio = &metrics.audio;
        let mute_tick = motion.tick_progress(Action::Mute);
        let vol_tone = if !audio.available {
            d.muted
        } else if audio.muted {
            d.error
        } else {
            d.accent
        };
        let speaker = if audio.muted {
            Glyph::VolumeMuted
        } else {
            Glyph::Volume
        };
        let icon_side = 30. * s * pulse_scale(mute_tick);
        let volume_icon = if audio.available {
            speaker.image(icon_side).opacity(ctrl_alpha)
        } else {
            speaker.tinted(icon_side, d.muted.scale_alpha(ctrl_alpha))
        };
        let mute_btn = hover(
            target(
                container(volume_icon).center(36. * s),
                "audio-mute".into(),
                if audio.muted {
                    "Réactiver le son".into()
                } else {
                    "Couper le son".into()
                },
                audio.available && !motion.is_closing(),
                Message::ToggleMute,
            ),
            Action::Mute,
        );
        let vol_value_text = if !audio.available {
            "indisponible".to_owned()
        } else if audio.muted {
            "MUET".into()
        } else {
            format!("{} %", audio.volume)
        };
        let vol_value_color = if !audio.available {
            d.muted
        } else if audio.muted {
            d.error
        } else {
            d.text
        }
        .scale_alpha(ctrl_alpha);
        let active_bar_color = d.accent.scale_alpha(ctrl_alpha);
        let rail_bg = d.frame_idle.scale_alpha(0.22 * ctrl_alpha);
        let handle_border = d.frame_idle.scale_alpha(0.55 * ctrl_alpha);
        let slider_widget: View = if audio.available && !audio.muted {
            slider(0..=100, audio.volume, Message::SetVolume)
                .width(Fill)
                .height(16. * s)
                .style(move |_, _| slider::Style {
                    rail: slider::Rail {
                        backgrounds: (active_bar_color.into(), rail_bg.into()),
                        width: 10. * s,
                        border: iced::Border::default().color(handle_border).width(1.),
                    },
                    handle: slider::Handle {
                        shape: slider::HandleShape::Rectangle {
                            width: (5. * s).round().max(1.) as u16,
                            border_radius: Default::default(),
                        },
                        background: d.text.scale_alpha(ctrl_alpha).into(),
                        border_width: 1.,
                        border_color: d.frame_ink.scale_alpha(ctrl_alpha),
                    },
                })
                .into()
        } else {
            container(Space::new().width(Fill).height(10. * s))
                .style(move |_| container::Style {
                    background: Some(rail_bg.into()),
                    border: iced::Border::default().color(handle_border).width(1.),
                    ..Default::default()
                })
                .into()
        };
        let mut vol_pose = motion.volume_pose();
        if audio.muted {
            vol_pose.border = 1.;
        }
        let vol_lit = vol_pose.lift;
        let audio_body = row![
            mute_btn,
            column![
                label(
                    "VOLUME · PIPEWIRE",
                    d.control_font,
                    13. * s,
                    if audio.muted {
                        d.error.scale_alpha(ctrl_alpha)
                    } else {
                        d.muted.scale_alpha(ctrl_alpha)
                    }
                ),
                slider_widget,
            ]
            .spacing(7. * s)
            .width(Fill),
            label(
                vol_value_text,
                d.display_font,
                if !audio.available {
                    24.
                } else if audio.muted {
                    32.
                } else {
                    40.
                } * s,
                vol_value_color,
            )
            .wrapping(text::Wrapping::None),
        ]
        .align_y(Center)
        .spacing(14. * s);
        let vol_card = hover(
            stack![
                plate(
                    vol_tone,
                    s,
                    PlateKind::Strip(StripRole::Volume, vol_pose),
                    ctrl_alpha,
                    d.gpu_aa,
                ),
                container(audio_body)
                    .padding([pad + 8. * s, pad + s_lean + 20. * s])
                    .center_y(Fill)
                    .width(Fill),
            ]
            .width(col_w(2) + s_lean + 2. * pad)
            .height(s_h + 2. * pad),
            Action::Volume,
        );
        strip = strip.push(
            pin(system_chrome_entry(vol_card, size, ctrl_enter))
                .x(col_x(2))
                .y(c_top_room - 6. * s * vol_lit),
        );

        // Actions de session : Verrouiller, Redémarrer, Éteindre (icône nue + libellé, 2 clics inline)
        for (index, (action, highlight, title, idle_label)) in [
            (
                SessionAction::Lock,
                Action::Lock,
                "VERROUILLER",
                "Verrouiller",
            ),
            (
                SessionAction::Reboot,
                Action::Reboot,
                "REDÉMARRER",
                "Redémarrer",
            ),
            (
                SessionAction::PowerOff,
                Action::PowerOff,
                "ÉTEINDRE",
                "Éteindre",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let pending = pending_session == Some(action);
            let lit = motion.highlight(highlight);
            let progress = motion.icon_progress(highlight);
            let arrive = if pending && !d.reduced {
                cubic(CURVE, ((1. - remaining) * 4. / 0.180).clamp(0., 1.))
            } else {
                1.
            };
            let power = action == SessionAction::PowerOff;
            let tone = if power { d.error } else { d.accent };
            let level = if pending { 1. } else { lit };
            let fg = mix(if power { tone } else { d.text }, d.canvas, level)
                .scale_alpha(ctrl_alpha * arrive);
            let name_col = mix(if power { tone } else { d.muted }, d.canvas, level)
                .scale_alpha(ctrl_alpha * arrive);
            let btn_w = col_w(3 + index);
            let mut body = column![].align_x(Center).spacing(5. * s);
            if !pending {
                let icon: View = action_icon(
                    match action {
                        SessionAction::Lock => ActionIcon::Lock,
                        SessionAction::Reboot => ActionIcon::Reboot,
                        SessionAction::PowerOff => ActionIcon::PowerOff,
                    },
                    s * 0.74,
                    lit,
                    progress,
                    ctrl_alpha * arrive,
                    &d,
                );
                body = body.push(icon).push(
                    label(idle_label.to_uppercase(), d.control_font, 11. * s, name_col)
                        .wrapping(text::Wrapping::None),
                );
            } else {
                body = body
                    .push(label(title, d.display_font, 20. * s, fg).wrapping(text::Wrapping::None))
                    .push(label("CONFIRMER", d.control_font, 12. * s, fg))
                    .push(label(
                        "Échap annuler",
                        d.mono_font,
                        10. * s,
                        fg.scale_alpha(0.78),
                    ));
            }
            let sess_pose = Pose {
                border: level,
                lift: level,
                ..Pose::default()
            };
            let kind = PlateKind::Power {
                lit: level,
                remaining: pending.then_some(remaining),
                power,
                pose: sess_pose,
            };
            let tile_stack = stack![
                plate(tone, s, kind, ctrl_alpha, d.gpu_aa),
                container(shifted(body, 0., -4. * s * (1. - arrive))).center(Fill),
            ]
            .width(btn_w + s_lean + 2. * pad)
            .height(s_h + 2. * pad);
            let tile = hover(
                target(
                    tile_stack,
                    action.control_id().into(),
                    if pending {
                        format!("{title} · Confirmer dans les quatre secondes")
                    } else {
                        title.into()
                    },
                    !motion.is_closing() && session_error.is_none(),
                    Message::Session(action),
                ),
                highlight,
            );
            strip = strip.push(
                pin(system_chrome_entry(tile, size, ctrl_enter))
                    .x(col_x(3 + index))
                    .y(c_top_room - 6. * s * level),
            );
        }

        if let Some(error_msg) = session_error.as_deref() {
            let banner = top_rule(
                container(
                    row![
                        label(error_msg, d.control_font, 20. * s, d.error),
                        button("session-cancel", "Fermer", true, Message::SessionCancel, &d),
                    ]
                    .align_y(Center)
                    .spacing(24. * s),
                )
                .center(Fill)
                .width(c_row_w + 2. * pad)
                .height(s_h + 2. * pad),
                d.frame_ink,
                d.error,
            );
            strip = strip.push(pin(banner).x(0.).y(c_top_room));
        }

        // ── 6. Pied de page : raccourcis clavier ──
        let foot_alpha = motion.entrance(3) * vis;
        let kbd_pill = |txt: &str| {
            container(label(
                txt,
                d.mono_font,
                13. * s,
                d.text.scale_alpha(foot_alpha),
            ))
            .padding([3. * s, 8. * s])
            .style(move |_| container::Style {
                background: Some(d.raised.scale_alpha(0.92 * foot_alpha).into()),
                border: iced::border::width(1).color(d.frame_idle.scale_alpha(foot_alpha)),
                ..Default::default()
            })
        };
        let footer = row![
            row![
                kbd_pill("←"),
                kbd_pill("→"),
                label(
                    "Défiler disques",
                    d.control_font,
                    14. * s,
                    d.accent.scale_alpha(foot_alpha)
                ),
            ]
            .align_y(Center)
            .spacing(7. * s),
            row![
                kbd_pill("Espace"),
                label(
                    "Lecture / Pause",
                    d.control_font,
                    14. * s,
                    d.muted.scale_alpha(foot_alpha)
                ),
            ]
            .align_y(Center)
            .spacing(7. * s),
            row![
                kbd_pill("M"),
                label(
                    "Muet",
                    d.control_font,
                    14. * s,
                    d.muted.scale_alpha(foot_alpha)
                ),
            ]
            .align_y(Center)
            .spacing(7. * s),
            row![
                kbd_pill("Échap"),
                label(
                    "Fermer",
                    d.control_font,
                    14. * s,
                    d.muted.scale_alpha(foot_alpha)
                ),
            ]
            .align_y(Center)
            .spacing(7. * s),
        ]
        .align_y(Center)
        .spacing(26. * s);

        let content = container(
            column![
                container(host_pill)
                    .width(size.width)
                    .padding(iced::Padding::new(0.).left((side_margin - pad).max(0.))),
                Space::new().height(4. * s),
                header_band,
                Space::new().height(Fill),
                container(metric_cards)
                    .width(size.width)
                    .padding(iced::Padding::new(0.).left(side_margin + 20. * s - pad)),
                disks_layer,
                container(strip)
                    .width(size.width)
                    .padding(iced::Padding::new(0.).left(side_margin + 20. * s - pad)),
                Space::new().height(Fill),
                container(footer).center_x(size.width),
            ]
            .width(size.width)
            .height(Fill),
        )
        .width(size.width)
        .height(size.height)
        .padding(iced::Padding::new(0.).top(32. * s).bottom(24. * s));

        page(content.into(), size, &d, &motion)
    })
    .into()
}

fn disk_status_color(status: DiskStatus, d: &Design) -> Color {
    match status {
        DiskStatus::System => d.accent,
        DiskStatus::Healthy => d.cool,
        DiskStatus::Warning => d.warn,
        DiskStatus::Critical => d.error,
        DiskStatus::Standby => d.frame_idle,
    }
}

fn compact_clock_face(time: &str, d: &Design, s: f32, alpha: f32) -> View<'static> {
    let digit = |part: &str, color: Color| {
        label(part, d.display_font, 76. * s, color)
            .line_height(text::LineHeight::Relative(0.86))
            .wrapping(text::Wrapping::None)
    };
    if let Some((hours, _)) = time.split_once(':') {
        stack![
            digit(time, d.text.scale_alpha(alpha)),
            row![
                digit(hours, Color::TRANSPARENT),
                digit(":", d.accent.scale_alpha(alpha)),
            ],
        ]
        .into()
    } else {
        digit(time, d.text.scale_alpha(alpha)).into()
    }
}

fn system_chrome_entry<'a>(body: impl Into<View<'a>>, size: Size, enter: f32) -> View<'a> {
    if enter >= 0.999 {
        return body.into();
    }
    iced::widget::float(body.into())
        .translate(move |_, _| {
            iced::Vector::new(
                -size.width * 0.02 * (1. - enter),
                size.height * 0.006 * (1. - enter),
            )
        })
        .into()
}

struct ObliqueSlash {
    accent: Color,
    steel: Color,
    ink: Color,
    s: f32,
}

impl canvas::Program<Message> for ObliqueSlash {
    type State = CachedCanvas<([u32; 4], [u32; 4], [u32; 4], u32)>;
    fn draw(
        &self,
        cache: &Self::State,
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let key = (
            color_key(self.accent),
            color_key(self.steel),
            color_key(self.ink),
            self.s.to_bits(),
        );
        let geom = cache.draw(key, renderer, bounds.size(), |frame| {
            let h = bounds.height;
            let lean = h * 16_f32.to_radians().tan();
            let w = (3. * self.s).max(1.5);
            let x0 = (bounds.width - lean - w) * 0.5;
            let make = |dx: f32, dy: f32| {
                canvas::Path::new(|p| {
                    p.move_to(Point::new(x0 + lean + dx, dy));
                    p.line_to(Point::new(x0 + lean + w + dx, dy));
                    p.line_to(Point::new(x0 + w + dx, h + dy));
                    p.line_to(Point::new(x0 + dx, h + dy));
                    p.close();
                })
            };
            frame.fill(&make(-3. * self.s, 3. * self.s), self.ink);
            let grad = canvas::gradient::Linear::new(Point::ORIGIN, Point::new(0., h))
                .add_stop(0., self.accent)
                .add_stop(1., self.steel);
            frame.fill(&make(0., 0.), grad);
        });
        vec![geom]
    }
}

/// Géométrie partagée du rail disques plein bord (miroir exact de `SpacesTrack`).
pub struct DisksTrack {
    pub viewport: f32,
    pub step: f32,
    pub card_w: f32,
    pub card_h: f32,
    pub side_pad: f32,
    pub pad: f32,
    pub count: usize,
    total_w: f32,
}

impl DisksTrack {
    pub fn new(width: f32, height: f32, count: usize) -> Self {
        let s = (width / 1920.).min(height / 1080.).max(0.36);
        let side_pad = 120. * s;
        let viewport = (width - 2. * side_pad).max(320. * s);
        let card_h = 134. * s;
        let lean = card_h * LEAN;
        let gap = 20. * s;
        let pad = card_inset(s);
        let visible_w = 518. * s;
        let step = visible_w + gap;
        let card_w = visible_w + lean + 2. * pad;
        let total_w = if count == 0 {
            width
        } else {
            side_pad * 2. + step * (count - 1) as f32 + card_w
        };
        Self {
            viewport,
            step,
            card_w,
            card_h,
            side_pad,
            pad,
            count,
            total_w,
        }
    }

    pub fn max_scroll(&self) -> f32 {
        (self.total_w - 2. * self.side_pad - self.viewport).max(0.)
    }
}

struct MetricRail {
    hits: Vec<(usize, Outline)>,
}

#[derive(Default)]
struct MetricPointer {
    hovered: Option<usize>,
}

impl MetricRail {
    fn hit(&self, bounds: iced::Rectangle, cursor: iced::mouse::Cursor) -> Option<usize> {
        let local = cursor.position_in(bounds)?;
        self.hits
            .iter()
            .rev()
            .find(|(_, shape)| shape.contains(local))
            .map(|(idx, _)| *idx)
    }
}

impl canvas::Program<Message> for MetricRail {
    type State = MetricPointer;
    fn update(
        &self,
        pointer: &mut MetricPointer,
        event: &canvas::Event,
        bounds: iced::Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        use iced::mouse::Event;
        match event {
            canvas::Event::Mouse(Event::CursorMoved { .. } | Event::CursorEntered) => {
                let hit = self.hit(bounds, cursor);
                if pointer.hovered != hit {
                    pointer.hovered = hit;
                    return Some(canvas::Action::publish(Message::SelectMetric(hit)));
                }
            }
            canvas::Event::Mouse(Event::CursorLeft) if pointer.hovered.take().is_some() => {
                return Some(canvas::Action::publish(Message::SelectMetric(None)));
            }
            _ => {}
        }
        None
    }

    fn draw(
        &self,
        _: &MetricPointer,
        _: &iced::Renderer,
        _: &iced::Theme,
        _: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        Vec::new()
    }
}

struct DiskRail {
    hits: Vec<(usize, Outline, Option<String>)>,
}

#[derive(Default)]
struct DiskPointer {
    hovered: Option<usize>,
    pressed: Option<usize>,
}

impl DiskRail {
    fn hit(
        &self,
        bounds: iced::Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Option<(usize, Option<&str>)> {
        let local = cursor.position_in(bounds)?;
        self.hits
            .iter()
            .rev()
            .find(|(_, shape, _)| shape.contains(local))
            .map(|(idx, _, mount)| (*idx, mount.as_deref()))
    }
}

impl canvas::Program<Message> for DiskRail {
    type State = DiskPointer;
    fn update(
        &self,
        pointer: &mut DiskPointer,
        event: &canvas::Event,
        bounds: iced::Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        use iced::mouse::{Button, Event};
        let hit = self.hit(bounds, cursor);
        let hit_idx = hit.map(|(idx, _)| idx);
        match event {
            canvas::Event::Mouse(Event::CursorMoved { .. } | Event::CursorEntered) => {
                if pointer.hovered != hit_idx {
                    pointer.hovered = hit_idx;
                    return Some(canvas::Action::publish(Message::SelectDisk(hit_idx)));
                }
            }
            canvas::Event::Mouse(Event::ButtonPressed(Button::Left)) => {
                if let Some((idx, Some(_))) = hit {
                    pointer.pressed = Some(idx);
                    return Some(canvas::Action::capture());
                }
                pointer.pressed = None;
            }
            canvas::Event::Mouse(Event::ButtonReleased(Button::Left)) => {
                if let Some(pressed) = pointer.pressed.take() {
                    if let Some((idx, Some(mount))) = hit
                        && idx == pressed
                    {
                        return Some(
                            canvas::Action::publish(Message::MountDisk(mount.to_owned()))
                                .and_capture(),
                        );
                    }
                    return Some(canvas::Action::capture());
                }
            }
            canvas::Event::Mouse(Event::CursorLeft) => {
                pointer.pressed = None;
                if pointer.hovered.take().is_some() {
                    return Some(canvas::Action::publish(Message::SelectDisk(None)));
                }
            }
            _ => {}
        }
        None
    }

    fn mouse_interaction(
        &self,
        _: &DiskPointer,
        bounds: iced::Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> iced::mouse::Interaction {
        if self
            .hit(bounds, cursor)
            .is_some_and(|(_, mount)| mount.is_some())
        {
            iced::mouse::Interaction::Pointer
        } else {
            iced::mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        _: &DiskPointer,
        _: &iced::Renderer,
        _: &iced::Theme,
        _: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        Vec::new()
    }
}

struct DiskBarCanvas {
    filled: u8,
    total: u8,
    tone: Color,
    steel: Color,
    ink: Color,
    reveal: f32,
    s: f32,
}

impl canvas::Program<Message> for DiskBarCanvas {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let inset = 1.0_f32;
        let ih_box = (h - 2. * inset).max(1.);
        let box_lean = ih_box * LEAN;
        let box_path = canvas::Path::new(|p| {
            p.move_to(Point::new(inset + box_lean, inset));
            p.line_to(Point::new(w - inset, inset));
            p.line_to(Point::new(w - inset - box_lean, h - inset));
            p.line_to(Point::new(inset, h - inset));
            p.close();
        });
        frame.fill(&box_path, self.ink.scale_alpha(0.94));
        let pad_y = 2.5 * self.s;
        let pad_x = 3.0 * self.s;
        let y0 = inset + pad_y;
        let y1 = h - inset - pad_y;
        let ih = (y1 - y0).max(1.);
        let y_mid = h * 0.5;
        let tan16 = 16_f32.to_radians().tan();
        let extra_lean = ((tan16 - LEAN) * ih * 0.5).max(0.);
        let x_start = inset + (h - inset - y_mid) * LEAN + pad_x + extra_lean;
        let x_end = w - inset - (y_mid - inset) * LEAN - pad_x - extra_lean;
        let iw = (x_end - x_start).max(1.);
        let total = usize::from(self.total.max(1));
        let gap = 3. * self.s;
        let step = (iw + gap) / total as f32;
        let seg_w = (step - gap).max(1.);
        let lean = ih * tan16;
        for idx in 0..total {
            let x0 = x_start + idx as f32 * step;
            let seg_path = |frac: f32| {
                let sw = seg_w * frac;
                canvas::Path::new(|p| {
                    p.move_to(Point::new(x0 + lean * 0.5, y0));
                    p.line_to(Point::new(x0 + sw + lean * 0.5, y0));
                    p.line_to(Point::new(x0 + sw - lean * 0.5, y1));
                    p.line_to(Point::new(x0 - lean * 0.5, y1));
                    p.close();
                })
            };
            frame.fill(&seg_path(1.), self.steel.scale_alpha(0.16));
            if idx < usize::from(self.filled) {
                let seg_t = ((self.reveal * total as f32 - idx as f32) * 1.4).clamp(0., 1.);
                if seg_t > 0.001 {
                    frame.fill(&seg_path(seg_t), self.tone);
                }
            }
        }
        frame.stroke(
            &box_path,
            canvas::Stroke::default()
                .with_color(self.steel.scale_alpha(0.45))
                .with_width(1.),
        );
        vec![frame.into_geometry()]
    }
}

// Keep only settled endpoints permanently. Zoom and CSS filter have independent
// easing, so a single shared quantized time step cannot describe the portrait.
const CAST: &[u8] = include_bytes!("../../docs/design/ligne-de-nuit/assets/cast.png");
// CSS skewX(-7deg). The same slope drives the portrait mask, outline,
// pointer projection and rail spacing.
/// Shared geometry for drawing, keyboard navigation and wheel scrolling.
pub struct SpacesTrack {
    pub viewport: f32,
    pub step: f32,
    pub card_w: f32,
    side_pad: f32,
    h: f32,
    lean: f32,
    pad: f32,
    total_w: f32,
}

impl SpacesTrack {
    pub fn new(width: f32, height: f32, count: usize) -> Self {
        let s = (width / 1920.).min(height / 1080.).max(0.36);
        let side_pad = width * 0.05;
        let viewport = width - 2. * side_pad;
        let h = (height * 0.578).min(width * 0.325);
        let lean = h * LEAN;
        let gap = 22. * s;
        let pad = card_inset(s);
        let step = (h * 0.532).max(280. * s);
        let card_w = step - gap + lean + 2. * pad;
        let total_w = if count == 0 {
            width
        } else {
            side_pad * 2. + step * (count - 1) as f32 + card_w
        };
        Self {
            viewport,
            step,
            card_w,
            side_pad,
            h,
            lean,
            pad,
            total_w,
        }
    }

    pub fn max_scroll(&self) -> f32 {
        (self.total_w - 2. * self.side_pad - self.viewport).max(0.)
    }
}

// Keep the outer edge fixed while the border grows inward. Allow for
// the offset echo, outer ink stroke and its miter even on small logical viewports.
fn card_inset(s: f32) -> f32 {
    (10. * s + 2.).ceil()
}

#[derive(Clone, Copy)]
struct Outline {
    rect: iced::Rectangle,
    inset: f32,
}
impl Outline {
    fn new(rect: iced::Rectangle, inset: f32) -> Self {
        Self { rect, inset }
    }
    fn sides(&self, y: f32) -> (f32, f32) {
        let r = self.rect;
        // Undo skewX(-7deg) at this scan line. A moving card has its own
        // origin and inset, including during a keyboard focus reversal.
        let skew = (y - r.y - self.inset) * LEAN;
        let dx = (r.height - 2. * self.inset) * LEAN;
        (
            r.x + dx + self.inset - skew,
            r.x + r.width - self.inset - skew,
        )
    }
    fn contains(&self, p: Point) -> bool {
        let r = self.rect;
        if p.y < r.y + self.inset || p.y >= r.y + r.height - self.inset {
            return false;
        }
        let (left, right) = self.sides(p.y);
        p.x >= left && p.x < right
    }
    fn path(self) -> canvas::Path {
        let top = self.rect.y + self.inset;
        let bottom = self.rect.y + self.rect.height - self.inset;
        let (tl, tr) = self.sides(top);
        let (bl, br) = self.sides(bottom);
        canvas::Path::new(|p| {
            p.move_to(Point::new(tl, top));
            p.line_to(Point::new(tr, top));
            p.line_to(Point::new(br, bottom));
            p.line_to(Point::new(bl, bottom));
            p.close();
        })
    }
}

// Keep focus traversal and scroll reveal without a rectangular pointer
// handler or a second focus decoration. Plate paints the focus itself.
struct CardKeys {
    id: iced::advanced::widget::Id,
    activate: Message,
}

use crate::focus::Interaction;
use iced::advanced::{
    Layout, Widget, layout,
    widget::{Operation, Tree, tree},
};

impl Widget<Message, iced::Theme, iced::Renderer> for CardKeys {
    fn size(&self) -> Size<iced::Length> {
        Size::new(Fill, Fill)
    }
    fn layout(
        &mut self,
        _: &mut Tree,
        _: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Fill, Fill)
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Interaction>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Interaction::default())
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _: &iced::Renderer,
        op: &mut dyn Operation,
    ) {
        op.container(Some(&self.id), layout.bounds());
        op.focusable(
            Some(&self.id),
            layout.bounds(),
            tree.state.downcast_mut::<Interaction>(),
        );
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &iced::Event,
        _: Layout<'_>,
        _: iced::mouse::Cursor,
        _: &iced::Renderer,
        _: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, Message>,
        _: &iced::Rectangle,
    ) {
        use iced::keyboard::{Event, Key, key::Named};
        let state = tree.state.downcast_mut::<Interaction>();
        if !state.focused {
            return;
        }
        match event {
            iced::Event::Keyboard(Event::KeyPressed {
                key: Key::Named(Named::Enter | Named::Space),
                repeat,
                ..
            }) => state.arm(true, *repeat),
            iced::Event::Keyboard(Event::KeyReleased {
                key: Key::Named(Named::Enter | Named::Space),
                ..
            }) => {
                if state.release(true) {
                    shell.publish(self.activate.clone());
                }
            }
            iced::Event::Window(iced::window::Event::Unfocused) => {
                state.cancel();
                return;
            }
            _ => return,
        }
        shell.capture_event();
    }
    fn draw(
        &self,
        _: &Tree,
        _: &mut iced::Renderer,
        _: &iced::Theme,
        _: &iced::advanced::renderer::Style,
        _: Layout<'_>,
        _: iced::mouse::Cursor,
        _: &iced::Rectangle,
    ) {
    }
}

struct Rail {
    output: u32,
    hits: Vec<(WorkspaceId, Outline)>,
}

#[derive(Default)]
struct Pointer {
    hovered: Option<WorkspaceId>,
    pressed: Option<WorkspaceId>,
}

impl Rail {
    fn hit(&self, bounds: iced::Rectangle, cursor: iced::mouse::Cursor) -> Option<&WorkspaceId> {
        let local = cursor.position_in(bounds)?;
        self.hits
            .iter()
            .rev()
            .find(|(_, shape)| shape.contains(local))
            .map(|(id, _)| id)
    }
}

impl canvas::Program<Message> for Rail {
    type State = Pointer;
    fn update(
        &self,
        pointer: &mut Pointer,
        event: &canvas::Event,
        bounds: iced::Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        use iced::mouse::{Button, Event};
        let hit = self.hit(bounds, cursor);
        let output = self.output;
        match event {
            canvas::Event::Mouse(Event::CursorMoved { .. } | Event::CursorEntered) => {
                if pointer.hovered.as_ref() != hit {
                    pointer.hovered = hit.cloned();
                    if let Some(id) = hit {
                        return Some(
                            canvas::Action::publish(Message::Select {
                                output,
                                workspace: id.clone(),
                            })
                            .and_capture(),
                        );
                    }
                }
            }
            canvas::Event::Mouse(Event::ButtonPressed(Button::Left)) => {
                pointer.pressed = hit.cloned();
                if hit.is_some() {
                    return Some(canvas::Action::capture());
                }
            }
            canvas::Event::Mouse(Event::ButtonReleased(Button::Left)) => {
                if let Some(pressed) = pointer.pressed.take() {
                    if hit == Some(&pressed) {
                        return Some(
                            canvas::Action::publish(Message::Activate {
                                output,
                                workspace: pressed,
                            })
                            .and_capture(),
                        );
                    }
                    return Some(canvas::Action::capture());
                }
            }
            canvas::Event::Mouse(Event::CursorLeft)
            | canvas::Event::Window(iced::window::Event::Unfocused) => {
                *pointer = Pointer::default();
            }
            _ => {}
        }
        None
    }
    fn mouse_interaction(
        &self,
        _: &Pointer,
        bounds: iced::Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> iced::mouse::Interaction {
        if self.hit(bounds, cursor).is_some() {
            iced::mouse::Interaction::Pointer
        } else {
            iced::mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        _: &Pointer,
        _: &iced::Renderer,
        _: &iced::Theme,
        _: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        Vec::new()
    }
}

const ART: f32 = 0.67;
struct Cast {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

impl Cast {
    fn load() -> Self {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(CAST));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().expect("embedded cast.png header");
        let mut pixels = vec![0; reader.output_buffer_size().expect("cast.png bounds")];
        let info = reader
            .next_frame(&mut pixels)
            .expect("embedded cast.png pixels");
        assert_eq!(info.color_type, png::ColorType::Rgb);
        Self {
            width: info.width as usize,
            height: info.height as usize,
            pixels,
        }
    }

    fn slice(&self, index: usize, focus: f32, filter: f32) -> iced::advanced::image::Handle {
        let width = self.width / 5;
        let height = (width as f32 * 1.30) as usize;
        let mut rgba = vec![0; 4 * width * height];
        let zoom = 1. + 0.07 * focus;
        let skew = LEAN * height as f32 / (width as f32 * ART);
        let start = index * self.width / 5;
        let end = (index + 1) * self.width / 5;
        let max_x = (end - 1) as f32;
        let max_y = (self.height - 1) as f32;
        let aa = 1.8 / width as f32;
        let scrim_rgb = [4., 19., 35.];
        for y in 0..height {
            let v = (y as f32 + 0.5) / height as f32;
            let fy = ((self.height - height) as f32 * 0.28
                + height as f32 * (0.5 + (v - 0.5) / zoom))
                .clamp(0., max_y);
            let y0 = fy.floor() as usize;
            let y1 = (y0 + 1).min(self.height - 1);
            let ty = fy - y0 as f32;
            let fade = ((1. - v) / 0.42).clamp(0., 1.);
            let shade = 1. - 0.55 * (1. - v / 0.32).max(0.);
            for x in 0..width {
                let u = (x as f32 + 0.5) / width as f32;
                // Counter-skew the artwork while keeping smooth antialiased slanted edges.
                let local = (u - skew * (1. - v * ART)) / (1. - skew);
                let edge_aa = (local / aa)
                    .clamp(0., 1.)
                    .min(((1. - local) / aa).clamp(0., 1.));
                if edge_aa <= 0. {
                    continue;
                }
                // Prototype top-left diagonal scrim: linear-gradient(135deg, #04132370, transparent 40%).
                let diag = (local + v) * 0.5;
                let scrim = (1. - diag / 0.44).clamp(0., 1.) * 0.48;
                let fx = (start as f32 + (0.5 + (u - 0.55) / zoom) * (end - start) as f32)
                    .clamp(start as f32, max_x);
                let x0 = fx.floor() as usize;
                let x1 = (x0 + 1).min(end - 1);
                let tx = fx - x0 as f32;
                let o00 = (y0 * self.width + x0) * 3;
                let o10 = (y0 * self.width + x1) * 3;
                let o01 = (y1 * self.width + x0) * 3;
                let o11 = (y1 * self.width + x1) * 3;
                let mut rgb = [0.0_f32; 3];
                for (c, channel) in rgb.iter_mut().enumerate() {
                    let top =
                        self.pixels[o00 + c] as f32 * (1. - tx) + self.pixels[o10 + c] as f32 * tx;
                    let bot =
                        self.pixels[o01 + c] as f32 * (1. - tx) + self.pixels[o11 + c] as f32 * tx;
                    *channel = top * (1. - ty) + bot * ty;
                }
                let gray = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
                let pixel = &mut rgba[4 * (y * width + x)..][..4];
                for c in 0..3 {
                    let value = gray + (rgb[c] - gray) * (0.58 + 0.42 * filter);
                    let lit = value * shade * (0.77 + 0.23 * filter);
                    pixel[c] = (lit * (1. - scrim) + scrim_rgb[c] * scrim) as u8;
                }
                pixel[3] = (255. * fade * edge_aa) as u8;
            }
        }
        iced::advanced::image::Handle::from_rgba(width as u32, height as u32, rgba)
    }
}

/// Decode off the rendering thread before the first panel opens.
pub fn preload_portraits() {
    for index in 0..5 {
        let _ = portrait_rest(index, false);
        let _ = portrait_rest(index, true);
    }
}

fn cast_atlas() -> &'static Cast {
    static ATLAS: OnceLock<Cast> = OnceLock::new();
    ATLAS.get_or_init(Cast::load)
}

fn portrait_rest(index: usize, focused: bool) -> iced::advanced::image::Handle {
    static REST: [[OnceLock<iced::advanced::image::Handle>; 2]; 5] =
        [const { [const { OnceLock::new() }; 2] }; 5];
    let slot = index % 5;
    let level = usize::from(focused);
    let value = f32::from(focused);
    REST[slot][level]
        .get_or_init(|| cast_atlas().slice(slot, value, value))
        .clone()
}

fn default_media_cover() -> iced::advanced::image::Handle {
    static COVER: OnceLock<iced::advanced::image::Handle> = OnceLock::new();
    COVER
        .get_or_init(|| {
            let cast = cast_atlas();
            let slice_w = cast.width / 5;
            let side = slice_w.min(cast.height);
            let x0 = (slice_w - side) / 2;
            let y0 = ((cast.height - side) as f32 * 0.14) as usize;
            let mut rgba = vec![0u8; side * side * 4];
            for y in 0..side {
                for x in 0..side {
                    let src = ((y0 + y) * cast.width + (x0 + x)) * 3;
                    let dst = (y * side + x) * 4;
                    rgba[dst] = cast.pixels[src];
                    rgba[dst + 1] = cast.pixels[src + 1];
                    rgba[dst + 2] = cast.pixels[src + 2];
                    rgba[dst + 3] = 255;
                }
            }
            crate::media::cover_texture(side as u32, rgba)
        })
        .clone()
}

struct SkewCoverFrame {
    fill_bg: bool,
    border: Color,
    bg: Color,
    ink: Color,
    pad: f32,
    s: f32,
}

impl canvas::Program<Message> for SkewCoverFrame {
    type State = CachedCanvas<(bool, [u32; 4], [u32; 4], [u32; 4], u32, u32)>;
    fn draw(
        &self,
        cache: &Self::State,
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let key = (
            self.fill_bg,
            color_key(self.border),
            color_key(self.bg),
            color_key(self.ink),
            self.pad.to_bits(),
            self.s.to_bits(),
        );
        let geom = cache.draw(key, renderer, bounds.size(), |frame| {
            let h = (bounds.height - 2. * self.pad).max(1.);
            let w = (bounds.width - 2. * self.pad).max(1.);
            let lean = h * LEAN;
            let x0 = self.pad;
            let y0 = self.pad;
            let make = |dx: f32, dy: f32| {
                canvas::Path::new(|p| {
                    p.move_to(Point::new(x0 + lean + dx, y0 + dy));
                    p.line_to(Point::new(x0 + w + dx, y0 + dy));
                    p.line_to(Point::new(x0 + w - lean + dx, y0 + h + dy));
                    p.line_to(Point::new(x0 + dx, y0 + h + dy));
                    p.close();
                })
            };
            if self.fill_bg {
                frame.fill(&make(-3. * self.s, 3. * self.s), self.ink);
                frame.fill(&make(0., 0.), self.bg);
            } else {
                frame.stroke(
                    &make(0., 0.),
                    canvas::Stroke::default()
                        .with_color(self.border)
                        .with_width((2. * self.s).max(1.5)),
                );
            }
        });
        vec![geom]
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StripRole {
    Network,
    Volume,
}

#[derive(Clone, Copy)]
enum PlateKind {
    Card(usize, Pose, bool),
    Metric(Pose),
    Disk {
        pose: Pose,
        critical: bool,
        left_bar: bool,
    },
    Strip(StripRole, Pose),
    Power {
        lit: f32,
        remaining: Option<f32>,
        power: bool,
        pose: Pose,
    },
}

fn plate(color: Color, s: f32, kind: PlateKind, alpha: f32, gpu_aa: bool) -> View<'static> {
    let plate = Plate {
        color,
        s,
        kind,
        alpha,
    };
    if gpu_aa {
        use crate::plate_shader::{Mode, PlateProgram};
        let (pose, active) = match kind {
            PlateKind::Card(_, pose, active) => (pose, active),
            PlateKind::Metric(pose) => (pose, false),
            PlateKind::Disk { pose, critical, .. } => (pose, critical),
            PlateKind::Strip(role, pose) => (pose, role == StripRole::Network),
            PlateKind::Power { pose, power, .. } => (pose, power),
        };
        let (line, inset) = plate.stroke_metrics(pose);
        let program = |mode| PlateProgram {
            color,
            s,
            inset,
            line,
            alpha,
            border: pose.border,
            slice: pose.slice,
            edge: pose.edge,
            brightness: pose.brightness,
            active,
            mode,
        };
        return match kind {
            PlateKind::Card(index, pose, _) => {
                iced::widget::shader::Shader::new(program(Mode::Portrait {
                    index,
                    zoom: pose.zoom,
                    filter: pose.filter,
                }))
                .width(Fill)
                .height(Fill)
                .into()
            }
            PlateKind::Metric(_) => iced::widget::shader::Shader::new(program(Mode::Metric))
                .width(Fill)
                .height(Fill)
                .into(),
            PlateKind::Disk {
                critical, left_bar, ..
            } => iced::widget::shader::Shader::new(program(Mode::Disk {
                critical,
                seed: if left_bar { 1.0 } else { -1.0 },
            }))
            .width(Fill)
            .height(Fill)
            .into(),
            PlateKind::Strip(_, _) => iced::widget::shader::Shader::new(program(Mode::Strip))
                .width(Fill)
                .height(Fill)
                .into(),
            PlateKind::Power { lit, remaining, .. } => {
                iced::widget::shader::Shader::new(program(Mode::Wedge { lit, remaining }))
                    .width(Fill)
                    .height(Fill)
                    .into()
            }
        };
    }
    let body = Canvas::new(plate).width(Fill).height(Fill);
    if matches!(kind, PlateKind::Card(..)) {
        // Renderers may batch all raster images after all paths in one
        // canvas. A separate stack layer guarantees the portrait stays below
        // the border and its travelling reflection.
        stack![body, Canvas::new(Rim(plate)).width(Fill).height(Fill)].into()
    } else {
        body.into()
    }
}
struct CachedCanvas<K> {
    cache: canvas::Cache,
    key: std::cell::Cell<Option<K>>,
}

impl<K> Default for CachedCanvas<K> {
    fn default() -> Self {
        Self {
            cache: canvas::Cache::new(),
            key: std::cell::Cell::new(None),
        }
    }
}

impl<K: Copy + PartialEq> CachedCanvas<K> {
    fn draw(
        &self,
        key: K,
        renderer: &iced::Renderer,
        size: Size,
        f: impl FnOnce(&mut canvas::Frame),
    ) -> canvas::Geometry {
        if self.key.get() != Some(key) {
            self.cache.clear();
            self.key.set(Some(key));
        }
        self.cache.draw(renderer, size, f)
    }
}

fn color_key(c: Color) -> [u32; 4] {
    [c.r.to_bits(), c.g.to_bits(), c.b.to_bits(), c.a.to_bits()]
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PlateKey {
    color: [u32; 4],
    s: u32,
    alpha: u32,
    tag: u8,
    index: usize,
    extra: u32,
    pose: [u32; 7],
}

#[derive(Clone, Copy)]
struct Plate {
    color: Color,
    s: f32,
    kind: PlateKind,
    alpha: f32,
}

fn pose_bits(p: Pose) -> [u32; 7] {
    [
        p.lift.to_bits(),
        p.border.to_bits(),
        p.zoom.to_bits(),
        p.filter.to_bits(),
        p.slice.to_bits(),
        p.edge.to_bits(),
        p.brightness.to_bits(),
    ]
}

impl Plate {
    fn pose(&self) -> Pose {
        match self.kind {
            PlateKind::Card(_, p, _)
            | PlateKind::Metric(p)
            | PlateKind::Disk { pose: p, .. }
            | PlateKind::Strip(_, p)
            | PlateKind::Power { pose: p, .. } => p,
        }
    }

    fn cache_key(&self) -> PlateKey {
        let (tag, index, extra, pose) = match self.kind {
            PlateKind::Card(index, p, active) => (u8::from(active), index, 0, pose_bits(p)),
            PlateKind::Metric(p) => (2, 0, 0, pose_bits(p)),
            PlateKind::Strip(role, p) => (3, role as usize, 0, pose_bits(p)),
            PlateKind::Power {
                lit,
                remaining,
                power,
                pose: p,
            } => (
                4,
                lit.to_bits() as usize,
                (u32::from(power) << 16)
                    | remaining.map_or(0, |r| (r.clamp(0., 1.) * 1000.).round() as u32 + 1),
                pose_bits(p),
            ),
            PlateKind::Disk {
                pose: p,
                critical,
                left_bar,
            } => (
                5,
                usize::from(critical) | (usize::from(left_bar) << 1),
                0,
                pose_bits(p),
            ),
        };
        PlateKey {
            color: color_key(self.color),
            s: self.s.to_bits(),
            alpha: self.alpha.to_bits(),
            tag,
            index,
            extra,
            pose,
        }
    }
}

impl canvas::Program<Message> for Plate {
    type State = CachedCanvas<PlateKey>;
    fn draw(
        &self,
        cache: &CachedCanvas<PlateKey>,
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let alpha = self.alpha;
        if alpha <= 0. {
            return Vec::new();
        }
        let geom = cache.draw(self.cache_key(), renderer, bounds.size(), |frame| {
            let s = self.s;
            let w = bounds.width;
            let h = bounds.height;
            let pose = self.pose();
            let (line, inset) = self.stroke_metrics(pose);
            let tint = self.color.scale_alpha(alpha);
            let outline = Outline::new(iced::Rectangle::with_size(bounds.size()), inset);
            let path = outline.path();
            let ink = iced::color!(0x030b17);
            let surface = iced::color!(0x081623);
            let steel = iced::color!(0x7192ab);
            let shard_dark = iced::color!(0x0e2338);
            let shard_light = iced::color!(0x163652);
            let cyan = iced::color!(0x45faff);
            let draw_shell_bg = |frame: &mut canvas::Frame, echo_col: Color, focus_k: f32| {
                if focus_k > 0.01 {
                    let far = 8.5 * s;
                    let far_c = ink.scale_alpha(alpha * focus_k);
                    frame.with_save(|f| {
                        f.translate(Vector::new(-far, far));
                        f.fill(&path, far_c);
                    });
                    let echo = 6.0 * s;
                    let echo_c = echo_col.scale_alpha(alpha * focus_k);
                    frame.with_save(|f| {
                        f.translate(Vector::new(-echo, echo));
                        f.fill(&path, echo_c);
                    });
                }
                if focus_k < 0.99 {
                    let idle = 5.5 * s;
                    frame.with_save(|f| {
                        f.translate(Vector::new(-idle, idle));
                        f.fill(&path, ink.scale_alpha(alpha * (1. - focus_k)));
                    });
                }
                frame.stroke(
                    &path,
                    canvas::Stroke::default()
                        .with_color(ink.scale_alpha(alpha))
                        .with_width(line + 4.),
                );
                frame.fill(&path, surface.scale_alpha(alpha));
            };
            match self.kind {
                PlateKind::Card(index, _, _) => {
                    if pose.border > 0.01 {
                        let far = 8.5 * s;
                        let far_color = ink.scale_alpha(alpha * pose.border);
                        frame.with_save(|f| {
                            f.translate(Vector::new(-far, far));
                            f.fill(&path, far_color);
                            f.stroke(
                                &path,
                                canvas::Stroke::default()
                                    .with_color(far_color)
                                    .with_width(line),
                            );
                        });
                        let echo = 6.2 * s;
                        let echo_color = cyan.scale_alpha(alpha * pose.border);
                        frame.with_save(|f| {
                            f.translate(Vector::new(-echo, echo));
                            f.fill(&path, echo_color);
                            f.stroke(
                                &path,
                                canvas::Stroke::default()
                                    .with_color(echo_color)
                                    .with_width(line),
                            );
                        });
                    }
                    if pose.border < 0.99 {
                        let idle_depth = 4.8 * s;
                        let idle_color = ink.scale_alpha(alpha * (1. - pose.border));
                        frame.with_save(|f| {
                            f.translate(Vector::new(-idle_depth, idle_depth));
                            f.fill(&path, idle_color);
                            f.stroke(
                                &path,
                                canvas::Stroke::default()
                                    .with_color(idle_color)
                                    .with_width(line),
                            );
                        });
                    }
                    // Outer 2 px ink halo around the card border.
                    frame.stroke(
                        &path,
                        canvas::Stroke::default()
                            .with_color(ink.scale_alpha(alpha))
                            .with_width(line + 4.),
                    );
                    frame.fill(&path, iced::color!(0x081323).scale_alpha(alpha));
                    let art_bounds = iced::Rectangle {
                        x: inset,
                        y: inset,
                        width: w - 2. * inset,
                        height: h * ART,
                    };
                    if pose.filter < 0.999 {
                        frame.draw_image(
                            art_bounds,
                            iced::advanced::image::Image::new(portrait_rest(index, false))
                                .opacity(alpha * (1. - pose.filter)),
                        );
                    }
                    if pose.filter > 0.001 {
                        frame.draw_image(
                            art_bounds,
                            iced::advanced::image::Image::new(portrait_rest(index, true))
                                .opacity(alpha * pose.filter),
                        );
                    }
                }
                PlateKind::Metric(_) => {
                    draw_shell_bg(frame, cyan, pose.border);
                    let ih = (h - 2. * inset).max(1.);
                    let y_l = inset + ih * 0.73;
                    let y_r = inset + ih * 0.65;
                    let pt = |u: f32, y: f32| {
                        let (lx, rx) = outline.sides(y);
                        Point::new(lx + (rx - lx) * u, y)
                    };
                    let zig = [
                        pt(0.0, y_l),
                        pt(0.20, y_l - 10. * s),
                        pt(0.24, y_l + 8. * s),
                        pt(0.46, y_l - 16. * s),
                        pt(0.50, y_l + 2. * s),
                        pt(0.72, y_r + 6. * s),
                        pt(0.76, y_r - 10. * s),
                        pt(1.0, y_r - 14. * s),
                    ];
                    let (bl, br) = outline.sides(h - inset);
                    let lower_poly = |dx: f32, dy: f32| {
                        canvas::Path::new(|p| {
                            p.move_to(Point::new(zig[0].x + dx, (zig[0].y + dy).max(inset)));
                            for q in &zig[1..] {
                                p.line_to(Point::new(q.x + dx, (q.y + dy).max(inset)));
                            }
                            p.line_to(Point::new(br, h - inset));
                            p.line_to(Point::new(bl, h - inset));
                            p.close();
                        })
                    };
                    let ink_dx = -4. * s - 6. * s * pose.border;
                    let ink_dy = -11. * s - 5. * s * pose.border;
                    frame.fill(&lower_poly(ink_dx, ink_dy), ink.scale_alpha(0.94 * alpha));
                    frame.fill(&lower_poly(0., 0.), surface.scale_alpha(0.98 * alpha));
                    let s2 = canvas::Path::new(|p| {
                        p.move_to(pt(0.58, y_l - 4. * s));
                        p.line_to(zig[5]);
                        p.line_to(zig[6]);
                        p.line_to(zig[7]);
                        p.line_to(Point::new(br, h - inset));
                        p.line_to(pt(0.55, h - inset));
                        p.close();
                    });
                    frame.fill(&s2, shard_dark.scale_alpha(0.96 * alpha));
                    let s1 = canvas::Path::new(|p| {
                        p.move_to(zig[5]);
                        p.line_to(zig[6]);
                        p.line_to(zig[7]);
                        p.line_to(Point::new(br, h - inset));
                        p.line_to(pt(0.69, h - inset));
                        p.close();
                    });
                    frame.fill(&s1, shard_light.scale_alpha(0.96 * alpha));
                    let w_ink = canvas::Path::new(|p| {
                        p.move_to(Point::new(br - 116. * s, h - inset));
                        p.line_to(Point::new(
                            outline.sides(h - inset - 74. * s).1,
                            h - inset - 74. * s,
                        ));
                        p.line_to(Point::new(br, h - inset));
                        p.close();
                    });
                    frame.fill(&w_ink, ink.scale_alpha(0.90 * alpha));
                    let w_acc = canvas::Path::new(|p| {
                        p.move_to(Point::new(br - 76. * s, h - inset));
                        p.line_to(Point::new(
                            outline.sides(h - inset - 52. * s).1,
                            h - inset - 52. * s,
                        ));
                        p.line_to(Point::new(br, h - inset));
                        p.close();
                    });
                    frame.fill(&w_acc, tint.scale_alpha(0.18 + 0.14 * pose.border));
                    let seam = canvas::Path::new(|p| {
                        p.move_to(zig[0]);
                        for q in &zig[1..] {
                            p.line_to(*q);
                        }
                    });
                    frame.stroke(
                        &seam,
                        canvas::Stroke::default()
                            .with_color(
                                mix(steel, cyan, pose.border)
                                    .scale_alpha((0.62 + 0.34 * pose.border) * alpha),
                            )
                            .with_width((2.2 + 1.0 * pose.border) * s),
                    );
                    let dc = Point::new(
                        outline.sides(h - inset - 46. * s).1 - 48. * s,
                        h - inset - 46. * s,
                    );
                    let dr = (12.5 + 1.6 * pose.border) * s;
                    let ang = 0.2618 * pose.border;
                    let (sa, ca) = ang.sin_cos();
                    let rot =
                        |x: f32, y: f32| Point::new(dc.x + x * ca - y * sa, dc.y + x * sa + y * ca);
                    let dia = canvas::Path::new(|p| {
                        p.move_to(rot(0., -dr));
                        p.line_to(rot(dr * 1.12, 0.));
                        p.line_to(rot(0., dr));
                        p.line_to(rot(-dr * 1.12, 0.));
                        p.close();
                    });
                    frame.fill(&dia, ink.scale_alpha(0.88 * alpha));
                    frame.stroke(
                        &dia,
                        canvas::Stroke::default()
                            .with_color(
                                mix(self.color, cyan, pose.border).scale_alpha(0.82 * alpha),
                            )
                            .with_width(2.1 * s),
                    );
                    self.draw_rim(frame, bounds.size());
                }
                PlateKind::Disk {
                    critical, left_bar, ..
                } => {
                    draw_shell_bg(frame, self.color, pose.border);
                    if critical {
                        frame.fill(&path, self.color.scale_alpha(0.08 * alpha));
                    }
                    let (tl, tr) = outline.sides(inset);
                    let (bl, br) = outline.sides(h - inset);
                    let bot = h - inset;
                    let right_at = |dy: f32| outline.sides(bot - dy * s).1;
                    // Paper-lift dark ink shift behind right shards (parity with paint_disk)
                    let ink_dx = -5. * s * pose.border;
                    let ink_dy = -4. * s * pose.border;
                    let s_ink = canvas::Path::new(|p| {
                        p.move_to(Point::new(br - 86. * s + ink_dx, bot));
                        p.line_to(Point::new(
                            right_at(56.) - 52. * s + ink_dx,
                            (bot - 56. * s + ink_dy).max(inset),
                        ));
                        p.line_to(Point::new(
                            right_at(56.),
                            (bot - 56. * s + ink_dy).max(inset),
                        ));
                        p.line_to(Point::new(br, bot));
                        p.close();
                    });
                    frame.fill(&s_ink, ink.scale_alpha(0.78 * alpha));

                    let s2 = canvas::Path::new(|p| {
                        p.move_to(Point::new(br - 80. * s, bot));
                        p.line_to(Point::new(right_at(54.) - 46. * s, bot - 54. * s));
                        p.line_to(Point::new(right_at(54.), bot - 54. * s));
                        p.line_to(Point::new(br, bot));
                        p.close();
                    });
                    frame.fill(&s2, shard_dark.scale_alpha(0.96 * alpha));
                    let s1 = canvas::Path::new(|p| {
                        p.move_to(Point::new(br - 54. * s, bot));
                        p.line_to(Point::new(right_at(44.) - 30. * s, bot - 44. * s));
                        p.line_to(Point::new(right_at(44.), bot - 44. * s));
                        p.line_to(Point::new(br, bot));
                        p.close();
                    });
                    frame.fill(&s1, shard_light.scale_alpha(0.96 * alpha));
                    let _ = tr;
                    if left_bar {
                        let w_acc = canvas::Path::new(|p| {
                            p.move_to(Point::new(br - 36. * s, bot));
                            p.line_to(Point::new(right_at(32.), bot - 32. * s));
                            p.line_to(Point::new(br, bot));
                            p.close();
                        });
                        frame.fill(
                            &w_acc,
                            self.color.scale_alpha((0.10 + 0.12 * pose.border) * alpha),
                        );

                        let dc = Point::new(right_at(26.) - 38. * s, bot - 26. * s);
                        let dr = (9.0 + 1.1 * pose.border) * s;
                        let ang = 0.2618 * pose.border;
                        let (sa, ca) = ang.sin_cos();
                        let rot = |x: f32, y: f32| {
                            Point::new(dc.x + x * ca - y * sa, dc.y + x * sa + y * ca)
                        };
                        let dia = canvas::Path::new(|p| {
                            p.move_to(rot(0., -dr));
                            p.line_to(rot(dr * 1.12, 0.));
                            p.line_to(rot(0., dr));
                            p.line_to(rot(-dr * 1.12, 0.));
                            p.close();
                        });
                        frame.fill(&dia, ink.scale_alpha(0.88 * alpha));
                        frame.stroke(
                            &dia,
                            canvas::Stroke::default()
                                .with_color(tint.scale_alpha(0.90))
                                .with_width(1.9 * s),
                        );

                        // Colored zigzag seam polyline p0..p4 (parity with paint_disk)
                        let seam = canvas::Path::new(|p| {
                            p.move_to(Point::new(br - 80. * s, bot));
                            p.line_to(Point::new(right_at(24.) - 60. * s, bot - 24. * s));
                            p.line_to(Point::new(right_at(32.) - 66. * s, bot - 32. * s));
                            p.line_to(Point::new(right_at(46.) - 46. * s, bot - 46. * s));
                            p.line_to(Point::new(right_at(52.), bot - 52. * s));
                        });
                        frame.stroke(
                            &seam,
                            canvas::Stroke::default()
                                .with_color(
                                    self.color.scale_alpha((0.48 + 0.36 * pose.border) * alpha),
                                )
                                .with_width((1.8 + 0.8 * pose.border) * s),
                        );

                        let left_bar_path = canvas::Path::new(|p| {
                            p.move_to(Point::new(tl, inset));
                            p.line_to(Point::new(tl + 4. * s, inset));
                            p.line_to(Point::new(bl + 4. * s, bot));
                            p.line_to(Point::new(bl, bot));
                            p.close();
                        });
                        frame.fill(&left_bar_path, tint);
                    }
                    self.draw_rim(frame, bounds.size());
                }
                PlateKind::Strip(role, _) => {
                    draw_shell_bg(frame, self.color, pose.border);
                    if role == StripRole::Network {
                        let (tl, _) = outline.sides(inset);
                        let (bl, _) = outline.sides(h - inset);
                        let left_bar = canvas::Path::new(|p| {
                            p.move_to(Point::new(tl, inset));
                            p.line_to(Point::new(tl + 4. * s, inset));
                            p.line_to(Point::new(bl + 4. * s, h - inset));
                            p.line_to(Point::new(bl, h - inset));
                            p.close();
                        });
                        frame.fill(&left_bar, tint);
                    }
                    self.draw_rim(frame, bounds.size());
                }
                PlateKind::Power {
                    lit,
                    remaining,
                    power,
                    ..
                } => {
                    let level = lit.clamp(0., 1.);
                    let focus_k = pose.border.max(level);
                    draw_shell_bg(frame, self.color, focus_k);
                    if power && level < 0.99 {
                        frame.fill(&path, self.color.scale_alpha(0.10 * (1. - level) * alpha));
                    }
                    let bottom = h - inset;
                    if level > 0.001 {
                        let top = bottom - (bottom - inset) * level;
                        let (tl, tr) = outline.sides(top);
                        let (bl, br) = outline.sides(bottom);
                        let fill = canvas::Path::new(|p| {
                            p.move_to(Point::new(tl, top));
                            p.line_to(Point::new(tr, top));
                            p.line_to(Point::new(br, bottom));
                            p.line_to(Point::new(bl, bottom));
                            p.close();
                        });
                        frame.fill(&fill, tint);
                    }
                    if let Some(rem) = remaining {
                        let bar_top = (bottom - 6. * s).max(inset);
                        let (tl, tr) = outline.sides(bar_top);
                        let (bl, br) = outline.sides(bottom);
                        let track = canvas::Path::new(|p| {
                            p.move_to(Point::new(tl, bar_top));
                            p.line_to(Point::new(tr, bar_top));
                            p.line_to(Point::new(br, bottom));
                            p.line_to(Point::new(bl, bottom));
                            p.close();
                        });
                        frame.fill(&track, ink.scale_alpha(alpha));
                        let frac = rem.clamp(0., 1.);
                        if frac > 0.001 {
                            let prog = canvas::Path::new(|p| {
                                p.move_to(Point::new(tl, bar_top));
                                p.line_to(Point::new(tl + (tr - tl) * frac, bar_top));
                                p.line_to(Point::new(bl + (br - bl) * frac, bottom));
                                p.line_to(Point::new(bl, bottom));
                                p.close();
                            });
                            frame.fill(&prog, iced::color!(0xeefaff).scale_alpha(alpha));
                        }
                    }
                    self.draw_rim(frame, bounds.size());
                }
            }
        });
        vec![geom]
    }
}
struct Rim(Plate);
impl canvas::Program<Message> for Rim {
    type State = CachedCanvas<PlateKey>;
    fn draw(
        &self,
        cache: &CachedCanvas<PlateKey>,
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        if self.0.alpha <= 0. {
            return Vec::new();
        }
        let geom = cache.draw(self.0.cache_key(), renderer, bounds.size(), |frame| {
            self.0.draw_rim(frame, bounds.size());
        });
        vec![geom]
    }
}
impl Plate {
    fn stroke_metrics(&self, pose: Pose) -> (f32, f32) {
        let line = 2. + 2. * pose.border;
        let inset = card_inset(self.s) + line * 0.5;
        (line, inset)
    }
    fn draw_rim(&self, frame: &mut canvas::Frame, size: Size) {
        let s = self.s;
        let w = size.width;
        let h = size.height;
        let lean = h * LEAN;
        let pose = self.pose();
        let active = matches!(self.kind, PlateKind::Card(_, _, true));
        let (line, inset) = self.stroke_metrics(pose);
        let alpha = self.alpha;
        let steel = iced::color!(0x7192ab);
        let cyan = iced::color!(0x45faff);
        let outline = Outline::new(iced::Rectangle::with_size(size), inset);
        let path = outline.path();
        if active {
            let b_top = inset + 24. * s;
            let b_bot = b_top + 30. * s;
            let b_w = 82. * s;
            let (_, tr) = outline.sides(b_top);
            let (_, br) = outline.sides(b_bot);
            let badge = canvas::Path::new(|p| {
                p.move_to(Point::new(tr - b_w, b_top));
                p.line_to(Point::new(tr, b_top));
                p.line_to(Point::new(br, b_bot));
                p.line_to(Point::new(br - b_w, b_bot));
                p.close();
            });
            frame.fill(&badge, cyan.scale_alpha(alpha));
        }
        let (rim_col, mark_col, focus_k) = match self.kind {
            PlateKind::Card(..) => (self.color, self.color, pose.border),
            PlateKind::Metric(_) => (mix(steel, cyan, pose.border), cyan, pose.border),
            PlateKind::Disk { critical, .. } => {
                let idle = if critical {
                    mix(steel, self.color, 0.65)
                } else {
                    steel
                };
                (mix(idle, self.color, pose.border), self.color, pose.border)
            }
            PlateKind::Strip(_, _) => {
                (mix(steel, self.color, pose.border), self.color, pose.border)
            }
            PlateKind::Power { lit, power, .. } => {
                let k = pose.border.max(lit);
                let idle = if power {
                    mix(steel, self.color, 0.78)
                } else {
                    steel
                };
                (mix(idle, self.color, k), self.color, k)
            }
        };
        frame.stroke(
            &path,
            canvas::Stroke::default()
                .with_color(rim_col.scale_alpha(alpha))
                .with_width(line),
        );
        if matches!(self.kind, PlateKind::Card(..)) && pose.slice > 0. && pose.slice < 1. {
            // Reflet diagonal uniquement sur le switcher d'espaces (pas sur les cartes Système)
            let skew = h * 20_f32.to_radians().tan();
            let x = w * (2.6 * pose.slice - 0.8) - skew * 0.5;
            let extent = (w + skew) * 0.1;
            let sheen = canvas::gradient::Linear::new(
                Point::new(x - extent, 0.),
                Point::new(x + extent, 2. * extent * 20_f32.to_radians().tan()),
            )
            .add_stop(0., Color::TRANSPARENT)
            .add_stop(0.5, iced::color!(0xd1ffff, 122. / 255.).scale_alpha(alpha))
            .add_stop(1., Color::TRANSPARENT);
            frame.fill(&path, sheen);
        }
        if pose.edge > 0. && pose.edge < 1. {
            let span = w - lean - 2. * inset;
            let x = lean + inset + span * pose.edge * 0.38 * 1.42;
            let bright = iced::color!(0xffffff).scale_alpha(alpha * pose.brightness);
            let edge =
                canvas::gradient::Linear::new(Point::new(x, 0.), Point::new(x + span * 0.38, 0.))
                    .add_stop(0., Color::TRANSPARENT)
                    .add_stop(0.5, bright)
                    .add_stop(1., Color::TRANSPARENT);
            let width = (w - inset - x).clamp(0., span * 0.38);
            frame.fill_rectangle(
                Point::new(x, inset - line / 2.),
                Size::new(width, line),
                edge,
            );
        }
        if focus_k > 0.01 {
            let (band_w, band_h, right_pad) = match self.kind {
                PlateKind::Card(..) => (64. * s, 9.6 * s, 20. * s),
                PlateKind::Metric(_) => (74. * s, 11. * s, 20. * s),
                PlateKind::Disk { .. } => (64. * s, 9.5 * s, 16. * s),
                PlateKind::Strip(_, _) => ((52. * s).min(w * 0.42), 8. * s, 14. * s),
                PlateKind::Power { .. } => ((44. * s).min(w * 0.42), 8. * s, 10. * s),
            };
            let top_y = inset - line * 0.5 - 5. * s;
            frame.with_save(|f| {
                f.translate(Vector::new(w - inset - right_pad - band_w, top_y));
                let skew = band_h * TAN_MARKS;
                let ink = iced::color!(0x030b17).scale_alpha(alpha * focus_k);
                let bx0 = 0.05 * band_w;
                let bx1 = 1.02 * band_w;
                for (dx, dy) in [(0., 0.), (2. * s, 2. * s)] {
                    let backing = canvas::Path::new(|p| {
                        p.move_to(Point::new(bx0 + dx, dy));
                        p.line_to(Point::new(bx1 + dx, dy));
                        p.line_to(Point::new(bx1 - skew + dx, band_h + dy));
                        p.line_to(Point::new(bx0 - skew + dx, band_h + dy));
                        p.close();
                    });
                    f.fill(&backing, ink);
                }
                for (a, b) in motif::BANDS {
                    let x = a * band_w;
                    let end = b * band_w;
                    let band = canvas::Path::new(|p| {
                        p.move_to(Point::new(x, 0.));
                        p.line_to(Point::new(end, 0.));
                        p.line_to(Point::new(end - skew, band_h));
                        p.line_to(Point::new(x - skew, band_h));
                        p.close();
                    });
                    f.fill(&band, mark_col.scale_alpha(alpha * focus_k));
                }
            });
        }
    }
}
struct Mark {
    icon: Icon,
    color: iced::Color,
}

impl<Message> iced::widget::canvas::Program<Message> for Mark {
    type State = CachedCanvas<(Icon, [u32; 4])>;

    fn draw(
        &self,
        cache: &CachedCanvas<(Icon, [u32; 4])>,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<iced::widget::canvas::Geometry> {
        let geom = cache.draw(
            (self.icon, color_key(self.color)),
            renderer,
            bounds.size(),
            |frame| motif::icon(frame, self.icon, self.color),
        );
        vec![geom]
    }
}

struct TransportPlate {
    direction: f32,
    lit: f32,
    base: Color,
    edge: Color,
    tone: Color,
}

impl canvas::Program<Message> for TransportPlate {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let s = bounds.height / 49.;
        let skew = bounds.height * LEAN;
        let width = bounds.width - skew;
        let plate = |left: f32, right: f32| {
            canvas::Path::new(|b| {
                b.move_to(Point::new(left + skew, 0.));
                b.line_to(Point::new(right + skew, 0.));
                b.line_to(Point::new(right, bounds.height));
                b.line_to(Point::new(left, bounds.height));
                b.close();
            })
        };
        let outline = plate(0., width);
        frame.fill(&outline, self.base);
        if self.lit > 0. {
            let start = if self.direction < 0. {
                width * (1. - self.lit)
            } else {
                0.
            };
            frame.fill(&plate(start, start + width * self.lit), self.tone);
        }
        frame.stroke(
            &outline,
            canvas::Stroke::default()
                .with_width(3. * s)
                .with_color(mix(self.edge, self.tone, self.lit)),
        );
        vec![frame.into_geometry()]
    }
}

fn truncate_title(title: &str) -> String {
    let mut chars = title.chars();
    let mut text = chars.by_ref().take(24).collect::<String>();
    if chars.next().is_some() {
        text.push('…');
    }
    text
}

struct Playhead {
    elapsed: u8,
    accent: Color,
    steel: Color,
    s: f32,
}

impl canvas::Program<Message> for Playhead {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let h = 10. * self.s;
        let lean = h * LEAN;
        let spacing = 3. * self.s;
        let step = (bounds.width - lean + spacing) / 40.;
        let y = (bounds.height - h) / 2.;
        for index in 0..40 {
            let left = index as f32 * step;
            let right = left + (step - spacing).max(0.);
            let path = canvas::Path::new(|p| {
                p.move_to(Point::new(left + lean, y));
                p.line_to(Point::new(right + lean, y));
                p.line_to(Point::new(right, y + h));
                p.line_to(Point::new(left, y + h));
                p.close();
            });
            let color = if index * 100 < usize::from(self.elapsed) * 40 {
                self.accent
            } else {
                self.steel
            };
            frame.fill(&path, color);
        }
        vec![frame.into_geometry()]
    }
}
fn player_card(
    player: Option<&Player>,
    motion: &Motion,
    d: &Design,
    s: f32,
    size: Size,
    alpha: f32,
    enter: f32,
) -> View<'static> {
    let fallback = Player {
        title: "Aucun lecteur".into(),
        ..Player::default()
    };
    let p = player.unwrap_or(&fallback);
    let paused = player.is_some() && !p.playing;
    let ink = d.canvas;
    let accent = d.accent.scale_alpha(alpha);
    let steel = d.frame_idle.scale_alpha(alpha);
    let muted = d.muted.scale_alpha(alpha);
    let fg = d.text.scale_alpha(alpha);
    let pad = card_inset(s);
    let card_h = 142. * s;
    let card_lean = card_h * LEAN;
    let card_w = 636. * s + card_lean + 2. * pad;

    // 3 boutons transport encadrés (seules icônes dans des conteneurs)
    let mut controls = row![].align_y(Center).spacing(6. * s);
    for (action, id, name, highlight, glyph, direction) in [
        (
            Transport::Previous,
            "media-prev",
            "Précédent",
            Action::MediaPrevious,
            Glyph::Previous,
            -1.,
        ),
        (
            Transport::Toggle,
            "media-toggle",
            if p.playing { "Pause" } else { "Lecture" },
            Action::MediaToggle,
            if p.playing { Glyph::Pause } else { Glyph::Play },
            0.,
        ),
        (
            Transport::Next,
            "media-next",
            "Suivant",
            Action::MediaNext,
            Glyph::Next,
            1.,
        ),
    ] {
        let enabled = p.enabled(action);
        let main = action == Transport::Toggle && enabled;
        let lit = if enabled {
            motion.highlight(highlight)
        } else {
            0.
        };
        let tone = if main { fg } else { accent };
        let face_w = if main { 52. * s } else { 38. * s };
        let face_h = 34. * s;
        let tick = if main {
            motion.tick_progress(Action::MediaToggle)
        } else {
            1.
        };
        let base_col = if main {
            if paused {
                d.raised.scale_alpha(alpha)
            } else {
                accent
            }
        } else {
            d.frame_ink.scale_alpha(0.88 * alpha)
        };
        let edge_col = if main { accent } else { steel };
        let plate_bg: View<'static> = if d.gpu_aa {
            iced::widget::shader(crate::plate_shader::PlateProgram {
                color: tone,
                s,
                inset: 1. * s,
                line: 1.5 * s,
                alpha: tone.a,
                border: 0.,
                slice: 0.,
                edge: 0.,
                brightness: 0.,
                active: false,
                mode: crate::plate_shader::Mode::Arrow {
                    direction,
                    lit,
                    base: base_col,
                    edge: edge_col,
                },
            })
            .width(Fill)
            .height(Fill)
            .into()
        } else {
            Canvas::new(TransportPlate {
                direction,
                lit,
                base: base_col,
                edge: edge_col,
                tone,
            })
            .width(Fill)
            .height(Fill)
            .into()
        };
        let side = 18. * pulse_scale(tick) * s;
        let image = if !enabled {
            glyph.tinted(side, steel)
        } else if (main && !paused) || lit >= 0.5 {
            glyph.tinted(side, ink)
        } else if main && paused {
            glyph.tinted(side, accent)
        } else {
            glyph.image(side)
        };
        let glyph_el = container(shifted(
            image.opacity(alpha * (0.5 + 0.5 * cubic(CURVE, tick))),
            direction * 2. * s * lit,
            0.,
        ))
        .center(Fill);
        let face = stack![plate_bg, glyph_el].width(face_w).height(face_h);
        controls = controls.push(hover(
            target(
                face,
                id.into(),
                name.into(),
                enabled,
                Message::Transport(action),
            ),
            highlight,
        ));
    }

    let elapsed = p.progress().unwrap_or_default();
    let rail_active_col = if paused { steel } else { accent };
    let rail_idle_col = d.frame_idle.scale_alpha(0.28 * alpha);
    let bars: View<'static> = if d.gpu_aa {
        iced::widget::shader(crate::plate_shader::PlateProgram {
            color: rail_active_col,
            s,
            inset: 0.,
            line: 0.,
            alpha: rail_active_col.a,
            border: 0.,
            slice: 0.,
            edge: 0.,
            brightness: 0.,
            active: false,
            mode: crate::plate_shader::Mode::Progress {
                elapsed,
                steel: rail_idle_col,
            },
        })
        .height(14. * s)
        .width(Fill)
        .into()
    } else {
        Canvas::new(Playhead {
            elapsed,
            accent: rail_active_col,
            steel: rail_idle_col,
            s,
        })
        .height(14. * s)
        .width(Fill)
        .into()
    };
    let mut progress = stack![bars].width(Fill).height(14. * s);
    if let Some(percent) = p.progress() {
        let seek = slider(0..=100, percent, |n| Message::Transport(Transport::Seek(n)))
            .height(14. * s)
            .style(move |_, _| slider::Style {
                rail: slider::Rail {
                    backgrounds: (Color::TRANSPARENT.into(), Color::TRANSPARENT.into()),
                    width: 1.,
                    border: Default::default(),
                },
                handle: slider::Handle {
                    shape: slider::HandleShape::Rectangle {
                        width: (4. * s).round().max(1.) as u16,
                        border_radius: Default::default(),
                    },
                    background: fg.into(),
                    border_width: 0.,
                    border_color: fg,
                },
            });
        if p.enabled(Transport::Seek(0)) {
            progress = progress.push(seek)
        }
    }
    let stamp = |us: i64| format!("{}:{:02}", us / 60_000_000, us / 1_000_000 % 60);
    let elapsed_color = if paused { muted } else { accent };
    let mut time_row = row![].align_y(Center).spacing(4. * s);
    if let Some(position) = p.position {
        time_row = time_row.push(label(stamp(position), d.mono_font, 12. * s, elapsed_color));
    }
    if let Some(duration) = p.duration {
        if p.position.is_some() {
            time_row = time_row.push(label("/", d.mono_font, 12. * s, muted));
        }
        time_row = time_row.push(label(stamp(duration), d.mono_font, 12. * s, muted));
    }

    let status = if player.is_none() {
        "LECTURE"
    } else if p.playing {
        "EN LECTURE"
    } else {
        "EN PAUSE"
    };
    let status_col = if paused { muted } else { accent };
    let offset = if d.reduced { 0. } else { motion.track_offset() };
    let dx = track_shift(offset, s, motion.previous_track);
    let track_alpha = alpha * (1. - offset);

    let meta_col = column![
        row![
            container(Space::new().width(6. * s).height(6. * s))
                .style(move |_| container::background(status_col)),
            label(status, d.mono_font, 11. * s, status_col),
        ]
        .align_y(Center)
        .spacing(6. * s),
        container(shifted(
            label(
                truncate_title(&p.title),
                d.display_font,
                28. * s,
                d.text.scale_alpha(track_alpha)
            )
            .wrapping(text::Wrapping::None)
            .width(Fill),
            dx,
            0.
        ))
        .width(Fill)
        .clip(true),
        container(shifted(
            label(
                p.artist.clone(),
                d.control_font,
                13. * s,
                d.muted.scale_alpha(track_alpha)
            )
            .wrapping(text::Wrapping::None),
            dx,
            0.
        ))
        .width(Fill)
        .clip(true),
    ]
    .spacing(3. * s)
    .width(Fill);

    let details = column![
        row![meta_col, controls].align_y(Center).spacing(12. * s),
        row![progress, time_row].align_y(Center).spacing(12. * s),
    ]
    .spacing(12. * s)
    .width(Fill);

    let p_pose = motion.player_pose();
    let cover_side = 98. * s;
    let cover_lean = cover_side * LEAN;
    let cover_w = cover_side + cover_lean;
    let cover_pad = 4. * s;
    let cover_border = mix(accent, fg, 0.25 * p_pose.filter);
    let cover_handle = p.art.clone().unwrap_or_else(default_media_cover);
    let cover_bg = d.canvas.scale_alpha(alpha);
    let cover_ink = d.frame_ink.scale_alpha(alpha);
    let frame_w = cover_w + 2. * cover_pad;
    let frame_h = cover_side + 2. * cover_pad;
    let cover_img = iced::widget::image(cover_handle)
        .width(cover_w)
        .height(cover_side)
        .content_fit(iced::ContentFit::Fill)
        .opacity((track_alpha * (0.94 + 0.06 * p_pose.filter)).clamp(0., 1.));
    let cover_back: View<'static> = if d.gpu_aa {
        iced::widget::shader(
            crate::chrome::SkewPill {
                fill: cover_bg,
                border: Color::TRANSPARENT,
                s,
                inset: cover_pad,
                line: 0.0,
                alpha,
                shadow_px: 3.0,
            }
            .program(),
        )
        .width(frame_w)
        .height(frame_h)
        .into()
    } else {
        Canvas::new(SkewCoverFrame {
            fill_bg: true,
            border: cover_border,
            bg: cover_bg,
            ink: cover_ink,
            pad: cover_pad,
            s,
        })
        .width(frame_w)
        .height(frame_h)
        .into()
    };
    let cover_rim: View<'static> = if d.gpu_aa {
        iced::widget::shader(
            crate::chrome::SkewPill {
                fill: Color::TRANSPARENT,
                border: cover_border,
                s,
                inset: cover_pad,
                line: (2. * s).max(1.5),
                alpha: cover_border.a,
                shadow_px: 0.0,
            }
            .program(),
        )
        .width(frame_w)
        .height(frame_h)
        .into()
    } else {
        Canvas::new(SkewCoverFrame {
            fill_bg: false,
            border: cover_border,
            bg: cover_bg,
            ink: cover_ink,
            pad: cover_pad,
            s,
        })
        .width(frame_w)
        .height(frame_h)
        .into()
    };
    let cover_frame = stack![
        cover_back,
        pin(cover_img).x(cover_pad).y(cover_pad),
        cover_rim
    ]
    .width(frame_w)
    .height(frame_h);

    let card = hover(
        shifted(
            stack![
                plate(
                    d.accent,
                    s,
                    PlateKind::Disk {
                        pose: p_pose,
                        critical: false,
                        left_bar: false,
                    },
                    alpha,
                    d.gpu_aa,
                ),
                container(
                    row![shifted(cover_frame, dx, 0.), details]
                        .align_y(Center)
                        .spacing(18. * s)
                        .width(Fill)
                )
                .padding(
                    iced::Padding::default()
                        .top(pad + 18. * s)
                        .bottom(pad + 18. * s)
                        .left(pad + card_lean + 16. * s)
                        .right(pad + 22. * s)
                )
                .width(Fill)
                .height(Fill),
            ]
            .width(card_w)
            .height(card_h + 2. * pad),
            0.,
            -6. * s * p_pose.lift,
        ),
        Action::Player,
    );
    system_chrome_entry(card, size, enter)
}

// Iced paints the caret in the text colour. Use a read-only painter
// with the live editor tree so selection, IME and horizontal scrolling
// share the exact same layout and cursor position.
mod prompt_field {
    use super::{Message, View};
    use iced::advanced::{
        Clipboard, Layout, Shell, Widget, layout, renderer,
        widget::{Operation, Tree, tree},
    };
    use iced::{Length, Rectangle, Renderer, Size, Theme, mouse, widget::TextInput};

    pub struct Field {
        pub editor: TextInput<'static, Message>,
        pub painter: TextInput<'static, Message>,
    }

    impl Widget<Message, Theme, Renderer> for Field {
        fn tag(&self) -> tree::Tag {
            self.editor.tag()
        }
        fn state(&self) -> tree::State {
            // The layer can receive keyboard focus before this responsive
            // child exists. Focus once on mount, preserving selection on redraw.
            let mut state = self.editor.state();
            type Paragraph = <Renderer as iced::advanced::text::Renderer>::Paragraph;
            state
                .downcast_mut::<iced::widget::text_input::State<Paragraph>>()
                .focus();
            state
        }
        fn size(&self) -> Size<Length> {
            Widget::size(&self.editor)
        }
        fn layout(
            &mut self,
            tree: &mut Tree,
            renderer: &Renderer,
            limits: &layout::Limits,
        ) -> layout::Node {
            Widget::layout(&mut self.editor, tree, renderer, limits)
        }
        fn operate(
            &mut self,
            tree: &mut Tree,
            layout: Layout<'_>,
            renderer: &Renderer,
            operation: &mut dyn Operation,
        ) {
            self.editor.operate(tree, layout, renderer, operation)
        }
        fn update(
            &mut self,
            tree: &mut Tree,
            event: &iced::Event,
            layout: Layout<'_>,
            cursor: mouse::Cursor,
            renderer: &Renderer,
            clipboard: &mut dyn Clipboard,
            shell: &mut Shell<'_, Message>,
            viewport: &Rectangle,
        ) {
            self.editor.update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            )
        }
        fn draw(
            &self,
            tree: &Tree,
            renderer: &mut Renderer,
            theme: &Theme,
            _: &renderer::Style,
            layout: Layout<'_>,
            cursor: mouse::Cursor,
            viewport: &Rectangle,
        ) {
            self.painter
                .draw(tree, renderer, theme, layout, cursor, None, viewport)
        }
        fn mouse_interaction(
            &self,
            tree: &Tree,
            layout: Layout<'_>,
            cursor: mouse::Cursor,
            viewport: &Rectangle,
            renderer: &Renderer,
        ) -> mouse::Interaction {
            self.editor
                .mouse_interaction(tree, layout, cursor, viewport, renderer)
        }
    }

    pub fn without_caret(
        editor: TextInput<'static, Message>,
        painter: TextInput<'static, Message>,
    ) -> View<'static> {
        iced::Element::new(Field { editor, painter })
    }
}

pub fn input(
    title: &str,
    placeholder: &str,
    value: &str,
    design: &Design,
    motion: &Motion,
) -> View<'static> {
    let (title, placeholder, value) = (title.to_owned(), placeholder.to_owned(), value.to_owned());
    let d = design.clone();
    let motion = motion.clone();
    responsive(move |size| {
        let s = (size.width / 1920.).min(size.height / 1080.).max(0.36);
        let field_alpha =
            motion.content_close_visibility() * motion.panel_fade() * motion.entrance(0);
        let mut body = column![]
            .width((size.width * 0.54).min(960.))
            .spacing(18. * s);
        if !title.is_empty() {
            body = body.push(
                label(
                    title.to_uppercase(),
                    d.display_font,
                    56. * s,
                    d.text.scale_alpha(field_alpha),
                )
                .line_height(text::LineHeight::Relative(0.92)),
            );
        }
        let input = || {
            iced::widget::text_input(&placeholder.to_uppercase(), &value)
                .id("generic-input")
                .font(d.display_font)
                .size(34. * s)
                .padding([6. * s, 0.])
                .style(move |theme, status| iced::widget::text_input::Style {
                    background: Color::TRANSPARENT.into(),
                    border: Default::default(),
                    value: iced::color!(0xeefaff).scale_alpha(field_alpha),
                    placeholder: iced::color!(0x86adc6).scale_alpha(field_alpha),
                    ..iced::widget::text_input::default(theme, status)
                })
        };
        let field = prompt_field::without_caret(
            input()
                .on_input(Message::InputChanged)
                .on_submit(Message::Submit),
            input(),
        );
        let typing = if d.reduced { None } else { motion.typing() };
        let mut layers = stack![container(field).center_y(58. * s).width(Fill)];
        if let Some(t) = typing.and_then(glyph_time)
            && !motion.typed.is_empty()
        {
            layers = layers.push(
                Canvas::new(TypedLetters {
                    text: value.clone(),
                    range: motion.typed.clone(),
                    t,
                    design: d.clone(),
                    s,
                })
                .width(Fill)
                .height(58. * s),
            );
        }
        layers = layers.push(crate::card_panel::search_rule_widget(
            d.accent.scale_alpha(field_alpha),
            typing.map(|t| cubic(CURVE, t)),
            s,
            d.gpu_aa,
            58. * s,
        ));
        body = body.push(
            container(layers)
                .padding([12. * s, 30. * s])
                .width(Fill)
                .style(move |_| {
                    container::background(iced::color!(0x081623).scale_alpha(field_alpha))
                }),
        );
        let alpha = motion.backdrop_close_visibility() * motion.panel_fade();
        if alpha <= 0.01 {
            return idle_layer();
        }
        let rain = (!motion.is_closing()).then(|| (motion.rain_time, motion.pulse()));
        let scene = greninja_ui::surfaces::panel_backdrop(&d, alpha, rain);
        if field_alpha <= 0.02 {
            return scene.into();
        }
        let offset = if d.reduced {
            0.
        } else {
            1. - motion.entrance(0)
        };
        scene
            .push(
                container(body)
                    .padding(
                        iced::Padding::default()
                            .left(size.width * 0.04 * offset)
                            .bottom(
                                size.height
                                    * (if title.is_empty() { 0. } else { 0.1 } + 0.10 * offset),
                            ),
                    )
                    .center(Fill),
            )
            .into()
    })
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Event, Output};
    use std::time::Duration;

    fn with_output(panel: Option<(u32, Edge)>) -> ShellState {
        let mut state = ShellState::default();
        state.apply(
            Event::Outputs(vec![Output {
                key: 1,
                name: "DP-1".into(),
                scale: 1,
            }]),
            40,
        );
        state.panel = panel;
        state
    }

    #[test]
    fn inserted_text_keeps_unchanged_graphemes_stationary() {
        assert_eq!(inserted_graphemes("Ça va", "Ça déjà va"), 3..8);
        assert_eq!(inserted_graphemes("CA", "C👨‍👩‍👧‍👦A"), 1..2);
        assert_eq!(inserted_graphemes("abc", "ac"), 1..1);
        assert_eq!(inserted_graphemes("Cafe", "Cafe\u{301}"), 3..4);
    }
    #[test]
    fn prototype_tracks_and_pulse_follow_independent_clocks() {
        let mut state = with_output(Some((1, Edge::Top)));
        let mut motion = Motion::default();
        let zero = Instant::now();
        let at = |ms| zero + Duration::from_millis(ms);
        motion.sync(&state, false, zero);
        assert!(motion.needs_frames(false));
        assert_eq!(motion.pulse(), 1.);
        motion.sync(&state, false, at(120));
        assert!(motion.entrance(5) < 1.);
        assert!((motion.pulse() - (-6_f32 * 0.120).exp()).abs() < 1e-5);
        state.panel = Some((1, Edge::Left));
        state.focused_workspace = Some((1, 1.into()));
        motion.sync(&state, false, at(600));
        state.focused_workspace = Some((1, 2.into()));
        motion.sync(&state, false, at(1200));
        assert_eq!(motion.pulse(), 0.);
        motion.sync(&state, false, at(1290));
        let p = motion.pose(&2.into(), true);
        assert_eq!(p.zoom, cubic(CURVE, 90. / 320.));
        assert_eq!(p.filter, cubic(EASE, 90. / 240.));
        assert_eq!(p.border, cubic(EASE, 0.5));
        assert_eq!(p.slice, cubic(EASE_OUT, 90. / 330.));
        motion.sync(&state, false, at(1390));
        let p = motion.pose(&2.into(), true);
        assert_eq!(p.lift, 1.);
        assert!(p.filter < 1. && p.zoom < 1.);
        motion.sync(&state, true, at(1391));
        assert_eq!(motion.pulse(), 0.);
        assert!(!motion.needs_frames(true));
        motion.sync(&state, false, at(1392));
        assert_eq!(motion.entrance(0), 1.);
        assert_eq!(motion.pulse(), 0.);
        assert!(motion.needs_frames(false));
        state.panel = None;
        motion.sync(&state, false, at(1500));
        assert!(motion.is_closing());
        assert!(motion.needs_frames(false));
        motion.sync(&state, false, at(1620));
        assert!(!motion.is_closing());
        assert!(!motion.needs_frames(false));
    }

    #[test]
    fn overview_selection_never_restarts_the_scene() {
        let start = Instant::now();
        let mut state = with_output(Some((1, Edge::Left)));
        let mut motion = Motion::default();
        motion.sync(&state, false, start);
        let mut previous = 0.;
        for (ms, id) in [(300, 1), (330, 2), (328, 3), (337, 2), (630, 1)] {
            state.focused_workspace = Some((1, id.into()));
            motion.sync(&state, false, start + Duration::from_millis(ms));
            assert_eq!(motion.entrance(4), 1.);
            assert_eq!(motion.pulse(), 0.);
            assert!(motion.rain_time >= previous);
            previous = motion.rain_time;
        }
    }

    #[test]
    fn focus_and_hover_share_the_fill_but_the_icon_keeps_turning() {
        let state = with_output(Some((1, Edge::Top)));
        let mut motion = Motion::default();
        let start = Instant::now();
        motion.sync(&state, false, start);
        motion.hover(Action::Reboot, true, false);
        motion.sync(&state, false, start + Duration::from_millis(180));
        assert_eq!(motion.highlight(Action::Reboot), 1.);
        assert!(motion.icon_progress(Action::Reboot) < 1.);
        motion.focus_control(Some(Action::Reboot), false);
        motion.hover(Action::Reboot, false, false);
        motion.sync(&state, false, start + Duration::from_millis(341));
        assert_eq!(motion.icon_progress(Action::Reboot), 1.);
        assert_eq!(motion.highlight(Action::Reboot), 1.);
        motion.focus_control(None, true);
        assert_eq!(motion.highlight(Action::Reboot), 0.);
    }

    #[test]
    fn system_tracks_finish_at_the_prototype_deadlines() {
        let mut state = with_output(Some((1, Edge::Top)));
        let mut motion = Motion::default();
        let start = Instant::now();
        for ms in [0, 24, 25, 39, 100, 245, 360, 539, 540, 541] {
            motion.sync(&state, false, start + Duration::from_millis(ms));
            for i in 0..=SYSTEM_LAST {
                let alpha = motion.entrance(i);
                assert_eq!(motion.panel_fade() == 1., ms >= 245);
                assert_eq!(alpha == 0., ms <= 25 + 14 * i as u64);
                assert_eq!(alpha == 1., ms >= 25 + 120 + 14 * i as u64);
            }
        }
        assert!(!motion.running());
        state.panel = None;
        motion.sync(&state, false, start + Duration::from_millis(541));
        assert_eq!(motion.visible(), Some((1, Edge::Top)));
        assert!(motion.is_closing());
        assert!(motion.needs_frames(false));
        motion.sync(&state, false, start + Duration::from_millis(601));
        assert!((0.01..0.99).contains(&motion.close_visibility()));
        motion.sync(&state, false, start + Duration::from_millis(661));
        assert_eq!(motion.visible(), None);
        assert!(!motion.is_closing());
        assert!(!motion.needs_frames(false));
    }

    #[test]
    fn system_metric_and_disk_focus_and_look_ahead_match_spaces_motion() {
        let mut state = with_output(Some((1, Edge::Top)));
        let mut motion = Motion::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        motion.sync(&state, false, start);
        motion.sync(&state, false, at(550));
        assert!(!motion.running());

        state.focused_metric = Some(0);
        motion.sync(&state, false, at(560));
        motion.sync(&state, false, at(620));
        let mp = motion.metric_pose(0);
        assert!((0.01..1.).contains(&mp.lift));
        assert_eq!(mp.slice, 0.);
        assert!(mp.edge > 0.);

        let track = DisksTrack::new(1920., 1080., 5);
        state.focused_disk = Some(2);
        state.ensure_disks_look_ahead(&track);
        assert!(state.disks_scroll > 0.);
        motion.sync(&state, false, at(620));
        motion.sync(&state, false, at(700));
        assert!(motion.disks_scroll_value(false) > 0.);
        assert!(motion.disks_scroll_value(false) < state.disks_scroll);
        motion.sync(&state, false, at(980));
        assert!((motion.disks_scroll_value(false) - state.disks_scroll).abs() < 0.5);
        assert!(!motion.running());
    }

    #[test]
    fn opening_focus_reversal_and_reduced_motion() {
        let mut state = with_output(Some((1, Edge::Top)));
        let mut motion = Motion::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        motion.sync(&state, false, start);
        assert!(motion.running());
        motion.sync(&state, false, at(30));
        assert!(motion.entrance(0) > 0.);
        assert_eq!(motion.entrance(1), 0.);
        motion.sync(&state, false, at(230));
        assert!(motion.running());
        motion.sync(&state, false, at(541));
        assert!(!motion.running());
        state.panel = Some((1, Edge::Left));
        state.focused_workspace = Some((1, 1.into()));
        motion.sync(&state, false, at(650));
        motion.sync(&state, false, at(688));
        assert_eq!(motion.pulse(), 0.);
        assert_eq!(motion.entrance(1), 0.);
        state.focused_workspace = Some((1, 2.into()));
        motion.sync(&state, false, at(900));
        assert_eq!(motion.entrance(0), 1.);
        assert_eq!(motion.pulse(), 0.);
        motion.sync(&state, false, at(940));
        let before = motion.pose(&2.into(), true);
        assert!((0.01..1.).contains(&before.lift));
        assert!(before.slice > 0. && before.edge > 0.);
        state.focused_workspace = Some((1, 1.into()));
        motion.sync(&state, false, at(940));
        assert_eq!(motion.pose(&2.into(), false).lift, before.lift);
        motion.sync(&state, false, at(1131));
        assert_eq!(motion.pose(&1.into(), true).lift, 1.);
        assert!(motion.running());
        motion.sync(&state, false, at(1281));
        assert!(!motion.running());
        motion.sync(&state, true, at(1300));
        assert_eq!(motion.entrance(4), 1.);
        assert_eq!(motion.pose(&1.into(), true).lift, 1.);
        assert!(!motion.running());
        state.panel = None;
        motion.sync(&state, true, at(1400));
        assert!(!motion.running());
        assert_eq!(motion.visible(), None);
    }

    #[test]
    fn metric_curve_updates_animate_then_settle_and_respect_reduced_motion() {
        let state = with_output(Some((1, Edge::Top)));
        let mut motion = Motion::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);

        motion.sync(&state, false, start);
        motion.sync(&state, false, at(600));
        assert!(!motion.running());

        motion.mark_metrics_update([Some((20., Some(12.))), None, Some((40., None))], false);
        assert!(motion.running());
        let (t0, drop0) = motion.metric_curve_update(0, false);
        assert_eq!(t0, 0.);
        assert_eq!(drop0, Some(12.));
        assert_eq!(
            motion.metric_display_percent(0, Some(80.), false),
            Some(20.)
        );

        motion.sync(&state, false, at(700));
        assert!(motion.running());
        let (t_mid, _) = motion.metric_curve_update(0, false);
        assert!((0.05..0.99).contains(&t_mid));
        let pct_mid = motion.metric_display_percent(0, Some(80.), false).unwrap();
        assert!(pct_mid > 20. && pct_mid < 80.);

        motion.sync(&state, false, at(900));
        assert!(!motion.running());
        assert_eq!(motion.metric_curve_update(0, false), (1., None));
        assert_eq!(
            motion.metric_display_percent(0, Some(80.), false),
            Some(80.)
        );

        motion.mark_metrics_update([Some((20., None)), None, None], true);
        assert!(!motion.running());
        assert_eq!(motion.metric_curve_update(0, true), (1., None));
        assert_eq!(motion.metric_display_percent(0, Some(80.), true), Some(80.));
    }
}
