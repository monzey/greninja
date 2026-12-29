//! Notifications natives `org.freedesktop.Notifications` (« Ligne de nuit », Lot 4).
//! Pile de toasts Layer::Overlay (haut-droite, exclusive_zone: 0, sans focus clavier),
//! démon D-Bus zbus avec dégradation propre si un autre démon (ex. Caelestia) possède déjà le nom.
pub use greninja_ui::notifications::*;
use iced::{Subscription, futures::SinkExt};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
};
pub const DBUS_NAME: &str = "org.freedesktop.Notifications";
pub const DBUS_PATH: &str = "/org/freedesktop/Notifications";
// ============================================================================
// Démon D-Bus org.freedesktop.Notifications (zbus)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DbusStatus {
    Active,
    AlreadyOwned,
    Unavailable(String),
}

#[derive(Debug, Clone)]
pub enum DbusEvent {
    Status(DbusStatus),
    Notify(IncomingNotification),
    Close(u32),
}

#[derive(Debug, Clone)]
enum DbusSignal {
    NotificationClosed(u32, CloseReason),
    ActionInvoked(u32, String),
}

fn parse_actions(raw: Vec<String>) -> Vec<NotifAction> {
    let mut actions = Vec::new();
    let mut iter = raw.into_iter();
    while let (Some(key), Some(label)) = (iter.next(), iter.next()) {
        if key.is_empty() || label.is_empty() {
            continue;
        }
        let lower = key.to_ascii_lowercase();
        let is_dismiss = matches!(lower.as_str(), "dismiss" | "ignore" | "cancel" | "close");
        let primary = actions.is_empty() && !is_dismiss;
        actions.push(NotifAction {
            key,
            label,
            primary,
        });
    }
    actions
}

fn parse_urgency_hint(hints: &HashMap<String, zbus::zvariant::OwnedValue>) -> Urgency {
    let Some(val) = hints.get("urgency") else {
        return Urgency::Normal;
    };
    if let Ok(v) = u8::try_from(val) {
        return Urgency::from_u8(v);
    }
    if let Ok(v) = i32::try_from(val) {
        return Urgency::from_u8(v.clamp(0, 2) as u8);
    }
    if let Ok(v) = u32::try_from(val) {
        return Urgency::from_u8(v.min(2) as u8);
    }
    Urgency::Normal
}

struct NotificationsDbus {
    events: tokio::sync::mpsc::UnboundedSender<DbusEvent>,
    next_id: Arc<AtomicU32>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl NotificationsDbus {
    fn get_capabilities(&self) -> Vec<String> {
        vec!["actions".into(), "body".into(), "persistence".into()]
    }

    fn get_server_information(&self) -> (String, String, String, String) {
        (
            "greninja".into(),
            "Greninja".into(),
            env!("CARGO_PKG_VERSION").into(),
            "1.2".into(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: Vec<String>,
        hints: HashMap<String, zbus::zvariant::OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        let id = if replaces_id > 0 {
            replaces_id
        } else {
            let allocated = self.next_id.fetch_add(1, Ordering::Relaxed);
            if allocated == 0 {
                self.next_id.fetch_add(1, Ordering::Relaxed)
            } else {
                allocated
            }
        };

        let incoming = IncomingNotification {
            id_override: Some(id),
            replaces_id,
            app_name: app_name.into(),
            app_icon: app_icon.into(),
            summary: summary.into(),
            body: body.into(),
            actions: parse_actions(actions),
            urgency: parse_urgency_hint(&hints),
            expire_timeout_ms: Some(expire_timeout),
            time_label: None,
        };
        let _ = self.events.send(DbusEvent::Notify(incoming));
        id
    }

    async fn close_notification(&self, id: u32) {
        let _ = self.events.send(DbusEvent::Close(id));
    }

    #[zbus(signal)]
    async fn notification_closed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        id: u32,
        reason: u32,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn action_invoked(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        id: u32,
        action_key: &str,
    ) -> zbus::Result<()>;
}

/// Poignée d'émission de signaux D-Bus (`ActionInvoked` / `NotificationClosed`).
#[derive(Clone)]
pub struct DbusEmitter {
    signals: tokio::sync::mpsc::UnboundedSender<DbusSignal>,
}

impl DbusEmitter {
    pub fn emit_closed(&self, id: u32, reason: CloseReason) {
        let _ = self
            .signals
            .send(DbusSignal::NotificationClosed(id, reason));
    }

    pub fn emit_action_invoked(&self, id: u32, action_key: String) {
        let _ = self.signals.send(DbusSignal::ActionInvoked(id, action_key));
    }
}

/// Démarre le démon `org.freedesktop.Notifications` sur une connexion D-Bus donnée
/// (session ou bus privé de test). Si un autre démon (ex. Caelestia) possède déjà le nom,
/// retourne `DbusStatus::AlreadyOwned` sans erreur fatale.
pub async fn start_on_connection(
    connection: zbus::Connection,
    events: tokio::sync::mpsc::UnboundedSender<DbusEvent>,
    next_id: Arc<AtomicU32>,
) -> Result<(DbusStatus, DbusEmitter, tokio::task::JoinHandle<()>), String> {
    let (sig_tx, mut sig_rx) = tokio::sync::mpsc::unbounded_channel::<DbusSignal>();
    let iface = NotificationsDbus {
        events: events.clone(),
        next_id,
    };

    connection
        .object_server()
        .at(DBUS_PATH, iface)
        .await
        .map_err(|e| e.to_string())?;

    let flags = zbus::fdo::RequestNameFlags::DoNotQueue.into();
    let status = match connection.request_name_with_flags(DBUS_NAME, flags).await {
        Ok(zbus::fdo::RequestNameReply::PrimaryOwner)
        | Ok(zbus::fdo::RequestNameReply::AlreadyOwner) => DbusStatus::Active,
        Ok(zbus::fdo::RequestNameReply::Exists)
        | Ok(zbus::fdo::RequestNameReply::InQueue)
        | Err(zbus::Error::NameTaken) => DbusStatus::AlreadyOwned,
        Err(e) => DbusStatus::Unavailable(e.to_string()),
    };

    let _ = events.send(DbusEvent::Status(status.clone()));

    let handle = tokio::spawn(async move {
        let _keep_alive = &connection;
        while let Some(sig) = sig_rx.recv().await {
            if let Ok(iface_ref) = connection
                .object_server()
                .interface::<_, NotificationsDbus>(DBUS_PATH)
                .await
            {
                let emitter = iface_ref.signal_emitter();
                match sig {
                    DbusSignal::NotificationClosed(id, reason) => {
                        let _ =
                            NotificationsDbus::notification_closed(emitter, id, reason.as_u32())
                                .await;
                    }
                    DbusSignal::ActionInvoked(id, key) => {
                        let _ = NotificationsDbus::action_invoked(emitter, id, &key).await;
                    }
                }
            }
        }
    });

    Ok((status, DbusEmitter { signals: sig_tx }, handle))
}

/// Service Iced pour le démon D-Bus `org.freedesktop.Notifications` de session.
#[derive(Clone)]
pub struct NotificationService {
    next_id: Arc<AtomicU32>,
    enabled: bool,
    signals: Arc<Mutex<Option<DbusEmitter>>>,
}

impl std::hash::Hash for NotificationService {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.next_id).hash(state);
        self.enabled.hash(state);
    }
}

impl NotificationService {
    pub fn new(next_id: Arc<AtomicU32>, enabled: bool) -> Self {
        Self {
            next_id,
            enabled,
            signals: Arc::new(Mutex::new(None)),
        }
    }

    pub fn emit_closed(&self, id: u32, reason: CloseReason) {
        if let Some(emitter) = self.signals.lock().unwrap().as_ref() {
            emitter.emit_closed(id, reason);
        }
    }

    pub fn emit_action_invoked(&self, id: u32, key: String) {
        if let Some(emitter) = self.signals.lock().unwrap().as_ref() {
            emitter.emit_action_invoked(id, key);
        }
    }

    pub fn subscription(&self) -> Subscription<DbusEvent> {
        if !self.enabled {
            return Subscription::none();
        }
        Subscription::run_with(self.clone(), |service| {
            let service = service.clone();
            iced::stream::channel(32, async move |mut output| {
                let connection = match zbus::Connection::session().await {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = output
                            .send(DbusEvent::Status(DbusStatus::Unavailable(e.to_string())))
                            .await;
                        return;
                    }
                };
                let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
                match start_on_connection(connection, tx, Arc::clone(&service.next_id)).await {
                    Ok((status, emitter, _task)) => {
                        *service.signals.lock().unwrap() = Some(emitter);
                        if status == DbusStatus::AlreadyOwned {
                            eprintln!(
                                "greninja: org.freedesktop.Notifications déjà actif sur la session — mode passif (CLI `greninja notify` disponible)"
                            );
                        }
                        while let Some(ev) = rx.recv().await {
                            if output.send(ev).await.is_err() {
                                break;
                            }
                        }
                    }
                    Err(e) => {
                        let _ = output
                            .send(DbusEvent::Status(DbusStatus::Unavailable(e)))
                            .await;
                    }
                }
            })
        })
    }
}
