use greninja::{
    Edge, Effect, Event, Gesture, Output, ShellState, bar,
    card_panel::{self, CardPanelSpec, CardPanelState, Outcome, PickerResult},
    clock::Clock,
    control::{self, Command, ControlEvent, Service},
    hyprland::{self, IpcEvent},
    launcher::{
        self, AppRunner, ExternalPanelConfig, ExternalPanelRunner, LauncherAction, LauncherIndex,
        LiveAppRunner, LiveExternalPanelRunner,
    },
    ligne,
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

struct NativeSurface {
    id: window::Id,
    bridge: Bridge,
    focused: bool,
    size: (i32, i32),
}
struct App {
    state: ShellState,
    design: Design,
    clock: Clock,
    surfaces: BTreeMap<u32, NativeSurface>,
    tops: BTreeMap<u32, NativeSurface>,
    bottoms: BTreeMap<u32, NativeSurface>,
    rights: BTreeMap<u32, NativeSurface>,
    arm_serial: u64,
    motion: panel::Motion,
    card_panel: Option<CardPanelState>,
    launcher_index: LauncherIndex,
    cached_apps: Vec<launcher::DesktopApp>,
    previous_window: Option<String>,
    app_runner: Arc<dyn AppRunner>,
    external_panels: Vec<ExternalPanelConfig>,
    active_external_panel: Option<ExternalPanelConfig>,
    external_runner: Arc<dyn ExternalPanelRunner>,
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
    osd: OsdState,
    osd_surface: Option<(u32, window::Id)>,
    notifications: NotificationStore,
    notif_surface: Option<(u32, window::Id)>,
    notif_dbus: NotificationService,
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
    Notif(notifications::Message),
    NotifDbus(DbusEvent),
    MetricsSample(system::MetricsSample),
    SessionResult(Result<SessionAction, String>),
    AudioResult(Result<(), String>),
    EdgeDue(u64),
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
impl App {
    fn effects(&mut self, event: Event) -> Task<Message> {
        let previous_focus = self.state.focused_workspace.clone();
        let produced = self.state.apply(event, bar::height(&self.design));
        let task = self.realize(produced);
        if previous_focus != self.state.focused_workspace
            && let Some(output) = self.state.engaged
            && self.surfaces.get(&output).is_some_and(|s| s.focused)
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
                    let left_id = window::Id::unique();
                    let top_id = window::Id::unique();
                    let bottom_id = window::Id::unique();
                    let right_id = window::Id::unique();
                    self.surfaces.insert(
                        key,
                        NativeSurface {
                            id: left_id,
                            bridge: Bridge::new(),
                            focused: false,
                            size: (0, 0),
                        },
                    );
                    self.tops.insert(
                        key,
                        NativeSurface {
                            id: top_id,
                            bridge: Bridge::new(),
                            focused: false,
                            size: (0, 0),
                        },
                    );
                    self.bottoms.insert(
                        key,
                        NativeSurface {
                            id: bottom_id,
                            bridge: Bridge::new(),
                            focused: false,
                            size: (0, 0),
                        },
                    );
                    self.rights.insert(
                        key,
                        NativeSurface {
                            id: right_id,
                            bridge: Bridge::new(),
                            focused: false,
                            size: (0, 0),
                        },
                    );
                    let mut left = wayland::fullscreen_panel(output.name.clone());
                    let mut top = wayland::fullscreen_panel(output.name.clone());
                    let mut bottom = wayland::fullscreen_panel(output.name.clone());
                    let mut right = wayland::fullscreen_panel(output.name);
                    if let Some(handle) = self.output_handles.get(&key) {
                        left.output_option =
                            iced_layershell::reexport::OutputOption::Output(handle.clone());
                        top.output_option =
                            iced_layershell::reexport::OutputOption::Output(handle.clone());
                        bottom.output_option =
                            iced_layershell::reexport::OutputOption::Output(handle.clone());
                        right.output_option =
                            iced_layershell::reexport::OutputOption::Output(handle.clone());
                    }
                    tasks.push(Task::done(Message::NewLayerShell {
                        id: top_id,
                        settings: top,
                    }));
                    tasks.push(Task::done(Message::NewLayerShell {
                        id: left_id,
                        settings: left,
                    }));
                    tasks.push(Task::done(Message::NewLayerShell {
                        id: bottom_id,
                        settings: bottom,
                    }));
                    tasks.push(Task::done(Message::NewLayerShell {
                        id: right_id,
                        settings: right,
                    }));
                    // Surfaces persistantes OSD & Notifications (créées une seule fois pour éviter
                    // le délai de création Wayland et les animations de couche Hyprland).
                    if self.osd_surface.is_none() {
                        let osd_id = window::Id::unique();
                        let mut osd_cfg =
                            wayland::osd_surface(self.state.surfaces[&key].output.name.clone());
                        if let Some(handle) = self.output_handles.get(&key) {
                            osd_cfg.output_option =
                                iced_layershell::reexport::OutputOption::Output(handle.clone());
                        }
                        self.osd_surface = Some((key, osd_id));
                        tasks.push(Task::done(Message::NewLayerShell {
                            id: osd_id,
                            settings: osd_cfg,
                        }));
                    }
                    if self.notif_surface.is_none() {
                        let notif_id = window::Id::unique();
                        let mut notif_cfg = wayland::notifications_surface(
                            self.state.surfaces[&key].output.name.clone(),
                        );
                        if let Some(handle) = self.output_handles.get(&key) {
                            notif_cfg.output_option =
                                iced_layershell::reexport::OutputOption::Output(handle.clone());
                        }
                        self.notif_surface = Some((key, notif_id));
                        tasks.push(Task::done(Message::NewLayerShell {
                            id: notif_id,
                            settings: notif_cfg,
                        }));
                    }
                }
                Effect::Remove(key) => {
                    if let Some(surface) = self.surfaces.remove(&key) {
                        tasks.push(Task::done(Message::RemoveWindow(surface.id)));
                    }
                    if let Some(surface) = self.tops.remove(&key) {
                        tasks.push(Task::done(Message::RemoveWindow(surface.id)));
                    }
                    if let Some(surface) = self.bottoms.remove(&key) {
                        tasks.push(Task::done(Message::RemoveWindow(surface.id)));
                    }
                    if let Some(surface) = self.rights.remove(&key) {
                        tasks.push(Task::done(Message::RemoveWindow(surface.id)));
                    }
                    if self.osd_surface.is_some_and(|(o, _)| o == key)
                        && let Some((_, id)) = self.osd_surface.take()
                    {
                        tasks.push(Task::done(Message::RemoveWindow(id)));
                    }
                    if self.notif_surface.is_some_and(|(o, _)| o == key)
                        && let Some((_, id)) = self.notif_surface.take()
                    {
                        tasks.push(Task::done(Message::RemoveWindow(id)));
                    }
                }
                Effect::Resize { output, .. } => tasks.extend(self.strip_tasks(output)),
                Effect::Panel { output, edge, open } => {
                    if open {
                        if self.previous_window.is_none() {
                            self.previous_window = active_hyprland_window();
                        }
                        if edge == Edge::Left {
                            self.sync_spaces_look_ahead(output);
                        }
                        self.prepare_card_panel(output, edge);
                    } else if matches!(edge, Edge::Bottom | Edge::Right) {
                        self.card_activate_serial += 1;
                        self.cancel_pending_picker();
                        if self.design.reduced {
                            self.active_external_panel = None;
                            self.card_panel = None;
                        }
                    }
                    if open {
                        tasks.extend(self.panel_tasks(output, edge, true));
                    } else {
                        // Restore 4 px edge strips on every surface of this output so no
                        // fullscreen overlay can ever stay stuck intercepting pointer input.
                        tasks.extend(self.strip_tasks(output));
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
                    let left = self.surfaces.get(&output).map(|surface| surface.id);
                    let top = self.tops.get(&output).map(|surface| surface.id);
                    let bottom = self.bottoms.get(&output).map(|surface| surface.id);
                    let right = self.rights.get(&output).map(|surface| surface.id);
                    let exclusive = if engaged {
                        match self.state.panel {
                            Some((key, Edge::Top)) if key == output => top,
                            Some((key, Edge::Bottom)) if key == output => bottom,
                            Some((key, Edge::Right)) if key == output => right,
                            _ => left,
                        }
                    } else {
                        None
                    };
                    for id in [left, top, bottom, right].into_iter().flatten() {
                        let keyboard_interactivity = if exclusive == Some(id) {
                            iced_layershell::reexport::KeyboardInteractivity::Exclusive
                        } else {
                            iced_layershell::reexport::KeyboardInteractivity::None
                        };
                        tasks.push(Task::done(Message::KeyboardInteractivityChange {
                            id,
                            keyboard_interactivity,
                        }));
                    }
                }
                Effect::Activate {
                    output,
                    workspace,
                    generation,
                } => {
                    self.previous_window = None;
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
        let is_dismiss = matches!(gesture, Gesture::Dismiss);
        let produced = self.state.gesture(gesture);
        let has_activate = produced
            .iter()
            .any(|e| matches!(e, Effect::Activate { .. }));
        let task = self.realize(produced);
        if has_activate {
            self.previous_window = None;
        } else if is_dismiss
            && self.state.panel.is_none()
            && let Some(addr) = self.previous_window.take()
        {
            return Task::batch([
                task,
                Task::perform(
                    async move {
                        let _ =
                            tokio::task::spawn_blocking(move || focus_hyprland_window(&addr)).await;
                    },
                    |()| Message::Noop,
                ),
            ]);
        }
        task
    }
    fn input_region_task(&self, output: u32, edge: Edge, open: bool) -> Option<Task<Message>> {
        let surface = match edge {
            Edge::Top => self.tops.get(&output)?,
            Edge::Left => self.surfaces.get(&output)?,
            Edge::Bottom => self.bottoms.get(&output)?,
            Edge::Right => self.rights.get(&output)?,
        };
        let id = surface.id;
        let (w, h) = if surface.size.0 > 0 && surface.size.1 > 0 {
            surface.size
        } else {
            (1920, 1080)
        };
        let scale = self
            .state
            .surfaces
            .get(&output)
            .map(|s| s.output.scale)
            .unwrap_or(1);
        let px = wayland::strip_px(scale) as i32;
        let callback = iced_layershell::actions::ActionCallback::new(move |region| {
            if open {
                region.add(0, 0, w, h);
            } else {
                match edge {
                    Edge::Top => region.add(0, 0, w, px),
                    // Workspace switcher triggered from the bottom edge.
                    Edge::Left => region.add(0, (h - px).max(0), w, px),
                    // App launcher and external picker are shortcut/CLI-only (no edge triggers).
                    Edge::Bottom | Edge::Right => {}
                }
            }
        });
        Some(Task::done(Message::SetInputRegion { id, callback }))
    }
    fn strip_tasks(&self, output: u32) -> Vec<Task<Message>> {
        let mut tasks = vec![];
        for edge in [Edge::Top, Edge::Left, Edge::Bottom, Edge::Right] {
            let open = self.state.panel == Some((output, edge));
            if let Some(task) = self.input_region_task(output, edge, open) {
                tasks.push(task);
            }
        }
        tasks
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
        if let Some(focused) = focused_hyprland_monitor()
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
    fn panel_tasks(&self, output: u32, edge: Edge, open: bool) -> Vec<Task<Message>> {
        self.input_region_task(output, edge, open)
            .into_iter()
            .collect()
    }
    fn accessible(&self) -> Task<Message> {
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
    fn sync_spaces_look_ahead(&mut self, output: u32) {
        let (w, h) = self
            .surfaces
            .get(&output)
            .filter(|s| s.size.0 > 0 && s.size.1 > 0)
            .map(|s| (s.size.0 as f32, s.size.1 as f32))
            .unwrap_or((1920.0, 1080.0));
        let s = (w / 1920.0).min(h / 1080.0).max(0.5);
        let viewport_w = w * 0.9;
        let card_h = (h * 0.50).min(w * 0.30);
        let lean = card_h * 0.122_784_56;
        let gap = w * 0.0068;
        let pad = (18.0 * s).ceil();
        let step = (card_h * 0.58).max(270.0 * s);
        let card_w = step - gap + lean + 2.0 * pad;
        let count = self.state.filtered_workspaces(output).len();
        let total_w = if count == 0 {
            viewport_w
        } else {
            step * count as f32 + lean - gap + 2.0 * pad
        };
        self.state
            .ensure_spaces_look_ahead(output, viewport_w, step, card_w, total_w);
    }
    fn open_spaces(&mut self, output: u32) -> Task<Message> {
        self.focus_epoch += 1;
        let epoch = self.focus_epoch;
        let task = self.act(Gesture::Open {
            output,
            edge: Edge::Left,
        });
        if self.surfaces.get(&output).is_some_and(|s| s.focused) {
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
        if let Some((key, _)) = self.surfaces.iter().find(|(_, surface)| surface.id == id) {
            return Some((*key, Edge::Left));
        }
        if let Some((key, _)) = self.tops.iter().find(|(_, surface)| surface.id == id) {
            return Some((*key, Edge::Top));
        }
        if let Some((key, _)) = self.bottoms.iter().find(|(_, surface)| surface.id == id) {
            return Some((*key, Edge::Bottom));
        }
        self.rights
            .iter()
            .find(|(_, surface)| surface.id == id)
            .map(|(key, _)| (*key, Edge::Right))
    }
    fn panel_focused(&self, output: u32) -> bool {
        match self.state.panel {
            Some((key, Edge::Top)) if key == output => self.window_focused(output, Edge::Top),
            Some((key, Edge::Bottom)) if key == output => self.window_focused(output, Edge::Bottom),
            Some((key, Edge::Right)) if key == output => self.window_focused(output, Edge::Right),
            _ => self.window_focused(output, Edge::Left),
        }
    }
    fn window_focused(&self, output: u32, edge: Edge) -> bool {
        match edge {
            Edge::Left => self
                .surfaces
                .get(&output)
                .is_some_and(|surface| surface.focused),
            Edge::Top => self
                .tops
                .get(&output)
                .is_some_and(|surface| surface.focused),
            Edge::Bottom => self
                .bottoms
                .get(&output)
                .is_some_and(|surface| surface.focused),
            Edge::Right => self
                .rights
                .get(&output)
                .is_some_and(|surface| surface.focused),
        }
    }
    fn chase(&mut self, output: u32, task: Task<Message>) -> Task<Message> {
        if self.panel_focused(output) {
            if let Some(request) = self.pending_focus.take() {
                request.respond(None);
            }
            return task.chain(self.focus_widget(output, None));
        }
        task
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
                        tokio::time::sleep(Duration::from_millis(greninja::EDGE_DELAY_MS)),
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
                let (w, h) = self
                    .surfaces
                    .get(&output)
                    .filter(|s| s.size.0 > 0 && s.size.1 > 0)
                    .map(|s| (s.size.0 as f32, s.size.1 as f32))
                    .unwrap_or((1920.0, 1080.0));
                let s = (w / 1920.0).min(h / 1080.0).max(0.5);
                let viewport_w = w * 0.9;
                let card_h = (h * 0.50).min(w * 0.30);
                let lean = card_h * 0.122_784_56;
                let gap = w * 0.0068;
                let pad = (18.0 * s).ceil();
                let step = (card_h * 0.58).max(270.0 * s);
                let count = self.state.filtered_workspaces(output).len();
                let total_w = (step * count as f32 + lean - gap + 2.0 * pad).max(viewport_w);
                self.state.spaces_scroll =
                    (self.state.spaces_scroll - d).clamp(0.0, (total_w - viewport_w).max(0.0));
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
            panel::Message::ClearSpacesQuery => {
                self.state.spaces_query.clear();
                self.state.spaces_scroll = 0.0;
                if let Some((output, Edge::Left)) = self.state.panel {
                    return self.focus_widget(output, None);
                }
                Task::none()
            }
            panel::Message::Hover { action, over } => {
                self.motion.hover(action, over, self.design.reduced);
                Task::none()
            }
            panel::Message::Back => self.act(Gesture::Dismiss).chain(self.accessible()),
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
                if action.requires_confirmation() {
                    if let Some((output, _)) = self.state.panel {
                        self.state.pending_session = Some((output, action));
                        self.state.session_error = None;
                    }
                    self.accessible()
                } else {
                    self.run_session_action(action)
                }
            }
            panel::Message::SessionCancel => {
                self.state.pending_session = None;
                self.state.session_error = None;
                self.accessible()
            }
            panel::Message::SessionConfirm => {
                if let Some((_, action)) = self.state.pending_session.take() {
                    self.run_session_action(action)
                } else {
                    self.accessible()
                }
            }
        }
    }
    fn run_session_action(&mut self, action: SessionAction) -> Task<Message> {
        let exec = Arc::clone(&self.executor);
        let dismiss = if matches!(action, SessionAction::Lock) {
            self.act(Gesture::Dismiss)
        } else {
            Task::none()
        };
        let run = Task::perform(
            async move {
                tokio::task::spawn_blocking(move || exec.run_session(action).map(|()| action))
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
            },
            Message::SessionResult,
        );
        Task::batch([dismiss, run]).chain(self.accessible())
    }
    fn is_overlay_window(&self, id: window::Id) -> bool {
        self.osd_surface.is_some_and(|(_, win)| win == id)
            || self.notif_surface.is_some_and(|(_, win)| win == id)
    }
    fn sync_osd_surface(&mut self, _preferred_output: Option<u32>) -> Task<Message> {
        // La surface OSD est persistante (events_transparent: true) et rend idle_layer()
        // quand OsdPhase::Hidden : zéro délai Wayland et zéro interférence Hyprland.
        Task::none()
    }
    fn sync_notif_surface(&mut self) -> Task<Message> {
        let Some((_, id)) = self.notif_surface else {
            return Task::none();
        };
        let h = self.notifications.overlay_input_height();
        let callback = iced_layershell::actions::ActionCallback::new(move |region| {
            if h > 0 {
                region.add(0, 0, 500, h);
            }
        });
        Task::done(Message::SetInputRegion { id, callback })
    }
    fn update(&mut self, message: Message) -> Task<Message> {
        let now = match &message {
            Message::Frame(instant) => *instant,
            _ => std::time::Instant::now(),
        };
        // Frame timestamps can belong to a different surface and arrive
        // after a newer input event. Sample hover at its actual event time.
        if matches!(message, Message::Panel(panel::Message::Hover { .. })) {
            self.motion.sync(&self.state, self.design.reduced, now);
        }
        let task = self.dispatch(message);
        self.motion.sync(&self.state, self.design.reduced, now);
        if self.state.panel.is_none()
            && !matches!(self.motion.visible(), Some((_, Edge::Bottom | Edge::Right)))
        {
            self.active_external_panel = None;
            self.card_panel = None;
        }
        if let Some(card) = &mut self.card_panel {
            card.motion.tick(now, self.design.reduced);
        }
        let osd_hidden = self.osd.tick(now, self.design.reduced);
        let closed_notifs = self.notifications.tick_frame(now, self.design.reduced);
        for (closed_id, reason) in &closed_notifs {
            self.notif_dbus.emit_closed(*closed_id, *reason);
        }
        let mut extra = vec![task];
        if osd_hidden {
            extra.push(self.sync_osd_surface(None));
        }
        if !closed_notifs.is_empty() {
            extra.push(self.sync_notif_surface());
        }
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
                task.chain(self.accessible())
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
                        let task = self.act(Gesture::Open {
                            output: output_key,
                            edge: Edge::Right,
                        });
                        return self.chase(output_key, task);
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
                        let output_key = match output {
                            Some(name) => self
                                .state
                                .surfaces
                                .iter()
                                .find(|(_, s)| &s.output.name == name)
                                .map(|(key, _)| *key),
                            None => self.state.surfaces.keys().next().copied(),
                        };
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
                        let mount = self.sync_osd_surface(output_key);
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
                        let surface = match edge {
                            Edge::Left => self.surfaces.get_mut(&key),
                            Edge::Top => self.tops.get_mut(&key),
                            Edge::Bottom => self.bottoms.get_mut(&key),
                            Edge::Right => self.rights.get_mut(&key),
                        };
                        if let Some(surface) = surface {
                            surface.size = (size.width.ceil() as i32, size.height.ceil() as i32);
                        }
                        if edge == Edge::Left {
                            self.state
                                .apply(Event::SurfaceReady(key), bar::height(&self.design));
                        }
                        let open = self.state.panel == Some((key, edge));
                        if let Some(region) = self.input_region_task(key, edge, open) {
                            return region.chain(self.accessible());
                        }
                    }
                    window::Event::Resized(size) => {
                        let surface = match edge {
                            Edge::Left => self.surfaces.get_mut(&key),
                            Edge::Top => self.tops.get_mut(&key),
                            Edge::Bottom => self.bottoms.get_mut(&key),
                            Edge::Right => self.rights.get_mut(&key),
                        };
                        if let Some(surface) = surface {
                            surface.size = (size.width.ceil() as i32, size.height.ceil() as i32);
                        }
                        let open = self.state.panel == Some((key, edge));
                        return self
                            .input_region_task(key, edge, open)
                            .unwrap_or_else(Task::none);
                    }
                    window::Event::Focused | window::Event::Unfocused => {
                        let focused = matches!(event, window::Event::Focused);
                        let surface = match edge {
                            Edge::Left => self.surfaces.get_mut(&key),
                            Edge::Top => self.tops.get_mut(&key),
                            Edge::Bottom => self.bottoms.get_mut(&key),
                            Edge::Right => self.rights.get_mut(&key),
                        };
                        let was_focused = surface.as_ref().is_some_and(|s| s.focused);
                        if let Some(surface) = surface {
                            surface.focused = focused;
                            surface.bridge.focus(focused);
                        }
                        let panel_window = self.state.panel == Some((key, edge));
                        if focused && panel_window && self.state.engaged == Some(key) {
                            if let Some(request) = self.pending_focus.take() {
                                request.respond(None);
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
                for (key, surface) in &self.surfaces {
                    let name = &self.state.surfaces[key].output.name;
                    let allowed: Vec<_> = self
                        .state
                        .snapshot
                        .workspaces
                        .iter()
                        .filter(|w| &w.output == name)
                        .map(|w| iced::advanced::widget::Id::from(bar::control_id(*key, &w.id)))
                        .collect();
                    let mut texts = vec![self.clock.label.clone()];
                    if !self.state.available(*key) {
                        texts.push("Espaces indisponibles".into());
                    }
                    if let Some(error) = &self.state.diagnostic {
                        texts.push(error.clone());
                    }
                    let title = if self.state.panel == Some((*key, Edge::Left)) {
                        format!("Espaces — {name}")
                    } else {
                        format!("Barre Greninja — {name}")
                    };
                    surface.bridge.describe(title, texts);
                    let selected = self
                        .state
                        .snapshot
                        .active
                        .get(name)
                        .map(|id| iced::advanced::widget::Id::from(bar::control_id(*key, id)))
                        .into_iter()
                        .collect();
                    surface.bridge.select(selected);
                    surface.bridge.update(
                        buttons
                            .iter()
                            .filter(|b| allowed.contains(&b.id))
                            .cloned()
                            .collect(),
                    );
                }
                for (key, surface) in &self.tops {
                    let name = &self.state.surfaces[key].output.name;
                    let open = self.state.panel == Some((*key, Edge::Top));
                    let allowed = [
                        "audio-mute",
                        "session-lock",
                        "session-reboot",
                        "session-poweroff",
                        "session-cancel",
                        "session-confirm",
                    ]
                    .into_iter()
                    .map(iced::advanced::widget::Id::from)
                    .collect::<Vec<_>>();
                    surface.bridge.describe(
                        if open {
                            format!("Système — {name}")
                        } else {
                            format!("Bord système — {name}")
                        },
                        vec![self.clock.label.clone(), self.clock.date.clone()],
                    );
                    surface.bridge.update(
                        buttons
                            .iter()
                            .filter(|button| open && allowed.contains(&button.id))
                            .cloned()
                            .collect(),
                    );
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
                let lost = matches!(event, Event::IpcLost(_));
                let task = self.effects(event);
                let release = if lost {
                    if let Some(request) = self.pending_focus.take() {
                        request.respond(Some("navigation-unavailable"));
                    }
                    self.act(Gesture::Dismiss)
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
                if !self.state.available(output) {
                    return Task::none();
                }
                let Some(surface) = self.surfaces.get(&output) else {
                    return Task::none();
                };
                let Some(target) = surface.bridge.target(&request) else {
                    return Task::none();
                };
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
            Message::MetricsSample(sample) => {
                if matches!(self.state.panel, Some((_, Edge::Top))) {
                    self.metrics.push(sample);
                }
                Task::none()
            }
            Message::SessionResult(Err(error)) => {
                self.state.session_error = Some(error);
                self.accessible()
            }
            Message::SessionResult(Ok(_)) => Task::none(),
            Message::AudioResult(Err(error)) => {
                eprintln!("Audio : {error}");
                Task::none()
            }
            Message::AudioResult(Ok(())) => Task::none(),
            Message::OsdExpire(serial) => {
                self.osd
                    .expire(serial, std::time::Instant::now(), self.design.reduced);
                self.sync_osd_surface(None)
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
        if self.osd_surface.is_some_and(|(_, win)| win == id) {
            if !self.osd.is_visible() {
                return panel::idle_layer();
            }
            return osd::overlay_view(&self.osd, &self.design);
        }
        if self.notif_surface.is_some_and(|(_, win)| win == id) {
            if !self.notifications.is_overlay_visible() {
                return panel::idle_layer();
            }
            return notifications::overlay_view(&self.notifications, &self.design)
                .map(Message::Notif);
        }
        let Some((key, edge)) = self.edge_of(id) else {
            return panel::idle_layer();
        };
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
        match edge {
            Edge::Top => panel::animated_system(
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
        }
    }
    fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions: Vec<_> = self
            .surfaces
            .iter()
            .chain(self.tops.iter())
            .chain(self.bottoms.iter())
            .chain(self.rights.iter())
            .map(|(key, surface)| {
                surface
                    .bridge
                    .subscription()
                    .with(*key)
                    .map(|(key, request)| Message::Accessible(key, request))
            })
            .collect();
        if !self.force_reduced {
            subscriptions.push(Subscription::run(appearance));
        }
        let card_animating = matches!(self.state.panel, Some((_, Edge::Bottom | Edge::Right)))
            && self
                .card_panel
                .as_ref()
                .is_some_and(|c| c.motion.needs_frames(self.design.reduced, true));
        if self.motion.needs_frames(self.design.reduced)
            || card_animating
            || self.osd.needs_frames(self.design.reduced)
            || self.notifications.needs_frames(self.design.reduced)
        {
            subscriptions.push(window::frames().map(Message::Frame));
        }
        if matches!(self.state.panel, Some((_, Edge::Top))) {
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
            iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick),
            self.control.subscription().map(Message::Control),
            event::listen_with(|event, _, id| Some(Message::Native(id, event))),
        ]);
        Subscription::batch(subscriptions)
    }
}
fn active_hyprland_window() -> Option<String> {
    let out = std::process::Command::new("hyprctl")
        .args(["-j", "activewindow"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    val.get("address")
        .and_then(serde_json::Value::as_str)
        .filter(|a| !a.is_empty() && *a != "0x0")
        .map(str::to_owned)
}

fn focus_hyprland_window(address: &str) {
    let lua_expr = format!("hl.dsp.focus({{ window = \"address:{address}\" }})");
    if let Ok(out) = std::process::Command::new("hyprctl")
        .args(["dispatch", &lua_expr])
        .output()
        && out.stdout.trim_ascii() == b"ok"
    {
        return;
    }
    let _ = std::process::Command::new("hyprctl")
        .args(["dispatch", "focuswindow", &format!("address:{address}")])
        .output();
}

fn focused_hyprland_monitor() -> Option<String> {
    let out = std::process::Command::new("hyprctl")
        .args(["-j", "monitors"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    val.as_array()?
        .iter()
        .find(|m| m.get("focused").and_then(serde_json::Value::as_bool) == Some(true))
        .and_then(|m| m.get("name").and_then(serde_json::Value::as_str))
        .map(str::to_owned)
}

fn fonts(
    path: &std::path::Path,
    loaded: &mut Vec<std::borrow::Cow<'static, [u8]>>,
) -> Result<(), String> {
    for entry in std::fs::read_dir(path).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_dir() {
            fonts(&path, loaded)?;
        } else if path.extension().is_some_and(|e| e == "ttf") {
            loaded.push(std::borrow::Cow::Owned(
                std::fs::read(path).map_err(|e| e.to_string())?,
            ));
        }
    }
    Ok(())
}
fn run() -> Result<(), (u8, String)> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let command = control::parse(&args).map_err(|e| (2, e))?;
    let force_reduced = matches!(command, Command::RunReduced | Command::RunReducedNoDbus);
    let enable_notif_dbus = !matches!(command, Command::RunNoDbus | Command::RunReducedNoDbus);
    match command {
        Command::Help => {
            println!(
                "greninja [--reduced-motion|--no-notifications-dbus|--help|--version|spaces [--output NOM]|system [--output NOM]|launcher [--output NOM]|panel [ID] [--output NOM]|picker [--output NOM] [--spec JSON]|osd --kind volume|brightness --value <0..100> [--muted] [--subtitle TEXT] [--output NOM]|notify --title TITRE [--body CORPS] [--app NOM] [--urgency low|normal|critical] [--action CLE:LIBELLE] [--timeout MS]|dnd [on|off|toggle]|focus --output NOM|quit]\nLancement volontaire ; aucun autostart ni réglage Hyprland installé."
            );
            return Ok(());
        }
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
    let app = Mutex::new(Some(App {
        state: ShellState::default(),
        design,
        clock,
        surfaces: BTreeMap::new(),
        tops: BTreeMap::new(),
        bottoms: BTreeMap::new(),
        rights: BTreeMap::new(),
        arm_serial: 0,
        motion: panel::Motion::default(),
        card_panel: None,
        launcher_index: LauncherIndex::default(),
        cached_apps: Vec::new(),
        previous_window: None,
        app_runner: Arc::new(LiveAppRunner),
        external_panels,
        active_external_panel: None,
        external_runner: Arc::new(LiveExternalPanelRunner),
        pending_picker: None,
        card_activate_serial: 0,
        force_reduced,
        control: service,
        fatal: fatal.clone(),
        ipc: hyprland::Service::new(),
        outputs: wayland::OutputService::new(connection.clone()),
        output_handles: BTreeMap::new(),
        pending_focus: None,
        focus_epoch: 0,
        activation_serial: 0,
        metrics: SystemMetrics::default(),
        metrics_source: Arc::new(system::LiveMetrics::new()),
        executor: Arc::new(system::LiveExecutor),
        osd: OsdState::default(),
        osd_surface: None,
        notifications: NotificationStore::new(notif_next_id),
        notif_surface: None,
        notif_dbus,
    }));
    let mut settings = Settings {
        antialiasing: true,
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
