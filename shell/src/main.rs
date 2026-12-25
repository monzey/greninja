use iced::{Element, Subscription, Task, event, futures::SinkExt, window};
use iced_layershell::{settings::Settings, to_layer_message};
use milotic_shell::{
    Edge, Effect, Event, Gesture, Output, ShellState, bar,
    clock::Clock,
    control::{self, Command, ControlEvent, Service},
    hyprland::{self, IpcEvent},
    ligne, panel,
    system::{self, MetricsSource, SessionAction, SystemExecutor, SystemMetrics},
    wayland,
};
use milotic_shell::{
    accessibility::{
        self,
        linux::{Bridge, NativeAction, NativeActionRequest},
    },
    tokens::Design,
};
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
    arm_serial: u64,
    motion: panel::Motion,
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
}
#[to_layer_message(multi)]
#[derive(Debug, Clone)]
enum Message {
    Outputs(Result<Vec<wayland::outputs::Output>, String>),
    Tick,
    Ipc(IpcEvent),
    Bar(bar::Message),
    Panel(panel::Message),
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
                    let mut left = wayland::fullscreen_panel(output.name.clone());
                    let mut top = wayland::fullscreen_panel(output.name);
                    if let Some(handle) = self.output_handles.get(&key) {
                        left.output_option =
                            iced_layershell::reexport::OutputOption::Output(handle.clone());
                        top.output_option =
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
                }
                Effect::Remove(key) => {
                    if let Some(surface) = self.surfaces.remove(&key) {
                        tasks.push(Task::done(Message::RemoveWindow(surface.id)));
                    }
                    if let Some(surface) = self.tops.remove(&key) {
                        tasks.push(Task::done(Message::RemoveWindow(surface.id)));
                    }
                }
                Effect::Resize { output, .. } => tasks.extend(self.strip_tasks(output)),
                Effect::Panel { output, edge, open } => {
                    tasks.extend(self.panel_tasks(output, edge, open));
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
                    let exclusive = if engaged {
                        match self.state.panel {
                            Some((key, Edge::Top)) if key == output => top,
                            _ => left,
                        }
                    } else {
                        None
                    };
                    for id in [left, top].into_iter().flatten() {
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
                    if let Err(error) = self.ipc.activate(
                        workspace,
                        generation,
                        &self.state.surfaces[&output].output.name,
                    ) {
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
    fn input_region_task(&self, output: u32, edge: Edge, open: bool) -> Option<Task<Message>> {
        let surface = match edge {
            Edge::Top => self.tops.get(&output)?,
            Edge::Left => self.surfaces.get(&output)?,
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
                    Edge::Left => region.add(0, px, px, (h - px).max(1)),
                }
            }
        });
        Some(Task::done(Message::SetInputRegion { id, callback }))
    }
    fn strip_tasks(&self, output: u32) -> Vec<Task<Message>> {
        let mut tasks = vec![];
        for edge in [Edge::Top, Edge::Left] {
            let open = self.state.panel == Some((output, edge));
            if let Some(task) = self.input_region_task(output, edge, open) {
                tasks.push(task);
            }
        }
        tasks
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
        let ids: Vec<_> = self
            .state
            .snapshot
            .workspaces
            .iter()
            .filter(|w| w.output == surface.output.name)
            .map(|w| w.id.clone())
            .collect();
        if ids.is_empty() {
            return Task::none();
        }
        let current = self
            .state
            .focused_workspace
            .clone()
            .filter(|(key, _)| *key == output)
            .and_then(|(_, id)| ids.iter().position(|w| *w == id));
        let index = match forward {
            Some(forward) => milotic_shell::focus::next_index(current, ids.len(), forward).unwrap(),
            None => current
                .or_else(|| {
                    self.state
                        .snapshot
                        .active
                        .get(&surface.output.name)
                        .and_then(|id| ids.iter().position(|w| w == id))
                })
                .unwrap_or(0),
        };
        self.state.focused_workspace = Some((output, ids[index].clone()));
        let target = iced::advanced::widget::Id::from(bar::control_id(output, &ids[index]));
        iced::widget::operation::focus(target.clone())
            .chain(milotic_shell::focus::reveal_in(
                target,
                bar::scroll_id(output),
            ))
            .map(|()| Message::Noop)
            .chain(self.accessible())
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
        self.tops
            .iter()
            .find(|(_, surface)| surface.id == id)
            .map(|(key, _)| (*key, Edge::Top))
    }
    fn direct(&mut self, output: u32, character: char) -> Task<Message> {
        let needle = character.to_string();
        let Some(surface) = self.state.surfaces.get(&output) else {
            return Task::none();
        };
        let name = surface.output.name.clone();
        let found = self
            .state
            .snapshot
            .workspaces
            .iter()
            .find(|workspace| {
                workspace.output == name
                    && (workspace.id.to_string() == needle || workspace.name == needle)
            })
            .map(|workspace| workspace.id.clone());
        let Some(workspace) = found else {
            return Task::none();
        };
        self.state.gesture(Gesture::Select { output, workspace });
        self.focus_widget(output, None)
    }
    fn panel_focused(&self, output: u32) -> bool {
        match self.state.panel {
            Some((key, Edge::Top)) if key == output => self.window_focused(output, Edge::Top),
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
        let Some((output, edge)) = self.edge_of(id) else {
            return Task::none();
        };
        match event {
            iced::mouse::Event::CursorEntered => {
                self.arm_serial += 1;
                let at = self.arm_serial;
                let task = self.act(Gesture::Enter { output, edge, at });
                if self.state.arm.is_some_and(|arm| arm.at == at) {
                    task.chain(Task::perform(
                        tokio::time::sleep(Duration::from_millis(milotic_shell::EDGE_DELAY_MS)),
                        move |_| Message::EdgeDue(at),
                    ))
                } else {
                    task
                }
            }
            iced::mouse::Event::CursorLeft => self.act(Gesture::Leave { output, edge }),
            iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)
                if self.state.panel.is_none() =>
            {
                let task = self.act(Gesture::Click { output, edge });
                if self.state.panel == Some((output, edge)) {
                    self.chase(output, task)
                } else {
                    task
                }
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
        task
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
                    Command::Spaces(ref name) | Command::System(ref name) => {
                        let edge = if matches!(request.command, Command::Spaces(_)) {
                            Edge::Left
                        } else {
                            Edge::Top
                        };
                        let output = match name {
                            Some(name) => self
                                .state
                                .surfaces
                                .iter()
                                .find(|(_, s)| &s.output.name == name)
                                .map(|(key, _)| *key),
                            None => self.state.surfaces.keys().next().copied(),
                        };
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
                    _ => request.respond(Some("invalid-request")),
                }
                Task::none()
            }
            Message::Control(ControlEvent::Stopped) | Message::Quit => {
                self.effects(Event::Quit).chain(iced::exit())
            }
            Message::Native(id, iced::Event::Window(event)) => {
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
                        };
                        if let Some(surface) = surface {
                            surface.focused = focused;
                            surface.bridge.focus(focused);
                        }
                        let panel_window = self.state.panel == Some((key, edge));
                        if focused && panel_window && self.state.engaged == Some(key) {
                            if let Some(request) = self.pending_focus.take() {
                                request.respond(None);
                            }
                            return self.focus_widget(key, None);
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
                        format!("Barre Milotic — {name}")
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
                        "system-back",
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
                    repeat,
                    ..
                }),
            ) => {
                let Some((output, edge)) = self.edge_of(id) else {
                    return Task::none();
                };
                if self.state.engaged != Some(output)
                    || self.state.panel != Some((output, edge))
                    || !self.window_focused(output, edge)
                {
                    return Task::none();
                }
                if (self.state.pending_session.is_some() || self.state.session_error.is_some())
                    && matches!(
                        key,
                        iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape)
                    )
                {
                    self.state.pending_session = None;
                    self.state.session_error = None;
                    return self.accessible();
                }
                match bar::navigation(&key, modifiers, repeat) {
                    Some(bar::Navigation::Release) => self.act(Gesture::Dismiss),
                    Some(bar::Navigation::Next(forward)) if edge == Edge::Left => {
                        self.focus_widget(output, Some(forward))
                    }
                    Some(bar::Navigation::Direct(character)) if edge == Edge::Left => {
                        self.direct(output, character)
                    }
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

            Message::Noop | Message::Native(_, _) => Task::none(),
            _ => Task::none(),
        }
    }
    fn view(&self, id: window::Id) -> Element<'_, Message> {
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
        }
    }
    fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions: Vec<_> = self
            .surfaces
            .iter()
            .chain(self.tops.iter())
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
        if self.motion.needs_frames(self.design.reduced) {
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
            Subscription::run(signals),
            iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick),
            self.control.subscription().map(Message::Control),
            event::listen_with(|event, _, id| Some(Message::Native(id, event))),
        ]);
        Subscription::batch(subscriptions)
    }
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
    let force_reduced = command == Command::RunReduced;
    match command {
        Command::Help => {
            println!(
                "milotic-shell [--reduced-motion|--help|--version|spaces [--output NOM]|system [--output NOM]|focus --output NOM|quit]\nLancement volontaire ; aucun autostart ni réglage Hyprland installé."
            );
            return Ok(());
        }
        Command::Version => {
            println!("milotic-shell {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Command::Quit | Command::Focus(_) | Command::Spaces(_) | Command::System(_) => {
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
        Command::Run | Command::RunReduced => {}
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
    let app = Mutex::new(Some(App {
        state: ShellState::default(),
        design,
        clock,
        surfaces: BTreeMap::new(),
        tops: BTreeMap::new(),
        arm_serial: 0,
        motion: panel::Motion::default(),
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
    }));
    let mut settings = Settings {
        antialiasing: true,
        with_connection: Some(iced_layershell::reexport::WithConnection::Value(connection)),
        layer_settings: wayland::background_settings(),
        default_font: iced::Font::with_name("Chakra Petch"),
        ..Settings::default()
    };
    let dir = std::env::var("MILOTIC_SANS_DIR")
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
                        panel::preload_portraits()
                    },
                    |()| Message::Noop,
                ),
            )
        },
        "milotic-shell",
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
