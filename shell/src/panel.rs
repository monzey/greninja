//! System panel and workspace selector. No live thumbnails.
use crate::media::{Player, Transport};
use crate::motion::{Transition, cubic};
use crate::system::{HISTORY_LEN, SessionAction, SystemMetrics};
use crate::{Edge, ShellState, WorkspaceId, bar, clock::Clock, ligne};
use crate::{
    focus::{action as button, target},
    motif::{self, Icon},
    tokens::Design,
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
use std::{collections::BTreeMap, sync::OnceLock, time::Instant};
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Select { output: u32, workspace: WorkspaceId },
    Activate { output: u32, workspace: WorkspaceId },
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

const CURVE: [f32; 4] = [0.15, 0.82, 0.22, 1.];
const BACKDROP_LEAD: f64 = 0.025;
const TILE_ENTER: f64 = 0.120;
const TILE_DELAY: f64 = 0.014;
const SYSTEM_ENTER: f64 = 0.280;
const SYSTEM_DELAY: f64 = 0.036;
const SYSTEM_LAST: usize = 10;
const LIFT: f64 = 0.190;
const EASE: [f32; 4] = [0.25, 0.1, 0.25, 1.];
const EASE_OUT: [f32; 4] = [0., 0., 0.58, 1.];
const BORDER: f64 = 0.180;
const ZOOM: f64 = 0.320;
const FILTER: f64 = 0.240;
const CLOSE_DURATION: f64 = 0.120;
pub const CLOSE_FALLBACK_MS: u64 = 140;
const SLICE: f64 = 0.330;
const EDGE: f64 = 0.340;

#[derive(Clone, Copy, Debug)]
struct Closing {
    output: u32,
    edge: Edge,
    start: Instant,
    elapsed: f64,
}

#[derive(Clone)]
pub struct Motion {
    open: Option<(u32, Edge)>,
    closing: Option<Closing>,
    start: Option<Instant>,
    elapsed: f64,
    entering_until: f64,
    focus: Option<WorkspaceId>,
    changed: Option<f64>,
    lifts: BTreeMap<WorkspaceId, [Transition; 4]>,
    spaces_scroll: Transition,
    spaces_query: String,
    spaces_typing_at: Option<f64>,
    card_slot: BTreeMap<WorkspaceId, Transition>,
    card_vis: BTreeMap<WorkspaceId, Transition>,
    epoch: Option<Instant>,
    rain_time: f32,
    track_start: Option<f64>,
    focused_control: Option<Action>,
    hovered: Option<Action>,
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
            focus: None,
            changed: None,
            lifts: BTreeMap::new(),
            spaces_scroll: Transition::new(0.),
            spaces_query: String::new(),
            spaces_typing_at: None,
            card_slot: BTreeMap::new(),
            card_vis: BTreeMap::new(),
            epoch: None,
            rain_time: 0.,
            focused_control: None,
            hovered: None,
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

#[derive(Clone, Copy, Default)]
struct Pose {
    lift: f32,
    border: f32,
    zoom: f32,
    filter: f32,
    slice: f32,
    edge: f32,
    brightness: f32,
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
                    ..Self::default()
                };
            } else {
                self.spaces_scroll = Transition::new(state.spaces_scroll);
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

        if self.start.is_none() && self.open == state.panel {
            self.focus = target.cloned();
            self.start = Some(now);
            return;
        }
        if self.open != state.panel {
            let entering_until = match edge {
                Edge::Left => {
                    let count = state.snapshot.workspaces.len();
                    BACKDROP_LEAD + TILE_ENTER + count.saturating_sub(1) as f64 * TILE_DELAY
                }
                Edge::Top => SYSTEM_ENTER + SYSTEM_LAST as f64 * SYSTEM_DELAY,
                Edge::Bottom | Edge::Right => BACKDROP_LEAD + TILE_ENTER,
            };
            *self = Self {
                open: state.panel,
                epoch: Some(epoch),
                rain_time: self.rain_time,
                changed: target.map(|_| 0.),
                start: Some(now),
                entering_until,
                focus: target.cloned(),
                ..Self::default()
            };
            return;
        }
        self.lifts
            .retain(|_, tracks| tracks.iter().any(|t| t.active(self.elapsed)));
        self.buttons
            .retain(|_, track| track.active(self.elapsed) || track.target() != 0.);
        if (self.spaces_scroll.target() - state.spaces_scroll).abs() > 0.5 {
            self.spaces_scroll
                .retarget(state.spaces_scroll, self.elapsed, 0.200, CURVE, false);
        }
        if edge == Edge::Left {
            if self
                .spaces_typing_at
                .is_some_and(|at| self.elapsed - at >= 0.220)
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
                            slot.retarget(new_idx as f32, self.elapsed, 0.210, CURVE, false);

                            let vis = self
                                .card_vis
                                .entry(w.id.clone())
                                .or_insert_with(|| Transition::new(1.0));
                            vis.retarget(1.0, self.elapsed, 0.180, CURVE, false);
                        } else {
                            self.card_slot
                                .entry(w.id.clone())
                                .or_insert_with(|| Transition::new(orig_idx as f32));
                            let vis = self
                                .card_vis
                                .entry(w.id.clone())
                                .or_insert_with(|| Transition::new(1.0));
                            vis.retarget(0.0, self.elapsed, 0.160, CURVE, false);
                        }
                    }
                }
            }
        }
        if self.focus.as_ref() != target {
            for (id, from) in [(self.focus.as_ref(), 1.), (target, 0.)] {
                let Some(id) = id else { continue };
                let tracks = self
                    .lifts
                    .entry(id.clone())
                    .or_insert_with(|| std::array::from_fn(|_| Transition::new(from)));
                for (track, (duration, curve)) in tracks.iter_mut().zip([
                    (LIFT, CURVE),
                    (BORDER, EASE),
                    (ZOOM, CURVE),
                    (FILTER, EASE),
                ]) {
                    track.retarget(1. - from, self.elapsed, duration, curve, false);
                }
            }
            self.focus = target.cloned();
            self.changed = target.map(|_| self.elapsed);
        }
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
            if self.changed.is_some() {
                self.changed = Some(0.);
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
            Some(c) => 1. - cubic(CURVE, (c.elapsed / CLOSE_DURATION).clamp(0., 1.) as f32),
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
            self.hovered = Some(action);
        } else if self.hovered == Some(action) {
            self.hovered = None;
        }
        self.update_highlights(reduced);
    }

    pub fn focus_control(&mut self, control: Option<Action>, reduced: bool) {
        self.focused_control = control;
        self.update_highlights(reduced);
    }

    fn update_highlights(&mut self, reduced: bool) {
        for action in [self.hovered, self.focused_control].into_iter().flatten() {
            self.buttons
                .entry(action)
                .or_insert_with(|| Transition::new(0.));
        }
        for (&action, fill) in &mut self.buttons {
            let on = self.hovered == Some(action) || self.focused_control == Some(action);
            let goal = f32::from(on);
            if fill.target() == goal {
                continue;
            }
            fill.retarget(goal, self.elapsed, 0.180, CURVE, reduced);
            let duration = match action {
                Action::Lock => 0.280,
                Action::Reboot | Action::PowerOff => 0.340,
                _ => continue,
            };
            let icon = self
                .icons
                .entry(action)
                .or_insert_with(|| Transition::new(0.));
            if on && action != Action::Reboot {
                *icon = Transition::new(0.);
            }
            icon.retarget(
                goal,
                self.elapsed,
                duration,
                CURVE,
                reduced || (!on && action != Action::Reboot),
            );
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
        self.ticks.get(&action).map_or(1., |start| {
            ((self.elapsed - start) / 0.24).clamp(0., 1.) as f32
        })
    }

    pub fn transport_requested(&mut self, action: Transport) {
        self.previous_track = action == Transport::Previous;
    }

    pub fn track_changed(&mut self) {
        self.track_start = Some(self.elapsed);
    }
    fn track_offset(&self) -> f32 {
        self.track_start.map_or(0., |start| {
            1. - cubic(CURVE, ((self.elapsed - start) / 0.24).clamp(0., 1.) as f32)
        })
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
    fn typing(&self) -> Option<f32> {
        self.typing_start
            .map(|at| ((self.elapsed - at) / 0.22) as f32)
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
            || !self.lifts.is_empty()
            || self.spaces_scroll.active(self.elapsed)
            || self.spaces_typing_at.is_some()
            || self.card_slot.values().any(|t| t.active(self.elapsed))
            || self.card_vis.values().any(|t| t.active(self.elapsed))
            || self.track_offset() > 0.
            || self.ticks.values().any(|at| self.elapsed < at + 0.24)
            || self.typing().is_some()
            || self.icons.values().any(|t| t.active(self.elapsed))
            || self.buttons.values().any(|t| t.active(self.elapsed))
            || self
                .changed
                .is_some_and(|at| self.elapsed < at + EDGE.max(SLICE))
    }

    fn spaces_scroll_value(&self, reduced: bool) -> f32 {
        if reduced {
            self.spaces_scroll.target()
        } else {
            self.spaces_scroll.value(self.elapsed)
        }
    }

    fn spaces_typing_progress(&self, reduced: bool) -> Option<f32> {
        if reduced {
            return None;
        }
        let at = self.spaces_typing_at?;
        let dt = self.elapsed - at;
        if !(0.0..0.220).contains(&dt) {
            return None;
        }
        Some(cubic(CURVE, (dt / 0.220) as f32))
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
            cubic(CURVE, (self.elapsed / 0.245).clamp(0., 1.) as f32)
        } else {
            1.
        }
    }

    fn entrance(&self, index: usize) -> f32 {
        if self.entering_until == 0. {
            return 1.;
        }
        if matches!(self.open, Some((_, Edge::Top))) {
            return cubic(
                CURVE,
                ((self.elapsed - index as f64 * SYSTEM_DELAY) / SYSTEM_ENTER).clamp(0., 1.) as f32,
            );
        }
        cubic(
            CURVE,
            ((self.elapsed - BACKDROP_LEAD - index as f64 * TILE_DELAY) / TILE_ENTER).clamp(0., 1.)
                as f32,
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
        (-6. * self.elapsed).exp() as f32
    }

    fn pose(&self, id: &WorkspaceId, selected: bool) -> Pose {
        let [lift, border, zoom, filter] = self
            .lifts
            .get(id)
            .map_or([f32::from(selected); 4], |tracks| {
                tracks.each_ref().map(|track| track.value(self.elapsed))
            });
        let progress = |duration: f64| {
            self.changed.filter(|_| selected).map_or(1., |at| {
                ((self.elapsed - at) / duration).clamp(0., 1.) as f32
            })
        };
        let edge = progress(EDGE);
        // CSS applies the timing function independently on both sides of 55%.
        let brightness = if edge < 0.55 {
            cubic(CURVE, edge / 0.55)
        } else {
            1. - cubic(CURVE, (edge - 0.55) / 0.45)
        };
        Pose {
            lift,
            border,
            zoom,
            filter,
            slice: cubic(EASE_OUT, progress(SLICE)),
            edge: cubic(CURVE, edge),
            brightness,
        }
    }
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let blend = |a: f32, b: f32| a + (b - a) * t;
    Color::from_rgba(
        blend(a.r, b.r),
        blend(a.g, b.g),
        blend(a.b, b.b),
        blend(a.a, b.a),
    )
}

const POWER: Color = iced::color!(0xff887f);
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

/// Translate without growing the row or moving its siblings. A pin reserves
/// the positive x offset during layout, so give that width back to the tile.
fn shifted<'a>(body: impl Into<View<'a>>, x: f32, y: f32) -> View<'a> {
    let body = body.into();
    let hint = body.as_widget().size();
    pin(container(body).padding(iced::Padding::default().right(-x)))
        .x(x)
        .y(y)
        .width(hint.width)
        .height(hint.height)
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

fn page<'a>(
    body: View<'a>,
    size: Size,
    d: &Design,
    _s: f32,
    edge: Edge,
    motion: &Motion,
) -> View<'a> {
    let backdrop_vis = motion.backdrop_close_visibility() * motion.panel_fade();
    let content_vis = motion.content_close_visibility();
    if backdrop_vis <= 0.01 {
        return idle_layer();
    }
    let wall = iced::widget::image(ligne::city())
        .content_fit(iced::ContentFit::Cover)
        .opacity(backdrop_vis)
        .width(Fill)
        .height(Fill);
    let mut scene = stack![wall].width(Fill).height(Fill);
    if ligne::shown(d.reduced) && !motion.is_closing() {
        let rain = ligne::Rain::from_design(d, motion.rain_time, motion.pulse());
        scene = scene.push(
            iced::widget::shader::Shader::new(rain)
                .width(Fill)
                .height(Fill),
        );
    }
    let veil_widget: View<'a> = if d.gpu_aa {
        let variant = match edge {
            Edge::Top => 1,
            Edge::Left | Edge::Bottom | Edge::Right => 0,
        };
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
            mode: crate::plate_shader::Mode::Veil { variant },
        })
        .width(Fill)
        .height(Fill)
        .into()
    } else {
        Canvas::new(Veil(edge, backdrop_vis))
            .width(Fill)
            .height(Fill)
            .into()
    };
    let veil = mouse_area(veil_widget).interaction(iced::mouse::Interaction::None);
    if content_vis <= 0.02 {
        return scene.push(veil).into();
    }
    let panel = stack![
        veil,
        container(body)
            .center_x(size.width)
            .height(size.height)
            .center_y(Fill),
    ];
    scene.push(panel).into()
}

struct Veil(Edge, f32);

pub(crate) fn halftone_dots(size: Size) -> iced::advanced::image::Handle {
    dots_texture(Edge::Left, size)
}

/// The prototype masks a six-pixel dot pattern with a CSS linear gradient.
/// Keep the resulting textures globally per `(edge, width, height)` so
/// alternating between Espaces and Système never stalls on CPU regeneration.
fn dots_texture(edge: Edge, size: Size) -> iced::advanced::image::Handle {
    static CACHE: std::sync::Mutex<Vec<(Edge, u32, u32, iced::advanced::image::Handle)>> =
        std::sync::Mutex::new(Vec::new());
    let width = size.width.ceil().max(1.) as u32;
    let height = size.height.ceil().max(1.) as u32;
    if let Ok(guard) = CACHE.lock()
        && let Some((_, _, _, handle)) = guard
            .iter()
            .find(|(kind, w, h, _)| *kind == edge && *w == width && *h == height)
    {
        return handle.clone();
    }
    let (angle, color, opacity) = match edge {
        Edge::Left | Edge::Bottom | Edge::Right => (25_f32, [0x7a, 0xce, 0xe8], 43.),
        Edge::Top => (65_f32, [0x91, 0xda, 0xff], 47.),
    };
    let (dx, dy) = angle.to_radians().sin_cos();
    let length = size.width * dx + size.height * dy;
    let w = width as usize;
    let h = height as usize;
    let mut pixels = vec![0; 4 * w * h];
    for y in (3..h).step_by(6) {
        for x in (3..w).step_by(6) {
            let t = (x as f32 * dx + (size.height - y as f32) * dy) / length;
            let mask = match edge {
                Edge::Top => (1. - t / 0.56).max(0.),
                Edge::Left | Edge::Bottom | Edge::Right if t < 0.55 => 1. - t / 0.55,
                Edge::Left | Edge::Bottom | Edge::Right => (t - 0.55) / 0.45,
            };
            let a = (mask * opacity * 0.785) as u8;
            for i in [y - 1, y] {
                for j in [x - 1, x] {
                    let offset = 4 * (i * w + j);
                    pixels[offset..offset + 3].copy_from_slice(&color);
                    pixels[offset + 3] = a;
                }
            }
        }
    }
    let handle = iced::advanced::image::Handle::from_rgba(width, height, pixels);
    if let Ok(mut guard) = CACHE.lock() {
        if guard.len() >= 8 {
            guard.remove(0);
        }
        guard.push((edge, width, height, handle.clone()));
    }
    handle
}

#[derive(Default)]
struct VeilCache {
    cache: canvas::Cache,
    key: std::cell::Cell<Option<(Edge, u32)>>,
}

impl canvas::Program<Message> for Veil {
    type State = VeilCache;
    fn draw(
        &self,
        state: &VeilCache,
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let vis = self.1;
        if vis <= 0. {
            return Vec::new();
        }
        let key = (self.0, vis.to_bits());
        if state.key.get() != Some(key) {
            state.cache.clear();
            state.key.set(Some(key));
        }
        let geom = state.cache.draw(renderer, bounds.size(), |frame| {
            let w = bounds.width;
            let h = bounds.height;
            let linear = canvas::gradient::Linear::new;
            match self.0 {
                Edge::Left | Edge::Bottom | Edge::Right => {
                    // CSS gradients span the projection of all four corners.
                    let angle = 20_f32.to_radians();
                    let axis = Vector::new(angle.cos(), angle.sin());
                    let half = axis * ((w * axis.x + h * axis.y) / 2.);
                    let center = Point::new(w / 2., h / 2.);
                    let spaces = linear(center - half, center + half)
                        .add_stop(0., iced::color!(0x040c17, 252. / 255. * vis))
                        .add_stop(0.58, iced::color!(0x081624, 237. / 255. * vis))
                        .add_stop(1., iced::color!(0x081624, 189. / 255. * vis));
                    frame.fill_rectangle(Point::ORIGIN, bounds.size(), spaces);
                }
                Edge::Top => {
                    let vertical = linear(Point::new(0., h), Point::new(0., 0.42 * h))
                        .add_stop(0., iced::color!(0x020b19, 232. / 255. * vis))
                        .add_stop(1., iced::color!(0x020b19, 0.));
                    let horizontal = linear(Point::ORIGIN, Point::new(w, 0.))
                        .add_stop(0., iced::color!(0x030d1b, 247. / 255. * vis))
                        .add_stop(0.33, iced::color!(0x041121, 235. / 255. * vis))
                        .add_stop(0.56, iced::color!(0x071729, 138. / 255. * vis))
                        .add_stop(0.80, iced::color!(0x010a16, 37. / 255. * vis));
                    frame.fill_rectangle(Point::ORIGIN, bounds.size(), vertical);
                    frame.fill_rectangle(Point::ORIGIN, bounds.size(), horizontal);
                }
            }
            frame.draw_image(
                iced::Rectangle::with_size(bounds.size()),
                iced::advanced::image::Image::new(dots_texture(self.0, bounds.size())).opacity(vis),
            );
        });
        vec![geom]
    }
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
                s,
                Edge::Left,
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
                motion.focus.as_ref() == Some(&w.id)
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
            s,
            Edge::Left,
            &motion,
        )
    })
    .into()
}

fn clock_face(time: &str, d: &Design, s: f32, vis: f32) -> View<'static> {
    let digit = |value: &str, color| {
        label(value, d.display_font, 228. * s, color)
            .wrapping(text::Wrapping::None)
            .line_height(text::LineHeight::Relative(0.88))
    };
    if let Some((hours, _)) = time.split_once(':') {
        // A fill-width line leaves room for the italic overhang of the final digit.
        stack![
            digit(time, d.text.scale_alpha(vis)).width(Fill),
            row![
                digit(hours, Color::TRANSPARENT),
                digit(":", d.accent.scale_alpha(vis))
            ]
        ]
        .into()
    } else {
        digit(time, d.text.scale_alpha(vis)).into()
    }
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
        let gap = 16. * s;
        let sys_pad = (5. * s + 1.).ceil();
        let m_h = 278. * s;
        let m_lean = m_h * LEAN;
        let m_total = (size.width * 0.84).min(1780. * s);
        let m_step = (m_total - m_lean + gap) / 3.;
        let m_w = m_step - gap + m_lean + 2. * sys_pad;
        let mut metric_cards = stack![
            Space::new()
                .width(m_total + 2. * sys_pad)
                .height(m_h + 2. * sys_pad)
        ];
        let metric_specs = [
            (
                "CPU",
                d.accent,
                Symbol::Cpu,
                metrics.cpu.as_ref().map(|c| c.percent),
                metrics.cpu_history.iter().copied().collect::<Vec<f32>>(),
                metrics.cpu_subtitle(),
            ),
            (
                "RAM",
                iced::color!(0xcdabff),
                Symbol::Ram,
                metrics.ram.as_ref().map(|r| r.percent),
                metrics.ram_history.iter().copied().collect::<Vec<f32>>(),
                metrics.ram_subtitle(),
            ),
            (
                "GPU",
                d.cool,
                Symbol::Gpu,
                metrics.gpu.as_ref().map(|g| g.percent),
                metrics.gpu_history.iter().copied().collect::<Vec<f32>>(),
                metrics.gpu_subtitle(),
            ),
        ];
        for (i, (name, color, kind, percent, history, subtitle)) in
            metric_specs.into_iter().enumerate()
        {
            let alpha = motion.entrance(2 + i) * vis;
            let readout: View = match percent {
                Some(pct) => row![
                    label(
                        format!("{}", pct.round().clamp(0., 100.) as u8),
                        d.display_font,
                        73. * s,
                        d.text.scale_alpha(alpha),
                    )
                    .line_height(text::LineHeight::Relative(0.92)),
                    label("%", d.display_font, 50. * s, color.scale_alpha(alpha))
                        .line_height(text::LineHeight::Relative(0.92)),
                ]
                .spacing(6. * s)
                .align_y(iced::Alignment::End)
                .into(),
                None => label("—", d.display_font, 54. * s, d.text.scale_alpha(alpha)).into(),
            };
            // CSS offsets are measured from the skewed edges, before
            // counter-skewing text around the centre of its line box.
            let left = |y: f32| sys_pad + 28.8 * s + (m_h - y) * LEAN;
            let graph_h = (size.height * 0.097).min(110.4 * s);
            let graph_y = (25.34 + 44.16 + 40.32) * s;
            let caption_y = graph_y + graph_h + 16.32 * s;
            let graph_w = m_w - 2. * sys_pad - m_lean - 57.6 * s + graph_h * LEAN;
            let graph: View<'static> = if d.gpu_aa {
                crate::icon_raster::metric_graph_widget(
                    &history,
                    color,
                    s,
                    graph_w,
                    graph_h,
                    alpha,
                    HISTORY_LEN,
                )
            } else {
                Canvas::new(MetricGraph {
                    values: history,
                    color,
                    s,
                    alpha,
                })
                .width(graph_w)
                .height(graph_h)
                .into()
            };
            let heading = row![
                symbol(kind, color.scale_alpha(alpha), 34.56 * s, d.gpu_aa),
                label(name, d.display_font, 44.16 * s, color.scale_alpha(alpha))
                    .line_height(text::LineHeight::Relative(1.)),
            ]
            .spacing(12.48 * s)
            .align_y(Center);
            let info = stack![
                plate(color, s, PlateKind::Metric, alpha, d.gpu_aa),
                pin(heading).x(left(47.42 * s)).y(sys_pad + 25.34 * s),
                container(readout).align_right(Fill).padding(
                    iced::Padding::default()
                        .top(sys_pad + 15.74 * s)
                        .right(sys_pad + 31.1 * s + 52.7 * s * LEAN)
                ),
                pin(graph).x(left(graph_y + graph_h)).y(sys_pad + graph_y),
                pin(label(
                    subtitle,
                    d.mono_font,
                    19.2 * s,
                    iced::color!(0xc3d6e8).scale_alpha(alpha)
                )
                .wrapping(text::Wrapping::None))
                .x(left(caption_y + 11. * s))
                .y(sys_pad + caption_y)
            ]
            .width(m_w)
            .height(m_h + 2. * sys_pad);
            let block = system_entry(info, size, motion.entrance(2 + i));
            metric_cards = metric_cards.push(pin(block).x(i as f32 * m_step).y(0.));
        }

        let s_h = 108. * s;
        let s_lean = s_h * LEAN;
        let s_total = m_total;
        let avail = s_total - 5. * gap - s_lean;
        let net_w = avail * 0.211;
        let vol_w = avail * 0.34;
        let session_w = (avail - 2. * net_w - vol_w) / 3.;
        let vol_x = 2. * (net_w + gap);
        let lock_x = vol_x + vol_w + gap;
        let mut strip = stack![
            Space::new()
                .width(s_total + 2. * sys_pad)
                .height(s_h + 2. * sys_pad)
        ];

        for (i, (name, icon, link)) in [
            ("ETHERNET", Symbol::Network, &metrics.network.ethernet),
            (
                "WI-FI",
                if metrics.network.wifi.connected {
                    Symbol::Wifi
                } else {
                    Symbol::WifiOff
                },
                &metrics.network.wifi,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let alpha = motion.entrance(5 + i) * vis;
            let color = if link.connected {
                d.accent
            } else {
                iced::color!(0x7192ab)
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
                boxed_icon(
                    symbol(icon, color.scale_alpha(alpha), 28. * s, d.gpu_aa),
                    color.scale_alpha(alpha),
                    s
                ),
                column![
                    label(name, d.display_font, 34. * s, d.text.scale_alpha(alpha)),
                    label(detail, d.mono_font, 17. * s, d.text.scale_alpha(alpha))
                        .wrapping(text::Wrapping::None)
                ]
            ]
            .align_y(Center)
            .spacing(14. * s);
            let block = tile_padded(
                container(body).center_y(Fill).width(Fill).into(),
                color,
                s,
                net_w + s_lean + 2. * sys_pad,
                s_h + 2. * sys_pad,
                alpha,
                size,
                PlateKind::Strip(StripRole::Network),
                d.gpu_aa,
                motion.entrance(5 + i),
                [12. * s, 28. * s],
            );
            strip = strip.push(pin(block).x(i as f32 * (net_w + gap)).y(0.));
        }
        // 2. Audio tile (Mute toggle + Slider)
        let vol_alpha = motion.entrance(7) * vis;
        let audio = &metrics.audio;
        let mute_lit = motion.highlight(Action::Mute);
        let mute_tick = motion.tick_progress(Action::Mute);
        let vol_icon_color = if !audio.available {
            d.muted
        } else if audio.muted {
            iced::color!(0xff887f)
        } else {
            mix(d.accent, Color::WHITE, mute_lit * 0.4)
        }
        .scale_alpha(vol_alpha);
        let mute_btn = hover(
            target(
                container(symbol(
                    if audio.muted {
                        Symbol::VolumeMuted
                    } else {
                        Symbol::Volume
                    },
                    vol_icon_color,
                    (28. + 3.36 * mute_lit) * s * pulse_scale(mute_tick),
                    d.gpu_aa,
                ))
                .center(44. * s),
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
            iced::color!(0xff887f)
        } else {
            d.text
        }
        .scale_alpha(vol_alpha);
        let active_bar_color = d.accent.scale_alpha(vol_alpha);
        let rail_bg = iced::color!(0x1d384f).scale_alpha(vol_alpha);
        let handle_border = iced::color!(0x7192ab).scale_alpha(vol_alpha);
        let slider_widget: View = if audio.available && !audio.muted {
            slider(0..=100, audio.volume, Message::SetVolume)
                .width(Fill)
                .height(22. * s)
                .style(move |_, _| slider::Style {
                    rail: slider::Rail {
                        backgrounds: (active_bar_color.into(), rail_bg.into()),
                        width: 12. * s,
                        border: iced::Border::default().color(handle_border).width(1. * s),
                    },
                    handle: slider::Handle {
                        shape: slider::HandleShape::Rectangle {
                            width: (4. * s).round().max(1.) as u16,
                            border_radius: Default::default(),
                        },
                        background: Color::WHITE.scale_alpha(vol_alpha).into(),
                        border_width: 1. * s,
                        border_color: handle_border,
                    },
                })
                .into()
        } else {
            container(Space::new().width(Fill).height(12. * s))
                .style(move |_| container::Style {
                    background: Some(rail_bg.into()),
                    border: iced::Border::default().color(handle_border).width(s),
                    ..Default::default()
                })
                .into()
        };
        let audio_body = row![
            boxed_icon(mute_btn, vol_icon_color, s),
            column![
                label(
                    "VOLUME",
                    d.control_font,
                    19. * s,
                    if audio.muted {
                        vol_value_color
                    } else {
                        d.text.scale_alpha(vol_alpha)
                    }
                ),
                slider_widget
            ]
            .spacing(3. * s)
            .width(Fill),
            label(
                vol_value_text,
                d.display_font,
                if audio.available { 47. } else { 27. } * s,
                vol_value_color
            )
            .wrapping(text::Wrapping::None),
        ]
        .align_y(Center)
        .spacing(16. * s);
        let vol_block = tile_padded(
            container(audio_body).center_y(Fill).width(Fill).into(),
            vol_icon_color,
            s,
            vol_w + s_lean + 2. * sys_pad,
            s_h + 2. * sys_pad,
            vol_alpha,
            size,
            PlateKind::Strip(StripRole::Volume),
            d.gpu_aa,
            motion.entrance(7),
            [12. * s, 32. * s],
        );
        strip = strip.push(pin(vol_block).x(vol_x).y(0.));

        // 3. Session action tiles (Lock, Reboot, PowerOff)
        for (index, (action, highlight, name)) in [
            (SessionAction::Lock, Action::Lock, "VERROUILLER"),
            (SessionAction::Reboot, Action::Reboot, "REDÉMARRER"),
            (SessionAction::PowerOff, Action::PowerOff, "ÉTEINDRE"),
        ]
        .into_iter()
        .enumerate()
        {
            let entry = motion.entrance(8 + index);
            let session_alpha = entry * vis;
            let pending = pending_session == Some(action);
            let lit = motion.highlight(highlight);
            let progress = motion.icon_progress(highlight);
            let arrive = if pending && !d.reduced {
                cubic(CURVE, ((1. - remaining) * 4. / 0.180).clamp(0., 1.))
            } else {
                1.
            };
            let power = action == SessionAction::PowerOff;
            let tone = if power {
                iced::color!(0xff887f)
            } else {
                d.accent
            };
            let color = if power {
                tone
            } else {
                mix(iced::color!(0x7192ab), tone, if pending { 1. } else { lit })
            };
            let level = if pending { 1. } else { lit };
            let fg = mix(if power { tone } else { d.text }, d.canvas, level)
                .scale_alpha(session_alpha * arrive);
            let icon: View = match action {
                SessionAction::Lock => {
                    system_icon_widget(Symbol::Lock, fg, progress, 38. * s, d.gpu_aa)
                }
                SessionAction::Reboot => {
                    system_icon_widget(Symbol::Reboot, fg, progress, 38. * s, d.gpu_aa)
                }
                SessionAction::PowerOff => {
                    let (zoom, opacity) = if progress > 0. {
                        (pulse_scale(progress), 0.5 + 0.5 * progress)
                    } else {
                        (1., 1.)
                    };
                    let side = 38. * zoom * s;
                    power_icon_widget(fg.scale_alpha(opacity), side, d.gpu_aa)
                }
            };
            let mut body = column![].align_x(Center).spacing(3. * s);
            if !pending {
                body = body.push(icon);
            } else {
                body = body
                    .push(label(name, d.display_font, 21. * s, fg).wrapping(text::Wrapping::None));
                body = body
                    .push(label("Confirmer", d.control_font, 19. * s, fg))
                    .push(
                        container(
                            Space::new()
                                .height(3. * s)
                                .width(session_w * 0.72 * remaining.clamp(0., 1.)),
                        )
                        .style(move |_| container::background(fg)),
                    );
            }
            let kind = if action == SessionAction::PowerOff {
                PlateKind::Power { lit: lit * 0.18 }
            } else {
                PlateKind::Strip(StripRole::Standard)
            };
            let fill_layer: View<'static> = if d.gpu_aa {
                if level > 0. {
                    let fill_inset = (5. * s + 1.).ceil() + 1.;
                    iced::widget::shader(crate::plate_shader::PlateProgram {
                        color: tone,
                        s,
                        inset: fill_inset,
                        line: 0.,
                        alpha: session_alpha,
                        border: 0.,
                        slice: 0.,
                        edge: 0.,
                        brightness: 0.,
                        active: false,
                        mode: crate::plate_shader::Mode::ActionFill { level },
                    })
                    .width(Fill)
                    .height(Fill)
                    .into()
                } else {
                    Space::new().width(Fill).height(Fill).into()
                }
            } else {
                Canvas::new(ActionFill {
                    color: tone.scale_alpha(session_alpha),
                    level,
                    s,
                })
                .width(Fill)
                .height(Fill)
                .into()
            };
            let tile = hover(
                target(
                    stack![
                        plate(color, s, kind, session_alpha, d.gpu_aa),
                        fill_layer,
                        container(shifted(body, 0., -6.72 * s * (1. - arrive))).center(Fill)
                    ]
                    .width(session_w + s_lean + 2. * sys_pad)
                    .height(s_h + 2. * sys_pad),
                    action.control_id().into(),
                    if pending {
                        format!("{name} · Confirmer dans les quatre secondes")
                    } else {
                        name.into()
                    },
                    !motion.is_closing() && session_error.is_none(),
                    Message::Session(action),
                ),
                highlight,
            );
            let x = lock_x + index as f32 * (session_w + gap);
            strip = strip.push(pin(system_entry(tile, size, entry)).x(x).y(0.));
            if !pending && lit > 0. {
                let tooltip = container(
                    label(
                        name,
                        d.control_font,
                        19.2 * s,
                        tone.scale_alpha(session_alpha * lit),
                    )
                    .wrapping(text::Wrapping::None),
                )
                .padding([7.3 * s, 13.4 * s])
                .style(move |_| {
                    container::background(iced::color!(0x07121f).scale_alpha(session_alpha * lit))
                });
                let offset = s_h + sys_pad + (14. - 7.68 * (1. - lit)) * s;
                let popup = iced::widget::float(container(tooltip).center_x(204. * s))
                    .translate(move |_, _| iced::Vector::new(0., offset));
                strip = strip
                    .push(pin(popup).x(x + (session_w + s_lean + 2. * sys_pad - 204. * s) * 0.5));
            }
        }
        if let Some(error_msg) = session_error.as_deref() {
            let banner = top_rule(
                container(
                    row![
                        label(error_msg, d.control_font, 22. * s, POWER),
                        button("session-cancel", "Fermer", true, Message::SessionCancel, &d),
                    ]
                    .align_y(Center)
                    .spacing(24. * s),
                )
                .center(Fill)
                .width(s_total + 2. * sys_pad)
                .height(s_h + 2. * sys_pad),
                iced::color!(0x081623, 0.96),
                POWER,
            );
            strip = strip.push(pin(banner).x(0.).y(0.));
        }
        let head_alpha = motion.entrance(1) * vis;
        let head = system_entry(
            column![
                row![
                    symbol(
                        Symbol::Cpu,
                        d.accent.scale_alpha(head_alpha),
                        26. * s,
                        d.gpu_aa,
                    ),
                    label(
                        &output,
                        d.control_font,
                        24. * s,
                        d.accent.scale_alpha(head_alpha)
                    ),
                    label(
                        "//",
                        d.mono_font,
                        23. * s,
                        iced::color!(0x86adc6).scale_alpha(head_alpha)
                    ),
                    label(
                        "NIXOS",
                        d.control_font,
                        24. * s,
                        d.accent.scale_alpha(head_alpha)
                    )
                ]
                .align_y(Center)
                .spacing(12. * s),
                clock_face(&time, &d, s, head_alpha),
                label(
                    &date,
                    d.control_font,
                    31. * s,
                    d.text.scale_alpha(head_alpha)
                )
            ]
            .spacing(8. * s),
            size,
            motion.entrance(1),
        );
        let content = column![
            container(
                row![
                    container(head).width(Fill),
                    player_card(
                        player.as_ref(),
                        &motion,
                        &d,
                        s,
                        size,
                        motion.entrance(0) * vis
                    )
                ]
                .align_y(Center)
                .width(m_total + 2. * sys_pad - 6. * s)
            )
            .padding(iced::Padding::default().left(102. * s).bottom(22. * s)),
            container(metric_cards).padding(iced::Padding::default().left(67.2 * s)),
            container(strip).padding(iced::Padding::default().left(34.56 * s))
        ]
        .spacing(16. * s);
        page(content.into(), size, &d, s, Edge::Top, &motion)
    })
    .into()
}

fn system_entry<'a>(body: impl Into<View<'a>>, size: Size, alpha: f32) -> View<'a> {
    if alpha == 1. {
        return body.into();
    }
    // Pin clips to its original rectangle. Translate the whole card
    // after layout so its top edge is visible throughout the slide.
    iced::widget::float(body.into())
        .translate(move |_, _| {
            iced::Vector::new(
                size.width * 0.02 * (1. - alpha),
                -size.height * 0.05 * (1. - alpha),
            )
        })
        .into()
}

#[allow(clippy::too_many_arguments)]
fn tile_padded<'a>(
    body: View<'a>,
    color: Color,
    s: f32,
    width: f32,
    height: f32,
    alpha: f32,
    size: Size,
    kind: PlateKind,
    gpu_aa: bool,
    entry: f32,
    padding: [f32; 2],
) -> View<'a> {
    let body_stack = stack![
        plate(color, s, kind, alpha, gpu_aa),
        container(body).padding(padding).width(Fill).height(Fill)
    ]
    .width(width)
    .height(height);
    system_entry(body_stack, size, entry)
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

pub(crate) const LEAN: f32 = 0.12278456; // -tan(-7°): x decreases as y increases.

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

fn portrait_rest(index: usize, focused: bool) -> iced::advanced::image::Handle {
    static ATLAS: OnceLock<Cast> = OnceLock::new();
    static REST: [[OnceLock<iced::advanced::image::Handle>; 2]; 5] =
        [const { [const { OnceLock::new() }; 2] }; 5];
    let slot = index % 5;
    let level = usize::from(focused);
    let value = f32::from(focused);
    REST[slot][level]
        .get_or_init(|| ATLAS.get_or_init(Cast::load).slice(slot, value, value))
        .clone()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StripRole {
    Standard,
    Network,
    Volume,
}

#[derive(Clone, Copy)]
enum PlateKind {
    Card(usize, Pose, bool),
    Metric,
    Strip(StripRole),
    Power { lit: f32 },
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
            PlateKind::Strip(role) => (Pose::default(), role == StripRole::Network),
            _ => (Pose::default(), false),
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
                iced::widget::shader::Shader::new(program(Mode::WorkspaceCard {
                    index,
                    zoom: pose.zoom,
                    filter: pose.filter,
                }))
                .width(Fill)
                .height(Fill)
                .into()
            }
            PlateKind::Metric => iced::widget::shader::Shader::new(program(Mode::Metric))
                .width(Fill)
                .height(Fill)
                .into(),
            PlateKind::Strip(_) => iced::widget::shader::Shader::new(program(Mode::Strip))
                .width(Fill)
                .height(Fill)
                .into(),
            PlateKind::Power { lit } => {
                iced::widget::shader::Shader::new(program(Mode::Power { lit }))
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
    pose: [u32; 7],
}

#[derive(Clone, Copy)]
struct Plate {
    color: Color,
    s: f32,
    kind: PlateKind,
    alpha: f32,
}

impl Plate {
    fn cache_key(&self) -> PlateKey {
        let (tag, index, pose) = match self.kind {
            PlateKind::Card(index, p, active) => (
                u8::from(active),
                index,
                [
                    p.lift.to_bits(),
                    p.border.to_bits(),
                    p.zoom.to_bits(),
                    p.filter.to_bits(),
                    p.slice.to_bits(),
                    p.edge.to_bits(),
                    p.brightness.to_bits(),
                ],
            ),
            PlateKind::Metric => (2, 0, [0; 7]),
            PlateKind::Strip(role) => (3, role as usize, [0; 7]),
            PlateKind::Power { lit } => (4, 0, [lit.to_bits(), 0, 0, 0, 0, 0, 0]),
        };
        PlateKey {
            color: color_key(self.color),
            s: self.s.to_bits(),
            alpha: self.alpha.to_bits(),
            tag,
            index,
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
            let pose = match self.kind {
                PlateKind::Card(_, pose, _) => pose,
                _ => Pose::default(),
            };
            let (line, inset) = self.stroke_metrics(pose);
            let tint = self.color.scale_alpha(alpha);
            let outline = Outline::new(iced::Rectangle::with_size(bounds.size()), inset);
            let path = outline.path();
            match self.kind {
                PlateKind::Card(index, _, _) => {
                    let ink = iced::color!(0x030b17);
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
                        let echo_color = iced::color!(0x45faff).scale_alpha(alpha * pose.border);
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
                PlateKind::Metric => {
                    let shadow = 0.0024 * 1920. * s;
                    frame.with_save(|f| {
                        f.translate(Vector::new(-shadow, shadow));
                        f.fill(&path, iced::color!(0x020914).scale_alpha(alpha));
                    });
                    let base = Color::from_rgba8(0x08, 0x16, 0x23, 245. / 255. * alpha);
                    frame.fill(&path, base);
                    for n in 0..=4 {
                        let y = h * 0.36 + n as f32 * h * 0.1;
                        frame.fill_rectangle(
                            Point::new(44. * s, y),
                            Size::new(w - 88. * s, 1.),
                            tint.scale_alpha(0.16),
                        );
                    }
                    self.draw_rim(frame, bounds.size());
                }
                PlateKind::Strip(_) => {
                    let audio = matches!(self.kind, PlateKind::Strip(StripRole::Volume));
                    let shadow = 0.0022 * 1920. * s;
                    frame.with_save(|f| {
                        f.translate(Vector::new(-shadow, shadow));
                        f.fill(&path, iced::color!(0x020914).scale_alpha(alpha));
                    });
                    let fill = Color::from_rgba8(0x08, 0x16, 0x23, 245. / 255. * alpha);
                    frame.fill(&path, fill);
                    if audio {
                        frame.with_save(|f| {
                            f.translate(Vector::new(-6. * s, 6. * s));
                            f.stroke(
                                &path,
                                canvas::Stroke::default()
                                    .with_color(tint.scale_alpha(0.55))
                                    .with_width(2. * s),
                            );
                        });
                    }
                    frame.stroke(
                        &path,
                        canvas::Stroke::default()
                            .with_color(if audio {
                                tint
                            } else {
                                iced::color!(0x7192ab).scale_alpha(alpha)
                            })
                            .with_width(line),
                    );
                    if matches!(self.kind, PlateKind::Strip(StripRole::Network)) {
                        let (left, _) = outline.sides(inset);
                        let (bottom, _) = outline.sides(h - inset);
                        frame.stroke(
                            &canvas::Path::line(
                                Point::new(left, inset),
                                Point::new(bottom, h - inset),
                            ),
                            canvas::Stroke::default()
                                .with_color(tint)
                                .with_width(4. * s),
                        );
                    }
                    let top = inset;
                    let (tl, tr) = outline.sides(top);
                    let top_line = canvas::Path::line(Point::new(tl, top), Point::new(tr, top));
                    frame.stroke(
                        &top_line,
                        canvas::Stroke::default().with_color(tint).with_width(2.),
                    );
                    self.draw_rim(frame, bounds.size());
                }
                PlateKind::Power { lit } => {
                    let shadow = 0.0022 * 1920. * s;
                    frame.with_save(|f| {
                        f.translate(Vector::new(-shadow, shadow));
                        f.fill(&path, iced::color!(0x020914).scale_alpha(alpha));
                    });
                    let fill = mix(
                        Color::from_rgba8(0x29, 0x19, 0x24, 250. / 255.),
                        iced::color!(0xff887f),
                        lit,
                    )
                    .scale_alpha(alpha);
                    frame.fill(&path, fill);
                    frame.stroke(
                        &path,
                        canvas::Stroke::default()
                            .with_color(iced::color!(0x944b4c).scale_alpha(0.7 * alpha))
                            .with_width(1.),
                    );
                    let top = inset;
                    let (tl, tr) = outline.sides(top);
                    let top_line = canvas::Path::line(Point::new(tl, top), Point::new(tr, top));
                    frame.stroke(
                        &top_line,
                        canvas::Stroke::default()
                            .with_color(iced::color!(0xff887f).scale_alpha(alpha))
                            .with_width(3. * s),
                    );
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
        let line = if matches!(self.kind, PlateKind::Strip(StripRole::Volume)) {
            3. * self.s
        } else {
            2. + 2. * pose.border
        };
        let inset = match self.kind {
            PlateKind::Card(..) => card_inset(self.s),
            PlateKind::Metric | PlateKind::Strip(_) | PlateKind::Power { .. } => {
                (5. * self.s + 1.).ceil()
            }
        } + line * 0.5;
        (line, inset)
    }
    fn draw_rim(&self, frame: &mut canvas::Frame, size: Size) {
        let s = self.s;
        let w = size.width;
        let h = size.height;
        let lean = h * LEAN;
        let (pose, active) = match self.kind {
            PlateKind::Card(_, pose, active) => (pose, active),
            _ => (Pose::default(), false),
        };
        let (line, inset) = self.stroke_metrics(pose);
        let alpha = self.alpha;
        let tint = self.color.scale_alpha(alpha);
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
            frame.fill(&badge, iced::color!(0x45faff).scale_alpha(alpha));
        }
        match self.kind {
            PlateKind::Metric => {
                let border_grad =
                    canvas::gradient::Linear::new(Point::ORIGIN, Point::new(w * 0.65, h * 0.65))
                        .add_stop(0., tint)
                        .add_stop(1., iced::color!(0x425976).scale_alpha(alpha));
                frame.stroke(
                    &path,
                    canvas::Stroke {
                        style: canvas::Style::Gradient(border_grad.into()),
                        width: 2.,
                        ..Default::default()
                    },
                );
            }
            PlateKind::Card(..) => {
                frame.stroke(
                    &path,
                    canvas::Stroke::default().with_color(tint).with_width(line),
                );
            }
            _ => {}
        }
        if pose.slice > 0. && pose.slice < 1. {
            // The 110° diagonal travels from -130% to +130% of the card.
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
        if matches!(
            self.kind,
            PlateKind::Card(..) | PlateKind::Metric | PlateKind::Strip(_) | PlateKind::Power { .. }
        ) {
            let (band_w, band_h, right_pad, band_alpha) = match self.kind {
                PlateKind::Card(..) => (64. * s, 9.6 * s, 20. * s, pose.border),
                _ => ((66. * s).min(w * 0.48), 8. * s, 20. * s, 1.),
            };
            if band_alpha > 0.01 {
                let top_y = inset - line * 0.5 - 2. * s;
                frame.with_save(|f| {
                    f.translate(Vector::new(w - inset - right_pad - band_w, top_y));
                    let skew = band_h * motif::ANGLE_DEGREES.to_radians().tan();
                    if matches!(self.kind, PlateKind::Card(..)) {
                        let ink = iced::color!(0x030b17).scale_alpha(alpha * band_alpha);
                        for (a, b) in motif::BANDS {
                            let x = a * band_w;
                            let end = b * band_w;
                            let shadow = canvas::Path::new(|p| {
                                p.move_to(Point::new(x + 2. * s, 2. * s));
                                p.line_to(Point::new(end + 2. * s, 2. * s));
                                p.line_to(Point::new(end - skew + 2. * s, band_h + 2. * s));
                                p.line_to(Point::new(x - skew + 2. * s, band_h + 2. * s));
                                p.close();
                            });
                            f.fill(&shadow, ink);
                        }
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
                        f.fill(&band, tint.scale_alpha(band_alpha));
                    }
                });
            }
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

struct MetricGraph {
    values: Vec<f32>,
    color: Color,
    s: f32,
    alpha: f32,
}

impl canvas::Program<Message> for MetricGraph {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        if self.alpha <= 0. || self.values.is_empty() || bounds.width <= 1. || bounds.height <= 1. {
            return Vec::new();
        }
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let slots = HISTORY_LEN.max(self.values.len());
        let gap = (3.2 * self.s).max(1.0);
        let skew_max = h * LEAN;
        let usable_w = (w - skew_max).max(1.);
        let bar_w = ((usable_w - gap * (slots.saturating_sub(1)) as f32) / slots as f32).max(1.5);
        let offset_slots = slots.saturating_sub(self.values.len());
        let base_dark = mix(self.color, iced::color!(0x071523), 0.76).scale_alpha(self.alpha);
        let bright = self.color.scale_alpha(self.alpha);
        let cap_h = (2.4 * self.s).max(1.5);

        // Fine 1 px baseline under the histogram, matching sheet.png.
        frame.fill_rectangle(
            Point::new(0., h - 1.),
            Size::new(usable_w, 1.),
            self.color.scale_alpha(0.32 * self.alpha),
        );

        for (i, &raw) in self.values.iter().enumerate() {
            let pct = raw.clamp(0., 100.) / 100.;
            let bar_h = if pct > 0.005 {
                (pct * h).max(cap_h + 1.)
            } else {
                0.
            };
            if bar_h <= 0. {
                continue;
            }
            let slot = offset_slots + i;
            let x_bot = slot as f32 * (bar_w + gap);
            let y_top = h - bar_h;
            let x_top = x_bot + bar_h * LEAN;
            let bar = canvas::Path::new(|p| {
                p.move_to(Point::new(x_top, y_top));
                p.line_to(Point::new(x_top + bar_w, y_top));
                p.line_to(Point::new(x_bot + bar_w, h));
                p.line_to(Point::new(x_bot, h));
                p.close();
            });
            let grad = canvas::gradient::Linear::new(Point::new(0., y_top), Point::new(0., h))
                .add_stop(0., bright)
                .add_stop(1., base_dark);
            frame.fill(&bar, grad);

            let cap_bot = (y_top + cap_h).min(h);
            let cap_dx = (cap_bot - y_top) * LEAN;
            let cap = canvas::Path::new(|p| {
                p.move_to(Point::new(x_top, y_top));
                p.line_to(Point::new(x_top + bar_w, y_top));
                p.line_to(Point::new(x_top - cap_dx + bar_w, cap_bot));
                p.line_to(Point::new(x_top - cap_dx, cap_bot));
                p.close();
            });
            frame.fill(&cap, bright);
        }
        vec![frame.into_geometry()]
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Symbol {
    Cpu,
    Ram,
    Gpu,
    Network,
    Wifi,
    WifiOff,
    Volume,
    VolumeMuted,
    Lock,
    Reboot,
}

fn symbol(kind: Symbol, color: Color, side: f32, gpu_aa: bool) -> View<'static> {
    system_icon_widget(kind, color, 0., side, gpu_aa)
}

fn system_icon_widget(
    kind: Symbol,
    color: Color,
    progress: f32,
    side: f32,
    gpu_aa: bool,
) -> View<'static> {
    if gpu_aa {
        let step = if matches!(kind, Symbol::Reboot | Symbol::Lock) && progress > 0. {
            (progress.clamp(0., 1.) * 60.).round() as u64
        } else {
            0
        };
        let key = 0x5359_5349_0000_0000_u64 | ((kind as u64) << 8) | step;
        let prog = step as f32 / 60.;
        return crate::icon_raster::icon_widget(key, side, color, |pm, px| {
            use tiny_skia::{LineCap, LineJoin, PathBuilder, Transform};
            let mut transform = Transform::from_scale(px / 24., px / 24.);
            if kind == Symbol::Reboot && prog > 0. {
                transform = Transform::from_translate(-12., -12.)
                    .post_rotate(prog * 360.)
                    .post_translate(12., 12.)
                    .post_concat(transform);
            }
            if kind == Symbol::Lock && prog > 0. {
                let lift = if prog < 0.45 {
                    prog / 0.45
                } else {
                    (1. - prog) / 0.55
                };
                transform = Transform::from_translate(0., -1.9 * lift).post_concat(transform);
            }
            let mut pb = PathBuilder::new();
            match kind {
                Symbol::Cpu => {
                    crate::icon_raster::push_rect(&mut pb, 5., 5., 14., 14.);
                    crate::icon_raster::push_rect(&mut pb, 9., 9., 6., 6.);
                    for i in [8., 12., 16.] {
                        crate::icon_raster::push_line(&mut pb, i, 2., i, 5.);
                        crate::icon_raster::push_line(&mut pb, i, 19., i, 22.);
                        crate::icon_raster::push_line(&mut pb, 2., i, 5., i);
                        crate::icon_raster::push_line(&mut pb, 19., i, 22., i);
                    }
                }
                Symbol::Ram => {
                    crate::icon_raster::push_rect(&mut pb, 2., 6., 20., 10.);
                    for i in [5., 9., 13., 17.] {
                        crate::icon_raster::push_line(&mut pb, i, 9., i, 13.);
                        crate::icon_raster::push_line(&mut pb, i, 16., i, 19.);
                    }
                }
                Symbol::Gpu => {
                    crate::icon_raster::push_rect(&mut pb, 3., 5., 19., 13.);
                    pb.push_circle(10., 11.5, 4.);
                    crate::icon_raster::push_line(&mut pb, 16., 10., 20., 10.);
                    crate::icon_raster::push_line(&mut pb, 16., 13., 20., 13.);
                    crate::icon_raster::push_line(&mut pb, 1., 2., 3., 5.);
                    crate::icon_raster::push_line(&mut pb, 6., 20., 15., 20.);
                }
                Symbol::Network => {
                    crate::icon_raster::push_polygon(
                        &mut pb,
                        &[
                            (2., 4.),
                            (22., 4.),
                            (22., 16.),
                            (18., 16.),
                            (18., 20.),
                            (6., 20.),
                            (6., 16.),
                            (2., 16.),
                        ],
                    );
                    for i in [6., 10., 14., 18.] {
                        crate::icon_raster::push_line(&mut pb, i, 7., i, 11.);
                    }
                }
                Symbol::Wifi => {
                    pb.push_circle(12., 19.5, 1.0);
                    for radius in [5., 9.5, 14.] {
                        crate::icon_raster::push_arc(&mut pb, 12., 19.5, radius, -2.356, -0.785);
                    }
                }
                Symbol::WifiOff => {
                    pb.push_circle(12., 19.5, 1.0);
                    for radius in [5., 9.5] {
                        crate::icon_raster::push_arc(&mut pb, 12., 19.5, radius, -2.356, -0.785);
                    }
                    crate::icon_raster::push_line(&mut pb, 3., 3., 21., 21.);
                }
                Symbol::Volume => {
                    crate::icon_raster::push_polygon(
                        &mut pb,
                        &[
                            (2., 9.),
                            (6., 9.),
                            (11., 5.),
                            (11., 19.),
                            (6., 15.),
                            (2., 15.),
                        ],
                    );
                    for radius in [6., 10.] {
                        crate::icon_raster::push_arc(&mut pb, 11., 12., radius, -0.644, 0.644);
                    }
                }
                Symbol::VolumeMuted => {
                    crate::icon_raster::push_polygon(
                        &mut pb,
                        &[
                            (2., 9.),
                            (6., 9.),
                            (11., 5.),
                            (11., 19.),
                            (6., 15.),
                            (2., 15.),
                        ],
                    );
                    crate::icon_raster::push_line(&mut pb, 16., 9., 22., 15.);
                    crate::icon_raster::push_line(&mut pb, 22., 9., 16., 15.);
                }
                Symbol::Lock => {
                    crate::icon_raster::push_rect(&mut pb, 4., 11., 16., 10.);
                    crate::icon_raster::push_line(&mut pb, 7., 11., 7., 7.);
                    crate::icon_raster::push_arc(
                        &mut pb,
                        12.,
                        7.,
                        5.,
                        std::f32::consts::PI,
                        std::f32::consts::TAU,
                    );
                    crate::icon_raster::push_line(&mut pb, 17., 7., 17., 11.);
                }
                Symbol::Reboot => {
                    crate::icon_raster::push_arc(&mut pb, 12., 12., 8., -1.2, 4.2);
                    crate::icon_raster::push_line(&mut pb, 15., 3., 16.5, 7.5);
                    crate::icon_raster::push_line(&mut pb, 16.5, 7.5, 11.5, 7.8);
                }
            }
            if let Some(path) = pb.finish() {
                crate::icon_raster::stroke_path(
                    pm,
                    &path,
                    2.0,
                    LineCap::Round,
                    LineJoin::Round,
                    transform,
                );
            }
        });
    }
    Canvas::new(SystemIcon(kind, color, progress))
        .width(side)
        .height(side)
        .into()
}

fn power_icon_widget(color: Color, side: f32, gpu_aa: bool) -> View<'static> {
    if gpu_aa {
        let key = 0x504F_5752_0000_0001_u64;
        return crate::icon_raster::icon_widget(key, side, color, |pm, px| {
            use tiny_skia::{LineCap, LineJoin, PathBuilder, Transform};
            let mut pb = PathBuilder::new();
            crate::icon_raster::push_arc(&mut pb, px * 0.5, px * 0.56, px * 0.39, -0.88, 4.02);
            crate::icon_raster::push_line(&mut pb, px * 0.5, 0., px * 0.5, px * 0.52);
            if let Some(path) = pb.finish() {
                crate::icon_raster::stroke_path(
                    pm,
                    &path,
                    px * 0.08,
                    LineCap::Butt,
                    LineJoin::Miter,
                    Transform::identity(),
                );
            }
        });
    }
    Canvas::new(PowerIcon(color))
        .width(side)
        .height(side)
        .into()
}

fn transport_glyph_widget(
    action: Transport,
    playing: bool,
    color: Color,
    side: f32,
) -> View<'static> {
    let variant: u64 = match (action, playing) {
        (Transport::Previous, _) => 1,
        (Transport::Next, _) => 2,
        (Transport::Toggle, true) => 3,
        (Transport::Toggle, false) => 4,
        (Transport::Seek(_), _) => 0,
    };
    let key = 0x5452_4E53_0000_0000_u64 | variant;
    crate::icon_raster::icon_widget(key, side, color, |pm, px| {
        use tiny_skia::{PathBuilder, Transform};
        let mut pb = PathBuilder::new();
        match action {
            Transport::Previous => {
                crate::icon_raster::push_polygon(
                    &mut pb,
                    &[(3., 5.), (7., 5.), (7., 27.), (3., 27.)],
                );
                crate::icon_raster::push_polygon(&mut pb, &[(18., 5.), (18., 27.), (7., 16.)]);
                crate::icon_raster::push_polygon(&mut pb, &[(30., 5.), (30., 27.), (19., 16.)]);
            }
            Transport::Next => {
                crate::icon_raster::push_polygon(
                    &mut pb,
                    &[(25., 5.), (29., 5.), (29., 27.), (25., 27.)],
                );
                crate::icon_raster::push_polygon(&mut pb, &[(2., 5.), (2., 27.), (13., 16.)]);
                crate::icon_raster::push_polygon(&mut pb, &[(14., 5.), (14., 27.), (25., 16.)]);
            }
            Transport::Toggle if playing => {
                for x in [6., 19.] {
                    crate::icon_raster::push_polygon(
                        &mut pb,
                        &[(x, 4.), (x + 8., 4.), (x + 6., 28.), (x - 2., 28.)],
                    );
                }
            }
            Transport::Toggle => {
                crate::icon_raster::push_polygon(&mut pb, &[(6., 3.), (29., 16.), (6., 29.)]);
            }
            Transport::Seek(_) => {}
        }
        if let Some(path) = pb.finish() {
            crate::icon_raster::fill_path(pm, &path, Transform::from_scale(px / 32., px / 32.));
        }
    })
}

struct SystemIcon(Symbol, Color, f32);
impl canvas::Program<Message> for SystemIcon {
    type State = CachedCanvas<(Symbol, [u32; 4], u32)>;
    fn draw(
        &self,
        cache: &CachedCanvas<(Symbol, [u32; 4], u32)>,
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let geom = cache.draw(
            (self.0, color_key(self.1), self.2.to_bits()),
            renderer,
            bounds.size(),
            |frame| {
                frame.scale(bounds.width / 24.);
                if self.0 == Symbol::Reboot {
                    frame.translate(Vector::new(12., 12.));
                    frame.rotate(iced::Radians(self.2 * std::f32::consts::TAU));
                    frame.translate(Vector::new(-12., -12.));
                }
                if self.0 == Symbol::Lock {
                    let lift = if self.2 < 0.45 {
                        self.2 / 0.45
                    } else {
                        (1. - self.2) / 0.55
                    };
                    frame.translate(Vector::new(0., -1.9 * lift));
                }
                let path = canvas::Path::new(|p| {
                    let line = |p: &mut canvas::path::Builder, x, y, u, v| {
                        p.move_to(Point::new(x, y));
                        p.line_to(Point::new(u, v));
                    };
                    match self.0 {
                        Symbol::Cpu => {
                            p.rectangle(Point::new(5., 5.), Size::new(14., 14.));
                            p.rectangle(Point::new(9., 9.), Size::new(6., 6.));
                            for i in [8., 12., 16.] {
                                line(p, i, 2., i, 5.);
                                line(p, i, 19., i, 22.);
                                line(p, 2., i, 5., i);
                                line(p, 19., i, 22., i);
                            }
                        }
                        Symbol::Ram => {
                            p.rectangle(Point::new(2., 6.), Size::new(20., 10.));
                            for i in [5., 9., 13., 17.] {
                                line(p, i, 9., i, 13.);
                                line(p, i, 16., i, 19.);
                            }
                        }
                        Symbol::Gpu => {
                            p.rectangle(Point::new(3., 5.), Size::new(19., 13.));
                            p.circle(Point::new(10., 11.5), 4.);
                            line(p, 16., 10., 20., 10.);
                            line(p, 16., 13., 20., 13.);
                            line(p, 1., 2., 3., 5.);
                            line(p, 6., 20., 15., 20.);
                        }
                        Symbol::Network => {
                            p.move_to(Point::new(2., 4.));
                            for (x, y) in [
                                (22., 4.),
                                (22., 16.),
                                (18., 16.),
                                (18., 20.),
                                (6., 20.),
                                (6., 16.),
                                (2., 16.),
                            ] {
                                p.line_to(Point::new(x, y));
                            }
                            p.close();
                            for i in [6., 10., 14., 18.] {
                                line(p, i, 7., i, 11.);
                            }
                        }
                        Symbol::Wifi => {
                            p.circle(Point::new(12., 19.5), 1.0);
                            for radius in [5., 9.5, 14.] {
                                let start = -2.356_f32;
                                let end = -0.785_f32;
                                p.move_to(Point::new(
                                    12. + radius * start.cos(),
                                    19.5 + radius * start.sin(),
                                ));
                                p.arc(canvas::path::Arc {
                                    center: Point::new(12., 19.5),
                                    radius,
                                    start_angle: iced::Radians(start),
                                    end_angle: iced::Radians(end),
                                });
                            }
                        }
                        Symbol::WifiOff => {
                            p.circle(Point::new(12., 19.5), 1.0);
                            for radius in [5., 9.5] {
                                let start = -2.356_f32;
                                let end = -0.785_f32;
                                p.move_to(Point::new(
                                    12. + radius * start.cos(),
                                    19.5 + radius * start.sin(),
                                ));
                                p.arc(canvas::path::Arc {
                                    center: Point::new(12., 19.5),
                                    radius,
                                    start_angle: iced::Radians(start),
                                    end_angle: iced::Radians(end),
                                });
                            }
                            line(p, 3., 3., 21., 21.);
                        }
                        Symbol::Volume => {
                            p.move_to(Point::new(2., 9.));
                            for (x, y) in [(6., 9.), (11., 5.), (11., 19.), (6., 15.), (2., 15.)] {
                                p.line_to(Point::new(x, y));
                            }
                            p.close();
                            for radius in [6., 10.] {
                                p.move_to(Point::new(11. + radius * 0.8, 12. - radius * 0.6));
                                p.arc(canvas::path::Arc {
                                    center: Point::new(11., 12.),
                                    radius,
                                    start_angle: iced::Radians(-0.644),
                                    end_angle: iced::Radians(0.644),
                                });
                            }
                        }
                        Symbol::VolumeMuted => {
                            p.move_to(Point::new(2., 9.));
                            for (x, y) in [(6., 9.), (11., 5.), (11., 19.), (6., 15.), (2., 15.)] {
                                p.line_to(Point::new(x, y));
                            }
                            p.close();
                            line(p, 16., 9., 22., 15.);
                            line(p, 22., 9., 16., 15.);
                        }
                        Symbol::Lock => {
                            p.rectangle(Point::new(4., 11.), Size::new(16., 10.));
                            p.move_to(Point::new(7., 11.));
                            p.line_to(Point::new(7., 7.));
                            p.arc(canvas::path::Arc {
                                center: Point::new(12., 7.),
                                radius: 5.,
                                start_angle: iced::Radians(std::f32::consts::PI),
                                end_angle: iced::Radians(std::f32::consts::TAU),
                            });
                            p.line_to(Point::new(17., 11.));
                        }
                        Symbol::Reboot => {
                            let start = -1.2_f32;
                            let end = 4.2_f32;
                            p.move_to(Point::new(12. + 8. * start.cos(), 12. + 8. * start.sin()));
                            p.arc(canvas::path::Arc {
                                center: Point::new(12., 12.),
                                radius: 8.,
                                start_angle: iced::Radians(start),
                                end_angle: iced::Radians(end),
                            });
                            line(p, 15., 3., 16.5, 7.5);
                            line(p, 16.5, 7.5, 11.5, 7.8);
                        }
                    }
                });
                frame.stroke(
                    &path,
                    canvas::Stroke::default()
                        .with_width(2.)
                        .with_color(self.1)
                        .with_line_cap(canvas::LineCap::Round)
                        .with_line_join(canvas::LineJoin::Round),
                );
            },
        );
        vec![geom]
    }
}
struct PowerIcon(Color);
impl canvas::Program<Message> for PowerIcon {
    type State = CachedCanvas<[u32; 4]>;
    fn draw(
        &self,
        cache: &CachedCanvas<[u32; 4]>,
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let geom = cache.draw(color_key(self.0), renderer, bounds.size(), |frame| {
            let side = bounds.width;
            let path = canvas::Path::new(|p| {
                p.arc(canvas::path::Arc {
                    center: Point::new(side * 0.5, side * 0.56),
                    radius: side * 0.39,
                    start_angle: iced::Radians(-0.88),
                    end_angle: iced::Radians(4.02),
                });
                p.move_to(Point::new(side * 0.5, 0.));
                p.line_to(Point::new(side * 0.5, side * 0.52));
            });
            frame.stroke(
                &path,
                canvas::Stroke::default()
                    .with_color(self.0)
                    .with_width(side * 0.08),
            );
        });
        vec![geom]
    }
}

fn boxed_icon(body: impl Into<View<'static>>, color: Color, s: f32) -> View<'static> {
    container(body)
        .center(50. * s)
        .style(move |_| container::Style {
            border: iced::Border::default().color(color).width(2. * s),
            background: Some(color.scale_alpha(0.08).into()),
            ..Default::default()
        })
        .into()
}

fn pulse_scale(t: f32) -> f32 {
    if t >= 1. {
        1.
    } else if t < 0.65 {
        0.65 + 0.49 * cubic(CURVE, t / 0.65)
    } else {
        1.14 - 0.14 * cubic(CURVE, (t - 0.65) / 0.35)
    }
}

struct TransportIcon {
    action: Transport,
    playing: bool,
    tick: f32,
    lit: f32,
    ink: Color,
    base: Color,
    edge: Color,
    tone: Color,
}

impl canvas::Program<Message> for TransportIcon {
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
        let direction = match self.action {
            Transport::Previous => -1.,
            Transport::Next => 1.,
            Transport::Toggle | Transport::Seek(_) => 0.,
        };
        if self.lit > 0. {
            let start = if direction < 0. {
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
        frame.translate(Vector::new(
            bounds.width / 2. + direction * 5. * s * self.lit,
            bounds.height / 2.,
        ));
        frame.scale(pulse_scale(self.tick) * s * if direction == 0. { 1.02 } else { 0.93 });
        frame.translate(Vector::new(-16., -16.));
        let path = canvas::Path::new(|b| {
            let mut polygon = |points: &[(f32, f32)]| {
                b.move_to(Point::new(points[0].0, points[0].1));
                for &(x, y) in &points[1..] {
                    b.line_to(Point::new(x, y));
                }
                b.close();
            };
            match self.action {
                Transport::Previous => {
                    polygon(&[(3., 5.), (7., 5.), (7., 27.), (3., 27.)]);
                    polygon(&[(18., 5.), (18., 27.), (7., 16.)]);
                    polygon(&[(30., 5.), (30., 27.), (19., 16.)]);
                }
                Transport::Next => {
                    polygon(&[(25., 5.), (29., 5.), (29., 27.), (25., 27.)]);
                    polygon(&[(2., 5.), (2., 27.), (13., 16.)]);
                    polygon(&[(14., 5.), (14., 27.), (25., 16.)]);
                }
                Transport::Toggle if self.playing => {
                    for x in [6., 19.] {
                        polygon(&[(x, 4.), (x + 8., 4.), (x + 6., 28.), (x - 2., 28.)]);
                    }
                }
                Transport::Toggle => polygon(&[(6., 3.), (29., 16.), (6., 29.)]),
                Transport::Seek(_) => {}
            }
        });
        frame.fill(
            &path,
            self.ink.scale_alpha(0.5 + 0.5 * cubic(CURVE, self.tick)),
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

struct ActionFill {
    color: Color,
    level: f32,
    s: f32,
}

impl canvas::Program<Message> for ActionFill {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        if self.level <= 0. {
            return vec![];
        }
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let inset = (5. * self.s + 1.).ceil() + 1.;
        let outline = Outline::new(iced::Rectangle::with_size(bounds.size()), inset);
        let bottom = bounds.height - inset;
        let top = bottom - (bottom - inset) * self.level;
        let (tl, tr) = outline.sides(top);
        let (bl, br) = outline.sides(bottom);
        let fill = canvas::Path::new(|p| {
            p.move_to(Point::new(tl, top));
            p.line_to(Point::new(tr, top));
            p.line_to(Point::new(br, bottom));
            p.line_to(Point::new(bl, bottom));
            p.close();
        });
        frame.fill(&fill, self.color);
        vec![frame.into_geometry()]
    }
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
) -> View<'static> {
    let fallback = Player {
        title: "Aucun lecteur".into(),
        ..Player::default()
    };
    let p = player.unwrap_or(&fallback);
    let ink = d.canvas;
    let accent = d.accent.scale_alpha(alpha);
    let steel = iced::color!(0x7192ab).scale_alpha(alpha);
    let fg = d.text.scale_alpha(alpha);
    let mut controls = row![].align_y(Center).spacing(10. * s).width(Fill);
    for (action, id, name, highlight) in [
        (
            Transport::Previous,
            "media-prev",
            "Précédent",
            Action::MediaPrevious,
        ),
        (
            Transport::Toggle,
            "media-toggle",
            if p.playing { "Pause" } else { "Lecture" },
            Action::MediaToggle,
        ),
        (Transport::Next, "media-next", "Suivant", Action::MediaNext),
    ] {
        let enabled = p.enabled(action);
        let main = action == Transport::Toggle && enabled;
        let color = if main {
            accent
        } else if enabled {
            fg
        } else {
            steel
        };
        let lit = if enabled {
            motion.highlight(highlight)
        } else {
            0.
        };
        let tone = if main { fg } else { accent };
        let zoom = if main { 1. + 0.08 * lit } else { 1. };
        let face_w = if main { 80. * s } else { 63. * s };
        let face_h = 49. * s;
        let tick = if main {
            motion.tick_progress(Action::MediaToggle)
        } else {
            1.
        };
        let glyph_ink = if main {
            ink.scale_alpha(alpha)
        } else {
            mix(color, ink.scale_alpha(alpha), lit)
        };
        let base_col = if main {
            accent
        } else {
            iced::color!(0x10273a).scale_alpha(alpha)
        };
        let edge_col = if main { accent } else { steel };
        let face: View<'static> = if d.gpu_aa {
            let direction = match action {
                Transport::Previous => -1.,
                Transport::Next => 1.,
                Transport::Toggle | Transport::Seek(_) => 0.,
            };
            let glyph_side =
                32. * pulse_scale(tick) * s * if direction == 0. { 1.02 } else { 0.93 };
            let glyph_color = glyph_ink.scale_alpha(0.5 + 0.5 * cubic(CURVE, tick));
            let plate_bg = iced::widget::shader(crate::plate_shader::PlateProgram {
                color: tone,
                s,
                inset: 1.5 * s,
                line: 3. * s,
                alpha: tone.a,
                border: 0.,
                slice: 0.,
                edge: 0.,
                brightness: 0.,
                active: false,
                mode: crate::plate_shader::Mode::TransportPlate {
                    direction,
                    lit,
                    base: base_col,
                    edge: edge_col,
                },
            })
            .width(Fill)
            .height(Fill);
            let glyph = container(shifted(
                transport_glyph_widget(action, p.playing, glyph_color, glyph_side),
                direction * 5. * s * lit,
                0.,
            ))
            .center(Fill);
            stack![plate_bg, glyph].width(face_w).height(face_h).into()
        } else {
            Canvas::new(TransportIcon {
                action,
                playing: p.playing,
                tick,
                lit,
                ink: glyph_ink,
                base: base_col,
                edge: edge_col,
                tone,
            })
            .width(face_w)
            .height(face_h)
            .into()
        };
        let face = iced::widget::float(face).scale(zoom);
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
    let stamp = |us: i64| format!("{}:{:02}", us / 60_000_000, us / 1_000_000 % 60);
    controls = controls.push(Space::new().width(Fill));
    if let Some(position) = p.position {
        controls = controls.push(label(stamp(position), d.mono_font, 18. * s, accent));
    }
    if let Some(duration) = p.duration {
        if p.position.is_some() {
            controls = controls.push(label("/", d.mono_font, 18. * s, steel));
        }
        controls = controls.push(label(stamp(duration), d.mono_font, 18. * s, fg));
    }
    let elapsed = p.progress().unwrap_or_default();
    let bars: View<'static> = if d.gpu_aa {
        iced::widget::shader(crate::plate_shader::PlateProgram {
            color: accent,
            s,
            inset: 0.,
            line: 0.,
            alpha: accent.a,
            border: 0.,
            slice: 0.,
            edge: 0.,
            brightness: 0.,
            active: false,
            mode: crate::plate_shader::Mode::Playhead { elapsed, steel },
        })
        .height(22. * s)
        .width(Fill)
        .into()
    } else {
        Canvas::new(Playhead {
            elapsed,
            accent,
            steel,
            s,
        })
        .height(22. * s)
        .width(Fill)
        .into()
    };
    let mut progress = stack![bars].width(Fill).height(22. * s);
    if let Some(percent) = p.progress() {
        let seek = slider(0..=100, percent, |n| Message::Transport(Transport::Seek(n)))
            .height(22. * s)
            .style(move |_, _| slider::Style {
                rail: slider::Rail {
                    backgrounds: (Color::TRANSPARENT.into(), Color::TRANSPARENT.into()),
                    width: 1.,
                    border: Default::default(),
                },
                handle: slider::Handle {
                    shape: slider::HandleShape::Rectangle {
                        width: (5. * s).round().max(1.) as u16,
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
    let status = if player.is_none() {
        "LECTURE"
    } else if p.playing {
        "EN LECTURE"
    } else {
        "EN PAUSE"
    };
    let offset = if d.reduced { 0. } else { motion.track_offset() };
    let dx = 18. * s * offset * if motion.previous_track { -1. } else { 1. };
    let track_alpha = alpha * (1. - offset);
    let details = column![
        label(status, d.control_font, 20. * s, accent),
        container(shifted(
            label(
                truncate_title(&p.title),
                d.display_font,
                58. * s,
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
                d.mono_font,
                20. * s,
                d.text.scale_alpha(track_alpha)
            )
            .wrapping(text::Wrapping::None),
            dx,
            0.
        ))
        .width(Fill)
        .clip(true),
        progress,
        controls
    ]
    .spacing(6. * s)
    .width(Fill);
    let cover: View = if let Some(handle) = p.art.clone() {
        container(
            iced::widget::image(handle)
                .width(210. * (1. + LEAN) * s)
                .height(210. * s)
                .content_fit(iced::ContentFit::Fill)
                .opacity(track_alpha),
        )
        .clip(true)
        .width(210. * (1. + LEAN) * s)
        .height(210. * s)
        .into()
    } else {
        container(label("♫", iced::Font::DEFAULT, 76. * s, steel))
            .center_x(210. * (1. + LEAN) * s)
            .center_y(210. * s)
            .into()
    };
    tile_padded(
        row![
            iced::widget::float(cover).translate(move |_, _| iced::Vector::new(dx, 0.)),
            details
        ]
        .align_y(Center)
        .spacing(18. * s)
        .width(Fill)
        .into(),
        d.accent,
        s,
        888. * s,
        272. * s,
        alpha,
        size,
        PlateKind::Strip(StripRole::Standard),
        d.gpu_aa,
        motion.entrance(0),
        [30. * s, 45. * s],
    )
}

// Use the same grapheme boundaries as the native editor for insertion,
// composition commits and paste. The unchanged suffix never animates.
fn inserted_graphemes(before: &str, after: &str) -> std::ops::Range<usize> {
    use iced::widget::text_input::Value;
    if after.is_empty() || after.len() > 2048 || before.len() > 2048 {
        return 0..0;
    }
    let old = Value::new(before);
    let new = Value::new(after);
    let len = old.len().min(new.len());
    let prefix = (0..len)
        .take_while(|i| old.select(*i, *i + 1).to_string() == new.select(*i, *i + 1).to_string())
        .count();
    let suffix = (1..=len - prefix)
        .take_while(|i| {
            let a = old.len() - i;
            let b = new.len() - i;
            old.select(a, a + 1).to_string() == new.select(b, b + 1).to_string()
        })
        .count();
    prefix..new.len() - suffix
}

struct TypedLetters {
    text: String,
    range: std::ops::Range<usize>,
    t: f32,
    design: Design,
    s: f32,
}
impl canvas::Program<Message> for TypedLetters {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        use iced::advanced::text::{self as layout_text, Paragraph, Renderer as TextRenderer};
        let size = iced::Pixels(34. * self.s);
        let font = self.design.display_font;
        let line_height = text::LineHeight::default();
        let paragraph = <iced::Renderer as TextRenderer>::Paragraph::with_text(layout_text::Text {
            content: self.text.as_str(),
            size,
            font,
            line_height,
            bounds: Size::new(f32::INFINITY, line_height.to_absolute(size).0),
            align_x: layout_text::Alignment::Default,
            align_y: iced::alignment::Vertical::Center,
            shaping: layout_text::Shaping::Advanced,
            wrapping: Default::default(),
        });
        // On a horizontally scrolled field, the native editor knows the
        // scroll offset and caret. Leave those pixels entirely to it.
        if paragraph.min_width() + 5. >= bounds.width {
            return vec![];
        }
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let t = self.t;
        let k = 1. - cubic(CURVE, t);
        let color = if t < 0.45 {
            mix(Color::WHITE, self.design.accent, cubic(CURVE, t / 0.45))
        } else {
            mix(
                self.design.accent,
                iced::color!(0xeefaff),
                cubic(CURVE, (t - 0.45) / 0.55),
            )
        };
        let value = iced::widget::text_input::Value::new(&self.text);
        for i in self.range.clone() {
            let (Some(left), Some(right)) = (
                paragraph.grapheme_position(0, i),
                paragraph.grapheme_position(0, i + 1),
            ) else {
                continue;
            };
            if right.x <= left.x {
                continue;
            }
            frame.fill_rectangle(
                Point::new(left.x, 0.),
                Size::new(right.x - left.x, bounds.height),
                iced::color!(0x081623),
            );
            frame.fill_text(canvas::Text {
                content: value.select(i, i + 1).to_string(),
                position: Point::new(
                    left.x + k * 8. * self.s,
                    bounds.height * 0.5 - k * 7. * self.s,
                ),
                font,
                size: iced::Pixels(size.0 * (1. + 0.22 * k)),
                align_y: iced::alignment::Vertical::Center,
                shaping: layout_text::Shaping::Advanced,
                line_height,
                color: color.scale_alpha(cubic(CURVE, (t / 0.45).min(1.))),
                ..Default::default()
            });
        }
        vec![frame.into_geometry()]
    }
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
        if let Some(t) = typing
            && t < 0.18 / 0.22
            && !motion.typed.is_empty()
        {
            layers = layers.push(
                Canvas::new(TypedLetters {
                    text: value.clone(),
                    range: motion.typed.clone(),
                    t: t * 0.22 / 0.18,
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
        let background = iced::widget::image(ligne::city())
            .content_fit(iced::ContentFit::Cover)
            .width(Fill)
            .height(Fill)
            .opacity(alpha);
        let shade = container(Space::new())
            .width(Fill)
            .height(Fill)
            .style(move |_| {
                container::background(iced::color!(0x030b17).scale_alpha(0.74 * alpha))
            });
        if field_alpha <= 0.02 {
            return stack![background, shade].into();
        }
        let offset = if d.reduced {
            0.
        } else {
            1. - motion.entrance(0)
        };
        stack![
            background,
            shade,
            container(body)
                .padding(
                    iced::Padding::default()
                        .left(size.width * 0.04 * offset)
                        .bottom(
                            size.height * (if title.is_empty() { 0. } else { 0.1 } + 0.10 * offset)
                        )
                )
                .center(Fill)
        ]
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
        for ms in [0, 35, 36, 100, 245, 280, 360, 639, 640, 641] {
            motion.sync(&state, false, start + Duration::from_millis(ms));
            for i in 0..=SYSTEM_LAST {
                let alpha = motion.entrance(i);
                assert_eq!(motion.panel_fade() == 1., ms >= 245);
                assert_eq!(alpha == 0., ms <= 36 * i as u64);
                assert_eq!(alpha == 1., ms >= 280 + 36 * i as u64);
            }
        }
        state.panel = None;
        motion.sync(&state, false, start + Duration::from_millis(641));
        assert_eq!(motion.visible(), Some((1, Edge::Top)));
        assert!(motion.is_closing());
        assert!(motion.needs_frames(false));
        motion.sync(&state, false, start + Duration::from_millis(701));
        assert!((0.01..0.99).contains(&motion.close_visibility()));
        motion.sync(&state, false, start + Duration::from_millis(761));
        assert_eq!(motion.visible(), None);
        assert!(!motion.is_closing());
        assert!(!motion.needs_frames(false));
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
        motion.sync(&state, false, at(641));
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
}
