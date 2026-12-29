//! Hyprland IPC adapter. All connections are confined to the selected instance.
use crate::{Snapshot, Workspace, WorkspaceId};
use iced::{Subscription, futures::SinkExt};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader},
    net::UnixStream,
    sync::{Notify, mpsc, watch},
};

pub fn parse_snapshot(
    monitors: &[u8],
    workspaces: &[u8],
    generation: u64,
) -> Result<Snapshot, String> {
    fn array(bytes: &[u8]) -> Result<Vec<Value>, String> {
        serde_json::from_slice::<Value>(bytes)
            .map_err(|e| e.to_string())?
            .as_array()
            .cloned()
            .ok_or("Tableau JSON attendu".into())
    }
    fn string<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
        value
            .get(key)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("Champ {key} absent ou invalide"))
    }
    fn identity(value: &Value, empty: bool) -> Result<WorkspaceId, String> {
        if let Some(id) = value.get("id").and_then(Value::as_i64)
            && (id != 0 || empty)
        {
            return Ok(id.into());
        }
        if let Some(address) = value.get("address").and_then(Value::as_str) {
            if empty && address.is_empty() {
                return Ok(0.into());
            }
            if !address.is_empty() {
                return Ok(WorkspaceId::Named(address.into()));
            }
        }
        Err("Identité d’espace invalide".into())
    }
    let mut active = BTreeMap::new();
    let mut focused_output = None;
    for monitor in array(monitors)? {
        let name = string(&monitor, "name")?;
        if monitor.get("focused").and_then(Value::as_bool) == Some(true) {
            focused_output = Some(name.to_owned());
        }
        let workspace = monitor
            .get("activeWorkspace")
            .ok_or("activeWorkspace absent")?;
        let id = identity(workspace, true)?;
        if active.insert(name.to_owned(), id).is_some() {
            return Err("Moniteur dupliqué".into());
        }
    }
    let mut ordered = BTreeMap::new();
    let mut legacy_named = BTreeMap::new();
    for workspace in array(workspaces)? {
        let name = string(&workspace, "name")?;
        let output = string(&workspace, "monitor")?;
        if workspace.get("type").and_then(Value::as_str) == Some("special")
            || workspace
                .get("address")
                .and_then(Value::as_str)
                .is_some_and(|address| address.starts_with("special:"))
            || name == "special"
            || name.starts_with("special:")
        {
            continue;
        }
        let clean_name = name.strip_prefix("name:").unwrap_or(name);
        let mut id = identity(&workspace, false)?;
        if workspace.get("address").is_none()
            && let WorkspaceId::Number(number) = &id
            && *number < 0
        {
            let number = *number;
            id = WorkspaceId::Named(format!("name:{clean_name}"));
            legacy_named.insert(number, id.clone());
        }
        if !active.contains_key(output) {
            return Err("Espace sans moniteur dans le snapshot".into());
        }
        if ordered
            .insert(
                id.clone(),
                Workspace {
                    id,
                    name: clean_name.into(),
                    output: output.into(),
                },
            )
            .is_some()
        {
            return Err("Espace dupliqué".into());
        }
    }
    for id in active.values_mut() {
        if let WorkspaceId::Number(number) = id
            && let Some(named) = legacy_named.get(number)
        {
            *id = named.clone();
        }
    }
    for (output, id) in &active {
        if id != &WorkspaceId::Number(0) && !ordered.get(id).is_some_and(|w| &w.output == output) {
            return Err("Espace actif incohérent".into());
        }
    }
    Ok(Snapshot {
        generation,
        active,
        focused_output,
        workspaces: ordered.into_values().collect(),
        windows: Vec::new(),
    })
}
/// Clients are optional. A bad payload must not fail the workspace snapshot.
pub fn parse_clients(bytes: &[u8]) -> Result<Vec<crate::Window>, String> {
    let values = serde_json::from_slice::<Value>(bytes).map_err(|e| e.to_string())?;
    let array = values.as_array().ok_or("Tableau JSON attendu")?;
    let mut windows = Vec::new();
    for client in array {
        if client.get("hidden").and_then(Value::as_bool) == Some(true)
            || client.get("mapped").and_then(Value::as_bool) == Some(false)
        {
            continue;
        }
        let Some(workspace) = client.get("workspace") else {
            continue;
        };
        let name = workspace.get("name").and_then(Value::as_str).unwrap_or("");
        if name == "special" || name.starts_with("special:") {
            continue;
        }
        let id = if let Some(id) = workspace.get("id").and_then(Value::as_i64) {
            if id > 0 {
                WorkspaceId::Number(id)
            } else if id < 0 && !name.is_empty() {
                let clean_name = name.strip_prefix("name:").unwrap_or(name);
                WorkspaceId::Named(format!("name:{clean_name}"))
            } else {
                continue;
            }
        } else if let Some(address) = workspace
            .get("address")
            .and_then(Value::as_str)
            .filter(|address| !address.is_empty())
        {
            WorkspaceId::Named(address.into())
        } else {
            continue;
        };
        let title = client
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let class = client
            .get("class")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        if title.is_empty() && class.is_empty() {
            continue;
        }
        windows.push(crate::Window {
            workspace: id,
            title,
            class,
        });
    }
    Ok(windows)
}
pub const RESPONSE_LIMIT: u64 = 1024 * 1024;
pub const EVENT_LIMIT: usize = 64 * 1024;
pub const QUEUE_LIMIT: usize = 256;
pub const REQUEST_TIMEOUT: Duration = Duration::from_millis(500);
pub async fn request(directory: &Path, command: &str) -> Result<Vec<u8>, String> {
    tokio::time::timeout(REQUEST_TIMEOUT, async {
        let mut socket = UnixStream::connect(directory.join(".socket.sock"))
            .await
            .map_err(|e| e.to_string())?;
        socket
            .write_all(command.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        let mut response = vec![];
        (&mut socket)
            .take(RESPONSE_LIMIT + 1)
            .read_to_end(&mut response)
            .await
            .map_err(|e| e.to_string())?;
        if response.len() as u64 > RESPONSE_LIMIT {
            return Err("Réponse IPC excessive".into());
        }
        Ok(response)
    })
    .await
    .map_err(|_| "Délai IPC dépassé".to_string())?
}
pub async fn read_event(reader: &mut (impl AsyncRead + Unpin)) -> Result<String, String> {
    let mut bytes = vec![];
    loop {
        let byte = reader.read_u8().await.map_err(|e| e.to_string())?;
        if byte == b'\n' {
            return String::from_utf8(bytes).map_err(|e| e.to_string());
        }
        bytes.push(byte);
        if bytes.len() > EVENT_LIMIT {
            return Err("Ligne IPC excessive".into());
        }
    }
}
pub fn invalidates(line: &str) -> bool {
    line.split_once(">>").is_some_and(|(kind, _)| {
        matches!(
            kind,
            "workspace"
                | "workspacev2"
                | "focusedmon"
                | "focusedmonv2"
                | "monitoradded"
                | "monitoraddedv2"
                | "monitorremoved"
                | "monitorremovedv2"
                | "createworkspace"
                | "createworkspacev2"
                | "destroyworkspace"
                | "destroyworkspacev2"
                | "moveworkspace"
                | "moveworkspacev2"
                | "renameworkspace"
                | "configreloaded"
                | "openwindow"
                | "closewindow"
                | "movewindow"
                | "movewindowv2"
                | "windowtitle"
                | "activewindow"
        )
    })
}

fn is_title_event(line: &str) -> bool {
    line.split_once(">>")
        .is_some_and(|(kind, _)| kind == "windowtitle")
}

fn is_focus_only_event(line: &str) -> bool {
    line.split_once(">>")
        .is_some_and(|(kind, _)| kind == "activewindow")
}
#[derive(Debug, Clone)]
pub enum IpcEvent {
    Syncing,
    Snapshot(Snapshot),
    Lost(String),
    Rejected(String),
}
#[derive(Debug, Clone)]
struct Activation {
    output: String,
    id: WorkspaceId,
    generation: u64,
}
// Hyprland cursorpos and the monitor origins use global logical coordinates.
// Keep the geometry from the existing snapshot instead of querying it on each move.
#[derive(Debug)]
struct MonitorBand {
    name: String,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl MonitorBand {
    fn parse(monitor: &Value) -> Option<Self> {
        let scale = monitor["scale"].as_f64()?;
        let rotated = monitor["transform"].as_u64().unwrap_or(0) % 2 == 1;
        let (width_key, height_key) = if rotated {
            ("height", "width")
        } else {
            ("width", "height")
        };
        if scale <= 0. {
            return None;
        }
        Some(Self {
            name: monitor["name"].as_str()?.into(),
            x: monitor["x"].as_f64()?,
            y: monitor["y"].as_f64()?,
            width: (monitor[width_key].as_f64()? / scale).round(),
            height: (monitor[height_key].as_f64()? / scale).round(),
        })
    }

    fn approach(
        &self,
        x: f64,
        y: f64,
        watch_top: bool,
        watch_bottom: bool,
    ) -> Option<crate::edge_hint::Side> {
        if !(self.x..self.x + self.width).contains(&x) {
            return None;
        }
        let range = f64::from(crate::edge_hint::RANGE);
        if watch_top && (self.y..self.y + range).contains(&y) {
            return Some(crate::edge_hint::Side::Top);
        }
        if watch_bottom && (self.y + self.height - range..self.y + self.height).contains(&y) {
            return Some(crate::edge_hint::Side::Bottom);
        }
        None
    }
}

struct Inner {
    bands: Mutex<Vec<MonitorBand>>,
    directory: Option<PathBuf>,
    commands: mpsc::Sender<Activation>,
    receiver: Mutex<Option<mpsc::Receiver<Activation>>>,
    track_titles: Arc<AtomicBool>,
    stale_titles: Arc<AtomicBool>,
    wake_refresh: Arc<Notify>,
}
#[derive(Clone)]
pub struct Service(Arc<Inner>);
impl Hash for Service {
    fn hash<H: Hasher>(&self, h: &mut H) {
        Arc::as_ptr(&self.0).hash(h);
    }
}
impl Default for Service {
    fn default() -> Self {
        Self::new()
    }
}
impl Service {
    pub fn new() -> Self {
        Self::configured(None)
    }
    pub fn for_instance(directory: PathBuf) -> Self {
        Self::configured(Some(directory))
    }
    fn configured(directory: Option<PathBuf>) -> Self {
        let (tx, rx) = mpsc::channel(1);
        Self(Arc::new(Inner {
            bands: Mutex::default(),
            directory,
            commands: tx,
            receiver: Mutex::new(Some(rx)),
            track_titles: Arc::new(AtomicBool::new(true)),
            stale_titles: Arc::new(AtomicBool::new(false)),
            wake_refresh: Arc::new(Notify::new()),
        }))
    }

    /// Active ou suspend le rafraîchissement immédiat sur changement de titre de fenêtre.
    /// Hors panneau affichant les fenêtres, les changements de titre marquent seulement
    /// les titres comme périmés et déclenchent une synchronisation dès réactivation.
    pub fn set_track_titles(&self, enabled: bool) {
        let was = self.0.track_titles.swap(enabled, Ordering::Relaxed);
        if enabled && !was && self.0.stale_titles.swap(false, Ordering::Relaxed) {
            self.0.wake_refresh.notify_one();
        }
    }
    pub fn activate(
        &self,
        id: impl Into<WorkspaceId>,
        generation: u64,
        output: &str,
    ) -> Result<(), String> {
        self.0
            .commands
            .try_send(Activation {
                output: output.into(),
                id: id.into(),
                generation,
            })
            .map_err(|_| "Commande déjà en cours".into())
    }
    fn directory(&self) -> Option<PathBuf> {
        self.0.directory.clone().or_else(|| {
            std::env::var_os("XDG_RUNTIME_DIR")
                .zip(std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok())
                .filter(|(_, instance)| {
                    !instance.is_empty() && !instance.contains('/') && instance != ".."
                })
                .map(|(runtime, instance)| PathBuf::from(runtime).join("hypr").join(instance))
        })
    }

    /// Wayland only delivers pointer events inside our one-pixel strip.
    /// Sample passively, notify Iced only when entering/leaving a watched approach zone.
    pub fn edge_approach(
        &self,
        watch_top: bool,
        watch_bottom: bool,
    ) -> Subscription<Option<(String, crate::edge_hint::Side)>> {
        Subscription::run_with(
            (self.clone(), watch_top, watch_bottom),
            |(service, watch_top, watch_bottom)| {
                let service = service.clone();
                let watch_top = *watch_top;
                let watch_bottom = *watch_bottom;
                iced::stream::channel(1, async move |mut output| {
                    if !watch_top && !watch_bottom {
                        return;
                    }
                    let Some(directory) = service.directory() else {
                        return;
                    };
                    let mut previous: Option<Option<(String, crate::edge_hint::Side)>> = None;
                    loop {
                        let cursor = request(&directory, "j/cursorpos")
                            .await
                            .ok()
                            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
                        let cursor_available = cursor.is_some();
                        let current = cursor.and_then(|point| {
                            let x = point["x"].as_f64()?;
                            let y = point["y"].as_f64()?;
                            service.0.bands.lock().unwrap().iter().find_map(|band| {
                                band.approach(x, y, watch_top, watch_bottom)
                                    .map(|side| (band.name.clone(), side))
                            })
                        });
                        if cursor_available && previous.as_ref() != Some(&current) {
                            if output.send(current.clone()).await.is_err() {
                                return;
                            }
                            previous = Some(current);
                        } else if !cursor_available
                            && previous.as_ref().is_some_and(Option::is_some)
                        {
                            if output.send(None).await.is_err() {
                                return;
                            }
                            previous = Some(None);
                        }
                        let interval = if cursor_available { 80 } else { 2000 };
                        tokio::time::sleep(Duration::from_millis(interval)).await;
                    }
                })
            },
        )
    }

    /// Passive approach sampling restricted to the top edge.
    pub fn top_approach(&self) -> Subscription<Option<String>> {
        self.edge_approach(true, false)
            .map(|hit| hit.map(|(name, _)| name))
    }

    pub fn subscription(&self) -> Subscription<IpcEvent> {
        Subscription::run_with(self.clone(), |service| {
            let service = service.clone();
            iced::stream::channel(32, async move |mut output| {
                let receiver = service.0.receiver.lock().unwrap().take();
                let Some(mut commands) = receiver else {
                    return;
                };
                let mut generation = 1;
                loop {
                    let directory = service.directory();
                    let result = match directory {
                        Some(directory) => {
                            session(
                                &directory,
                                generation,
                                &mut commands,
                                &mut output,
                                &service.0.bands,
                                &service.0.track_titles,
                                &service.0.stale_titles,
                                &service.0.wake_refresh,
                            )
                            .await
                        }
                        None => Err("Instance Hyprland absente".into()),
                    };
                    if let Err(error) = result
                        && output.send(IpcEvent::Lost(error)).await.is_err()
                    {
                        return;
                    }
                    generation += 1;
                    while commands.try_recv().is_ok() {}
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            })
        })
    }
}
/// Pending notifications are bounded; overflow lives outside the queue.
#[derive(Clone)]
pub struct Invalidations {
    sender: mpsc::Sender<()>,
    overflow: Arc<std::sync::atomic::AtomicBool>,
}
impl Invalidations {
    pub fn new() -> (Self, mpsc::Receiver<()>) {
        let (tx, rx) = mpsc::channel(QUEUE_LIMIT);
        (
            Self {
                sender: tx,
                overflow: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
            rx,
        )
    }
    pub fn notify(&self) {
        if self.sender.try_send(()).is_err() {
            self.overflow
                .store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }
    pub fn take_overflow(&self) -> bool {
        self.overflow
            .swap(false, std::sync::atomic::Ordering::SeqCst)
    }
}
#[allow(clippy::too_many_arguments)]
async fn session(
    directory: &Path,
    generation: u64,
    commands: &mut mpsc::Receiver<Activation>,
    output: &mut iced::futures::channel::mpsc::Sender<IpcEvent>,
    bands: &Mutex<Vec<MonitorBand>>,
    track_titles: &Arc<AtomicBool>,
    stale_titles: &Arc<AtomicBool>,
    wake_refresh: &Arc<Notify>,
) -> Result<(), String> {
    let socket = tokio::time::timeout(
        REQUEST_TIMEOUT,
        UnixStream::connect(directory.join(".socket2.sock")),
    )
    .await
    .map_err(|_| "Connexion événementielle expirée")?
    .map_err(|e| e.to_string())?;
    let (notices, mut events) = Invalidations::new();
    let (lost_tx, mut lost) = watch::channel(None::<String>);
    let reader_notices = notices.clone();
    let reader_track_titles = Arc::clone(track_titles);
    let reader_stale_titles = Arc::clone(stale_titles);
    let reader = tokio::spawn(async move {
        let mut socket = BufReader::new(socket);
        loop {
            match read_event(&mut socket).await {
                Ok(line) => {
                    if is_focus_only_event(&line) {
                        // `parse_clients` n'exploite pas la fenêtre active : éviter
                        // trois requêtes IPC et un redraw à chaque changement de focus.
                        continue;
                    }
                    if is_title_event(&line) && !reader_track_titles.load(Ordering::Relaxed) {
                        reader_stale_titles.store(true, Ordering::Relaxed);
                        continue;
                    }
                    if invalidates(&line) {
                        reader_notices.notify();
                    }
                }
                Err(error) => {
                    let _ = lost_tx.send(Some(error));
                    break;
                }
            }
        }
    });
    // Always abort the event reader when this connection generation ends.
    struct Reader(tokio::task::JoinHandle<()>);
    impl Drop for Reader {
        fn drop(&mut self) {
            self.0.abort();
        }
    }
    let _reader = Reader(reader);
    let mut dirty = true;
    let mut lua = false;
    let mut confirmed: Option<Snapshot> = None;
    let mut health = tokio::time::interval(Duration::from_secs(2));
    health.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    health.tick().await;
    loop {
        if dirty {
            if confirmed.is_none() {
                output
                    .send(IpcEvent::Syncing)
                    .await
                    .map_err(|e| e.to_string())?;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
            while events.try_recv().is_ok() {}
            notices.take_overflow();
            stale_titles.store(false, Ordering::Relaxed);
            let read = async {
                let monitors = request(directory, "j/monitors").await?;
                let workspaces = request(directory, "j/workspaces").await?;
                let screens: Vec<Value> =
                    serde_json::from_slice(&monitors).map_err(|e| e.to_string())?;
                let modern = screens.iter().any(|m| {
                    m.get("activeWorkspace")
                        .and_then(|w| w.get("address"))
                        .is_some()
                });
                let top_bands = screens
                    .iter()
                    .filter_map(MonitorBand::parse)
                    .collect::<Vec<_>>();
                let mut snapshot = parse_snapshot(&monitors, &workspaces, generation)?;
                if let Ok(bytes) = request(directory, "j/clients").await
                    && let Ok(windows) = parse_clients(&bytes)
                {
                    snapshot.windows = windows;
                }
                Ok::<_, String>((snapshot, modern, top_bands))
            };
            tokio::pin!(read);
            dirty = false;
            let (snapshot, modern, top_bands) = loop {
                tokio::select! {
                    result=&mut read=>break result?,
                    notice=events.recv()=>{if notice.is_none(){return Err("Flux fermé".into());}dirty=true;},
                    _=lost.changed()=>return Err(lost.borrow().clone().unwrap_or("Flux fermé".into())),
                }
            };
            while events.try_recv().is_ok() {
                dirty = true;
            }
            dirty |= notices.take_overflow();
            if !dirty {
                *bands.lock().unwrap() = top_bands;
                lua = modern;
                let changed = confirmed.as_ref() != Some(&snapshot);
                confirmed = Some(snapshot.clone());
                if changed {
                    output
                        .send(IpcEvent::Snapshot(snapshot))
                        .await
                        .map_err(|e| e.to_string())?;
                }
            }
            continue;
        }
        tokio::select! {
            notice=events.recv()=>{if notice.is_none(){return Err("Flux fermé".into());}dirty=true;},
            _=lost.changed()=>return Err(lost.borrow().clone().unwrap_or("Flux fermé".into())),
            _=wake_refresh.notified()=>dirty=true,
            _=health.tick()=>dirty=true,
            command=commands.recv()=>if let Some(command)=command {
                if command.generation!=generation {output.send(IpcEvent::Rejected("Commande périmée".into())).await.map_err(|e|e.to_string())?;continue;}
                if !confirmed.as_ref().is_some_and(|snapshot|snapshot.workspaces.iter().any(|w|w.id==command.id && w.output==command.output)) {
                    output.send(IpcEvent::Rejected("Cible disparue ou déplacée".into())).await.map_err(|e|e.to_string())?;continue;
                }
                let wire=match activation_command(&command.id,lua){Ok(wire)=>wire,Err(error)=>{output.send(IpcEvent::Rejected(error)).await.map_err(|e|e.to_string())?;continue;}};
                let mut response=request(directory,&wire).await?;
                if response.trim_ascii() != b"ok" {
                    // Hyprland 0.55+ Lua configs expose `j/monitors` without `address`, so `lua`
                    // may still be false on the first switch; try both Lua (`hl.dsp.focus`) and
                    // legacy (`dispatch workspace`) forms with and without leading `/`.
                    let mut fallbacks: Vec<(String, bool)> = Vec::new();
                    if let WorkspaceId::Number(n) = &command.id {
                        let lua_num = format!("dispatch hl.dsp.focus({{ workspace = {n} }})");
                        fallbacks.push((lua_num.clone(), true));
                        fallbacks.push((format!("/{lua_num}"), true));
                    }
                    if let Ok(lua_wire) = activation_command(&command.id, true) {
                        if !lua {
                            fallbacks.push((lua_wire.clone(), true));
                        }
                        fallbacks.push((format!("/{lua_wire}"), true));
                    }
                    if let Ok(legacy) = activation_command(&command.id, false) {
                        fallbacks.push((format!("/{legacy}"), false));
                        if lua {
                            fallbacks.push((legacy, false));
                        }
                    }
                    for (fallback, is_lua) in fallbacks {
                        if let Ok(retry) = request(directory, &fallback).await
                            && retry.trim_ascii() == b"ok"
                        {
                            lua = is_lua;
                            response = retry;
                            break;
                        }
                    }
                }
                if response.trim_ascii() != b"ok" {
                    let msg = String::from_utf8_lossy(&response).into_owned();
                    eprintln!("greninja: activation workspace {} rejetée : {msg}", command.id);
                    output.send(IpcEvent::Rejected(msg)).await.map_err(|e|e.to_string())?;
                } else if confirmed
                    .as_ref()
                    .is_some_and(|s| s.active.get(&command.output) == Some(&command.id))
                {
                    // If the target workspace is already active on another monitor, explicitly
                    // focus that monitor so cross-monitor selection always lands on it.
                    let mon_cmd = if lua {
                        format!(
                            "dispatch hl.dsp.focus({{ monitor = \"{}\" }})",
                            command.output.replace('\\', "\\\\").replace('"', "\\\"")
                        )
                    } else {
                        format!("/dispatch focusmonitor {}", command.output)
                    };
                    let _ = request(directory, &mon_cmd).await;
                }
                dirty=true;
            }else{return Err("Commandes fermées".into());}
        }
    }
}

pub fn activation_command(id: &WorkspaceId, lua: bool) -> Result<String, String> {
    let address = id.to_string();
    if !lua {
        if address.chars().any(char::is_control) {
            return Err("Adresse non représentable par le protocole historique".into());
        }
        return Ok(format!("dispatch workspace {address}"));
    }
    let mut literal = String::from("\"");
    for character in address.chars() {
        match character {
            '"' | '\\' => {
                literal.push('\\');
                literal.push(character);
            }
            c if c.is_control() => {
                use std::fmt::Write;
                let mut bytes = [0; 4];
                for byte in c.encode_utf8(&mut bytes).as_bytes() {
                    write!(&mut literal, "\\{byte:03}").unwrap();
                }
            }
            c => literal.push(c),
        }
    }
    literal.push('"');
    Ok(format!(
        "dispatch hl.dsp.focus({{ workspace = {literal} }})"
    ))
}

#[cfg(test)]
mod approach_tests {
    use super::*;
    use crate::edge_hint::Side;

    #[test]
    fn approach_respects_monitor_offsets_fractional_scale_and_rotation() {
        let rotated = MonitorBand::parse(&serde_json::json!({
            "name":"DP-1","x":-1440,"y":-80,"scale":1.5,"transform":1,
            "width":3840,"height":2160
        }))
        .unwrap();
        assert_eq!(rotated.approach(-1440., -80., true, true), Some(Side::Top));
        assert_eq!(rotated.approach(-1., -49., true, true), Some(Side::Top));
        assert_eq!(rotated.approach(0., -80., true, true), None);
        assert_eq!(rotated.approach(-1., -48., true, true), None);
        // Rotated height = 3840 / 1.5 = 2560, bottom band = [-80 + 2560 - 32 .. -80 + 2560) = [2448 .. 2480)
        assert_eq!(rotated.approach(-720., 2447., true, true), None);
        assert_eq!(
            rotated.approach(-720., 2448., true, true),
            Some(Side::Bottom)
        );
        assert_eq!(
            rotated.approach(-720., 2479., true, true),
            Some(Side::Bottom)
        );
        assert_eq!(rotated.approach(-720., 2480., true, true), None);
        assert_eq!(rotated.approach(-720., 2460., true, false), None);
        assert!(MonitorBand::parse(&serde_json::json!({"name":"DP-1"})).is_none());
    }

    #[test]
    fn approach_reports_only_crossings_on_the_selected_instance() {
        use iced::futures::{StreamExt, stream};
        use std::os::unix::fs::DirBuilderExt;

        let path = std::env::temp_dir().join(format!("greninja-edge-{}", std::process::id()));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let socket = tokio::net::UnixListener::bind(path.join(".socket.sock")).unwrap();
            let service = Service::for_instance(path.clone());
            service.0.bands.lock().unwrap().push(MonitorBand {
                name: "DP-1".into(),
                x: 0.,
                y: 0.,
                width: 1920.,
                height: 1080.,
            });
            let recipe =
                iced::advanced::subscription::into_recipes(service.edge_approach(true, true))
                    .pop()
                    .unwrap();
            let mut messages = recipe.stream(Box::pin(stream::pending()));
            let server = async {
                for y in [128, 20, 9, 33, 1055, 1079, 900] {
                    let (mut client, _) = socket.accept().await.unwrap();
                    let mut request = [0; 11];
                    client.read_exact(&mut request).await.unwrap();
                    assert_eq!(&request, b"j/cursorpos");
                    client
                        .write_all(serde_json::json!({"x":500,"y":y}).to_string().as_bytes())
                        .await
                        .unwrap();
                }
            };
            let observe = async {
                assert_eq!(messages.next().await, Some(None));
                assert_eq!(
                    messages.next().await,
                    Some(Some(("DP-1".into(), Side::Top)))
                );
                assert_eq!(messages.next().await, Some(None));
                assert_eq!(
                    messages.next().await,
                    Some(Some(("DP-1".into(), Side::Bottom)))
                );
                assert_eq!(messages.next().await, Some(None));
            };
            tokio::time::timeout(Duration::from_secs(3), async {
                tokio::join!(server, observe)
            })
            .await
            .unwrap();
        });
        std::fs::remove_file(path.join(".socket.sock")).unwrap();
        std::fs::remove_dir(path).unwrap();
    }
}
