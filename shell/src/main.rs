mod loading_client;

use greninja::{
    Edge, Effect, Event, Gesture, Output, ShellState, bar,
    card_panel::{self, CardPanelSpec, CardPanelState, Outcome, PickerResult},
    clock::Clock,
    control::{self, Command, ControlEvent, Service},
    edge_hint::{self, Action as HintAction},
    hyprland::{self, IpcEvent},
    launcher::{
        self, AppRunner, ExternalPanelConfig, ExternalPanelRunner, LauncherAction, LauncherIndex,
        LiveAppRunner, LiveExternalPanelRunner,
    },
    ligne,
    lock::{self, Authenticator, LockEffect, LockMessage, LockState, PamAuthenticator},
    media::Player,
    notifications::{
        self, CloseReason, DbusEvent, IncomingNotification, NotifAction, NotificationService,
        NotificationStore,
    },
    osd::{self, OsdEvent, OsdState},
    panel,
    system::{self, MetricsSource, SessionAction, SystemExecutor, SystemMetrics},
    wayland,
};
use greninja::{
    accessibility::{
        self,
        linux::{Bridge, NativeAction, NativeActionRequest},
    },
    tokens::Design,
};
use iced::{Element, Subscription, Task, event, futures::SinkExt, window};
use iced_layershell::{settings::Settings, to_layer_message};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

struct PerfMonitor {
    enabled: bool,
    panel_requested: Option<(Edge, std::time::Instant)>,
    last_frame: Option<std::time::Instant>,
    window_start: Option<std::time::Instant>,
    frames: u32,
    sum_ms: f64,
    max_ms: f64,
}

impl PerfMonitor {
    fn from_env() -> Self {
        let enabled = std::env::var("GRENINJA_PERF")
            .ok()
            .is_some_and(|v| !v.is_empty() && v != "0");
        Self {
            enabled,
            panel_requested: None,
            last_frame: None,
            window_start: None,
            frames: 0,
            sum_ms: 0.0,
            max_ms: 0.0,
        }
    }

    fn panel_request(&mut self, edge: Edge) {
        if self.enabled {
            self.panel_requested = Some((edge, std::time::Instant::now()));
        }
    }

    fn panel_opened(&mut self, edge: Edge) {
        if !self.enabled {
            return;
        }
        if let Some((req_edge, at)) = self.panel_requested.take()
            && req_edge == edge
        {
            eprintln!(
                "[perf] panel {edge:?} opened in {:.1} ms",
                at.elapsed().as_secs_f64() * 1000.0
            );
        }
    }

    fn frame(&mut self, now: std::time::Instant) {
        if !self.enabled {
            return;
        }
        if let Some(prev) = self.last_frame {
            let dt_ms = now.saturating_duration_since(prev).as_secs_f64() * 1000.0;
            // Ignore long idle gaps when no animations were running.
            if dt_ms < 500.0 {
                self.frames += 1;
                self.sum_ms += dt_ms;
                if dt_ms > self.max_ms {
                    self.max_ms = dt_ms;
                }
            } else {
                self.window_start = Some(now);
                self.frames = 0;
                self.sum_ms = 0.0;
                self.max_ms = 0.0;
            }
        }
        self.last_frame = Some(now);
        let start = *self.window_start.get_or_insert(now);
        let span = now.saturating_duration_since(start).as_secs_f64();
        if span >= 1.0 && self.frames > 0 {
            let avg = self.sum_ms / f64::from(self.frames);
            let fps = f64::from(self.frames) / span;
            eprintln!(
                "[perf] fps={fps:.1} avg={avg:.2}ms max={:.2}ms (frames={})",
                self.max_ms, self.frames
            );
            self.window_start = Some(now);
            self.frames = 0;
            self.sum_ms = 0.0;
            self.max_ms = 0.0;
        }
    }
}

const POINTER_WAKE_PX: f32 = 6.0;

#[derive(Debug, Clone, Copy, Default)]
struct PointerGate {
    awake: bool,
    origin: Option<iced::Point>,
    last: Option<iced::Point>,
}

impl PointerGate {
    fn on_move(&mut self, pos: iced::Point) -> bool {
        self.last = Some(pos);
        if self.awake {
            return true;
        }
        match self.origin {
            None => {
                self.origin = Some(pos);
                false
            }
            Some(origin) => {
                if (pos.x - origin.x).hypot(pos.y - origin.y) >= POINTER_WAKE_PX {
                    self.awake = true;
                    true
                } else {
                    false
                }
            }
        }
    }

    fn wake(&mut self) {
        self.awake = true;
    }

    fn sleep(&mut self) {
        self.awake = false;
        self.origin = self.last;
    }
}

struct ActivePanel {
    output: u32,
    edge: Edge,
    id: window::Id,
    bridge: Bridge,
    focused: bool,
    size: (i32, i32),
    pointer: PointerGate,
}
struct App {
    state: ShellState,
    design: Design,
    clock: Clock,
    triggers: greninja::TriggerConfig,
    strips: BTreeMap<(u32, Edge), window::Id>,
    hint_window: Option<((u32, edge_hint::Side), window::Id)>,
    hint: edge_hint::Hint,
    approach: Option<(String, edge_hint::Side)>,
    dismiss_distance: Option<f32>,
    dragging: bool,
    active_panel: Option<ActivePanel>,
    arm_serial: u64,
    motion: panel::Motion,
    card_panel: Option<CardPanelState>,
    launcher_index: LauncherIndex,
    cached_apps: Vec<launcher::DesktopApp>,
    app_runner: Arc<dyn AppRunner>,
    external_panels: Vec<ExternalPanelConfig>,
    active_external_panel: Option<ExternalPanelConfig>,
    external_runner: Arc<dyn ExternalPanelRunner>,
    input: Option<(Arc<control::Request>, String)>,
    closing_input: Option<(String, String, String)>,
    player: Option<Player>,
    session_busy: bool,
    composing: bool,
    armed_at: std::time::Instant,
    pending_picker: Option<Arc<control::Request>>,
    card_activate_serial: u64,
    force_reduced: bool,
    control: Service,
    fatal: Arc<AtomicBool>,
    ipc: hyprland::Service,
    outputs: wayland::OutputService,
    output_handles: BTreeMap<u32, wayland_client::protocol::wl_output::WlOutput>,
    pending_focus: Option<Arc<control::Request>>,
    focus_epoch: u64,
    activation_serial: u64,
    metrics: SystemMetrics,
    metrics_source: Arc<dyn MetricsSource>,
    executor: Arc<dyn SystemExecutor>,
    loading: BTreeMap<u32, greninja::loader::Sessions>,
    loading_cleanup_serial: u64,
    osd: OsdState,
    osd_surface: Option<(u32, window::Id)>,
    osd_output: Option<u32>,
    notifications: NotificationStore,
    notif_surface: Option<(u32, window::Id)>,
    notif_output: Option<u32>,
    notif_input_region: Option<(window::Id, i32)>,
    notif_dbus: NotificationService,
    perf: PerfMonitor,
}
#[to_layer_message(multi)]
#[derive(Debug, Clone)]
enum Message {
    Outputs(Result<Vec<wayland::outputs::Output>, String>),
    Tick,
    Ipc(IpcEvent),
    Bar(bar::Message),
    Panel(panel::Message),
    Card(card_panel::Message),
    CardActivateDone(u64),
    OsdExpire(u64),
    LoadingCleanup(u64),
    Notif(notifications::Message),
    NotifDbus(DbusEvent),
    Player(Option<Player>),
    MetricsSample(system::MetricsSample),
    SessionResult(Result<SessionAction, String>),
    MediaResult(Result<(), String>),
    AudioResult(Result<(), String>),
    EdgeDue(u64),
    Approach(Option<(String, edge_hint::Side)>),
    CloseDue(std::time::Instant),
    Frame(std::time::Instant),
    Reduced(bool),
    Accessible(u32, NativeActionRequest),
    FocusExpired(u64),
    ActivationExpired(u64),
    Control(ControlEvent),
    Native(window::Id, iced::Event),
    Buttons(Vec<accessibility::ButtonNode>),
    AppsLoaded(Vec<launcher::DesktopApp>),
    Noop,
    Quit,
}

#[derive(Clone)]
struct MetricsSub(Arc<dyn MetricsSource>);

impl std::hash::Hash for MetricsSub {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        0x4d45_5452_u32.hash(state);
    }
}

fn metrics_stream(sub: &MetricsSub) -> iced::futures::stream::BoxStream<'static, Message> {
    let source = Arc::clone(&sub.0);
    Box::pin(iced::stream::channel(2, async move |mut out| {
        loop {
            let src = Arc::clone(&source);
            let sample = tokio::task::spawn_blocking(move || src.sample()).await;
            if let Ok(sample) = sample
                && out.send(Message::MetricsSample(sample)).await.is_err()
            {
                return;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }))
}
fn player_stream() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(1, async move |mut out| {
        let Ok(conn) = zbus::Connection::session().await else {
            return;
        };
        let mut previous: Option<Player> = None;
        loop {
            let mut current = tokio::time::timeout(Duration::from_secs(3), Player::current(&conn))
                .await
                .ok()
                .flatten();
            if let Some(p) = current.as_mut()
                && let Some(path) = p.cover.clone()
            {
                p.art = if let Some(old) = previous.as_ref().filter(|old| old.cover == p.cover) {
                    old.art.clone()
                } else {
                    tokio::task::spawn_blocking(move || greninja::media::load_cover(&path))
                        .await
                        .ok()
                        .flatten()
                };
            }
            if previous != current {
                previous = current.clone();
                if out.send(Message::Player(current)).await.is_err() {
                    break;
                }
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    })
}
// Subscribe before reading so a change during the initial read is not lost.
fn appearance() -> impl iced::futures::Stream<Item = Message> {
    use ashpd::desktop::settings::{ReducedMotion, Settings as Portal};
    use iced::futures::StreamExt;
    iced::stream::channel(4, async |mut out| {
        let Ok(portal) = Portal::new().await else {
            return;
        };
        let changes = portal.receive_reduced_motion_changed().await;
        let reduced = |value| Message::Reduced(matches!(value, ReducedMotion::ReducedMotion));
        if let Ok(value) = portal.reduced_motion().await
            && out.send(reduced(value)).await.is_err()
        {
            return;
        }
        if let Ok(mut changes) = changes {
            while let Some(value) = changes.next().await {
                if out.send(reduced(value)).await.is_err() {
                    return;
                }
            }
        }
    })
}

fn signals() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(1, async |mut output| {
        if let Ok(shutdown) = control::shutdown_signal() {
            shutdown.await;
            let _ = output.send(Message::Quit).await;
        }
    })
}

/// N'écoute `RedrawRequested` que pour l'unique surface qui pilote l'animation active.
/// Évite l'amplification ×N des `Message::Frame` lorsque plusieurs surfaces Wayland coexistent.
fn window_frames(target: window::Id) -> Subscription<std::time::Instant> {
    struct WindowFrames(window::Id);

    impl iced::advanced::subscription::Recipe for WindowFrames {
        type Output = std::time::Instant;

        fn hash(&self, state: &mut iced::advanced::subscription::Hasher) {
            use std::hash::Hash;
            0x4652_414d_u32.hash(state);
            self.0.hash(state);
        }

        fn stream(
            self: Box<Self>,
            input: iced::advanced::subscription::EventStream,
        ) -> iced::futures::stream::BoxStream<'static, Self::Output> {
            use iced::futures::{StreamExt, future};
            let target = self.0;
            input
                .filter_map(move |event| {
                    let matched = match event {
                        iced::advanced::subscription::Event::Interaction {
                            window,
                            event: iced::Event::Window(window::Event::RedrawRequested(at)),
                            ..
                        } if window == target => Some(at),
                        _ => None,
                    };
                    future::ready(matched)
                })
                .boxed()
        }
    }

    iced::advanced::subscription::from_recipe(WindowFrames(target))
}

fn minute_clock_stream() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(1, async move |mut out| {
        loop {
            let wait = greninja::clock::until_next_minute(chrono::Local::now());
            tokio::time::sleep(wait).await;
            if out.send(Message::Tick).await.is_err() {
                return;
            }
        }
    })
}

fn lock_minute_clock_stream() -> impl iced::futures::Stream<Item = LockAppMessage> {
    iced::stream::channel(1, async move |mut out| {
        loop {
            let wait = greninja::clock::until_next_minute(chrono::Local::now());
            tokio::time::sleep(wait).await;
            if out.send(LockAppMessage::SecondTick).await.is_err() {
                return;
            }
        }
    })
}
impl App {
    fn effects(&mut self, event: Event) -> Task<Message> {
        let previous_focus = self.state.focused_workspace.clone();
        let produced = self.state.apply(event, bar::height(&self.design));
        let task = self.realize(produced);
        if previous_focus != self.state.focused_workspace
            && let Some(output) = self.state.engaged
            && self
                .active_panel
                .as_ref()
                .is_some_and(|p| p.output == output && p.edge == Edge::Left && p.focused)
        {
            return task.chain(self.focus_widget(output, None));
        }
        task
    }
    fn realize(&mut self, produced: Vec<Effect>) -> Task<Message> {
        let mut tasks = vec![];
        for effect in produced {
            match effect {
                Effect::Create(output) => {
                    let key = output.key;
                    let px = wayland::strip_px_for(self.triggers.strip_px, output.scale);
                    let mut used_edges = Vec::new();
                    let mut created_strip = false;
                    for (panel_edge, physical_edge) in [
                        (Edge::Top, self.triggers.system_edge),
                        (Edge::Left, self.triggers.spaces_edge),
                    ] {
                        if physical_edge == greninja::TriggerEdge::None
                            || used_edges.contains(&physical_edge)
                        {
                            continue;
                        }
                        if let Some(mut strip_cfg) =
                            wayland::strip_for_edge(output.name.clone(), physical_edge, px)
                        {
                            used_edges.push(physical_edge);
                            let strip_id = window::Id::unique();
                            self.strips.insert((key, panel_edge), strip_id);
                            if let Some(handle) = self.output_handles.get(&key) {
                                strip_cfg.output_option =
                                    iced_layershell::reexport::OutputOption::Output(handle.clone());
                            }
                            tasks.push(Task::done(Message::NewLayerShell {
                                id: strip_id,
                                settings: strip_cfg,
                            }));
                            created_strip = true;
                        }
                    }
                    if !created_strip {
                        self.state
                            .apply(Event::SurfaceReady(key), bar::height(&self.design));
                    }
                }
                Effect::Remove(key) => {
                    let strip_keys: Vec<_> = self
                        .strips
                        .keys()
                        .filter(|(k, _)| *k == key)
                        .copied()
                        .collect();
                    for strip_key in strip_keys {
                        if let Some(id) = self.strips.remove(&strip_key) {
                            tasks.push(Task::done(Message::RemoveWindow(id)));
                        }
                    }
                    if self.active_panel.as_ref().is_some_and(|p| p.output == key)
                        && let Some(panel) = self.active_panel.take()
                    {
                        tasks.push(Task::done(Message::RemoveWindow(panel.id)));
                    }
                    if self.hint_window.is_some_and(|((k, _), _)| k == key)
                        && let Some((_, id)) = self.hint_window.take()
                    {
                        tasks.push(Task::done(Message::RemoveWindow(id)));
                    }
                    self.loading.remove(&key);
                    if self.osd_surface.is_some_and(|(k, _)| k == key)
                        && let Some((_, id)) = self.osd_surface.take()
                    {
                        tasks.push(Task::done(Message::RemoveWindow(id)));
                    }
                    if self.osd_output == Some(key) {
                        self.osd_output = None;
                    }
                    if self.notif_surface.is_some_and(|(k, _)| k == key)
                        && let Some((_, id)) = self.notif_surface.take()
                    {
                        self.notif_input_region = None;
                        tasks.push(Task::done(Message::RemoveWindow(id)));
                    }
                    if self.notif_output == Some(key) {
                        self.notif_output = None;
                    }
                }
                Effect::Resize { .. } => {}
                Effect::Panel { output, edge, open } => {
                    if open {
                        self.clock.now();
                        if let Some(old) = self.active_panel.take() {
                            tasks.push(Task::done(Message::RemoveWindow(old.id)));
                        }
                        if edge == Edge::Left {
                            self.sync_spaces_look_ahead(output);
                        }
                        self.prepare_card_panel(output, edge);
                        if let Some(surface) = self.state.surfaces.get(&output) {
                            let id = window::Id::unique();
                            let mut cfg = wayland::fullscreen_panel(surface.output.name.clone());
                            if let Some(handle) = self.output_handles.get(&output) {
                                cfg.output_option =
                                    iced_layershell::reexport::OutputOption::Output(handle.clone());
                            }
                            self.perf.panel_request(edge);
                            self.dragging = false;
                            self.dismiss_distance = None;
                            self.active_panel = Some(ActivePanel {
                                output,
                                edge,
                                id,
                                bridge: Bridge::new(),
                                focused: false,
                                size: (0, 0),
                                pointer: PointerGate::default(),
                            });
                            tasks.push(Task::done(Message::NewLayerShell { id, settings: cfg }));
                        }
                    } else {
                        if let Some(panel) = self
                            .active_panel
                            .as_ref()
                            .filter(|p| p.output == output && p.edge == edge)
                            && let Some(pos) = panel.pointer.last
                            && panel.size.0 > 0
                            && panel.size.1 > 0
                        {
                            let physical = match edge {
                                Edge::Top => self.triggers.system_edge,
                                Edge::Left => self.triggers.spaces_edge,
                                _ => greninja::TriggerEdge::None,
                            };
                            let on_opening_edge = match physical {
                                greninja::TriggerEdge::Top => pos.y <= edge_hint::RANGE,
                                greninja::TriggerEdge::Bottom => {
                                    (panel.size.1 as f32 - pos.y) <= edge_hint::RANGE
                                }
                                greninja::TriggerEdge::Left => pos.x <= edge_hint::RANGE,
                                greninja::TriggerEdge::Right => {
                                    (panel.size.0 as f32 - pos.x) <= edge_hint::RANGE
                                }
                                greninja::TriggerEdge::None => false,
                            };
                            if !on_opening_edge && self.state.hold == Some((output, edge)) {
                                self.state.hold = None;
                            }
                        }
                        if matches!(edge, Edge::Bottom | Edge::Right) {
                            self.card_activate_serial += 1;
                            self.cancel_pending_picker();
                            if self.design.reduced {
                                self.active_external_panel = None;
                                self.card_panel = None;
                            }
                        }
                        if self.design.reduced {
                            if let Some(panel) = self.active_panel.take() {
                                tasks.push(Task::done(Message::RemoveWindow(panel.id)));
                            }
                        } else if let Some(panel) = self.active_panel.as_ref()
                            && panel.output == output
                            && panel.edge == edge
                        {
                            // Release pointer/keyboard immediately while fade-out finishes;
                            // `update()` unmaps the layer-surface once the close fade ends so
                            // Hyprland runs its native `refocus()`.
                            let id = panel.id;
                            let empty = iced_layershell::actions::ActionCallback::new(|_| {});
                            tasks.push(Task::done(Message::SetInputRegion {
                                id,
                                callback: empty,
                            }));
                            tasks.push(Task::done(Message::KeyboardInteractivityChange {
                                id,
                                keyboard_interactivity:
                                    iced_layershell::reexport::KeyboardInteractivity::None,
                            }));
                        }
                    }
                }
                Effect::Keyboard { output, engaged } => {
                    if !engaged {
                        tasks.push(
                            iced::advanced::widget::operate(
                                iced::advanced::widget::operation::focusable::unfocus::<()>(),
                            )
                            .map(|()| Message::Noop),
                        );
                    }
                    if let Some(panel) = self.active_panel.as_ref()
                        && panel.output == output
                    {
                        let keyboard_interactivity = if engaged {
                            iced_layershell::reexport::KeyboardInteractivity::Exclusive
                        } else {
                            iced_layershell::reexport::KeyboardInteractivity::None
                        };
                        tasks.push(Task::done(Message::KeyboardInteractivityChange {
                            id: panel.id,
                            keyboard_interactivity,
                        }));
                    }
                }
                Effect::Activate {
                    output,
                    workspace,
                    generation,
                } => {
                    let target_output = self
                        .state
                        .snapshot
                        .workspaces
                        .iter()
                        .find(|w| w.id == workspace)
                        .map(|w| w.output.as_str())
                        .unwrap_or(&self.state.surfaces[&output].output.name);
                    if let Err(error) = self.ipc.activate(workspace, generation, target_output) {
                        self.state
                            .apply(Event::Rejected(error), bar::height(&self.design));
                    } else {
                        self.activation_serial += 1;
                        let serial = self.activation_serial;
                        tasks.push(Task::perform(
                            tokio::time::sleep(Duration::from_secs(1)),
                            move |_| Message::ActivationExpired(serial),
                        ));
                    }
                }
            }
        }
        Task::batch(tasks)
    }
    fn act(&mut self, gesture: Gesture) -> Task<Message> {
        let produced = self.state.gesture(gesture);
        self.realize(produced)
    }
    fn cancel_pending_picker(&mut self) {
        if let Some(request) = self.pending_picker.take() {
            request.respond_value(PickerResult::Cancelled.to_json());
        }
    }
    fn resolve_output(&self, requested: Option<&str>) -> Option<u32> {
        if let Some(name) = requested {
            return self
                .state
                .surfaces
                .iter()
                .find(|(_, s)| s.output.name == name)
                .map(|(key, _)| *key);
        }
        if let Some(focused) = self.state.snapshot.focused_output.as_deref()
            && let Some(key) = self
                .state
                .surfaces
                .iter()
                .find(|(_, s)| s.output.name == focused)
                .map(|(key, _)| *key)
        {
            return Some(key);
        }
        self.state.surfaces.keys().next().copied()
    }
    fn host_label_for(&self, output: u32) -> String {
        std::env::var("HOSTNAME")
            .ok()
            .filter(|s| !s.is_empty())
            .or_else(|| {
                self.state
                    .surfaces
                    .get(&output)
                    .map(|s| s.output.name.clone())
            })
            .unwrap_or_else(|| "GRENINJA".into())
    }
    fn prepare_card_panel(&mut self, output: u32, edge: Edge) {
        let now = std::time::Instant::now();
        let host = self.host_label_for(output);
        match edge {
            Edge::Bottom => {
                self.cancel_pending_picker();
                self.active_external_panel = None;
                let apps = if self.cached_apps.is_empty() {
                    let loaded = launcher::index_applications();
                    self.cached_apps = loaded.clone();
                    loaded
                } else {
                    self.cached_apps.clone()
                };
                let (index, spec) = LauncherIndex::build(&host, apps, &self.state.snapshot);
                self.launcher_index = index;
                let mut state = CardPanelState::new(spec);
                state.open(state.spec.clone(), now, self.design.reduced);
                self.card_panel = Some(state);
            }
            Edge::Right => {
                if self.pending_picker.is_some() && self.card_panel.is_some() {
                    return;
                }
                if let Some(path) = launcher::default_panels_config_path()
                    && let Ok(configs) = launcher::load_panels_config(&path)
                {
                    self.external_panels = configs;
                }
                let chosen = self
                    .active_external_panel
                    .clone()
                    .or_else(|| self.external_panels.first().cloned());
                let spec = match chosen {
                    Some(cfg) => {
                        self.active_external_panel = Some(cfg.clone());
                        self.external_runner
                            .fetch_spec(&cfg, &host)
                            .unwrap_or_else(|err| {
                                let mut empty = launcher::empty_external_panel_spec(&host);
                                empty.title_main = cfg.label;
                                empty.title_accent.clear();
                                empty.empty_title = "Erreur de chargement".into();
                                empty.empty_message = Some(err);
                                empty
                            })
                    }
                    None => {
                        self.active_external_panel = None;
                        launcher::empty_external_panel_spec(&host)
                    }
                };
                let mut state = CardPanelState::new(spec);
                state.open(state.spec.clone(), now, self.design.reduced);
                self.card_panel = Some(state);
            }
            Edge::Top | Edge::Left => {}
        }
    }
    fn handle_card_outcome(&mut self, outcome: Outcome) -> Task<Message> {
        match outcome {
            Outcome::None => Task::none(),
            Outcome::Dismissed => {
                self.card_activate_serial += 1;
                self.cancel_pending_picker();
                self.act(Gesture::Dismiss).chain(self.accessible())
            }
            Outcome::Activated(item) => {
                let dismiss_task = if self.design.reduced {
                    self.act(Gesture::Dismiss)
                } else {
                    self.card_activate_serial += 1;
                    let serial = self.card_activate_serial;
                    Task::perform(
                        tokio::time::sleep(Duration::from_millis(card_panel::ACTIVATE_MS)),
                        move |_| Message::CardActivateDone(serial),
                    )
                };
                if let Some(request) = self.pending_picker.take() {
                    request.respond_value(PickerResult::Selected(item.id).to_json());
                    return dismiss_task.chain(self.accessible());
                }
                match self.state.panel {
                    Some((_, Edge::Bottom)) => {
                        if let Some(action) = self.launcher_index.resolve(&item.id).cloned() {
                            match action {
                                LauncherAction::FocusWorkspace { workspace, output } => {
                                    if let Some(key) = self
                                        .state
                                        .surfaces
                                        .iter()
                                        .find(|(_, s)| s.output.name == output)
                                        .map(|(k, _)| *k)
                                    {
                                        let activate = self.effects(Event::Activate {
                                            output: key,
                                            workspace,
                                        });
                                        let ensure_close = if self.state.panel.is_some() {
                                            self.act(Gesture::Dismiss)
                                        } else {
                                            Task::none()
                                        };
                                        return Task::batch([activate, ensure_close])
                                            .chain(self.accessible());
                                    }
                                }
                                LauncherAction::LaunchApp { argv, terminal, .. } => {
                                    let runner = Arc::clone(&self.app_runner);
                                    let launch = Task::perform(
                                        async move {
                                            let _ = tokio::task::spawn_blocking(move || {
                                                runner.launch(&argv, terminal)
                                            })
                                            .await;
                                        },
                                        |()| Message::Noop,
                                    );
                                    return Task::batch([dismiss_task, launch])
                                        .chain(self.accessible());
                                }
                            }
                        }
                        dismiss_task.chain(self.accessible())
                    }
                    Some((_, Edge::Right)) => {
                        if let Some(cfg) = self.active_external_panel.clone() {
                            let runner = Arc::clone(&self.external_runner);
                            let id = item.id;
                            let run = Task::perform(
                                async move {
                                    let _ = tokio::task::spawn_blocking(move || {
                                        runner.activate(&cfg, &id)
                                    })
                                    .await;
                                },
                                |()| Message::Noop,
                            );
                            return Task::batch([dismiss_task, run]).chain(self.accessible());
                        }
                        dismiss_task.chain(self.accessible())
                    }
                    _ => Task::none(),
                }
            }
        }
    }
    fn accessible(&self) -> Task<Message> {
        if !matches!(
            self.active_panel.as_ref().map(|p| p.edge),
            Some(Edge::Top | Edge::Left)
        ) {
            return Task::none();
        }
        accessibility::buttons().map(Message::Buttons)
    }
    fn focus_widget(&mut self, output: u32, forward: Option<bool>) -> Task<Message> {
        let Some(surface) = self.state.surfaces.get(&output) else {
            return Task::none();
        };
        let output_name = surface.output.name.clone();
        let ids: Vec<_> = self
            .state
            .filtered_workspaces(output)
            .into_iter()
            .map(|w| w.id.clone())
            .collect();
        if ids.is_empty() {
            self.state.focused_workspace = None;
            self.state.spaces_scroll = 0.0;
            return Task::none();
        }
        let current = self
            .state
            .focused_workspace
            .clone()
            .filter(|(key, _)| *key == output)
            .and_then(|(_, id)| ids.iter().position(|w| *w == id));
        let index = match forward {
            Some(forward) => greninja::focus::next_index(current, ids.len(), forward).unwrap(),
            None => current
                .or_else(|| {
                    self.state
                        .snapshot
                        .active
                        .get(&output_name)
                        .and_then(|id| ids.iter().position(|w| w == id))
                })
                .unwrap_or(0),
        };
        self.state.focused_workspace = Some((output, ids[index].clone()));
        self.sync_spaces_look_ahead(output);
        let target = iced::advanced::widget::Id::from(bar::control_id(output, &ids[index]));
        iced::widget::operation::focus(target.clone())
            .map(|()| Message::Noop)
            .chain(self.accessible())
    }
    fn spaces_track(&self, output: u32) -> panel::SpacesTrack {
        let (w, h) = self
            .active_panel
            .as_ref()
            .filter(|p| p.output == output && p.size.0 > 0 && p.size.1 > 0)
            .map(|p| (p.size.0 as f32, p.size.1 as f32))
            .unwrap_or((1920.0, 1080.0));
        panel::SpacesTrack::new(w, h, self.state.filtered_workspaces(output).len())
    }
    fn sync_spaces_look_ahead(&mut self, output: u32) {
        let track = self.spaces_track(output);
        self.state.ensure_spaces_look_ahead(output, &track);
    }
    fn disks_track(&self, output: u32) -> panel::DisksTrack {
        let (w, h) = self
            .active_panel
            .as_ref()
            .filter(|p| p.output == output && p.size.0 > 0 && p.size.1 > 0)
            .map(|p| (p.size.0 as f32, p.size.1 as f32))
            .unwrap_or((1920.0, 1080.0));
        panel::DisksTrack::new(w, h, self.metrics.disks.len())
    }
    fn open_spaces(&mut self, output: u32) -> Task<Message> {
        self.focus_epoch += 1;
        let epoch = self.focus_epoch;
        let task = self.act(Gesture::Open {
            output,
            edge: Edge::Left,
        });
        if self.window_focused(output, Edge::Left) {
            if let Some(request) = self.pending_focus.take() {
                request.respond(None);
            }
            return task.chain(self.focus_widget(output, None));
        }
        task.chain(Task::perform(
            tokio::time::sleep(control::FOCUS),
            move |_| Message::FocusExpired(epoch),
        ))
    }
    fn edge_of(&self, id: window::Id) -> Option<(u32, Edge)> {
        if let Some(panel) = self.active_panel.as_ref()
            && panel.id == id
        {
            return Some((panel.output, panel.edge));
        }
        self.strips
            .iter()
            .find(|(_, wid)| **wid == id)
            .map(|((key, edge), _)| (*key, *edge))
    }
    fn is_strip_window(&self, id: window::Id) -> bool {
        self.strips.values().any(|wid| *wid == id)
    }
    fn panel_focused(&self, output: u32) -> bool {
        self.active_panel
            .as_ref()
            .is_some_and(|p| p.output == output && p.focused)
    }
    fn window_focused(&self, output: u32, edge: Edge) -> bool {
        self.active_panel
            .as_ref()
            .is_some_and(|p| p.output == output && p.edge == edge && p.focused)
    }
    fn chase(&mut self, output: u32, task: Task<Message>) -> Task<Message> {
        if self.panel_focused(output) {
            if let Some(request) = self.pending_focus.take() {
                request.respond(None);
            }
            if self.input.is_some() {
                return task.chain(
                    iced::widget::operation::focus("generic-input").map(|()| Message::Noop),
                );
            }
            return task.chain(self.focus_widget(output, None));
        }
        task
    }
    fn preview_top(&self) -> bool {
        self.triggers.system_edge == greninja::TriggerEdge::Top
            && self.state.panel.is_none()
            && self.active_panel.is_none()
            && self.state.connection == greninja::ConnectionState::Ready
    }

    fn preview_bottom(&self) -> bool {
        self.triggers.spaces_edge == greninja::TriggerEdge::Bottom
            && self.state.panel.is_none()
            && self.active_panel.is_none()
            && self.state.connection == greninja::ConnectionState::Ready
    }

    fn workspace_label(&self, output: u32) -> edge_hint::Label {
        let Some(surface) = self.state.surfaces.get(&output) else {
            return edge_hint::Label::for_workspace(None, None);
        };
        let output_name = &surface.output.name;
        let active_id = self.state.snapshot.active.get(output_name);
        if let Some(ws) = active_id.and_then(|id| {
            self.state
                .snapshot
                .workspaces
                .iter()
                .find(|w| w.output == *output_name && w.id == *id)
        }) {
            let num = match ws.id {
                greninja::WorkspaceId::Number(n) => Some(n),
                greninja::WorkspaceId::Named(_) => None,
            };
            return edge_hint::Label::for_workspace(num, Some(&ws.name));
        }
        match active_id {
            Some(greninja::WorkspaceId::Number(n)) => {
                edge_hint::Label::for_workspace(Some(*n), None)
            }
            Some(greninja::WorkspaceId::Named(name)) => {
                edge_hint::Label::for_workspace(None, Some(name))
            }
            None => edge_hint::Label::for_workspace(None, None),
        }
    }

    fn sync_hint_surface(&mut self, now: std::time::Instant) -> Task<Message> {
        let desired = match self.hint.visible(now) {
            Some(HintAction::Open { output, side, .. })
                if self.state.surfaces.contains_key(&output) =>
            {
                Some((output, side))
            }
            _ => None,
        };
        match desired {
            Some((output, side)) => {
                if self.hint_window.is_some_and(|(t, _)| t == (output, side)) {
                    return Task::none();
                }
                let mut tasks = Vec::new();
                if let Some((_, old_id)) = self.hint_window.take() {
                    tasks.push(Task::done(Message::RemoveWindow(old_id)));
                }
                let name = self.state.surfaces[&output].output.name.clone();
                let id = window::Id::unique();
                let mut cfg = wayland::hint_surface_for(name, side);
                if let Some(handle) = self.output_handles.get(&output) {
                    cfg.output_option =
                        iced_layershell::reexport::OutputOption::Output(handle.clone());
                }
                self.hint_window = Some(((output, side), id));
                tasks.push(Task::done(Message::NewLayerShell { id, settings: cfg }));
                Task::batch(tasks)
            }
            None => {
                if let Some((_, old_id)) = self.hint_window.take() {
                    Task::done(Message::RemoveWindow(old_id))
                } else {
                    Task::none()
                }
            }
        }
    }

    fn sync_hint(&mut self, now: std::time::Instant) -> Task<Message> {
        let delay = Duration::from_millis(self.triggers.delay_ms);
        let mut action = None;
        let mut touching = false;
        let closed = self.state.panel.is_none() && self.active_panel.is_none();
        if closed {
            if self.triggers.system_edge == greninja::TriggerEdge::Top
                && let Some(arm) = self.state.arm.filter(|a| a.edge == Edge::Top)
            {
                self.clock.now();
                action = Some(HintAction::system_open(
                    arm.output,
                    self.clock.label.clone(),
                ));
                touching = true;
            } else if self.triggers.spaces_edge == greninja::TriggerEdge::Bottom
                && let Some(arm) = self.state.arm.filter(|a| a.edge == Edge::Left)
            {
                action = Some(HintAction::workspace_open(
                    arm.output,
                    self.workspace_label(arm.output),
                ));
                touching = true;
            } else if let Some((name, side)) = self.approach.as_ref()
                && let Some(key) = self.resolve_output(Some(name))
            {
                match side {
                    edge_hint::Side::Top
                        if self.preview_top() && self.state.hold != Some((key, Edge::Top)) =>
                    {
                        self.clock.now();
                        action = Some(HintAction::system_open(key, self.clock.label.clone()));
                    }
                    edge_hint::Side::Bottom
                        if self.preview_bottom() && self.state.hold != Some((key, Edge::Left)) =>
                    {
                        action = Some(HintAction::workspace_open(key, self.workspace_label(key)));
                    }
                    _ => {}
                }
            }
        } else {
            self.approach = None;
        }
        if let Some((key, Edge::Top)) = self.state.panel
            && self.input.is_none()
            && self.state.pending_session.is_none()
            && let Some(distance) = self.dismiss_distance
            && let Some(surface) = self.state.surfaces.get(&key)
        {
            let px = wayland::strip_px_for(self.triggers.strip_px, surface.output.scale) as f32;
            if distance <= edge_hint::RANGE.max(px) {
                action = Some(HintAction::system_close(key));
                touching = distance <= px;
            }
        } else if let Some((key, Edge::Left)) = self.state.panel
            && self.triggers.spaces_edge == greninja::TriggerEdge::Bottom
            && self.input.is_none()
            && self.state.spaces_query.is_empty()
            && let Some(distance) = self.dismiss_distance
            && let Some(surface) = self.state.surfaces.get(&key)
        {
            let px = wayland::strip_px_for(self.triggers.strip_px, surface.output.scale) as f32;
            if distance <= edge_hint::RANGE.max(px) {
                action = Some(HintAction::workspace_close(key));
                touching = distance <= px;
            }
        } else {
            self.dismiss_distance = None;
        }
        let previous = self.hint.contact();
        self.hint
            .update(action.clone(), touching, now, self.design.reduced);
        let surface_task = self.sync_hint_surface(now);
        if action.as_ref().is_some_and(HintAction::is_close)
            && let Some(start) = self.hint.contact()
            && previous != Some(start)
        {
            return Task::batch([
                surface_task,
                Task::perform(tokio::time::sleep(delay), move |_| Message::CloseDue(start)),
            ]);
        }
        surface_task
    }

    fn pointer(&mut self, id: window::Id, event: iced::mouse::Event) -> Task<Message> {
        if self.notif_surface.is_some_and(|(_, win)| win == id) {
            let now = std::time::Instant::now();
            match event {
                iced::mouse::Event::CursorMoved { position } => {
                    self.notifications.swipe_move(position.x, now);
                }
                iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)
                | iced::mouse::Event::CursorLeft => {
                    if let Some((closed_id, reason)) =
                        self.notifications.swipe_end(now, self.design.reduced)
                    {
                        self.notif_dbus.emit_closed(closed_id, reason);
                    }
                    return self.sync_notif_surface();
                }
                _ => {}
            }
            return Task::none();
        }
        if let Some(panel) = self.active_panel.as_mut().filter(|p| p.id == id) {
            match event {
                iced::mouse::Event::CursorMoved { position } => {
                    panel.pointer.on_move(position);
                    if panel.pointer.awake && !self.dragging && panel.size.1 > 0 {
                        if panel.edge == Edge::Top {
                            self.dismiss_distance =
                                Some((panel.size.1 as f32 - position.y).max(0.));
                        } else if panel.edge == Edge::Left
                            && self.triggers.spaces_edge == greninja::TriggerEdge::Bottom
                        {
                            self.dismiss_distance = Some(position.y.max(0.));
                        }
                    }
                }
                iced::mouse::Event::ButtonPressed(_) | iced::mouse::Event::WheelScrolled { .. } => {
                    self.dragging = matches!(event, iced::mouse::Event::ButtonPressed(_));
                    self.dismiss_distance = None;
                    panel.pointer.wake();
                }
                iced::mouse::Event::ButtonReleased(_) => self.dragging = false,
                iced::mouse::Event::CursorLeft => {
                    self.dismiss_distance = None;
                    self.dragging = false;
                }
                _ => {}
            }
        }
        let Some((output, edge)) = self.edge_of(id) else {
            return Task::none();
        };
        match event {
            iced::mouse::Event::CursorEntered
                if !(matches!(edge, Edge::Bottom | Edge::Right) && self.state.panel.is_none()) =>
            {
                self.arm_serial += 1;
                let at = self.arm_serial;
                let task = self.act(Gesture::Enter { output, edge, at });
                if self.state.arm.is_some_and(|arm| arm.at == at) {
                    task.chain(Task::perform(
                        tokio::time::sleep(Duration::from_millis(self.triggers.delay_ms)),
                        move |_| Message::EdgeDue(at),
                    ))
                } else {
                    task
                }
            }
            iced::mouse::Event::CursorLeft => self.act(Gesture::Leave { output, edge }),
            iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)
                if self.state.panel.is_none() && !matches!(edge, Edge::Bottom | Edge::Right) =>
            {
                let task = self.act(Gesture::Click { output, edge });
                if self.state.panel == Some((output, edge)) {
                    self.chase(output, task)
                } else {
                    task
                }
            }
            iced::mouse::Event::WheelScrolled { delta }
                if edge == Edge::Top
                    && self.input.is_none()
                    && self.state.panel == Some((output, Edge::Top)) =>
            {
                let d = match delta {
                    iced::mouse::ScrollDelta::Lines { x, y } => {
                        if x.abs() > 0.01 {
                            x * 96.0
                        } else {
                            y * 96.0
                        }
                    }
                    iced::mouse::ScrollDelta::Pixels { x, y } => {
                        if x.abs() > 0.01 {
                            x
                        } else {
                            y
                        }
                    }
                };
                let max_scroll = self.disks_track(output).max_scroll();
                self.state.disks_scroll = (self.state.disks_scroll - d).clamp(0.0, max_scroll);
                Task::none()
            }
            iced::mouse::Event::WheelScrolled { delta }
                if edge == Edge::Left && self.state.panel == Some((output, Edge::Left)) =>
            {
                let d = match delta {
                    iced::mouse::ScrollDelta::Lines { x, y } => {
                        if x.abs() > 0.01 {
                            x * 96.0
                        } else {
                            y * 96.0
                        }
                    }
                    iced::mouse::ScrollDelta::Pixels { x, y } => {
                        if x.abs() > 0.01 {
                            x
                        } else {
                            y
                        }
                    }
                };
                let max_scroll = self.spaces_track(output).max_scroll();
                self.state.spaces_scroll = (self.state.spaces_scroll - d).clamp(0.0, max_scroll);
                Task::none()
            }
            iced::mouse::Event::WheelScrolled { delta }
                if matches!(edge, Edge::Bottom | Edge::Right)
                    && self.state.panel == Some((output, edge)) =>
            {
                let dy = match delta {
                    iced::mouse::ScrollDelta::Lines { y, .. } => y * 48.0,
                    iced::mouse::ScrollDelta::Pixels { y, .. } => y,
                };
                if let Some(panel) = &mut self.card_panel {
                    panel.update(card_panel::Message::ScrollDelta(dy), self.design.reduced);
                }
                Task::none()
            }
            _ => Task::none(),
        }
    }
    fn panel(&mut self, message: panel::Message) -> Task<Message> {
        match message {
            panel::Message::Select { output, workspace } => {
                self.state.gesture(Gesture::Select { output, workspace });
                self.focus_widget(output, None).chain(self.accessible())
            }
            panel::Message::Activate { output, workspace } => {
                self.state.focused_workspace = Some((output, workspace.clone()));
                self.effects(Event::Activate { output, workspace })
                    .chain(self.accessible())
            }
            panel::Message::SelectMetric(idx) => {
                if idx.is_some() && self.active_panel.as_ref().is_some_and(|p| !p.pointer.awake) {
                    return Task::none();
                }
                self.state.focused_metric = idx;
                Task::none()
            }
            panel::Message::SelectDisk(idx) => {
                if idx.is_some() && self.active_panel.as_ref().is_some_and(|p| !p.pointer.awake) {
                    return Task::none();
                }
                self.state.focused_disk = idx;
                if let Some((output, Edge::Top)) = self.state.panel {
                    let track = self.disks_track(output);
                    self.state.ensure_disks_look_ahead(&track);
                }
                Task::none()
            }
            panel::Message::MountDisk(mount) => {
                let source = Arc::clone(&self.metrics_source);
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            if let Err(err) = system::trigger_automount(&mount) {
                                eprintln!("{err}");
                            }
                            source.invalidate_disks();
                            source.sample()
                        })
                        .await
                        .ok()
                    },
                    |sample| sample.map_or(Message::Noop, Message::MetricsSample),
                )
            }
            panel::Message::ClearSpacesQuery => {
                self.state.spaces_query.clear();
                self.state.spaces_scroll = 0.0;
                if let Some((output, Edge::Left)) = self.state.panel {
                    return self.focus_widget(output, None);
                }
                Task::none()
            }
            panel::Message::Hover { action, over } => {
                if over && self.active_panel.as_ref().is_some_and(|p| !p.pointer.awake) {
                    return Task::none();
                }
                self.motion.hover(action, over, self.design.reduced);
                Task::none()
            }
            panel::Message::SetVolume(volume) => {
                self.metrics.audio.volume = volume.min(100);
                let exec = Arc::clone(&self.executor);
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || exec.set_volume(volume))
                            .await
                            .unwrap_or_else(|e| Err(e.to_string()))
                    },
                    Message::AudioResult,
                )
            }
            panel::Message::ToggleMute => {
                if !self.design.reduced {
                    self.motion.tick_icon(panel::Action::Mute);
                }
                self.metrics.audio.muted = !self.metrics.audio.muted;
                let exec = Arc::clone(&self.executor);
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || exec.toggle_mute())
                            .await
                            .unwrap_or_else(|e| Err(e.to_string()))
                    },
                    Message::AudioResult,
                )
                .chain(self.accessible())
            }
            panel::Message::Session(action) => {
                if self.session_busy || self.input.is_some() {
                    return Task::none();
                }
                let Some((output, Edge::Top)) = self.state.panel else {
                    return Task::none();
                };
                if self
                    .state
                    .activate_session(output, action, self.armed_at.elapsed())
                {
                    return self.run_session_action(action);
                }
                self.armed_at = std::time::Instant::now();

                let id = action.control_id();
                iced::widget::operation::focus(id)
                    .map(|()| Message::Noop)
                    .chain(self.accessible())
            }
            panel::Message::SessionCancel => {
                self.state.pending_session = None;
                self.state.session_error = None;
                self.accessible()
            }
            panel::Message::Transport(action) => {
                self.motion.transport_requested(action);
                self.state.pending_session = None;
                let Some(player) = self.player.clone() else {
                    return Task::none();
                };
                Task::perform(
                    async move { player.send(action).await.map_err(|e| e.to_string()) },
                    Message::MediaResult,
                )
            }
            panel::Message::InputChanged(value) => {
                if let Some((_, text)) = &mut self.input {
                    if !self.design.reduced {
                        self.motion.mark_input(text, &value);
                    }
                    *text = value
                }
                Task::none()
            }
            panel::Message::Submit if self.composing => Task::none(),
            panel::Message::Submit => {
                if let Some((request, value)) = self.input.take() {
                    if let Command::Input {
                        title, placeholder, ..
                    } = &request.command
                    {
                        self.closing_input =
                            Some((title.clone(), placeholder.clone(), value.clone()));
                    }
                    request.respond_value(serde_json::json!({"value":value}));
                    return self.act(Gesture::Dismiss);
                }
                Task::none()
            }
        }
    }
    fn run_session_action(&mut self, action: SessionAction) -> Task<Message> {
        self.session_busy = true;
        let exec = Arc::clone(&self.executor);

        let run = Task::perform(
            async move {
                tokio::task::spawn_blocking(move || exec.run_session(action).map(|()| action))
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
            },
            Message::SessionResult,
        );
        run.chain(self.accessible())
    }
    fn is_overlay_window(&self, id: window::Id) -> bool {
        self.hint_window.is_some_and(|(_, win)| win == id)
            || self.osd_surface.is_some_and(|(_, win)| win == id)
            || self.notif_surface.is_some_and(|(_, win)| win == id)
    }
    fn sync_osd_surface(
        &mut self,
        preferred_output: Option<u32>,
        now: std::time::Instant,
    ) -> Task<Message> {
        self.loading
            .retain(|_, sessions| sessions.loader().visible(now, self.design.reduced));
        if preferred_output.is_some() {
            self.osd_output = preferred_output;
        }
        let desired = if self.osd.is_visible() {
            let target = self
                .osd_output
                .filter(|k| self.state.surfaces.contains_key(k))
                .or_else(|| self.resolve_output(None));
            self.osd_output = target;
            target
        } else {
            self.osd_output = None;
            self.loading
                .iter()
                .find(|(k, s)| {
                    self.state.surfaces.contains_key(k)
                        && s.loader().visible(now, self.design.reduced)
                })
                .map(|(&k, _)| k)
        };
        match desired {
            Some(target) => {
                if self.osd_surface.is_some_and(|(o, _)| o == target) {
                    return Task::none();
                }
                let mut tasks = Vec::new();
                if let Some((_, old_id)) = self.osd_surface.take() {
                    tasks.push(Task::done(Message::RemoveWindow(old_id)));
                }
                let name = self.state.surfaces[&target].output.name.clone();
                let osd_id = window::Id::unique();
                let mut osd_cfg = wayland::osd_surface(name);
                if let Some(handle) = self.output_handles.get(&target) {
                    osd_cfg.output_option =
                        iced_layershell::reexport::OutputOption::Output(handle.clone());
                }
                self.osd_surface = Some((target, osd_id));
                tasks.push(Task::done(Message::NewLayerShell {
                    id: osd_id,
                    settings: osd_cfg,
                }));
                Task::batch(tasks)
            }
            None => {
                if let Some((_, old_id)) = self.osd_surface.take() {
                    Task::done(Message::RemoveWindow(old_id))
                } else {
                    Task::none()
                }
            }
        }
    }
    fn sync_notif_surface(&mut self) -> Task<Message> {
        if !self.notifications.is_overlay_visible() {
            self.notif_output = None;
            self.notif_input_region = None;
            if let Some((_, old_id)) = self.notif_surface.take() {
                return Task::done(Message::RemoveWindow(old_id));
            }
            return Task::none();
        }
        let Some(target) = self.resolve_output(None) else {
            return Task::none();
        };
        self.notif_output = Some(target);
        let h = self.notifications.overlay_input_height();
        if let Some((o, id)) = self.notif_surface
            && o == target
        {
            if self.notif_input_region == Some((id, h)) {
                return Task::none();
            }
            self.notif_input_region = Some((id, h));
            let callback = iced_layershell::actions::ActionCallback::new(move |region| {
                if h > 0 {
                    region.add(0, 0, notifications::NOTIF_SURFACE_WIDTH as i32, h);
                }
            });
            return Task::done(Message::SetInputRegion { id, callback });
        }
        let mut tasks = Vec::new();
        if let Some((_, old_id)) = self.notif_surface.take() {
            tasks.push(Task::done(Message::RemoveWindow(old_id)));
        }
        self.notif_input_region = None;
        let name = self.state.surfaces[&target].output.name.clone();
        let notif_id = window::Id::unique();
        let mut notif_cfg = wayland::notifications_surface(name);
        if let Some(handle) = self.output_handles.get(&target) {
            notif_cfg.output_option =
                iced_layershell::reexport::OutputOption::Output(handle.clone());
        }
        self.notif_surface = Some((target, notif_id));
        tasks.push(Task::done(Message::NewLayerShell {
            id: notif_id,
            settings: notif_cfg,
        }));
        Task::batch(tasks)
    }
    fn update(&mut self, message: Message) -> Task<Message> {
        if matches!(message, Message::SessionResult(_)) {
            self.session_busy = false;
        }
        if matches!(
            &message,
            Message::Panel(panel::Message::ToggleMute | panel::Message::SetVolume(_))
        ) {
            self.state.pending_session = None;
        }
        let now = match &message {
            Message::Frame(instant) => {
                self.perf.frame(*instant);
                *instant
            }
            _ => std::time::Instant::now(),
        };
        // Frame timestamps can belong to a different surface and arrive
        // after a newer input event. Sample hover at its actual event time.
        if matches!(
            message,
            Message::Panel(
                panel::Message::Hover { .. }
                    | panel::Message::SelectMetric(_)
                    | panel::Message::SelectDisk(_)
                    | panel::Message::InputChanged(_)
                    | panel::Message::ToggleMute
            ) | Message::Player(_)
                | Message::Buttons(_)
        ) {
            self.motion.sync(&self.state, self.design.reduced, now);
        }
        let inspect_focus = self.state.pending_session.is_some()
            && matches!(
                message,
                Message::Native(_, iced::Event::Mouse(iced::mouse::Event::ButtonPressed(_)))
            );
        let task = self.dispatch(message);
        let task = if inspect_focus {
            task.chain(self.accessible())
        } else {
            task
        };
        if !matches!(self.state.panel, Some((_, Edge::Top))) {
            self.player = None;
            if let Some((request, value)) = self.input.take() {
                if let Command::Input {
                    title, placeholder, ..
                } = &request.command
                {
                    self.closing_input = Some((title.clone(), placeholder.clone(), value));
                }
                request.respond_value(serde_json::json!({"cancelled":true}));
            }
        } else if self.input.is_none() {
            self.closing_input = None;
        }
        let task = if self.state.expire_session(self.armed_at.elapsed()) {
            task.chain(self.accessible())
        } else {
            task
        };
        self.motion.sync(&self.state, self.design.reduced, now);
        let mut extra = vec![task];
        if self.state.panel.is_none()
            && !matches!(self.motion.visible(), Some((_, Edge::Bottom | Edge::Right)))
        {
            self.active_external_panel = None;
            self.card_panel = None;
        }
        if self.state.panel.is_none()
            && self.motion.visible().is_none()
            && let Some(panel) = self.active_panel.take()
        {
            self.closing_input = None;
            extra.push(Task::done(Message::RemoveWindow(panel.id)));
        }
        if let Some(card) = &mut self.card_panel {
            card.motion.tick(now, self.design.reduced);
        }
        let osd_hidden = self.osd.tick(now, self.design.reduced);
        let closed_notifs = self.notifications.tick_frame(now, self.design.reduced);
        for (closed_id, reason) in &closed_notifs {
            self.notif_dbus.emit_closed(*closed_id, *reason);
        }
        if osd_hidden || (self.osd_surface.is_some() && !self.osd.is_visible()) {
            extra.push(self.sync_osd_surface(None, now));
        }
        if !closed_notifs.is_empty() {
            extra.push(self.sync_notif_surface());
        }
        self.ipc.set_track_titles(matches!(
            self.state.panel,
            Some((_, Edge::Left | Edge::Bottom))
        ));
        extra.push(self.sync_hint(now));
        Task::batch(extra)
    }

    fn dispatch(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Outputs(Ok(outputs)) => {
                self.output_handles = outputs.iter().map(|o| (o.key, o.handle.clone())).collect();
                let task = self.effects(Event::Outputs(
                    outputs
                        .into_iter()
                        .map(|o| Output {
                            key: o.key,
                            name: o.name,
                            scale: o.scale,
                        })
                        .collect(),
                ));
                if self.pending_focus.as_ref().is_some_and(|request|matches!(&request.command,Command::Focus(name) if !self.state.surfaces.values().any(|s| &s.output.name==name))) && let Some(request)=self.pending_focus.take(){request.respond(Some("output-unavailable"));}
                let now = std::time::Instant::now();
                let osd_sync = self.sync_osd_surface(None, now);
                let notif_sync = self.sync_notif_surface();
                Task::batch([task, osd_sync, notif_sync]).chain(self.accessible())
            }
            Message::Outputs(Err(error)) => {
                self.fatal.store(true, Ordering::SeqCst);
                eprintln!("Affichage indisponible : {error}");
                self.effects(Event::Quit).chain(iced::exit())
            }
            Message::Tick => {
                if self.clock.now() {
                    return self.accessible();
                }
                Task::none()
            }
            Message::Control(ControlEvent::LoadingStarted { serial, label }) => {
                let now = std::time::Instant::now();
                if let Some(key) = self.resolve_output(None) {
                    self.loading
                        .entry(key)
                        .or_default()
                        .start(serial, label, now);
                }
                self.sync_osd_surface(None, now)
            }
            Message::Control(ControlEvent::LoadingEnded(serial)) => {
                let now = std::time::Instant::now();
                for sessions in self.loading.values_mut() {
                    sessions.end(serial, now);
                }
                let mount = self.sync_osd_surface(None, now);
                if !self.design.reduced
                    && self
                        .loading
                        .values()
                        .any(|sessions| sessions.loader().visible(now, false))
                {
                    self.loading_cleanup_serial += 1;
                    let cleanup_serial = self.loading_cleanup_serial;
                    let delay_ms = (greninja::loader::EXIT * 1000.0).ceil() as u64 + 32;
                    return Task::batch([
                        mount,
                        Task::perform(
                            tokio::time::sleep(Duration::from_millis(delay_ms)),
                            move |_| Message::LoadingCleanup(cleanup_serial),
                        ),
                    ]);
                }
                mount
            }
            Message::LoadingCleanup(serial) => {
                if serial == self.loading_cleanup_serial {
                    self.sync_osd_surface(None, std::time::Instant::now())
                } else {
                    Task::none()
                }
            }
            Message::Control(ControlEvent::Request(request)) => {
                match request.command {
                    Command::Quit => request.respond(None),
                    Command::Spaces(ref name)
                    | Command::System(ref name)
                    | Command::Launcher(ref name) => {
                        let edge = match request.command {
                            Command::Spaces(_) => Edge::Left,
                            Command::System(_) => Edge::Top,
                            Command::Launcher(_) => Edge::Bottom,
                            _ => unreachable!(),
                        };
                        let output = self.resolve_output(name.as_deref());
                        let Some(output) = output else {
                            request.respond(Some("output-unavailable"));
                            return Task::none();
                        };
                        request.respond(None);
                        if self.state.panel == Some((output, edge)) {
                            return self.act(Gesture::Dismiss);
                        }
                        self.card_activate_serial += 1;
                        let task = self.act(Gesture::Open { output, edge });
                        return self.chase(output, task);
                    }
                    Command::ExternalPanel { ref id, ref output } => {
                        let output_key = self.resolve_output(output.as_deref());
                        let Some(output_key) = output_key else {
                            request.respond(Some("output-unavailable"));
                            return Task::none();
                        };
                        if let Some(path) = launcher::default_panels_config_path()
                            && let Ok(configs) = launcher::load_panels_config(&path)
                        {
                            self.external_panels = configs;
                        }
                        self.active_external_panel = id.as_ref().and_then(|wanted| {
                            self.external_panels
                                .iter()
                                .find(|p| &p.id == wanted)
                                .cloned()
                        });
                        request.respond(None);
                        self.card_activate_serial += 1;
                        let task = self.act(Gesture::Open {
                            output: output_key,
                            edge: Edge::Right,
                        });
                        return self.chase(output_key, task);
                    }
                    Command::Input { ref output, .. } => {
                        let Some(output) = self.resolve_output(output.as_deref()) else {
                            request.respond(Some("output-unavailable"));
                            return Task::none();
                        };
                        self.card_activate_serial += 1;
                        self.cancel_pending_picker();

                        self.composing = false;
                        if let Some((old, _)) = self.input.replace((request, String::new())) {
                            old.respond_value(serde_json::json!({"cancelled":true}));
                        }
                        self.state.pending_session = None;
                        self.state.session_error = None;
                        let task = self.act(Gesture::Open {
                            output,
                            edge: Edge::Top,
                        });
                        return self.chase(output, task);
                    }
                    Command::Picker {
                        ref output,
                        ref spec,
                    } => {
                        let output_key = self.resolve_output(output.as_deref());
                        let Some(output_key) = output_key else {
                            request.respond(Some("output-unavailable"));
                            return Task::none();
                        };
                        let Some(spec_str) = spec.as_deref() else {
                            request.respond(Some("invalid-request"));
                            return Task::none();
                        };
                        let parsed = match CardPanelSpec::from_json(spec_str.as_bytes()) {
                            Ok(mut s) => {
                                if s.host_label == "GRENINJA" {
                                    s.host_label = self.host_label_for(output_key);
                                }
                                s
                            }
                            Err(_) => {
                                request.respond(Some("invalid-request"));
                                return Task::none();
                            }
                        };
                        self.card_activate_serial += 1;
                        self.cancel_pending_picker();
                        let now = std::time::Instant::now();
                        let mut panel_state = CardPanelState::new(parsed);
                        panel_state.open(panel_state.spec.clone(), now, self.design.reduced);
                        self.card_panel = Some(panel_state);
                        self.pending_picker = Some(request);
                        let task = self.act(Gesture::Open {
                            output: output_key,
                            edge: Edge::Right,
                        });
                        return self.chase(output_key, task);
                    }
                    Command::Focus(ref name) => {
                        let output = self
                            .state
                            .surfaces
                            .iter()
                            .find(|(_, s)| &s.output.name == name)
                            .map(|(key, _)| *key);
                        let Some(output) = output else {
                            request.respond(Some("output-unavailable"));
                            return Task::none();
                        };
                        if !self.state.available(output) {
                            request.respond(Some("navigation-unavailable"));
                            return Task::none();
                        }
                        if let Some(previous) = self.pending_focus.replace(request) {
                            previous.respond(Some("focus-failed"));
                        }
                        return self.open_spaces(output);
                    }
                    Command::Osd {
                        kind,
                        value,
                        muted,
                        ref subtitle,
                        ref output,
                    } => {
                        let output_key = self.resolve_output(output.as_deref());
                        if output.is_some() && output_key.is_none() {
                            request.respond(Some("output-unavailable"));
                            return Task::none();
                        }
                        let now = std::time::Instant::now();
                        let serial = self.osd.trigger(
                            OsdEvent {
                                kind,
                                value,
                                muted,
                                subtitle: subtitle.clone(),
                            },
                            now,
                            self.design.reduced,
                        );
                        request.respond(None);
                        let mount = self.sync_osd_surface(output_key, now);
                        let timer = Task::perform(
                            tokio::time::sleep(Duration::from_millis(osd::OSD_TIMEOUT_MS)),
                            move |_| Message::OsdExpire(serial),
                        );
                        return Task::batch([mount, timer]);
                    }
                    Command::Notify {
                        ref title,
                        ref body,
                        ref app,
                        urgency,
                        ref actions,
                        timeout_ms,
                    } => {
                        let parsed_actions = actions
                            .iter()
                            .enumerate()
                            .map(|(idx, (k, l))| {
                                let lower = k.to_ascii_lowercase();
                                let is_dismiss = matches!(
                                    lower.as_str(),
                                    "dismiss" | "ignore" | "cancel" | "close"
                                );
                                NotifAction {
                                    key: k.clone(),
                                    label: l.clone(),
                                    primary: idx == 0 && !is_dismiss,
                                }
                            })
                            .collect();
                        let incoming = IncomingNotification {
                            app_name: app.clone().unwrap_or_else(|| "greninja".into()),
                            summary: title.clone(),
                            body: body.clone(),
                            actions: parsed_actions,
                            urgency,
                            expire_timeout_ms: timeout_ms,
                            ..IncomingNotification::default()
                        };
                        let (id, evicted) = self
                            .notifications
                            .notify(incoming, std::time::Instant::now());
                        for (evicted_id, reason) in evicted {
                            self.notif_dbus.emit_closed(evicted_id, reason);
                        }
                        request.respond_value(serde_json::json!({"ok": true, "id": id}));
                        return self.sync_notif_surface();
                    }
                    Command::Dnd(enabled) => {
                        match enabled {
                            Some(val) => self.notifications.set_dnd(val),
                            None => self.notifications.toggle_dnd(),
                        }
                        request.respond_value(
                            serde_json::json!({"ok": true, "dnd": self.notifications.dnd}),
                        );
                        return self.sync_notif_surface();
                    }
                    _ => request.respond(Some("invalid-request")),
                }
                Task::none()
            }
            Message::Control(ControlEvent::Stopped) | Message::Quit => {
                self.effects(Event::Quit).chain(iced::exit())
            }
            Message::Native(id, iced::Event::InputMethod(event)) => {
                if self.input.is_some() && self.active_panel.as_ref().is_some_and(|p| p.id == id) {
                    self.composing = matches!(event,iced::advanced::input_method::Event::Preedit(ref value,_) if !value.is_empty());
                }
                Task::none()
            }
            Message::Native(id, iced::Event::Window(event)) => {
                if self.is_overlay_window(id) {
                    if matches!(event, window::Event::Opened { .. })
                        && self.notif_surface.is_some_and(|(_, win)| win == id)
                    {
                        return self.sync_notif_surface();
                    }
                    return Task::none();
                }
                if matches!(event, window::Event::Opened { .. }) && self.edge_of(id).is_none() {
                    return Task::done(Message::RemoveWindow(id));
                }
                let Some((key, edge)) = self.edge_of(id) else {
                    return self.accessible();
                };
                match event {
                    window::Event::Opened { size, .. } => {
                        if let Some(panel) = self.active_panel.as_mut().filter(|p| p.id == id) {
                            panel.size = (size.width.ceil() as i32, size.height.ceil() as i32);
                            let opened_edge = panel.edge;
                            let now = std::time::Instant::now();
                            self.perf.panel_opened(opened_edge);
                            self.motion.restart_opening(now);
                            if let Some(card) = &mut self.card_panel {
                                card.motion.restart_opening(now, self.design.reduced);
                            }
                        } else if self.is_strip_window(id) {
                            self.state
                                .apply(Event::SurfaceReady(key), bar::height(&self.design));
                        }
                    }
                    window::Event::Resized(size) => {
                        if let Some(panel) = self.active_panel.as_mut().filter(|p| p.id == id) {
                            panel.size = (size.width.ceil() as i32, size.height.ceil() as i32);
                        }
                        return Task::none();
                    }
                    window::Event::Focused | window::Event::Unfocused => {
                        let focused = matches!(event, window::Event::Focused);
                        if self.is_strip_window(id) {
                            if focused {
                                return Task::done(Message::KeyboardInteractivityChange {
                                    id,
                                    keyboard_interactivity:
                                        iced_layershell::reexport::KeyboardInteractivity::None,
                                });
                            }
                            return Task::none();
                        }
                        let Some(panel) = self.active_panel.as_mut().filter(|p| p.id == id) else {
                            return Task::none();
                        };
                        let was_focused = panel.focused;
                        panel.focused = focused;
                        panel.bridge.focus(focused);
                        let panel_window = self.state.panel == Some((key, edge));
                        if focused && panel_window && self.state.engaged == Some(key) {
                            if let Some(request) = self.pending_focus.take() {
                                request.respond(None);
                            }
                            if edge == Edge::Top && self.input.is_some() {
                                return iced::widget::operation::focus("generic-input")
                                    .map(|()| Message::Noop);
                            }
                            if edge == Edge::Left {
                                return self.focus_widget(key, None);
                            }
                            return self.accessible();
                        }
                        if !focused && was_focused && panel_window {
                            self.cancel_pending_picker();
                            return self.act(Gesture::Dismiss).chain(self.accessible());
                        }
                        if focused && !panel_window {
                            return Task::done(Message::KeyboardInteractivityChange {
                                id,
                                keyboard_interactivity:
                                    iced_layershell::reexport::KeyboardInteractivity::None,
                            });
                        }
                    }
                    _ => {}
                }
                self.accessible()
            }
            Message::Buttons(buttons) => {
                let focused = |id: &str| {
                    buttons.iter().any(|b| {
                        b.focused && b.id == iced::advanced::widget::Id::from(id.to_string())
                    })
                };
                if matches!(self.state.panel, Some((_, Edge::Top))) {
                    self.motion.focus_control(
                        [
                            (panel::Action::Mute, "audio-mute"),
                            (panel::Action::Lock, "session-lock"),
                            (panel::Action::Reboot, "session-reboot"),
                            (panel::Action::PowerOff, "session-poweroff"),
                            (panel::Action::MediaPrevious, "media-prev"),
                            (panel::Action::MediaToggle, "media-toggle"),
                            (panel::Action::MediaNext, "media-next"),
                        ]
                        .into_iter()
                        .find(|(_, id)| focused(id))
                        .map(|(action, _)| action),
                        self.design.reduced,
                    );
                    if self
                        .state
                        .pending_session
                        .is_some_and(|(_, pending)| !focused(pending.control_id()))
                    {
                        self.state.pending_session = None;
                    }
                }
                if let Some(panel) = self.active_panel.as_ref()
                    && let Some(surface) = self.state.surfaces.get(&panel.output)
                {
                    let key = panel.output;
                    let name = &surface.output.name;
                    match panel.edge {
                        Edge::Left => {
                            let allowed: Vec<_> = self
                                .state
                                .snapshot
                                .workspaces
                                .iter()
                                .map(|w| {
                                    iced::advanced::widget::Id::from(bar::control_id(key, &w.id))
                                })
                                .collect();
                            let mut texts = vec![self.clock.label.clone()];
                            if !self.state.available(key) {
                                texts.push("Espaces indisponibles".into());
                            }
                            if let Some(error) = &self.state.diagnostic {
                                texts.push(error.clone());
                            }
                            panel.bridge.describe(format!("Espaces — {name}"), texts);
                            let selected = self
                                .state
                                .snapshot
                                .active
                                .get(name)
                                .map(|id| {
                                    iced::advanced::widget::Id::from(bar::control_id(key, id))
                                })
                                .into_iter()
                                .collect();
                            panel.bridge.select(selected);
                            panel.bridge.update(
                                buttons
                                    .iter()
                                    .filter(|b| allowed.contains(&b.id))
                                    .cloned()
                                    .collect(),
                            );
                        }
                        Edge::Top => {
                            let open = self.state.panel == Some((key, Edge::Top));
                            let allowed = [
                                "audio-mute",
                                "session-lock",
                                "session-reboot",
                                "session-poweroff",
                                "session-cancel",
                                "media-prev",
                                "media-next",
                                "media-toggle",
                            ]
                            .into_iter()
                            .map(iced::advanced::widget::Id::from)
                            .collect::<Vec<_>>();
                            let description = if let Some((request, _)) = &self.input
                                && let Command::Input {
                                    title, placeholder, ..
                                } = &request.command
                            {
                                (
                                    format!("Saisie — {name}"),
                                    vec![title.clone(), placeholder.clone()],
                                )
                            } else {
                                (
                                    format!("Système — {name}"),
                                    vec![self.clock.label.clone(), self.clock.date.clone()],
                                )
                            };
                            panel.bridge.describe(description.0, description.1);
                            panel.bridge.update(
                                buttons
                                    .iter()
                                    .filter(|button| open && allowed.contains(&button.id))
                                    .cloned()
                                    .collect(),
                            );
                        }
                        Edge::Bottom | Edge::Right => {}
                    }
                }
                Task::none()
            }
            Message::Ipc(event) => {
                let event = match event {
                    IpcEvent::Snapshot(s) => Event::Snapshot(s),
                    IpcEvent::Syncing => Event::Syncing,
                    IpcEvent::Lost(e) => Event::IpcLost(e),
                    IpcEvent::Rejected(e) => Event::Rejected(e),
                };
                let was_ready = self.state.connection == greninja::ConnectionState::Ready;
                let is_snapshot = matches!(event, Event::Snapshot(_));
                let lost = matches!(event, Event::IpcLost(_));
                let task = self.effects(event);
                let notif_sync = if is_snapshot && self.notifications.is_overlay_visible() {
                    self.sync_notif_surface()
                } else {
                    Task::none()
                };
                let task = task.chain(notif_sync);
                let release = if lost {
                    let had_focus_request = self.pending_focus.take().map(|request| {
                        request.respond(Some("navigation-unavailable"));
                    });
                    if had_focus_request.is_some()
                        || (was_ready && matches!(self.state.panel, Some((_, Edge::Left))))
                    {
                        self.act(Gesture::Dismiss)
                    } else {
                        Task::none()
                    }
                } else {
                    Task::none()
                };
                Task::batch([task, release]).chain(self.accessible())
            }
            Message::Bar(bar::Message::Activate { output, workspace }) => {
                self.state.focused_workspace = Some((output, workspace.clone()));
                self.effects(Event::Activate { output, workspace })
                    .chain(self.accessible())
            }
            Message::Accessible(output, request) => {
                let Some(panel) = self.active_panel.as_ref().filter(|p| p.output == output) else {
                    return Task::none();
                };
                let Some(target) = panel.bridge.target(&request) else {
                    return Task::none();
                };
                if panel.edge == Edge::Top {
                    return greninja::accessibility::request(
                        target,
                        match request.action {
                            NativeAction::Click => greninja::accessibility::Action::Activate,
                            NativeAction::Focus => greninja::accessibility::Action::Focus,
                            _ => return Task::none(),
                        },
                    )
                    .map(|()| Message::Noop)
                    .chain(self.accessible());
                }
                if !self.state.available(output) {
                    return Task::none();
                }
                let Some(workspace) = self
                    .state
                    .snapshot
                    .workspaces
                    .iter()
                    .find(|w| {
                        target == iced::advanced::widget::Id::from(bar::control_id(output, &w.id))
                    })
                    .map(|w| w.id.clone())
                else {
                    return Task::none();
                };
                match request.action {
                    NativeAction::Click => self
                        .effects(Event::Activate { output, workspace })
                        .chain(self.accessible()),
                    NativeAction::Focus => {
                        self.state.focused_workspace = Some((output, workspace.clone()));
                        self.open_spaces(output)
                    }
                    _ => Task::none(),
                }
            }
            Message::Control(ControlEvent::Cancel(serial)) => {
                if self
                    .pending_focus
                    .as_ref()
                    .is_some_and(|r| r.serial == serial)
                {
                    self.pending_focus = None;
                    return self.act(Gesture::Dismiss);
                }
                Task::none()
            }
            Message::FocusExpired(epoch) => {
                if epoch == self.focus_epoch
                    && self.pending_focus.is_some()
                    && self
                        .state
                        .engaged
                        .is_some_and(|key| !self.panel_focused(key))
                {
                    if let Some(request) = self.pending_focus.take() {
                        request.respond(Some("focus-failed"));
                    }
                    return self.act(Gesture::Dismiss);
                }
                Task::none()
            }
            Message::ActivationExpired(serial) => {
                if serial == self.activation_serial && self.state.pending.is_some() {
                    return self
                        .effects(Event::Rejected("Activation non confirmée".into()))
                        .chain(self.accessible());
                }
                Task::none()
            }
            Message::Native(
                id,
                iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                    key,
                    modifiers,
                    text,
                    repeat,
                    ..
                }),
            ) => {
                let is_escape = matches!(
                    key,
                    iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape)
                );
                let Some((output, edge)) = self.state.panel else {
                    return Task::none();
                };
                if let Some(panel) = self.active_panel.as_mut() {
                    self.dismiss_distance = None;
                    panel.pointer.sleep();
                }
                if edge == Edge::Top && self.input.is_some() && self.composing {
                    return Task::none();
                }
                if edge == Edge::Top && !is_escape {
                    if self.input.is_some() {
                        return Task::none();
                    }
                    use iced::keyboard::{Key, key::Named};
                    match &key {
                        Key::Named(Named::Tab) => {
                            self.state.pending_session = None;
                            let task = if modifiers.shift() {
                                iced::widget::operation::focus_previous()
                            } else {
                                iced::widget::operation::focus_next()
                            };
                            return task.map(|()| Message::Noop).chain(self.accessible());
                        }
                        Key::Named(Named::ArrowRight) if !self.metrics.disks.is_empty() => {
                            let max_idx = self.metrics.disks.len() - 1;
                            let next = match self.state.focused_disk {
                                None => 1.min(max_idx),
                                Some(i) => (i + 1).min(max_idx),
                            };
                            self.state.focused_disk = Some(next);
                            let track = self.disks_track(output);
                            self.state.ensure_disks_look_ahead(&track);
                            return Task::none();
                        }
                        Key::Named(Named::ArrowLeft) if !self.metrics.disks.is_empty() => {
                            let prev = match self.state.focused_disk {
                                None | Some(0) => 0,
                                Some(i) => i - 1,
                            };
                            self.state.focused_disk = Some(prev);
                            let track = self.disks_track(output);
                            self.state.ensure_disks_look_ahead(&track);
                            return Task::none();
                        }
                        Key::Named(Named::Space) if !modifiers.control() && !modifiers.alt() => {
                            if self
                                .player
                                .as_ref()
                                .is_some_and(|p| p.enabled(greninja::media::Transport::Toggle))
                            {
                                return self.panel(panel::Message::Transport(
                                    greninja::media::Transport::Toggle,
                                ));
                            }
                        }
                        Key::Character(c)
                            if (c.as_str() == "m" || c.as_str() == "M")
                                && !modifiers.control()
                                && !modifiers.alt()
                                && self.metrics.audio.available =>
                        {
                            return self.panel(panel::Message::ToggleMute);
                        }
                        _ => {}
                    }
                }
                if matches!(edge, Edge::Bottom | Edge::Right) {
                    if let Some(card) = &mut self.card_panel {
                        let outcome =
                            card.handle_key(&key, modifiers, text.as_deref(), self.design.reduced);
                        return self.handle_card_outcome(outcome);
                    }
                    if is_escape {
                        self.cancel_pending_picker();
                        return self.act(Gesture::Dismiss).chain(self.accessible());
                    }
                    return Task::none();
                }
                if is_escape {
                    if edge == Edge::Left && !self.state.spaces_query.trim().is_empty() {
                        self.state.spaces_query.clear();
                        self.state.spaces_scroll = 0.0;
                        return self.focus_widget(output, None);
                    }
                    if self.state.pending_session.is_some() || self.state.session_error.is_some() {
                        self.state.pending_session = None;
                        self.state.session_error = None;
                        return self.accessible();
                    }
                    return self.act(Gesture::Dismiss).chain(self.accessible());
                }
                if edge == Edge::Left {
                    use iced::keyboard::{Key, key::Named};
                    if modifiers.control() && !modifiers.alt() && !modifiers.logo() {
                        return match key.as_ref() {
                            Key::Character("j" | "J") => self.focus_widget(output, Some(true)),
                            Key::Character("k" | "K") => self.focus_widget(output, Some(false)),
                            _ => Task::none(),
                        };
                    }
                    if modifiers.alt() || modifiers.logo() {
                        return Task::none();
                    }
                    match key {
                        Key::Named(Named::Tab) => {
                            return self.focus_widget(output, Some(!modifiers.shift()));
                        }
                        Key::Named(Named::ArrowRight) => {
                            return self.focus_widget(output, Some(true));
                        }
                        Key::Named(Named::ArrowLeft) => {
                            return self.focus_widget(output, Some(false));
                        }
                        Key::Named(Named::Enter) => {
                            let target = self
                                .state
                                .focused_workspace
                                .as_ref()
                                .filter(|(k, _)| *k == output)
                                .map(|(_, id)| id.clone())
                                .or_else(|| {
                                    self.state
                                        .filtered_workspaces(output)
                                        .first()
                                        .map(|w| w.id.clone())
                                });
                            if let Some(workspace) = target {
                                let act = self.effects(Event::Activate { output, workspace });
                                let ensure_close = if self.state.panel.is_some() {
                                    self.act(Gesture::Dismiss)
                                } else {
                                    Task::none()
                                };
                                return Task::batch([act, ensure_close]).chain(self.accessible());
                            }
                            return Task::none();
                        }
                        Key::Named(Named::Backspace) => {
                            if self.state.spaces_query.pop().is_some() {
                                self.state.spaces_scroll = 0.0;
                                return self.focus_widget(output, None);
                            }
                            return Task::none();
                        }
                        Key::Named(Named::Space) => {
                            self.state.spaces_query.push(' ');
                            self.state.spaces_scroll = 0.0;
                            return self.focus_widget(output, None);
                        }
                        _ => {
                            if let Some(txt) = text.as_deref() {
                                let mut pushed = false;
                                for ch in txt.chars() {
                                    if !ch.is_control() {
                                        self.state.spaces_query.push(ch);
                                        pushed = true;
                                    }
                                }
                                if pushed {
                                    self.state.spaces_scroll = 0.0;
                                    return self.focus_widget(output, None);
                                }
                            }
                            return Task::none();
                        }
                    }
                }
                if self.edge_of(id) != Some((output, edge))
                    || self.state.engaged != Some(output)
                    || !self.window_focused(output, edge)
                {
                    return Task::none();
                }
                match bar::navigation(&key, modifiers, repeat) {
                    Some(bar::Navigation::Release) => self.act(Gesture::Dismiss),
                    _ => Task::none(),
                }
            }
            Message::Native(id, iced::Event::Mouse(event)) => self.pointer(id, event),
            Message::Approach(hit) => {
                self.approach = hit;
                if let Some((hold_output, hold_edge)) = self.state.hold {
                    let hold_side = match hold_edge {
                        Edge::Top if self.triggers.system_edge == greninja::TriggerEdge::Top => {
                            Some(edge_hint::Side::Top)
                        }
                        Edge::Left
                            if self.triggers.spaces_edge == greninja::TriggerEdge::Bottom =>
                        {
                            Some(edge_hint::Side::Bottom)
                        }
                        _ => None,
                    };
                    if let Some(side) = hold_side {
                        let still_in_zone = self.approach.as_ref().is_some_and(|(name, s)| {
                            *s == side && self.resolve_output(Some(name)) == Some(hold_output)
                        });
                        if !still_in_zone {
                            self.state.hold = None;
                        }
                    }
                }
                Task::none()
            }
            Message::CloseDue(start) => {
                if self.hint.contact() == Some(start)
                    && self
                        .hint
                        .visible(std::time::Instant::now())
                        .as_ref()
                        .is_some_and(HintAction::is_close)
                {
                    self.act(Gesture::Dismiss)
                } else {
                    Task::none()
                }
            }
            Message::EdgeDue(at) => {
                let output = self
                    .state
                    .arm
                    .filter(|arm| arm.at == at)
                    .map(|arm| arm.output);
                let task = self.act(Gesture::Due { at });
                if let Some(output) = output.filter(|_| self.state.panel.is_some()) {
                    self.chase(output, task)
                } else {
                    task
                }
            }
            // The common update path samples the frame timestamp after dispatch.
            Message::Frame(_) => Task::none(),
            Message::Reduced(value) => {
                self.design.reduced = self.force_reduced || value;
                Task::none()
            }
            Message::Panel(message) => self.panel(message),
            Message::Card(message) => {
                if matches!(
                    message,
                    card_panel::Message::HoverIndex(_) | card_panel::Message::HoverBack(true)
                ) && self.active_panel.as_ref().is_some_and(|p| !p.pointer.awake)
                {
                    return Task::none();
                }
                if let Some(card) = &mut self.card_panel {
                    let outcome = card.update(message, self.design.reduced);
                    return self.handle_card_outcome(outcome);
                }
                Task::none()
            }
            Message::CardActivateDone(serial) => {
                if serial == self.card_activate_serial
                    && matches!(self.state.panel, Some((_, Edge::Bottom | Edge::Right)))
                {
                    return self.act(Gesture::Dismiss).chain(self.accessible());
                }
                Task::none()
            }
            Message::MediaResult(result) => {
                if let Err(e) = result {
                    eprintln!("MPRIS : {e}");
                }
                Task::none()
            }
            Message::Player(player) => {
                if matches!(self.state.panel, Some((_, Edge::Top))) && self.input.is_none() {
                    if !self.design.reduced
                        && self
                            .player
                            .as_ref()
                            .zip(player.as_ref())
                            .is_some_and(|(a, b)| a.track != b.track || a.title != b.title)
                    {
                        self.motion.track_changed();
                    }
                    if !self.design.reduced
                        && self
                            .player
                            .as_ref()
                            .zip(player.as_ref())
                            .is_some_and(|(a, b)| a.playing != b.playing)
                    {
                        self.motion.tick_icon(panel::Action::MediaToggle);
                    }
                    self.player = player;
                }
                self.accessible()
            }
            Message::MetricsSample(sample) => {
                if matches!(self.state.panel, Some((_, Edge::Top))) {
                    let updates = self.metrics.push_tracked(sample);
                    self.motion
                        .sync(&self.state, self.design.reduced, std::time::Instant::now());
                    self.motion
                        .mark_metrics_update(updates, self.design.reduced);
                }
                Task::none()
            }
            Message::SessionResult(Err(error)) => {
                eprintln!("Session : {error}");
                self.state.session_error = Some(error);
                self.accessible()
            }
            Message::SessionResult(Ok(_))
                if self.input.is_none() && matches!(self.state.panel, Some((_, Edge::Top))) =>
            {
                self.act(Gesture::Dismiss)
            }
            Message::SessionResult(Ok(_)) => Task::none(),
            Message::AudioResult(Err(error)) => {
                eprintln!("Audio : {error}");
                Task::none()
            }
            Message::AudioResult(Ok(())) => Task::none(),
            Message::OsdExpire(serial) => {
                let now = std::time::Instant::now();
                self.osd.expire(serial, now, self.design.reduced);
                self.sync_osd_surface(None, now)
            }
            Message::Notif(msg) => {
                let now = std::time::Instant::now();
                match msg {
                    notifications::Message::Close(id) => {
                        if let Some((closed_id, reason)) = self.notifications.dismiss_animated(
                            id,
                            CloseReason::Dismissed,
                            false,
                            now,
                            self.design.reduced,
                        ) {
                            self.notif_dbus.emit_closed(closed_id, reason);
                        }
                    }
                    notifications::Message::Action(id, key) => {
                        if let Some((action_id, action_key, immediate_reason)) = self
                            .notifications
                            .invoke_action_animated(id, &key, now, self.design.reduced)
                        {
                            self.notif_dbus.emit_action_invoked(action_id, action_key);
                            if let Some(reason) = immediate_reason {
                                self.notif_dbus.emit_closed(action_id, reason);
                            }
                        }
                    }
                    notifications::Message::Hover(id, over) => {
                        self.notifications
                            .set_hovered_at(id, over, now, self.design.reduced);
                    }
                    notifications::Message::HoverControl(ctrl) => {
                        self.notifications.set_hovered_control(ctrl);
                    }
                    notifications::Message::ToggleExpand(id) => {
                        self.notifications
                            .toggle_expanded(id, now, self.design.reduced);
                    }
                    notifications::Message::SwipeStart(id) => {
                        let x = self.notifications.last_cursor_x;
                        self.notifications.swipe_start(id, x, now);
                    }
                    notifications::Message::ToggleDnd => {
                        self.notifications.toggle_dnd();
                    }
                    notifications::Message::ClearAll => {
                        for (closed_id, reason) in self.notifications.clear_all() {
                            self.notif_dbus.emit_closed(closed_id, reason);
                        }
                    }
                }
                self.sync_notif_surface()
            }
            Message::NotifDbus(ev) => match ev {
                DbusEvent::Status(_) => Task::none(),
                DbusEvent::Notify(incoming) => {
                    let (_, evicted) = self
                        .notifications
                        .notify(incoming, std::time::Instant::now());
                    for (evicted_id, reason) in evicted {
                        self.notif_dbus.emit_closed(evicted_id, reason);
                    }
                    self.sync_notif_surface()
                }
                DbusEvent::Close(id) => {
                    if let Some((closed_id, reason)) = self.notifications.dismiss_animated(
                        id,
                        CloseReason::ClosedByCall,
                        false,
                        std::time::Instant::now(),
                        self.design.reduced,
                    ) {
                        self.notif_dbus.emit_closed(closed_id, reason);
                    }
                    self.sync_notif_surface()
                }
            },

            Message::AppsLoaded(apps) => {
                self.cached_apps = apps;
                Task::none()
            }
            Message::Noop | Message::Native(_, _) => Task::none(),
            _ => Task::none(),
        }
    }
    fn view(&self, id: window::Id) -> Element<'_, Message> {
        let now = std::time::Instant::now();
        let delay = Duration::from_millis(self.triggers.delay_ms);
        if let Some(((hint_output, hint_side), win)) = self.hint_window
            && win == id
        {
            if let Some(HintAction::Open { output, side, .. }) = self.hint.visible(now)
                && output == hint_output
                && side == hint_side
            {
                return self.hint.view(&self.design, now, delay);
            }
            return panel::idle_layer();
        }
        if let Some((key, win)) = self.osd_surface
            && win == id
        {
            if self.osd.is_visible() && self.osd_output == Some(key) {
                return osd::overlay_view(&self.osd, &self.design);
            }
            if let Some(sessions) = self.loading.get(&key)
                && sessions.loader().visible(now, self.design.reduced)
            {
                return sessions.loader().overlay(
                    &self.design,
                    osd::OSD_BOTTOM_OFFSET - wayland::OSD_MARGIN as f32,
                );
            }
            return panel::idle_layer();
        }
        if let Some((key, win)) = self.notif_surface
            && win == id
        {
            let target = self.notif_output.or_else(|| self.resolve_output(None));
            if !self.notifications.is_overlay_visible() || target != Some(key) {
                return panel::idle_layer();
            }
            return notifications::overlay_view(&self.notifications, &self.design)
                .map(Message::Notif);
        }
        let Some(panel) = self.active_panel.as_ref().filter(|p| p.id == id) else {
            return panel::idle_layer();
        };
        let (key, edge) = (panel.output, panel.edge);
        let shown =
            self.state.panel == Some((key, edge)) || self.motion.visible() == Some((key, edge));
        if !shown || !self.state.surfaces.contains_key(&key) {
            return panel::idle_layer();
        }
        let mut design = self.design.clone();
        let scale = self
            .state
            .surfaces
            .get(&key)
            .map(|surface| surface.output.scale.max(1) as f32)
            .unwrap_or(1.);
        design.set_device_scale(scale);
        let content = match edge {
            Edge::Top
                if let Some((request, value)) = &self.input
                    && let Command::Input {
                        title, placeholder, ..
                    } = &request.command =>
            {
                panel::input(title, placeholder, value, &design, &self.motion).map(Message::Panel)
            }
            Edge::Top
                if self.state.panel.is_none()
                    && let Some((title, placeholder, value)) = &self.closing_input =>
            {
                panel::input(title, placeholder, value, &design, &self.motion).map(Message::Panel)
            }
            Edge::Top => panel::system_view(
                &self.state.surfaces[&key].output.name,
                &self.clock,
                &design,
                &self.metrics,
                self.state
                    .pending_session
                    .filter(|(output, _)| *output == key)
                    .map(|(_, action)| action),
                self.state.session_error.as_deref(),
                &self.motion,
                self.player.as_ref(),
                1. - self.armed_at.elapsed().as_secs_f32() / 4.,
            )
            .map(Message::Panel),
            Edge::Left => {
                panel::animated_spaces(&self.state, key, &design, &self.motion).map(Message::Panel)
            }
            Edge::Bottom | Edge::Right => {
                if let Some(card) = self.card_panel.as_ref() {
                    card_panel::view_with_fade(card, &design, self.motion.close_visibility())
                        .map(Message::Card)
                } else {
                    panel::idle_layer()
                }
            }
        };
        let content = if let Some(HintAction::Close { output, .. }) = self.hint.visible(now)
            && output == key
            && matches!(edge, Edge::Top | Edge::Left)
            && self.input.is_none()
        {
            iced::widget::stack![content, self.hint.view(&self.design, now, delay)].into()
        } else {
            content
        };
        if panel.pointer.awake {
            content
        } else {
            let shield = iced::widget::mouse_area(
                iced::widget::Space::new()
                    .width(iced::Length::Fill)
                    .height(iced::Length::Fill),
            )
            .interaction(iced::mouse::Interaction::Hidden);
            iced::widget::stack![content, shield].into()
        }
    }
    fn frame_driver(&self, now: std::time::Instant) -> Option<window::Id> {
        let card_animating = matches!(self.state.panel, Some((_, Edge::Bottom | Edge::Right)))
            && self
                .card_panel
                .as_ref()
                .is_some_and(|c| c.motion.needs_frames(self.design.reduced, true));
        let panel_needs = self.motion.needs_frames(self.design.reduced)
            || (self.state.pending_session.is_some() && !self.design.reduced)
            || card_animating
            || (self.active_panel.is_some() && self.hint.needs_frames(now, self.design.reduced));
        if panel_needs && let Some(panel) = &self.active_panel {
            return Some(panel.id);
        }
        if self.hint.needs_frames(now, self.design.reduced)
            && let Some((_, id)) = self.hint_window
        {
            return Some(id);
        }
        if self.osd.needs_frames(self.design.reduced)
            && let Some((_, id)) = self.osd_surface
        {
            return Some(id);
        }
        if self.notifications.needs_frames(self.design.reduced)
            && let Some((_, id)) = self.notif_surface
        {
            return Some(id);
        }
        None
    }
    fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions: Vec<_> = self
            .active_panel
            .iter()
            .map(|panel| {
                panel
                    .bridge
                    .subscription()
                    .with(panel.output)
                    .map(|(key, request)| Message::Accessible(key, request))
            })
            .collect();
        if !self.force_reduced {
            subscriptions.push(Subscription::run(appearance));
        }
        if self.preview_top() || self.preview_bottom() {
            subscriptions.push(
                self.ipc
                    .edge_approach(self.preview_top(), self.preview_bottom())
                    .map(Message::Approach),
            );
        }
        let now = std::time::Instant::now();
        if let Some(driver) = self.frame_driver(now) {
            subscriptions.push(window_frames(driver).map(Message::Frame));
        }
        if self.active_panel.is_some()
            || self
                .hint_window
                .is_some_and(|((_, side), _)| side == edge_hint::Side::Top)
        {
            subscriptions.push(Subscription::run(minute_clock_stream));
        }
        if self.input.is_none() && matches!(self.state.panel, Some((_, Edge::Top))) {
            subscriptions.push(Subscription::run(player_stream));
            subscriptions.push(Subscription::run_with(
                MetricsSub(Arc::clone(&self.metrics_source)),
                metrics_stream,
            ));
        }
        subscriptions.extend([
            self.ipc.subscription().map(Message::Ipc),
            self.outputs.subscription().map(Message::Outputs),
            self.notif_dbus.subscription().map(Message::NotifDbus),
            Subscription::run(signals),
            self.control.subscription().map(Message::Control),
            event::listen_with(|event, _, id| Some(Message::Native(id, event))),
        ]);
        Subscription::batch(subscriptions)
    }
}
use greninja_ui::tokens::fonts;
fn run() -> Result<(), (u8, String)> {
    let mut args = std::env::args_os().skip(1).peekable();
    if args.peek().is_some_and(|arg| arg == "loading") {
        let code = loading_client::run(&args.collect::<Vec<_>>())?;
        std::process::exit(code.into());
    }
    let args: Vec<_> = args
        .map(|arg| {
            arg.into_string()
                .map_err(|_| (2, "Argument UTF-8 invalide".to_owned()))
        })
        .collect::<Result<_, _>>()?;
    let command = control::parse(&args).map_err(|e| (2, e))?;
    let force_reduced = matches!(command, Command::RunReduced | Command::RunReducedNoDbus);
    let enable_notif_dbus = !matches!(command, Command::RunNoDbus | Command::RunReducedNoDbus);
    match command {
        Command::Help => {
            println!(
                "greninja [--reduced-motion|--no-notifications-dbus|--help|--version|lock [--reduced-motion]|spaces [--output NOM]|system [--output NOM]|input [--title TITRE] [--placeholder EXEMPLE] [--output NOM]|launcher [--output NOM]|panel [ID] [--output NOM]|picker [--output NOM] [--spec JSON]|loading [--texte TEXTE] -- COMMANDE [ARG…]|osd --kind volume|brightness --value <0..100> [--muted] [--subtitle TEXT] [--output NOM]|notify --title TITRE [--body CORPS] [--app NOM] [--urgency low|normal|critical] [--action CLE:LIBELLE] [--timeout MS]|dnd [on|off|toggle]|focus --output NOM|quit]\nLancement volontaire ; aucun autostart ni réglage Hyprland installé."
            );
            return Ok(());
        }
        Command::Loading(_) => unreachable!("traité avant le décodage UTF-8 des arguments"),
        Command::Lock { reduced } => return run_lock(reduced),
        Command::Version => {
            println!("greninja {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Command::Quit
        | Command::Focus(_)
        | Command::Spaces(_)
        | Command::System(_)
        | Command::Launcher(_)
        | Command::ExternalPanel { .. }
        | Command::Osd { .. }
        | Command::Notify { .. }
        | Command::Dnd(_) => {
            let path = control::socket_path().map_err(|e| (3, e))?;
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| (1, e.to_string()))?;
            let response = rt
                .block_on(control::client(&path, &command))
                .map_err(|e| (3, e))?;
            if response["ok"] == true {
                return Ok(());
            }
            return Err((3, response.to_string()));
        }
        Command::Input { .. } => {
            let path = control::socket_path().map_err(|e| (3, e))?;
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| (1, e.to_string()))?;
            let response = rt
                .block_on(control::client(&path, &command))
                .map_err(|e| (3, e))?;
            if response.get("value").is_some() || response["cancelled"] == true {
                println!("{response}");
                return Ok(());
            }
            return Err((3, response.to_string()));
        }
        Command::Picker { output, spec } => {
            let raw_spec = match spec {
                Some(s) => s,
                None => {
                    use std::io::Read;
                    let mut buf = String::new();
                    std::io::stdin()
                        .read_to_string(&mut buf)
                        .map_err(|e| (2, e.to_string()))?;
                    buf
                }
            };
            CardPanelSpec::from_json(raw_spec.as_bytes()).map_err(|e| (2, e))?;
            let path = control::socket_path().map_err(|e| (3, e))?;
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| (1, e.to_string()))?;
            let response = rt
                .block_on(control::client(
                    &path,
                    &Command::Picker {
                        output,
                        spec: Some(raw_spec),
                    },
                ))
                .map_err(|e| (3, e))?;
            if response.get("selected").is_some() || response.get("cancelled").is_some() {
                println!("{response}");
                return Ok(());
            }
            return Err((3, response.to_string()));
        }
        Command::Run | Command::RunReduced | Command::RunNoDbus | Command::RunReducedNoDbus => {}
    }
    // No backend or accessibility bridge is constructed before explicit Run.
    let connection = wayland_client::Connection::connect_to_env()
        .map_err(|e| (1, format!("Affichage Wayland indisponible : {e}")))?;
    wayland::check_protocols(&connection).map_err(|e| (1, e))?;
    let server =
        control::Server::bind(&control::socket_path().map_err(|e| (1, e))?).map_err(|e| (1, e))?;
    let service = Service::new(server);
    let mut design = Design::brand().map_err(|e| (1, e))?;
    design.reduced = force_reduced;
    design.gpu_aa = true;
    let mut clock = Clock::default();
    clock.now();
    let fatal = Arc::new(AtomicBool::new(false));
    let external_panels = launcher::default_panels_config_path()
        .and_then(|path| launcher::load_panels_config(&path).ok())
        .unwrap_or_default();
    let notif_next_id = Arc::new(std::sync::atomic::AtomicU32::new(1));
    let notif_dbus = NotificationService::new(Arc::clone(&notif_next_id), enable_notif_dbus);
    let ipc = hyprland::Service::new();
    ipc.set_track_titles(false);
    let app = Mutex::new(Some(App {
        state: ShellState::default(),
        design,
        clock,
        triggers: greninja::TriggerConfig::load(),
        strips: BTreeMap::new(),
        hint_window: None,
        hint: edge_hint::Hint::default(),
        approach: None,
        dismiss_distance: None,
        dragging: false,
        active_panel: None,
        arm_serial: 0,
        motion: panel::Motion::default(),
        card_panel: None,
        launcher_index: LauncherIndex::default(),
        cached_apps: Vec::new(),
        app_runner: Arc::new(LiveAppRunner),
        external_panels,
        active_external_panel: None,
        external_runner: Arc::new(LiveExternalPanelRunner),
        input: None,
        closing_input: None,
        player: None,
        session_busy: false,
        composing: false,
        armed_at: std::time::Instant::now(),
        pending_picker: None,
        card_activate_serial: 0,
        force_reduced,
        control: service,
        fatal: fatal.clone(),
        ipc,
        outputs: wayland::OutputService::new(connection.clone()),
        output_handles: BTreeMap::new(),
        pending_focus: None,
        focus_epoch: 0,
        activation_serial: 0,
        metrics: SystemMetrics::default(),
        metrics_source: Arc::new(system::LiveMetrics::new()),
        executor: Arc::new(system::LiveExecutor),
        loading: BTreeMap::new(),
        loading_cleanup_serial: 0,
        osd: OsdState::default(),
        osd_surface: None,
        osd_output: None,
        notifications: NotificationStore::new(notif_next_id),
        notif_surface: None,
        notif_output: None,
        notif_input_region: None,
        notif_dbus,
        perf: PerfMonitor::from_env(),
    }));
    let mut settings = Settings {
        antialiasing: false,
        with_connection: Some(iced_layershell::reexport::WithConnection::Value(connection)),
        layer_settings: wayland::background_settings(),
        default_font: iced::Font::with_name("Chakra Petch"),
        ..Settings::default()
    };
    let dir = std::env::var("GRENINJA_SANS_DIR")
        .map_err(|_| (1, "Polices absentes ; lancer depuis devenv shell".into()))?;
    fonts(std::path::Path::new(&dir), &mut settings.fonts).map_err(|e| (1, e))?;
    iced_layershell::disable_clipboard();
    iced_layershell::daemon(
        move || {
            (
                app.lock().unwrap().take().expect("Single boot"),
                Task::perform(
                    async {
                        let _ = ligne::city();
                        panel::preload_portraits();
                        launcher::index_applications()
                    },
                    Message::AppsLoaded,
                ),
            )
        },
        "greninja",
        App::update,
        App::view,
    )
    .style(|_, _| iced::theme::Style {
        background_color: iced::Color::TRANSPARENT,
        text_color: iced::Color::WHITE,
    })
    .subscription(App::subscription)
    .settings(settings)
    .run()
    .map_err(|e| (1, e.to_string()))?;
    if fatal.load(Ordering::SeqCst) {
        Err((1, "Connexion d’affichage perdue".into()))
    } else {
        Ok(())
    }
}
fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err((code, error)) => {
            eprintln!("{error}");
            std::process::ExitCode::from(code)
        }
    }
}

#[iced_sessionlock::to_session_message]
#[derive(Debug, Clone)]
enum LockAppMessage {
    Ui(LockMessage),
    Native(window::Id, iced::Event),
    Frame(std::time::Instant),
    SecondTick,
    FinishUnlock,
}

struct LockApp {
    state: LockState,
    design: Design,
    clock: Clock,
    auth: Arc<dyn Authenticator>,
    primary_window: Option<window::Id>,
}

impl LockApp {
    fn update(&mut self, msg: LockAppMessage) -> Task<LockAppMessage> {
        let now = std::time::Instant::now();
        match msg {
            LockAppMessage::Ui(lock_msg) => {
                let effect = self.state.apply(lock_msg, now);
                match effect {
                    LockEffect::None => Task::none(),
                    LockEffect::Authenticate { user, password } => {
                        lock::spawn_auth_task(Arc::clone(&self.auth), user, password)
                            .map(LockAppMessage::Ui)
                    }
                    LockEffect::Unlocked => {
                        if self.design.reduced {
                            Task::done(LockAppMessage::UnLock)
                        } else {
                            Task::perform(
                                tokio::time::sleep(Duration::from_millis(lock::UNLOCK_EXIT_MS)),
                                |_| LockAppMessage::FinishUnlock,
                            )
                        }
                    }
                }
            }
            LockAppMessage::Native(id, iced::Event::Window(window::Event::Opened { .. })) => {
                if self.primary_window.is_none() {
                    self.primary_window = Some(id);
                    self.state.apply(LockMessage::Opened, now);
                    iced::widget::operation::focus(lock::PASSWORD_INPUT_ID)
                } else {
                    Task::none()
                }
            }
            LockAppMessage::Native(id, iced::Event::Window(window::Event::Focused)) => {
                self.primary_window = Some(id);
                iced::widget::operation::focus(lock::PASSWORD_INPUT_ID)
            }
            LockAppMessage::Native(
                _,
                iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, .. }),
            ) => match key.as_ref() {
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape) => {
                    self.state.apply(LockMessage::Clear, now);
                    iced::widget::operation::focus(lock::PASSWORD_INPUT_ID)
                }
                iced::keyboard::Key::Named(iced::keyboard::key::Named::CapsLock) => {
                    let next = !self.state.caps_lock;
                    self.state.apply(LockMessage::CapsLockChanged(next), now);
                    Task::none()
                }
                _ => Task::none(),
            },
            LockAppMessage::Native(_, _) => Task::none(),
            LockAppMessage::Frame(t) => {
                self.state.apply(LockMessage::Tick(t), t);
                Task::none()
            }
            LockAppMessage::SecondTick => {
                if self.clock.now()
                    && let Some((h, m)) = self.clock.label.split_once(':')
                {
                    self.state.apply(
                        LockMessage::ClockUpdated {
                            hours: h.to_owned(),
                            minutes: m.to_owned(),
                            date: self.clock.date.to_lowercase(),
                        },
                        now,
                    );
                }
                if self.state.is_locked_out() {
                    self.state.apply(LockMessage::LockoutTick, now);
                }
                Task::none()
            }
            LockAppMessage::FinishUnlock | LockAppMessage::UnLock => {
                Task::done(LockAppMessage::UnLock)
            }
        }
    }

    fn view(&self, id: window::Id) -> Element<'_, LockAppMessage> {
        let is_primary = self.primary_window.is_none() || self.primary_window == Some(id);
        if is_primary {
            lock::view(&self.state, &self.design).map(LockAppMessage::Ui)
        } else {
            lock::view_secondary(&self.state, &self.design).map(LockAppMessage::Ui)
        }
    }

    fn subscription(&self) -> Subscription<LockAppMessage> {
        let mut subs = vec![
            if self.state.is_locked_out() {
                iced::time::every(Duration::from_secs(1)).map(|_| LockAppMessage::SecondTick)
            } else {
                Subscription::run(lock_minute_clock_stream)
            },
            event::listen_with(|ev, _, id| Some(LockAppMessage::Native(id, ev))),
        ];
        if self.state.is_animating() {
            subs.push(
                self.primary_window
                    .map(window_frames)
                    .unwrap_or_else(window::frames)
                    .map(LockAppMessage::Frame),
            );
        } else if self.state.needs_blink() {
            subs.push(iced::time::every(Duration::from_millis(120)).map(LockAppMessage::Frame));
        }
        Subscription::batch(subs)
    }
}

fn run_lock(force_reduced: bool) -> Result<(), (u8, String)> {
    let connection = wayland_client::Connection::connect_to_env()
        .map_err(|e| (1, format!("Affichage Wayland indisponible : {e}")))?;
    let mut design = Design::brand().map_err(|e| (1, e))?;
    design.reduced = force_reduced;
    design.gpu_aa = true;
    let mut clock = Clock::default();
    clock.now();
    let mut state = LockState::from_system(force_reduced);
    state.set_clock_from(&clock);
    let app = Mutex::new(Some(LockApp {
        state,
        design,
        clock,
        auth: Arc::new(PamAuthenticator::default()),
        primary_window: None,
    }));
    let mut settings = iced_sessionlock::Settings {
        id: Some("greninja-lock".into()),
        antialiasing: false,
        with_connection: Some(connection),
        default_font: iced::Font::with_name("Chakra Petch"),
        ..iced_sessionlock::Settings::default()
    };
    let dir = std::env::var("GRENINJA_SANS_DIR")
        .map_err(|_| (1, "Polices absentes ; lancer depuis devenv shell".into()))?;
    fonts(std::path::Path::new(&dir), &mut settings.fonts).map_err(|e| (1, e))?;
    iced_sessionlock::disable_clipboard();
    iced_sessionlock::application(
        move || {
            (
                app.lock().unwrap().take().expect("Single lock boot"),
                Task::perform(
                    async {
                        let _ = ligne::city();
                    },
                    |_| LockAppMessage::SecondTick,
                ),
            )
        },
        LockApp::update,
        LockApp::view,
    )
    .style(|_, _| iced::theme::Style {
        background_color: iced::Color::BLACK,
        text_color: iced::Color::WHITE,
    })
    .subscription(LockApp::subscription)
    .settings(settings)
    .run()
    .map_err(|e| (1, e.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod pointer_gate_tests {
    use super::*;

    #[test]
    fn pointer_gate_starts_asleep_wakes_on_real_move_and_sleeps_on_key() {
        let mut gate = PointerGate::default();
        assert!(!gate.awake);

        // Premier CursorMoved synthétisé à l'ouverture : enregistre l'origine, reste endormi.
        assert!(!gate.on_move(iced::Point::new(500.0, 400.0)));
        assert!(!gate.awake);

        // Micro-bruit (< 6 px) : reste endormi.
        assert!(!gate.on_move(iced::Point::new(503.0, 402.0)));
        assert!(!gate.awake);

        // Vrai mouvement (>= 6 px) : réveille la souris.
        assert!(gate.on_move(iced::Point::new(510.0, 400.0)));
        assert!(gate.awake);

        // Touche clavier : ré-endort à la dernière position connue.
        gate.sleep();
        assert!(!gate.awake);
        assert!(!gate.on_move(iced::Point::new(512.0, 401.0)));
        assert!(gate.on_move(iced::Point::new(520.0, 400.0)));
        assert!(gate.awake);

        // Clic/molette : réveille immédiatement.
        gate.sleep();
        gate.wake();
        assert!(gate.awake);
    }

    #[test]
    fn window_frames_only_forwards_target_window_redraws() {
        use iced::futures::{StreamExt, stream};

        let target = window::Id::unique();
        let other = window::Id::unique();
        let t1 = std::time::Instant::now();
        let t2 = t1 + Duration::from_millis(16);
        let events = stream::iter([
            iced::advanced::subscription::Event::Interaction {
                window: other,
                event: iced::Event::Window(window::Event::RedrawRequested(t1)),
                status: iced::event::Status::Ignored,
            },
            iced::advanced::subscription::Event::Interaction {
                window: target,
                event: iced::Event::Window(window::Event::RedrawRequested(t2)),
                status: iced::event::Status::Ignored,
            },
        ]);
        let recipe = iced::advanced::subscription::into_recipes(window_frames(target))
            .pop()
            .unwrap();
        let received: Vec<_> =
            iced::futures::executor::block_on(recipe.stream(Box::pin(events)).collect::<Vec<_>>());
        assert_eq!(received, vec![t2]);
    }
}
