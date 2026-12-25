//! System panel and workspace selector. No live thumbnails.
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
    Back,
    Session(SessionAction),
    SessionCancel,
    SessionConfirm,
    SetVolume(u8),
    ToggleMute,
    Hover { action: Action, over: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    Back,
    Lock,
    Reboot,
    PowerOff,
    Confirm,
    Mute,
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
                Edge::Top => BACKDROP_LEAD + TILE_ENTER + 6. * TILE_DELAY,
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
        let t = self
            .buttons
            .entry(action)
            .or_insert_with(|| Transition::new(0.));
        t.retarget(f32::from(over), self.elapsed, 0.130, EASE, reduced);
    }

    fn highlight(&self, action: Action) -> f32 {
        self.buttons
            .get(&action)
            .map_or(0., |t| t.value(self.elapsed))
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

    fn entrance(&self, index: usize) -> f32 {
        if self.entering_until == 0. {
            return 1.;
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
    let backdrop_vis = motion.backdrop_close_visibility();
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
    let veil = mouse_area(
        Canvas::new(Veil(edge, backdrop_vis))
            .width(Fill)
            .height(Fill),
    )
    .interaction(iced::mouse::Interaction::None);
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
        let vis = motion.content_close_visibility();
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
        let side_pad = size.width * 0.05;
        let h = (size.height * 0.50).min(size.width * 0.30);
        let lean = h * LEAN;
        let gap = size.width * 0.0068;
        let pad = card_inset(s);
        // Fixed portrait-matched card width so 1..N workspaces never stretch the artwork.
        let step = (h * 0.58).max(270. * s);
        let card_w = step - gap + lean + 2. * pad;
        let card_h = h + 2. * pad;
        let total_w = if items.is_empty() {
            width
        } else {
            side_pad * 2. + step * items.len() as f32 + lean - gap + 2. * pad
        };
        let scroll_x = motion
            .spaces_scroll_value(d.reduced)
            .clamp(0.0, (total_w - width).max(0.0));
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
                65. * s,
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
            let mut windows = column![].spacing(8. * s);
            if titles.peek().is_none() {
                windows = windows.push(label(
                    "Aucune fenêtre",
                    d.control_font,
                    18. * s,
                    mix(d.muted, iced::color!(0x45faff), pose.border).scale_alpha(alpha),
                ));
            }
            for title in titles {
                windows = windows.push(
                    container(
                        label(
                            title,
                            d.control_font,
                            19. * s,
                            mix(d.muted, iced::color!(0x45faff), pose.border).scale_alpha(alpha),
                        )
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
                        50. * s,
                        Color::BLACK.scale_alpha(0.85 * alpha),
                    )
                    .wrapping(text::Wrapping::None),
                    0.,
                    3. * s,
                ),
                label(&upper_name, d.display_font, 50. * s, color).wrapping(text::Wrapping::None)
            ];
            let info_color = mix(d.muted, iced::color!(0x45faff), pose.border).scale_alpha(alpha);
            let info_row = row![
                Canvas::new(Mark {
                    icon: motif::icon_for(index),
                    color: info_color
                })
                .width(22. * s)
                .height(22. * s),
                scrollable(windows).height(Fill).width(Fill)
            ]
            .spacing(10. * s);
            let contents = column![
                container(top).padding(
                    iced::Padding::new(pad + 14. * s)
                        .left(pad + lean + 14. * s)
                        .right(pad + 16. * s)
                ),
                Space::new().height(Fill),
                container(caption).clip(true).width(Fill).padding(
                    iced::Padding::default()
                        .left(pad + lean * 0.4 + 18. * s)
                        .bottom(14. * s)
                        .right(pad + 12. * s)
                ),
                container(info_row).height(h * 0.31).padding(
                    iced::Padding::new(18. * s)
                        .left(pad + lean * 0.31 + 16. * s)
                        .right(pad + lean + 12. * s)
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
                let badge_w = 82. * s;
                let badge_h = 30. * s;
                let badge_y = inset + 24. * s;
                let right_mid = card_w - inset - (24. * s + badge_h * 0.5) * LEAN;
                let badge_label = container(label(
                    "ACTIF",
                    d.control_font,
                    16. * s,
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
            label("ESPACES ", d.display_font, 96. * s, d.text.scale_alpha(vis)),
            label(
                "DE TRAVAIL",
                d.display_font,
                96. * s,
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
                .spacing(22. * s)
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
        label(value, d.display_font, 278. * s, color).line_height(text::LineHeight::Relative(0.94))
    };
    if let Some((hours, _)) = time.split_once(':') {
        // Keep the full clock label available to text operations.
        stack![
            digit(time, d.text.scale_alpha(vis)),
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
        let vis = motion.content_close_visibility();
        let s = (size.width / 1920.).min(size.height / 1080.).max(0.36);
        let gap = size.width * 0.0085;
        let sys_pad = (5. * s + 1.).ceil();
        let m_h = 216. * s;
        let m_lean = m_h * LEAN;
        let m_total = size.width * 0.67;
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
            let alpha = motion.entrance(1 + i) * vis;
            let readout: View = match percent {
                Some(pct) => row![
                    label(
                        format!("{}", pct.round().clamp(0., 100.) as u8),
                        d.display_font,
                        68. * s,
                        d.text.scale_alpha(alpha),
                    )
                    .line_height(text::LineHeight::Relative(0.92)),
                    label("%", d.display_font, 46. * s, color.scale_alpha(alpha))
                        .line_height(text::LineHeight::Relative(0.92)),
                ]
                .spacing(6. * s)
                .align_y(iced::Alignment::End)
                .into(),
                None => label("—", d.display_font, 54. * s, d.text.scale_alpha(alpha)).into(),
            };
            let graph = Canvas::new(MetricGraph {
                values: history,
                color,
                s,
                alpha,
            })
            .width(Fill)
            .height(96. * s);
            let info = column![
                row![
                    symbol(kind, color.scale_alpha(alpha), 34. * s),
                    label(name, d.display_font, 44. * s, color.scale_alpha(alpha)),
                    Space::new().width(Fill),
                    readout,
                ]
                .spacing(12. * s)
                .align_y(Center),
                graph,
                label(
                    subtitle,
                    d.mono_font,
                    18. * s,
                    iced::color!(0xc3d6e8).scale_alpha(alpha)
                )
                .wrapping(text::Wrapping::None)
            ]
            .spacing(6. * s);
            let block = tile_padded(
                info.into(),
                color,
                s,
                m_w,
                m_h + 2. * sys_pad,
                alpha,
                size,
                PlateKind::Metric,
                d.gpu_aa,
                [16. * s, 34. * s],
            );
            metric_cards = metric_cards.push(pin(block).x(i as f32 * m_step).y(0.));
        }

        let s_h = 114. * s;
        let s_lean = s_h * LEAN;
        let s_total = size.width * 0.88;
        let avail = s_total - 4. * gap - s_lean;
        let net_w = avail * 0.34;
        let vol_w = avail * 0.25;
        let lock_w = avail * 0.13;
        let reboot_w = avail * 0.145;
        let power_w = avail * 0.135;

        let net_x = 0.;
        let vol_x = net_w + gap;
        let lock_x = vol_x + vol_w + gap;
        let reboot_x = lock_x + lock_w + gap;
        let power_x = reboot_x + reboot_w + gap;

        let mut strip = stack![
            Space::new()
                .width(s_total + 2. * sys_pad)
                .height(s_h + 2. * sys_pad)
        ];

        // 1. Network tile (Ethernet + Wi-Fi)
        let net_alpha = motion.entrance(4) * vis;
        let eth = &metrics.network.ethernet;
        let wifi = &metrics.network.wifi;
        let eth_icon_color = if eth.connected {
            d.accent
        } else {
            iced::color!(0x7f9eb5)
        }
        .scale_alpha(net_alpha);
        let eth_title_color = if eth.connected {
            d.text
        } else {
            iced::color!(0xb4cadf)
        }
        .scale_alpha(net_alpha);
        let wifi_icon_color = if wifi.connected {
            d.accent
        } else {
            iced::color!(0x7f9eb5)
        }
        .scale_alpha(net_alpha);
        let wifi_title_color = if wifi.connected {
            d.text
        } else {
            iced::color!(0xb4cadf)
        }
        .scale_alpha(net_alpha);
        let net_body = row![
            row![
                symbol(Symbol::Network, eth_icon_color, 34. * s),
                column![
                    label("Ethernet", d.control_font, 22. * s, eth_title_color),
                    label(
                        eth.detail.clone(),
                        d.mono_font,
                        16.5 * s,
                        iced::color!(0xc3d6e8).scale_alpha(net_alpha)
                    )
                    .wrapping(text::Wrapping::None)
                ]
                .spacing(6. * s)
            ]
            .align_y(Center)
            .spacing(14. * s)
            .width(Fill),
            row![
                symbol(
                    if wifi.connected {
                        Symbol::Wifi
                    } else {
                        Symbol::WifiOff
                    },
                    wifi_icon_color,
                    34. * s
                ),
                column![
                    label("Wi-Fi", d.control_font, 22. * s, wifi_title_color),
                    label(
                        wifi.detail.clone(),
                        d.mono_font,
                        16.5 * s,
                        iced::color!(0xc3d6e8).scale_alpha(net_alpha)
                    )
                    .wrapping(text::Wrapping::None)
                ]
                .spacing(6. * s)
            ]
            .align_y(Center)
            .spacing(14. * s)
            .width(Fill),
        ]
        .align_y(Center)
        .spacing(18. * s);
        let net_block = tile_padded(
            container(net_body).center_y(Fill).width(Fill).into(),
            iced::color!(0x6c94a7),
            s,
            net_w + s_lean + 2. * sys_pad,
            s_h + 2. * sys_pad,
            net_alpha,
            size,
            PlateKind::Strip,
            d.gpu_aa,
            [12. * s, 32. * s],
        );
        strip = strip.push(pin(net_block).x(net_x).y(0.));

        // 2. Audio tile (Mute toggle + Slider)
        let vol_alpha = motion.entrance(5) * vis;
        let audio = &metrics.audio;
        let mute_lit = motion.highlight(Action::Mute);
        let vol_icon_color = if !audio.available {
            d.muted
        } else if audio.muted {
            iced::color!(0xff948b)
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
                    34. * s,
                ))
                .padding([6. * s, 6. * s]),
                "audio-mute".into(),
                if audio.muted {
                    "Réactiver le son".into()
                } else {
                    "Couper le son".into()
                },
                audio.available && !motion.is_closing() && pending_session.is_none(),
                Message::ToggleMute,
            ),
            Action::Mute,
        );
        let vol_value_text = if !audio.available {
            "indisponible".to_owned()
        } else if audio.muted {
            format!("Muet · {} %", audio.volume)
        } else {
            format!("{} %", audio.volume)
        };
        let vol_value_color = if !audio.available {
            d.muted
        } else if audio.muted {
            iced::color!(0xff948b)
        } else {
            d.accent
        }
        .scale_alpha(vol_alpha);
        let active_bar_color = if audio.muted {
            iced::color!(0xff948b)
        } else {
            d.accent
        }
        .scale_alpha(vol_alpha);
        let rail_bg = iced::color!(0x1d384f).scale_alpha(vol_alpha);
        let handle_border = iced::color!(0x07121f).scale_alpha(vol_alpha);
        let slider_widget: View = if audio.available {
            slider(0..=100, audio.volume, Message::SetVolume)
                .width(Fill)
                .height(22. * s)
                .style(move |_, _| slider::Style {
                    rail: slider::Rail {
                        backgrounds: (active_bar_color.into(), rail_bg.into()),
                        width: 5. * s,
                        border: iced::Border::default(),
                    },
                    handle: slider::Handle {
                        shape: slider::HandleShape::Circle { radius: 8.5 * s },
                        background: active_bar_color.into(),
                        border_width: 2. * s,
                        border_color: handle_border,
                    },
                })
                .into()
        } else {
            container(Space::new().width(Fill).height(5. * s))
                .style(move |_| container::background(rail_bg))
                .into()
        };
        let audio_body = row![
            mute_btn,
            column![
                row![
                    label(
                        "Volume",
                        d.control_font,
                        22. * s,
                        d.text.scale_alpha(vol_alpha)
                    ),
                    Space::new().width(Fill),
                    label(vol_value_text, d.control_font, 20. * s, vol_value_color),
                ]
                .align_y(Center),
                slider_widget,
            ]
            .spacing(10. * s)
            .width(Fill),
        ]
        .align_y(Center)
        .spacing(14. * s);
        let vol_block = tile_padded(
            container(audio_body).center_y(Fill).width(Fill).into(),
            iced::color!(0x6c94a7),
            s,
            vol_w + s_lean + 2. * sys_pad,
            s_h + 2. * sys_pad,
            vol_alpha,
            size,
            PlateKind::Strip,
            d.gpu_aa,
            [12. * s, 32. * s],
        );
        strip = strip.push(pin(vol_block).x(vol_x).y(0.));

        // 3. Session action tiles (Lock, Reboot, PowerOff)
        let session_alpha = if pending_session.is_some() || session_error.is_some() {
            vis
        } else {
            motion.entrance(6) * vis
        };
        let interactive_session =
            !motion.is_closing() && pending_session.is_none() && session_error.is_none();

        let lock_lit = motion.highlight(Action::Lock);
        let lock_fg = mix(d.text, d.accent, lock_lit).scale_alpha(session_alpha);
        let lock_top = mix(iced::color!(0x6c94a7), d.accent, lock_lit);
        let lock_tile = hover(
            target(
                stack![
                    plate(lock_top, s, PlateKind::Strip, session_alpha, d.gpu_aa),
                    container(
                        row![
                            symbol(Symbol::Lock, lock_fg, 22. * s),
                            label("VERROUILLER", d.display_font, 25. * s, lock_fg)
                                .wrapping(text::Wrapping::None)
                        ]
                        .align_y(Center)
                        .spacing(8. * s),
                    )
                    .center(Fill)
                    .padding([0., 18. * s])
                ]
                .width(lock_w + s_lean + 2. * sys_pad)
                .height(s_h + 2. * sys_pad),
                "session-lock".into(),
                "Verrouiller".into(),
                interactive_session,
                Message::Session(SessionAction::Lock),
            ),
            Action::Lock,
        );

        let reboot_lit = motion.highlight(Action::Reboot);
        let reboot_fg = mix(iced::color!(0xeefaff), iced::color!(0xffcb80), reboot_lit)
            .scale_alpha(session_alpha);
        let reboot_top = mix(iced::color!(0x6c94a7), iced::color!(0xffcb80), reboot_lit);
        let reboot_tile = hover(
            target(
                stack![
                    plate(reboot_top, s, PlateKind::Strip, session_alpha, d.gpu_aa),
                    container(
                        row![
                            symbol(Symbol::Reboot, reboot_fg, 22. * s),
                            label("REDÉMARRER", d.display_font, 25. * s, reboot_fg)
                                .wrapping(text::Wrapping::None)
                        ]
                        .align_y(Center)
                        .spacing(8. * s),
                    )
                    .center(Fill)
                    .padding([0., 18. * s])
                ]
                .width(reboot_w + s_lean + 2. * sys_pad)
                .height(s_h + 2. * sys_pad),
                "session-reboot".into(),
                "Redémarrer".into(),
                interactive_session,
                Message::Session(SessionAction::Reboot),
            ),
            Action::Reboot,
        );

        let power_lit = motion.highlight(Action::PowerOff);
        let red = mix(iced::color!(0xff948b), iced::color!(0x07121f), power_lit);
        let power_tile = hover(
            target(
                stack![
                    plate(
                        iced::color!(0xff887f),
                        s,
                        PlateKind::Power { lit: power_lit },
                        session_alpha,
                        d.gpu_aa,
                    ),
                    container(
                        row![
                            Canvas::new(PowerIcon(red.scale_alpha(session_alpha)))
                                .width(26. * s)
                                .height(26. * s),
                            label(
                                "ÉTEINDRE",
                                d.display_font,
                                29. * s,
                                red.scale_alpha(session_alpha)
                            )
                            .wrapping(text::Wrapping::None)
                        ]
                        .align_y(Center)
                        .spacing(10. * s),
                    )
                    .center(Fill)
                    .padding([0., 18. * s])
                ]
                .width(power_w + s_lean + 2. * sys_pad)
                .height(s_h + 2. * sys_pad),
                "session-poweroff".into(),
                "Éteindre".into(),
                interactive_session,
                Message::Session(SessionAction::PowerOff),
            ),
            Action::PowerOff,
        );

        strip = strip.push(
            pin(system_entry(lock_tile, size, session_alpha))
                .x(lock_x)
                .y(0.),
        );
        strip = strip.push(
            pin(system_entry(reboot_tile, size, session_alpha))
                .x(reboot_x)
                .y(0.),
        );
        strip = strip.push(
            pin(system_entry(power_tile, size, session_alpha))
                .x(power_x)
                .y(0.),
        );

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
        } else if let Some(action) = pending_session {
            let t = motion.highlight(Action::Confirm);
            let mut confirm_design = d.clone();
            confirm_design.text = mix(POWER, d.canvas, t);
            let confirm_bar = top_rule(
                container(
                    row![
                        label(action.confirm_prompt(), d.control_font, 24. * s, d.text),
                        key("Échap", &d, s),
                        container(button(
                            "session-cancel",
                            "Annuler",
                            true,
                            Message::SessionCancel,
                            &d
                        ))
                        .style(|_| container::Style {
                            background: Some(iced::color!(0x14283b).into()),
                            border: iced::border::width(1).color(iced::color!(0x47738a)),
                            ..Default::default()
                        }),
                        hover(
                            container(button(
                                "session-confirm",
                                "Confirmer",
                                true,
                                Message::SessionConfirm,
                                &confirm_design
                            ))
                            .style(move |_| container::Style {
                                background: Some(mix(iced::color!(0x291924), POWER, t).into()),
                                border: iced::border::width(1).color(POWER),
                                ..Default::default()
                            }),
                            Action::Confirm
                        )
                    ]
                    .align_y(Center)
                    .spacing(20. * s),
                )
                .center(Fill)
                .width(s_total + 2. * sys_pad)
                .height(s_h + 2. * sys_pad),
                iced::color!(0x081623, 0.96),
                POWER,
            );
            strip = strip.push(pin(confirm_bar).x(0.).y(0.));
        }

        let head_alpha = motion.entrance(0) * vis;
        let head = system_entry(
            column![
                row![
                    symbol(Symbol::Cpu, d.accent.scale_alpha(head_alpha), 26. * s),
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
                        "SYSTÈME",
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
                    30. * s,
                    d.text.scale_alpha(head_alpha)
                )
            ]
            .spacing(16. * s),
            size,
            head_alpha,
        );
        let content = column![
            head,
            Space::new().height(28. * s),
            container(metric_cards).padding(iced::Padding::default().left(22. * s)),
            strip
        ]
        .spacing(16. * s);
        page(content.into(), size, &d, s, Edge::Top, &motion)
    })
    .into()
}

fn system_entry<'a>(body: impl Into<View<'a>>, size: Size, alpha: f32) -> View<'a> {
    shifted(body, 0., -size.height * 0.045 * (1. - alpha))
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
    padding: [f32; 2],
) -> View<'a> {
    let body_stack = stack![
        plate(color, s, kind, alpha, gpu_aa),
        container(body).padding(padding).width(Fill).height(Fill)
    ]
    .width(width)
    .height(height);
    system_entry(body_stack, size, alpha)
}

// Keep only settled endpoints permanently. Zoom and CSS filter have independent
// easing, so a single shared quantized time step cannot describe the portrait.
const CAST: &[u8] = include_bytes!("../../docs/design/ligne-de-nuit/assets/cast.png");
// CSS skewX(-7deg). The same slope drives the portrait mask, outline,
// pointer projection and rail spacing.
const LEAN: f32 = 0.12278456; // -tan(-7°): x decreases as y increases.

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
    let _ = dots_texture(Edge::Left, Size::new(1920., 1080.));
    let _ = dots_texture(Edge::Top, Size::new(1920., 1080.));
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

#[derive(Clone, Copy)]
enum PlateKind {
    Card(usize, Pose, bool),
    Metric,
    Strip,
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
            PlateKind::Strip => iced::widget::shader::Shader::new(program(Mode::Strip))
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
            PlateKind::Strip => (3, 0, [0; 7]),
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
                    let base = Color::from_rgba8(0x07, 0x15, 0x23, 250. / 255. * alpha);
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
                PlateKind::Strip => {
                    let shadow = 0.0022 * 1920. * s;
                    frame.with_save(|f| {
                        f.translate(Vector::new(-shadow, shadow));
                        f.fill(&path, iced::color!(0x020914).scale_alpha(alpha));
                    });
                    let fill = Color::from_rgba8(0x09, 0x1b, 0x2c, 247. / 255. * alpha);
                    frame.fill(&path, fill);
                    frame.stroke(
                        &path,
                        canvas::Stroke::default()
                            .with_color(iced::color!(0x47738a).scale_alpha(alpha))
                            .with_width(1.5),
                    );
                    let top = inset;
                    let (tl, tr) = outline.sides(top);
                    let top_line = canvas::Path::line(Point::new(tl, top), Point::new(tr, top));
                    frame.stroke(
                        &top_line,
                        canvas::Stroke::default().with_color(tint).with_width(2.),
                    );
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
        let inset = match self.kind {
            PlateKind::Card(..) => card_inset(self.s),
            PlateKind::Metric | PlateKind::Strip | PlateKind::Power { .. } => {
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
        if matches!(self.kind, PlateKind::Card(..) | PlateKind::Metric) {
            let (band_w, band_h, right_pad, band_alpha) = match self.kind {
                PlateKind::Card(..) => (64. * s, 9.6 * s, 20. * s, pose.border),
                _ => (49. * s, 7. * s, 20. * s, 1.),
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
        let gap = (2.2 * self.s).max(1.0);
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

fn symbol(kind: Symbol, color: Color, side: f32) -> Canvas<SystemIcon, Message> {
    Canvas::new(SystemIcon(kind, color))
        .width(side)
        .height(side)
}

struct SystemIcon(Symbol, Color);
impl canvas::Program<Message> for SystemIcon {
    type State = CachedCanvas<(Symbol, [u32; 4])>;
    fn draw(
        &self,
        cache: &CachedCanvas<(Symbol, [u32; 4])>,
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let geom = cache.draw(
            (self.0, color_key(self.1)),
            renderer,
            bounds.size(),
            |frame| {
                frame.scale(bounds.width / 24.);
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
    fn system_tracks_finish_at_the_snappy_deadlines() {
        let mut state = with_output(Some((1, Edge::Top)));
        let mut motion = Motion::default();
        let start = Instant::now();
        for ms in [0, 25, 39, 100, 145, 228, 229] {
            motion.sync(&state, false, start + Duration::from_millis(ms));
            for i in 0..7 {
                let alpha = motion.entrance(i);
                assert_eq!(alpha == 0., ms <= 25 + 14 * i as u64);
                assert_eq!(alpha == 1., ms >= 25 + 120 + 14 * i as u64);
            }
        }
        state.panel = None;
        motion.sync(&state, false, start + Duration::from_millis(229));
        assert_eq!(motion.visible(), Some((1, Edge::Top)));
        assert!(motion.is_closing());
        assert!(motion.needs_frames(false));
        motion.sync(&state, false, start + Duration::from_millis(289));
        assert!((0.01..0.99).contains(&motion.close_visibility()));
        motion.sync(&state, false, start + Duration::from_millis(349));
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
        assert!(!motion.running());
        state.panel = Some((1, Edge::Left));
        state.focused_workspace = Some((1, 1.into()));
        motion.sync(&state, false, at(500));
        motion.sync(&state, false, at(538));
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
