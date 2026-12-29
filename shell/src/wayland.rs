//! Layer-shell configuration, kept separate from the state and Milotic views.
use iced::window;
use iced_layershell::{
    actions::{LayerShellCustomAction, LayerShellCustomActionWithId},
    reexport::{Anchor, KeyboardInteractivity, Layer, NewLayerShellSettings, OutputOption},
    settings::{LayerShellSettings, StartMode},
};

pub fn background_settings() -> LayerShellSettings {
    LayerShellSettings {
        anchor: Anchor::Top | Anchor::Left | Anchor::Right,
        layer: Layer::Top,
        exclusive_zone: 0,
        keyboard_interactivity: KeyboardInteractivity::None,
        start_mode: StartMode::Background,
        ..LayerShellSettings::default()
    }
}

/// Four physical pixels, expressed in logical pixels at the output scale.
pub fn strip_px(scale: i32) -> u32 {
    strip_px_for(4, scale)
}

/// Convert a desired physical pixel thickness into logical pixels for the output scale.
pub fn strip_px_for(physical_px: u32, scale: i32) -> u32 {
    (physical_px.max(1) as f32 / scale.max(1) as f32)
        .ceil()
        .max(1.0) as u32
}

pub fn strip_for_edge(
    output: String,
    edge: crate::TriggerEdge,
    px: u32,
) -> Option<NewLayerShellSettings> {
    match edge {
        crate::TriggerEdge::Top => Some(top_strip(output, px)),
        crate::TriggerEdge::Bottom => Some(bottom_strip(output, px)),
        crate::TriggerEdge::Left => Some(left_strip(output, px)),
        crate::TriggerEdge::Right => Some(right_strip(output, px)),
        crate::TriggerEdge::None => None,
    }
}

pub fn fullscreen_panel(output: String) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: Some((0, 0)),
        layer: Layer::Overlay,
        anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
        exclusive_zone: Some(0),
        margin: Some((0, 0, 0, 0)),
        keyboard_interactivity: KeyboardInteractivity::Exclusive,
        output_option: OutputOption::OutputName(output),
        events_transparent: false,
        namespace: Some("greninja-panel".into()),
    }
}

/// Marge externe de la surface Wayland, incluse dans la distance au bord inférieur.
pub const OSD_MARGIN: i32 = 16;

/// Surface OSD et chargement partagée, sans focus ni interception du pointeur.
pub fn osd_surface(output: String) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: Some((520, 152)),
        layer: Layer::Overlay,
        anchor: Anchor::Bottom,
        exclusive_zone: Some(0),
        margin: Some((0, 0, OSD_MARGIN, 0)),
        keyboard_interactivity: KeyboardInteractivity::None,
        output_option: OutputOption::OutputName(output),
        events_transparent: true,
        namespace: Some("greninja-osd".into()),
    }
}

/// Passive preview. Keep the actual input region on the narrow trigger strip.
pub fn hint_surface(output: String) -> NewLayerShellSettings {
    hint_surface_for(output, crate::edge_hint::Side::Top)
}

/// Passive edge hint anchored to the top or bottom screen edge.
pub fn hint_surface_for(output: String, side: crate::edge_hint::Side) -> NewLayerShellSettings {
    let (anchor, namespace) = match side {
        crate::edge_hint::Side::Top => (Anchor::Top, "greninja-edge-hint"),
        crate::edge_hint::Side::Bottom => (Anchor::Bottom, "greninja-edge-hint-bottom"),
    };
    NewLayerShellSettings {
        size: Some(crate::edge_hint::SIZE),
        anchor,
        margin: Some((0, 0, 0, 0)),
        namespace: Some(namespace.into()),
        ..osd_surface(output)
    }
}

/// Surface dédiée à la pile de notifications (haut-droite, Layer::Overlay, sans focus clavier).
pub fn notifications_surface(output: String) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: Some((crate::notifications::NOTIF_SURFACE_WIDTH, 0)),
        layer: Layer::Overlay,
        anchor: Anchor::Top | Anchor::Bottom | Anchor::Right,
        exclusive_zone: Some(0),
        margin: Some((12, 0, 12, 0)),
        keyboard_interactivity: KeyboardInteractivity::None,
        output_option: OutputOption::OutputName(output),
        events_transparent: false,
        namespace: Some("greninja-notifications".into()),
    }
}

pub fn top_strip(output: String, px: u32) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: Some((0, px)),
        layer: Layer::Top,
        anchor: Anchor::Top | Anchor::Left | Anchor::Right,
        exclusive_zone: Some(0),
        margin: Some((0, 0, 0, 0)),
        keyboard_interactivity: KeyboardInteractivity::None,
        output_option: OutputOption::OutputName(output),
        events_transparent: false,
        namespace: Some("greninja".into()),
    }
}

pub fn left_strip(output: String, px: u32) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: Some((px, 0)),
        layer: Layer::Top,
        anchor: Anchor::Left | Anchor::Top | Anchor::Bottom,
        exclusive_zone: Some(0),
        // (top, right, bottom, left): the corner stays on the top strip.
        margin: Some((px as i32, 0, 0, 0)),
        keyboard_interactivity: KeyboardInteractivity::None,
        output_option: OutputOption::OutputName(output),
        events_transparent: false,
        namespace: Some("greninja".into()),
    }
}

pub fn bottom_strip(output: String, px: u32) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: Some((0, px)),
        layer: Layer::Top,
        anchor: Anchor::Bottom | Anchor::Left | Anchor::Right,
        exclusive_zone: Some(0),
        margin: Some((0, 0, 0, 0)),
        keyboard_interactivity: KeyboardInteractivity::None,
        output_option: OutputOption::OutputName(output),
        events_transparent: false,
        namespace: Some("greninja".into()),
    }
}

pub fn right_strip(output: String, px: u32) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: Some((px, 0)),
        layer: Layer::Top,
        anchor: Anchor::Right | Anchor::Top | Anchor::Bottom,
        exclusive_zone: Some(0),
        margin: Some((px as i32, 0, px as i32, 0)),
        keyboard_interactivity: KeyboardInteractivity::None,
        output_option: OutputOption::OutputName(output),
        events_transparent: false,
        namespace: Some("greninja".into()),
    }
}

pub fn surface_settings(output: String, height: u32) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: Some((0, height)),
        layer: Layer::Top,
        anchor: Anchor::Top | Anchor::Left | Anchor::Right,
        exclusive_zone: Some(height as i32),
        margin: Some((0, 0, 0, 0)),
        keyboard_interactivity: KeyboardInteractivity::None,
        output_option: OutputOption::OutputName(output),
        events_transparent: false,
        namespace: Some("greninja".into()),
    }
}

pub fn open(id: window::Id, settings: NewLayerShellSettings) -> LayerShellCustomActionWithId {
    LayerShellCustomActionWithId::new(None, LayerShellCustomAction::NewLayerShell { id, settings })
}

pub fn keyboard(id: window::Id, engaged: bool) -> LayerShellCustomActionWithId {
    LayerShellCustomActionWithId::new(
        Some(id),
        LayerShellCustomAction::KeyboardInteractivityChange(if engaged {
            KeyboardInteractivity::Exclusive
        } else {
            KeyboardInteractivity::None
        }),
    )
}

pub fn reserve(id: window::Id, height: u32) -> LayerShellCustomActionWithId {
    LayerShellCustomActionWithId::new(
        Some(id),
        LayerShellCustomAction::ExclusiveZoneChange(height as i32),
    )
}

pub fn close(id: window::Id) -> LayerShellCustomActionWithId {
    LayerShellCustomActionWithId::new(Some(id), LayerShellCustomAction::RemoveWindow)
}

/// A registry observer supplies output names independently of Hyprland IPC.
/// The Iced adapter does not forward its own XdgInfoChanged notifications.
pub mod outputs {
    use std::collections::BTreeMap;
    use wayland_client::{
        Connection, Dispatch, QueueHandle,
        protocol::{wl_output, wl_registry},
    };

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Output {
        pub key: u32,
        pub name: String,
        pub scale: i32,
        pub handle: wl_output::WlOutput,
    }
    struct Registry {
        outputs: BTreeMap<u32, (wl_output::WlOutput, Output)>,
        changed: bool,
        unsupported: bool,
    }
    impl Dispatch<wl_registry::WlRegistry, ()> for Registry {
        fn event(
            state: &mut Self,
            registry: &wl_registry::WlRegistry,
            event: wl_registry::Event,
            _: &(),
            _: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            match event {
                wl_registry::Event::Global {
                    name,
                    interface,
                    version,
                } if interface == "wl_output" => {
                    // Output names are guaranteed by wl_output v4 on the reference compositor.
                    if version >= 4 {
                        let output = registry.bind(name, 4, qh, name);
                        state.outputs.insert(
                            name,
                            (
                                output.clone(),
                                Output {
                                    key: name,
                                    name: String::new(),
                                    scale: 1,
                                    handle: output,
                                },
                            ),
                        );
                    } else {
                        state.unsupported = true;
                    }
                }
                wl_registry::Event::GlobalRemove { name } => {
                    if let Some((output, _)) = state.outputs.remove(&name) {
                        output.release();
                        state.changed = true;
                    }
                }
                _ => {}
            }
        }
    }
    impl Dispatch<wl_output::WlOutput, u32> for Registry {
        fn event(
            state: &mut Self,
            _: &wl_output::WlOutput,
            event: wl_output::Event,
            key: &u32,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let Some((_, output)) = state.outputs.get_mut(key) {
                match event {
                    wl_output::Event::Name { name } => output.name = name,
                    wl_output::Event::Scale { factor } => output.scale = factor,
                    wl_output::Event::Done => state.changed = true,
                    _ => {}
                }
            }
        }
    }
    /// Run only from the native entry point, never from headless tests.
    pub fn observe(
        connection: Connection,
        mut publish: impl FnMut(Vec<Output>) -> bool,
    ) -> Result<(), String> {
        let mut queue = connection.new_event_queue();
        let qh = queue.handle();
        connection.display().get_registry(&qh, ());
        let mut registry = Registry {
            outputs: BTreeMap::new(),
            changed: true,
            unsupported: false,
        };
        queue.roundtrip(&mut registry).map_err(|e| e.to_string())?;
        queue.roundtrip(&mut registry).map_err(|e| e.to_string())?;
        loop {
            if registry.unsupported {
                return Err("wl_output v4 requis pour identifier les écrans".into());
            }
            if registry.changed {
                registry.changed = false;
                let outputs = registry
                    .outputs
                    .values()
                    .filter(|(_, o)| !o.name.is_empty())
                    .map(|(_, o)| o.clone())
                    .collect();
                if !publish(outputs) {
                    return Ok(());
                }
            }
            queue
                .blocking_dispatch(&mut registry)
                .map_err(|e| e.to_string())?;
        }
    }
}

/// The observer and renderer share the connection so output handles cannot fall
/// back to another monitor when the named output disappears during creation.
#[derive(Clone)]
pub struct OutputService(std::sync::Arc<wayland_client::Connection>);
impl std::hash::Hash for OutputService {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        std::hash::Hash::hash(&std::sync::Arc::as_ptr(&self.0), h);
    }
}
impl OutputService {
    pub fn new(connection: wayland_client::Connection) -> Self {
        Self(std::sync::Arc::new(connection))
    }
    pub fn subscription(&self) -> iced::Subscription<Result<Vec<outputs::Output>, String>> {
        iced::Subscription::run_with(self.clone(), |service| {
            use iced::futures::{SinkExt, StreamExt};
            let connection = service.0.as_ref().clone();
            iced::stream::channel(8, async move |mut output| {
                let (mut tx, mut rx) = iced::futures::channel::mpsc::channel(8);
                std::thread::spawn(move || {
                    let result = outputs::observe(connection, |outputs| {
                        iced::futures::executor::block_on(tx.send(Ok(outputs))).is_ok()
                    });
                    if let Err(error) = result {
                        let _ = iced::futures::executor::block_on(tx.send(Err(error)));
                    }
                });
                while let Some(value) = rx.next().await {
                    if output.send(value).await.is_err() {
                        break;
                    }
                }
            })
        })
    }
}

/// Fail with a diagnostic before the rendering backend binds required protocols.
pub fn check_protocols(connection: &wayland_client::Connection) -> Result<(), String> {
    use wayland_client::{Dispatch, QueueHandle, protocol::wl_registry};
    #[derive(Default)]
    struct Probe {
        layer_shell: bool,
        old_output: bool,
    }
    impl Dispatch<wl_registry::WlRegistry, ()> for Probe {
        fn event(
            state: &mut Self,
            _: &wl_registry::WlRegistry,
            event: wl_registry::Event,
            _: &(),
            _: &wayland_client::Connection,
            _: &QueueHandle<Self>,
        ) {
            if let wl_registry::Event::Global {
                interface, version, ..
            } = event
            {
                if interface == "zwlr_layer_shell_v1" && version >= 3 {
                    state.layer_shell = true;
                }
                if interface == "wl_output" && version < 4 {
                    state.old_output = true;
                }
            }
        }
    }
    let mut queue = connection.new_event_queue();
    connection.display().get_registry(&queue.handle(), ());
    let mut probe = Probe::default();
    queue.roundtrip(&mut probe).map_err(|e| e.to_string())?;
    if !probe.layer_shell {
        return Err("Session incompatible : wlr-layer-shell v3 requis".into());
    }
    if probe.old_output {
        return Err("Session incompatible : wl_output v4 requis".into());
    }
    Ok(())
}
