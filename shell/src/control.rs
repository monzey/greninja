use crate::{notifications::Urgency, osd::OsdKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Run,
    RunReduced,
    RunNoDbus,
    RunReducedNoDbus,
    Help,
    Version,
    Focus(String),
    Spaces(Option<String>),
    System(Option<String>),
    Launcher(Option<String>),
    ExternalPanel {
        id: Option<String>,
        output: Option<String>,
    },
    Input {
        output: Option<String>,
        title: String,
        placeholder: String,
    },
    Picker {
        output: Option<String>,
        spec: Option<String>,
    },
    Loading(String),
    Osd {
        kind: OsdKind,
        value: u8,
        muted: bool,
        subtitle: Option<String>,
        output: Option<String>,
    },
    Notify {
        title: String,
        body: String,
        app: Option<String>,
        urgency: Urgency,
        actions: Vec<(String, String)>,
        timeout_ms: Option<i32>,
    },
    Dnd(Option<bool>),
    Lock {
        reduced: bool,
    },
    Quit,
}
fn parse_osd(args: &[&str]) -> Result<Command, String> {
    let mut kind: Option<OsdKind> = None;
    let mut value: Option<u8> = None;
    let mut muted = false;
    let mut subtitle: Option<String> = None;
    let mut output: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--kind" => {
                let raw = args.get(i + 1).ok_or("Option --kind sans valeur")?;
                kind = Some(
                    OsdKind::parse(raw)
                        .ok_or_else(|| format!("Type OSD invalide : {raw} (volume|brightness)"))?,
                );
                i += 2;
            }
            "--value" => {
                let raw = args.get(i + 1).ok_or("Option --value sans valeur")?;
                let parsed: u8 = raw
                    .parse()
                    .map_err(|_| format!("Valeur OSD invalide : {raw} (0..100)"))?;
                if parsed > 100 {
                    return Err(format!("Valeur OSD hors bornes : {parsed} (0..100)"));
                }
                value = Some(parsed);
                i += 2;
            }
            "--muted" => {
                muted = true;
                i += 1;
            }
            "--subtitle" => {
                let raw = args.get(i + 1).ok_or("Option --subtitle sans valeur")?;
                if !raw.is_empty() {
                    subtitle = Some((*raw).into());
                }
                i += 2;
            }
            "--output" => {
                let raw = args.get(i + 1).ok_or("Option --output sans valeur")?;
                if raw.is_empty() {
                    return Err("Option --output vide".into());
                }
                output = Some((*raw).into());
                i += 2;
            }
            other => return Err(format!("Argument OSD invalide : {other}")),
        }
    }
    let kind = kind.ok_or("Option --kind requise (volume|brightness)")?;
    let value = value.ok_or("Option --value requise (0..100)")?;
    Ok(Command::Osd {
        kind,
        value,
        muted,
        subtitle,
        output,
    })
}

fn parse_notify(args: &[&str]) -> Result<Command, String> {
    let mut title: Option<String> = None;
    let mut body = String::new();
    let mut app: Option<String> = None;
    let mut urgency = Urgency::Normal;
    let mut actions: Vec<(String, String)> = Vec::new();
    let mut timeout_ms: Option<i32> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--title" => {
                let raw = args.get(i + 1).ok_or("Option --title sans valeur")?;
                if raw.is_empty() {
                    return Err("Option --title vide".into());
                }
                title = Some((*raw).into());
                i += 2;
            }
            "--body" => {
                let raw = args.get(i + 1).ok_or("Option --body sans valeur")?;
                body = (*raw).into();
                i += 2;
            }
            "--app" => {
                let raw = args.get(i + 1).ok_or("Option --app sans valeur")?;
                if !raw.is_empty() {
                    app = Some((*raw).into());
                }
                i += 2;
            }
            "--urgency" => {
                let raw = args.get(i + 1).ok_or("Option --urgency sans valeur")?;
                urgency = Urgency::parse(raw)
                    .ok_or_else(|| format!("Urgence invalide : {raw} (low|normal|critical)"))?;
                i += 2;
            }
            "--action" => {
                let raw = args.get(i + 1).ok_or("Option --action sans valeur")?;
                let (k, l) = raw
                    .split_once(':')
                    .filter(|(k, l)| !k.is_empty() && !l.is_empty())
                    .ok_or_else(|| format!("Action invalide : {raw} (format cle:libelle)"))?;
                actions.push((k.into(), l.into()));
                i += 2;
            }
            "--timeout" => {
                let raw = args.get(i + 1).ok_or("Option --timeout sans valeur")?;
                let ms: i32 = raw
                    .parse()
                    .map_err(|_| format!("Timeout invalide : {raw}"))?;
                timeout_ms = Some(ms);
                i += 2;
            }
            other => return Err(format!("Argument notify invalide : {other}")),
        }
    }
    let title = title.ok_or("Option --title requise")?;
    Ok(Command::Notify {
        title,
        body,
        app,
        urgency,
        actions,
        timeout_ms,
    })
}

pub fn parse(args: &[String]) -> Result<Command, String> {
    let slice: Vec<&str> = args.iter().map(String::as_str).collect();
    match slice.as_slice() {
        [] => Ok(Command::Run),
        ["--reduced-motion"] => Ok(Command::RunReduced),
        ["--no-notifications-dbus"] => Ok(Command::RunNoDbus),
        ["--reduced-motion", "--no-notifications-dbus"]
        | ["--no-notifications-dbus", "--reduced-motion"] => Ok(Command::RunReducedNoDbus),
        ["--help"] => Ok(Command::Help),
        ["--version"] => Ok(Command::Version),
        ["quit"] => Ok(Command::Quit),
        ["loading"] => Ok(Command::Loading(String::new())),
        ["loading", "--texte", label] if label.len() <= LOADING_LABEL_LIMIT => {
            Ok(Command::Loading((*label).into()))
        }
        ["osd", rest @ ..] => parse_osd(rest),
        ["notify", rest @ ..] => parse_notify(rest),
        ["dnd"] | ["dnd", "toggle"] => Ok(Command::Dnd(None)),
        ["dnd", "on"] => Ok(Command::Dnd(Some(true))),
        ["dnd", "off"] => Ok(Command::Dnd(Some(false))),
        ["lock"] => Ok(Command::Lock { reduced: false }),
        ["lock", "--reduced-motion"] => Ok(Command::Lock { reduced: true }),
        ["spaces"] => Ok(Command::Spaces(None)),
        ["spaces", "--output", name] if !name.is_empty() => {
            Ok(Command::Spaces(Some((*name).into())))
        }
        ["system"] => Ok(Command::System(None)),
        ["system", "--output", name] if !name.is_empty() => {
            Ok(Command::System(Some((*name).into())))
        }
        ["launcher"] => Ok(Command::Launcher(None)),
        ["launcher", "--output", name] if !name.is_empty() => {
            Ok(Command::Launcher(Some((*name).into())))
        }
        ["panel"] => Ok(Command::ExternalPanel {
            id: None,
            output: None,
        }),
        ["panel", "--output", name] if !name.is_empty() => Ok(Command::ExternalPanel {
            id: None,
            output: Some((*name).into()),
        }),
        ["panel", id] if !id.is_empty() && !id.starts_with('-') => Ok(Command::ExternalPanel {
            id: Some((*id).into()),
            output: None,
        }),
        ["panel", id, "--output", name]
            if !id.is_empty() && !id.starts_with('-') && !name.is_empty() =>
        {
            Ok(Command::ExternalPanel {
                id: Some((*id).into()),
                output: Some((*name).into()),
            })
        }
        ["input", args @ ..] => {
            let mut output = None;
            let mut title = None;
            let mut placeholder = None;
            for pair in args.chunks(2) {
                let [flag, value] = pair else {
                    return Err("Option de saisie incomplète".into());
                };
                let field = match *flag {
                    "--output" if !value.is_empty() => &mut output,
                    "--title" => &mut title,
                    "--placeholder" => &mut placeholder,
                    _ => return Err("Option de saisie invalide".into()),
                };
                if field.replace((*value).to_owned()).is_some() {
                    return Err("Option répétée".into());
                }
            }
            Ok(Command::Input {
                output,
                title: title.unwrap_or_default(),
                placeholder: placeholder.unwrap_or_default(),
            })
        }
        ["picker"] => Ok(Command::Picker {
            output: None,
            spec: None,
        }),
        ["picker", "--output", name] if !name.is_empty() => Ok(Command::Picker {
            output: Some((*name).into()),
            spec: None,
        }),
        ["picker", "--spec", spec] if !spec.is_empty() => Ok(Command::Picker {
            output: None,
            spec: Some((*spec).into()),
        }),
        ["picker", spec] if !spec.is_empty() && !spec.starts_with('-') => Ok(Command::Picker {
            output: None,
            spec: Some((*spec).into()),
        }),
        ["picker", "--output", name, "--spec", spec] if !name.is_empty() && !spec.is_empty() => {
            Ok(Command::Picker {
                output: Some((*name).into()),
                spec: Some((*spec).into()),
            })
        }
        ["picker", "--spec", spec, "--output", name] if !name.is_empty() && !spec.is_empty() => {
            Ok(Command::Picker {
                output: Some((*name).into()),
                spec: Some((*spec).into()),
            })
        }
        ["focus", "--output", name] if !name.is_empty() => Ok(Command::Focus((*name).into())),
        _ => Err("Arguments invalides ; utiliser --help".into()),
    }
}

use iced::{Subscription, futures::SinkExt};
use serde_json::{Value, json};
use std::{
    fs,
    hash::{Hash, Hasher},
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{UnixListener, UnixStream},
    sync::oneshot,
};

const LOADING_LABEL_LIMIT: usize = 512;
const LOADING_DELAY: Duration = Duration::from_millis(200);
pub const LIMIT: u64 = 4096;
pub const PICKER_LIMIT: u64 = 256 * 1024;
pub const TRANSPORT: Duration = Duration::from_secs(2);
pub const FOCUS: Duration = Duration::from_secs(1);
pub fn socket_path() -> Result<PathBuf, String> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(|p| PathBuf::from(p).join("greninja/control.sock"))
        .ok_or("XDG_RUNTIME_DIR absent".into())
}
pub fn decode(bytes: &[u8]) -> Result<Command, &'static str> {
    if bytes.len() as u64 > LIMIT {
        return Err("invalid-request");
    }
    decode_with_limit(bytes, LIMIT)
}
pub fn decode_wire(bytes: &[u8]) -> Result<Command, &'static str> {
    decode_with_limit(bytes, PICKER_LIMIT)
}
fn decode_with_limit(bytes: &[u8], max_len: u64) -> Result<Command, &'static str> {
    if bytes.len() as u64 > max_len {
        return Err("invalid-request");
    }
    let value: Value = serde_json::from_slice(bytes).map_err(|_| "invalid-request")?;
    if value.get("version").and_then(Value::as_u64) != Some(1) {
        return Err("unsupported-version");
    }
    let cmd = value.get("command").and_then(Value::as_str);
    if cmd != Some("picker") && bytes.len() as u64 > LIMIT {
        return Err("invalid-request");
    }
    match cmd {
        Some("quit") => Ok(Command::Quit),
        Some("loading") => {
            let label = value
                .get("label")
                .and_then(Value::as_str)
                .ok_or("invalid-request")?;
            if label.len() > LOADING_LABEL_LIMIT
                || value.as_object().is_none_or(|obj| obj.len() != 3)
            {
                return Err("invalid-request");
            }
            Ok(Command::Loading(label.to_owned()))
        }
        Some("spaces") => Ok(Command::Spaces(
            value
                .get("output")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
        )),
        Some("system") => Ok(Command::System(
            value
                .get("output")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
        )),
        Some("launcher") => Ok(Command::Launcher(
            value
                .get("output")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
        )),
        Some("panel") => Ok(Command::ExternalPanel {
            id: value
                .get("id")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
            output: value
                .get("output")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
        }),
        Some("input") => Ok(Command::Input {
            output: match &value["output"] {
                Value::Null => None,
                Value::String(name) if !name.is_empty() => Some(name.clone()),
                _ => return Err("invalid-request"),
            },
            title: value["title"].as_str().ok_or("invalid-request")?.into(),
            placeholder: value["placeholder"]
                .as_str()
                .ok_or("invalid-request")?
                .into(),
        }),
        Some("picker") => {
            let spec_val = value.get("spec").ok_or("invalid-request")?;
            let spec_str = match spec_val {
                Value::String(s) if !s.is_empty() => s.clone(),
                Value::Object(_) => {
                    serde_json::to_string(spec_val).map_err(|_| "invalid-request")?
                }
                _ => return Err("invalid-request"),
            };
            Ok(Command::Picker {
                output: value
                    .get("output")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned),
                spec: Some(spec_str),
            })
        }
        Some("focus") => value
            .get("output")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(|s| Command::Focus(s.into()))
            .ok_or("invalid-request"),
        Some("osd") => {
            let kind = value
                .get("kind")
                .and_then(Value::as_str)
                .and_then(OsdKind::parse)
                .ok_or("invalid-request")?;
            let val = value
                .get("value")
                .and_then(Value::as_u64)
                .filter(|v| *v <= 100)
                .ok_or("invalid-request")? as u8;
            let muted = value.get("muted").and_then(Value::as_bool).unwrap_or(false);
            let subtitle = value
                .get("subtitle")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            let output = value
                .get("output")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            Ok(Command::Osd {
                kind,
                value: val,
                muted,
                subtitle,
                output,
            })
        }
        Some("notify") => {
            let title = value
                .get("title")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .ok_or("invalid-request")?;
            let body = value
                .get("body")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let app = value
                .get("app")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            let urgency = value
                .get("urgency")
                .and_then(Value::as_str)
                .map(|s| Urgency::parse(s).ok_or("invalid-request"))
                .transpose()?
                .unwrap_or(Urgency::Normal);
            let mut actions = Vec::new();
            if let Some(arr) = value.get("actions").and_then(Value::as_array) {
                for item in arr {
                    let pair = item.as_array().ok_or("invalid-request")?;
                    if pair.len() != 2 {
                        return Err("invalid-request");
                    }
                    let k = pair[0]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .ok_or("invalid-request")?;
                    let l = pair[1]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .ok_or("invalid-request")?;
                    actions.push((k.into(), l.into()));
                }
            }
            let timeout_ms = value
                .get("timeout_ms")
                .and_then(Value::as_i64)
                .map(|v| v as i32);
            Ok(Command::Notify {
                title,
                body,
                app,
                urgency,
                actions,
                timeout_ms,
            })
        }
        Some("dnd") => Ok(Command::Dnd(value.get("enabled").and_then(Value::as_bool))),
        _ => Err("invalid-request"),
    }
}
pub fn response(error: Option<&str>) -> Value {
    match error {
        Some(error) => json!({"ok":false,"error":error}),
        None => json!({"ok":true}),
    }
}
async fn line(stream: &mut UnixStream, max_len: u64) -> Result<Vec<u8>, String> {
    // Read bytewise to enforce the frame limit before allocating an unbounded line.
    let mut bytes = Vec::new();
    loop {
        let byte = stream.read_u8().await.map_err(|e| e.to_string())?;
        if byte == b'\n' {
            return Ok(bytes);
        }
        bytes.push(byte);
        if bytes.len() as u64 > max_len {
            return Err("invalid-request".into());
        }
    }
}
async fn write(stream: &mut UnixStream, value: &Value) -> Result<(), String> {
    let mut bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    stream.write_all(&bytes).await.map_err(|e| e.to_string())
}
#[derive(Debug)]
pub struct Request {
    pub command: Command,
    pub serial: u64,
    reply: Mutex<Option<oneshot::Sender<Value>>>,
}
impl Request {
    pub fn respond(&self, error: Option<&str>) {
        self.respond_value(response(error));
    }
    pub fn respond_value(&self, value: Value) {
        if let Some(reply) = self.reply.lock().unwrap().take() {
            let _ = reply.send(value);
        }
    }
}
#[derive(Debug, Clone)]
pub enum ControlEvent {
    Request(Arc<Request>),
    Cancel(u64),
    LoadingStarted { serial: u64, label: String },
    LoadingEnded(u64),
    Stopped,
}

pub struct Server {
    listener: std::os::unix::net::UnixListener,
    path: PathBuf,
    inode: u64,
}
fn private_directory(path: &Path) -> Result<(), String> {
    let uid = fs::metadata("/proc/self").map_err(|e| e.to_string())?.uid();
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o077 != 0 {
        return Err("Répertoire runtime non privé ou propriétaire incorrect".into());
    }
    Ok(())
}
impl Server {
    pub fn bind(path: &Path) -> Result<Self, String> {
        let dir = path.parent().ok_or("Chemin runtime invalide")?;
        private_directory(dir.parent().ok_or("Runtime invalide")?)?;
        match fs::DirBuilder::new().mode(0o700).create(dir) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.to_string()),
        }
        private_directory(dir)?;
        if let Ok(meta) = fs::symlink_metadata(path) {
            use std::os::unix::fs::FileTypeExt;
            if !meta.file_type().is_socket()
                || meta.uid() != fs::metadata(dir).map_err(|e| e.to_string())?.uid()
            {
                return Err("Endpoint non sûr".into());
            }
            match std::os::unix::net::UnixStream::connect(path) {
                Ok(_) => return Err("Une instance est déjà active".into()),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::NotFound
                    ) =>
                {
                    fs::remove_file(path).map_err(|e| e.to_string())?
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        let listener = std::os::unix::net::UnixListener::bind(path).map_err(|e| e.to_string())?;
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let inode = fs::symlink_metadata(path).map_err(|e| e.to_string())?.ino();
        Ok(Self {
            listener,
            path: path.into(),
            inode,
        })
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        if fs::symlink_metadata(&self.path).is_ok_and(|m| m.ino() == self.inode) {
            let _ = fs::remove_file(&self.path);
            if let Some(dir) = self.path.parent() {
                let _ = fs::remove_dir(dir);
            }
        }
    }
}
#[derive(Clone)]
pub struct Service(Arc<Mutex<Option<Server>>>);
impl Hash for Service {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.0).hash(state);
    }
}
impl Service {
    pub fn new(server: Server) -> Self {
        Self(Arc::new(Mutex::new(Some(server))))
    }
    pub fn subscription(&self) -> Subscription<ControlEvent> {
        Subscription::run_with(self.clone(), |service| {
            let service = service.clone();
            iced::stream::channel(32, async move |output| {
                let server = service.0.lock().unwrap().take();
                let Some(server) = server else {
                    return;
                };
                let Ok(cloned) = server.listener.try_clone() else {
                    return;
                };
                let Ok(listener) = UnixListener::from_std(cloned) else {
                    return;
                };
                let permits = Arc::new(tokio::sync::Semaphore::new(32));
                let mut serial = 0;
                while let Ok((mut stream, _)) = listener.accept().await {
                    let Ok(permit) = permits.clone().try_acquire_owned() else {
                        continue;
                    };
                    serial += 1;
                    let mut output = output.clone();
                    tokio::spawn(async move {
                        let _permit = permit;
                        let operation = async {
                            let bytes =
                                tokio::time::timeout(TRANSPORT, line(&mut stream, PICKER_LIMIT))
                                    .await
                                    .map_err(|_| "timeout".to_string())??;
                            let command = match decode_wire(&bytes) {
                                Ok(c) => c,
                                Err(e) => return write(&mut stream, &response(Some(e))).await,
                            };
                            if let Command::Loading(label) = command {
                                // Le délai de transport couvre uniquement la négociation. La
                                // connexion reste ensuite ouverte aussi longtemps que le client.
                                tokio::time::timeout(
                                    TRANSPORT,
                                    write(&mut stream, &response(None)),
                                )
                                .await
                                .map_err(|_| "timeout".to_string())??;
                                if tokio::time::timeout(LOADING_DELAY, stream.read_u8())
                                    .await
                                    .is_err()
                                {
                                    output
                                        .send(ControlEvent::LoadingStarted { serial, label })
                                        .await
                                        .map_err(|e| e.to_string())?;
                                    let _ = stream.read_u8().await;
                                    let _ = output.send(ControlEvent::LoadingEnded(serial)).await;
                                }
                                return Ok(());
                            }
                            let focus = matches!(command, Command::Focus(_));
                            let picker =
                                matches!(command, Command::Picker { .. } | Command::Input { .. });
                            let quit = matches!(command, Command::Quit);
                            let (tx, rx) = oneshot::channel();
                            let request = Arc::new(Request {
                                command,
                                serial,
                                reply: Mutex::new(Some(tx)),
                            });
                            output
                                .send(ControlEvent::Request(request))
                                .await
                                .map_err(|e| e.to_string())?;
                            let value = if focus {
                                match tokio::time::timeout(FOCUS, rx).await {
                                    Ok(Ok(value)) => value,
                                    _ => {
                                        let _ = output.send(ControlEvent::Cancel(serial)).await;
                                        response(Some("focus-failed"))
                                    }
                                }
                            } else if picker {
                                rx.await.map_err(|e| e.to_string())?
                            } else {
                                tokio::time::timeout(TRANSPORT, rx)
                                    .await
                                    .map_err(|_| "timeout".to_string())?
                                    .map_err(|e| e.to_string())?
                            };
                            tokio::time::timeout(TRANSPORT, write(&mut stream, &value))
                                .await
                                .map_err(|_| "timeout".to_string())??;
                            if quit {
                                let _ = output.send(ControlEvent::Stopped).await;
                            }
                            Ok::<(), String>(())
                        };
                        let _ = operation.await;
                    });
                }
            })
        })
    }
}
pub async fn client(path: &Path, command: &Command) -> Result<Value, String> {
    let is_picker = matches!(command, Command::Picker { .. } | Command::Input { .. });
    let io_fut = async {
        let mut stream = UnixStream::connect(path).await.map_err(|e| e.to_string())?;
        let request = match command {
            Command::Quit => json!({"version":1,"command":"quit"}),
            Command::Spaces(output) => json!({"version":1,"command":"spaces","output":output}),
            Command::Input {
                output,
                title,
                placeholder,
            } => {
                json!({"version":1,"command":"input","output":output,"title":title,"placeholder":placeholder})
            }
            Command::System(output) => json!({"version":1,"command":"system","output":output}),
            Command::Launcher(output) => json!({"version":1,"command":"launcher","output":output}),
            Command::ExternalPanel { id, output } => {
                json!({"version":1,"command":"panel","id":id,"output":output})
            }
            Command::Picker { output, spec } => {
                let spec_str = spec
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| "Spécification JSON picker absente".to_string())?;
                json!({"version":1,"command":"picker","output":output,"spec":spec_str})
            }
            Command::Focus(output) => json!({"version":1,"command":"focus","output":output}),
            Command::Osd {
                kind,
                value,
                muted,
                subtitle,
                output,
            } => json!({
                "version": 1,
                "command": "osd",
                "kind": kind.as_str(),
                "value": value,
                "muted": muted,
                "subtitle": subtitle,
                "output": output,
            }),
            Command::Notify {
                title,
                body,
                app,
                urgency,
                actions,
                timeout_ms,
            } => json!({
                "version": 1,
                "command": "notify",
                "title": title,
                "body": body,
                "app": app,
                "urgency": urgency.as_str(),
                "actions": actions.iter().map(|(k, l)| json!([k, l])).collect::<Vec<_>>(),
                "timeout_ms": timeout_ms,
            }),
            Command::Dnd(enabled) => json!({"version": 1, "command": "dnd", "enabled": enabled}),
            _ => return Err("Commande de contrôle invalide".into()),
        };
        write(&mut stream, &request).await?;
        let value = serde_json::from_slice(&line(&mut stream, PICKER_LIMIT).await?)
            .map_err(|e| e.to_string())?;
        if matches!(command, Command::Quit) {
            let mut end = Vec::new();
            stream
                .read_to_end(&mut end)
                .await
                .map_err(|e| e.to_string())?;
        }
        Ok(value)
    };
    if is_picker {
        io_fut.await
    } else {
        tokio::time::timeout(TRANSPORT, io_fut)
            .await
            .map_err(|_| "Délai de contrôle dépassé".to_string())?
    }
}

/// Seul le libellé est envoyé au shell. Le propriétaire du flux détermine
/// la durée de vie de l'indicateur en fermant son extrémité.
pub async fn loading_session(path: &Path, label: &str) -> Result<UnixStream, String> {
    let request = json!({"version":1,"command":"loading","label":label});
    tokio::time::timeout(TRANSPORT, async {
        let mut stream = UnixStream::connect(path).await.map_err(|e| e.to_string())?;
        write(&mut stream, &request).await?;
        let reply: Value =
            serde_json::from_slice(&line(&mut stream, LIMIT).await?).map_err(|e| e.to_string())?;
        if reply["ok"] != true {
            return Err(reply.to_string());
        }
        Ok(stream)
    })
    .await
    .map_err(|_| "timeout".to_string())?
}

/// Register both shutdown signals before returning the future to the runtime.
pub fn shutdown_signal() -> Result<impl std::future::Future<Output = ()> + Send, String> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut terminate = signal(SignalKind::terminate()).map_err(|e| e.to_string())?;
    let mut interrupt = signal(SignalKind::interrupt()).map_err(|e| e.to_string())?;
    Ok(async move {
        tokio::select! {_=terminate.recv()=>{},_=interrupt.recv()=>{}}
    })
}
