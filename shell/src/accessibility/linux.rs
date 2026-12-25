//! Linux Button accessibility bridge. Constructed only by the native application.
use crate::accessibility::{self, ButtonNode};
use accesskit::{
    Action, ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, Node, NodeId,
    Rect, Role, TreeId, TreeInfo, TreeUpdate,
};
use iced::{
    Subscription, Task,
    advanced::widget::Id,
    futures::{SinkExt, StreamExt, channel::mpsc},
};
use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    sync::{Arc, Mutex},
};

pub use accesskit::{Action as NativeAction, ActionRequest as NativeActionRequest};

const ROOT: NodeId = NodeId(0);
#[derive(Default)]
pub struct SemanticTree {
    ids: HashMap<Id, (NodeId, bool)>,
    next: u64,
    label: String,
    texts: Vec<String>,
    selected: Option<std::collections::HashSet<Id>>,
}
impl SemanticTree {
    pub fn describe(&mut self, label: String, texts: Vec<String>) {
        self.label = label;
        self.texts = texts;
    }
    pub fn select(&mut self, ids: Vec<Id>) {
        self.selected = Some(ids.into_iter().collect());
    }
    pub fn update(&mut self, buttons: Vec<ButtonNode>) -> TreeUpdate {
        self.ids
            .retain(|id, _| buttons.iter().any(|button| &button.id == id));
        let mut root = Node::new(Role::Window);
        root.set_label(if self.label.is_empty() {
            "Milotic — Component Gallery"
        } else {
            &self.label
        });
        let mut nodes = vec![];
        let mut focus = ROOT;
        for button in buttons {
            let (id, enabled) = self.ids.entry(button.id.clone()).or_insert_with(|| {
                self.next += 1;
                (NodeId(self.next), button.enabled)
            });
            *enabled = button.enabled;
            let selected = self.selected.as_ref().map(|ids| ids.contains(&button.id));
            let mut node = Node::new(Role::Button);
            node.set_label(button.label);
            if let Some(selected) = selected {
                node.set_selected(selected);
                if selected {
                    node.set_state_description("Actif");
                }
            }
            node.set_bounds(Rect::new(
                button.bounds.x as f64,
                button.bounds.y as f64,
                (button.bounds.x + button.bounds.width) as f64,
                (button.bounds.y + button.bounds.height) as f64,
            ));
            if button.enabled {
                node.add_action(Action::Click);
                node.add_action(Action::Focus);
            } else {
                node.set_disabled();
            }
            if button.pressed {
                node.set_state_description("Pressé");
            }
            if button.focused && button.enabled {
                focus = *id;
            }
            root.push_child(*id);
            nodes.push((*id, node));
        }
        for (index, text) in self.texts.iter().enumerate() {
            let id = NodeId(u64::MAX - index as u64);
            let mut node = Node::new(Role::Label);
            node.set_label(text.clone());
            node.set_value(text.clone());
            root.push_child(id);
            nodes.push((id, node));
        }
        nodes.push((ROOT, root));
        TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            focus,
        }
    }
    fn request(&self, request: ActionRequest) -> Task<()> {
        if request.target_tree != TreeId::ROOT {
            return Task::none();
        }
        let action = match request.action {
            Action::Click => accessibility::Action::Activate,
            Action::Focus => accessibility::Action::Focus,
            _ => return Task::none(),
        };
        self.ids
            .iter()
            .find(|(_, (node, enabled))| *node == request.target_node && *enabled)
            .map_or_else(Task::none, |(id, _)| {
                accessibility::request(id.clone(), action)
            })
    }
}
struct Activation(Arc<Mutex<Option<TreeUpdate>>>);
impl ActivationHandler for Activation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.lock().unwrap().clone()
    }
}
struct Actions(mpsc::UnboundedSender<ActionRequest>);
impl ActionHandler for Actions {
    fn do_action(&mut self, request: ActionRequest) {
        let _ = self.0.unbounded_send(request);
    }
}
struct Deactivation;
impl DeactivationHandler for Deactivation {
    fn deactivate_accessibility(&mut self) {}
}
enum Command {
    Tree(TreeUpdate),
    Focus(bool),
}
struct Inner {
    commands: tokio::sync::mpsc::UnboundedSender<Command>,
    actions: Mutex<Option<mpsc::UnboundedReceiver<ActionRequest>>>,
    model: Mutex<SemanticTree>,
}
#[derive(Clone)]
pub struct Bridge(Arc<Inner>);
impl Hash for Bridge {
    fn hash<H: Hasher>(&self, h: &mut H) {
        Arc::as_ptr(&self.0).hash(h);
    }
}
impl Bridge {
    pub fn new() -> Self {
        let (commands, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        let (actions, requests) = mpsc::unbounded();
        let latest = Arc::new(Mutex::new(None));
        std::thread::Builder::new()
            .name("milotic-accessibility".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("Accessibility runtime");
                runtime.block_on(async move {
                    let mut adapter = accesskit_unix::Adapter::new(
                        Activation(latest.clone()),
                        Actions(actions),
                        Deactivation,
                    );
                    while let Some(command) = receiver.recv().await {
                        match command {
                            Command::Tree(tree) => {
                                *latest.lock().unwrap() = Some(tree.clone());
                                adapter.update_if_active(|| tree);
                            }
                            Command::Focus(focused) => adapter.update_window_focus_state(focused),
                        }
                    }
                });
            })
            .expect("Accessibility worker");
        Self(Arc::new(Inner {
            commands,
            actions: Mutex::new(Some(requests)),
            model: Mutex::new(SemanticTree::default()),
        }))
    }
    pub fn update(&self, buttons: Vec<ButtonNode>) {
        let tree = self.0.model.lock().unwrap().update(buttons);
        let _ = self.0.commands.send(Command::Tree(tree));
    }
    /// Update the window name and non-interactive text without live-alert announcements.
    pub fn describe(&self, label: String, texts: Vec<String>) {
        let mut model = self.0.model.lock().unwrap();
        model.label = label;
        model.texts = texts;
    }
    pub fn select(&self, ids: Vec<Id>) {
        self.0.model.lock().unwrap().select(ids);
    }
    pub fn target(&self, request: &ActionRequest) -> Option<Id> {
        if request.target_tree != TreeId::ROOT {
            return None;
        }
        self.0
            .model
            .lock()
            .unwrap()
            .ids
            .iter()
            .find(|(_, (node, enabled))| *node == request.target_node && *enabled)
            .map(|(id, _)| id.clone())
    }
    pub fn focus(&self, focused: bool) {
        let _ = self.0.commands.send(Command::Focus(focused));
    }
    pub fn request(&self, request: ActionRequest) -> Task<()> {
        self.0.model.lock().unwrap().request(request)
    }
    pub fn subscription(&self) -> Subscription<ActionRequest> {
        Subscription::run_with(self.clone(), |bridge| {
            let bridge = bridge.clone();
            iced::stream::channel(32, async move |mut output| {
                let requests = bridge.0.actions.lock().unwrap().take();
                if let Some(mut requests) = requests {
                    while let Some(request) = requests.next().await {
                        if output.send(request).await.is_err() {
                            break;
                        }
                    }
                }
            })
        })
    }
}
impl Default for Bridge {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn button(enabled: bool) -> ButtonNode {
        ButtonNode {
            id: Id::from("action".to_string()),
            label: "Confirmer".into(),
            bounds: iced::Rectangle::with_size(iced::Size::new(100., 40.)),
            enabled,
            focused: enabled,
            pressed: false,
        }
    }
    #[test]
    fn semantic_tree_preserves_name_role_focus_disabled_and_identity() {
        let mut model = SemanticTree::default();
        let first = model.update(vec![button(true)]);
        let id = first.focus;
        let node = first.nodes.iter().find(|(n, _)| *n == id).unwrap();
        assert_eq!(node.1.role(), Role::Button);
        assert_eq!(node.1.label(), Some("Confirmer"));
        assert!(node.1.supports_action(Action::Click));
        let disabled = model.update(vec![button(false)]);
        assert_eq!(disabled.focus, ROOT);
        let node = disabled.nodes.iter().find(|(n, _)| *n == id).unwrap();
        assert!(node.1.is_disabled());
        assert!(!node.1.supports_action(Action::Click));
        let empty = model.update(vec![]);
        assert_eq!(empty.nodes.len(), 1);
        assert!(model.ids.is_empty());
        let replacement = model.update(vec![button(true)]);
        assert_ne!(
            replacement.focus, id,
            "A stale request must not activate a replacement node"
        );
    }
}

#[cfg(test)]
mod transport_tests {
    use super::*;
    use std::process::{Command, Stdio};
    use std::time::Duration;

    struct Process(std::process::Child);
    impl Drop for Process {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn native_transport_exposes_a_button_on_an_isolated_atspi_bus() {
        const TEST: &str = "accessibility::linux::transport_tests::native_transport_exposes_a_button_on_an_isolated_atspi_bus";
        if std::env::var("MILOTIC_ATSPI_WORKER").as_deref() != Ok("1") {
            let directory = std::env::var("MILOTIC_ATSPI_DIR").expect("Run in devenv shell");
            use std::os::unix::fs::PermissionsExt;
            let runtime_dir =
                std::env::temp_dir().join(format!("milotic-atspi-{}", std::process::id()));
            std::fs::create_dir(&runtime_dir).unwrap();
            std::fs::set_permissions(&runtime_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
            let status = Command::new("dbus-run-session")
                .arg(format!(
                    "--config-file={}",
                    std::env::var("MILOTIC_DBUS_CONFIG").expect("Run in devenv shell")
                ))
                .arg("--")
                // Some session.conf files listen on several sockets. zbus
                // needs a single address with its own matching server GUID.
                .args(["sh", "-c",r#"export DBUS_SESSION_BUS_ADDRESS="${DBUS_SESSION_BUS_ADDRESS%%;*}"; exec "$@""#,"atspi-test"])
                .arg(std::env::current_exe().unwrap())
                .args(["--exact", TEST, "--nocapture"])
                .env("MILOTIC_ATSPI_WORKER", "1")
                .env("XDG_RUNTIME_DIR", &runtime_dir)
                .env("GSETTINGS_BACKEND", "memory")
                .env(
                    "DBUS_SYSTEM_BUS_ADDRESS",
                    "unix:path=/nonexistent-milotic-system-bus",
                )
                .env("XDG_DATA_DIRS", format!("{directory}/share"))
                .env_remove("DBUS_SESSION_BUS_ADDRESS")
                .env_remove("AT_SPI_BUS_ADDRESS")
                .env_remove("DBUS_STARTER_ADDRESS")
                .env_remove("DBUS_STARTER_BUS_TYPE")
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .status()
                .expect("Start isolated accessibility bus");
            std::fs::remove_dir_all(&runtime_dir).unwrap();
            assert!(status.success());
            return;
        }
        let launcher = std::path::Path::new(&std::env::var("MILOTIC_ATSPI_DIR").unwrap())
            .join("libexec/at-spi-bus-launcher");
        let _launcher = Process(
            Command::new(launcher)
                .args(["--launch-immediately", "--a11y=1", "--screen-reader=1"])
                .stdout(Stdio::null())
                .spawn()
                .unwrap(),
        );
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let result = runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(10), async {
                let session = zbus::Connection::session().await.unwrap();
                let bus = zbus::Proxy::new(
                    &session,
                    "org.freedesktop.DBus",
                    "/org/freedesktop/DBus",
                    "org.freedesktop.DBus",
                )
                .await
                .unwrap();
                while !bus
                    .call::<_, _, bool>("NameHasOwner", &("org.a11y.Bus",))
                    .await
                    .unwrap()
                {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                let status =
                    zbus::Proxy::new(&session, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Status")
                        .await
                        .unwrap();
                status.set_property("IsEnabled", true).await.unwrap();
                status
                    .set_property("ScreenReaderEnabled", true)
                    .await
                    .unwrap();
                let address: String = loop {
                    if let Ok(proxy) =
                        zbus::Proxy::new(&session, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus").await
                        && let Ok(address) = proxy.call("GetAddress", &()).await {
                        break address;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                };
                let connection = zbus::connection::Builder::address(address.as_str())
                    .unwrap()
                    .build()
                    .await
                    .unwrap();
                let registry = std::path::Path::new(&std::env::var("MILOTIC_ATSPI_DIR").unwrap())
                    .join("libexec/at-spi2-registryd");
                let mut registry_process = Process(
                    Command::new(registry)
                        .env("AT_SPI_BUS_ADDRESS", &address)
                        .env("DBUS_SESSION_BUS_ADDRESS", &address)
                        .env("DBUS_STARTER_ADDRESS", &address)
                        .env("DBUS_STARTER_BUS_TYPE", "session")
                        .spawn()
                        .unwrap(),
                );
                let registry_bus = zbus::Proxy::new(&connection, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus").await.unwrap();
                while !registry_bus.call::<_,_,bool>("NameHasOwner", &("org.a11y.atspi.Registry",)).await.unwrap() {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                eprintln!("Isolated AT-SPI registry ready");
                let bridge = Bridge::new();
                bridge.describe("Barre Milotic — DP-1".into(), vec!["12:59".into(), "Espaces indisponibles".into()]);
                bridge.update(vec![ButtonNode {
                    id: Id::from("transport".to_string()),
                    label: "Confirmer".into(),
                    bounds: iced::Rectangle::with_size(iced::Size::new(100., 40.)),
                    enabled: true,
                    focused: true,
                    pressed: false,
                }]);
                bridge.focus(true);
                let desktop = zbus::Proxy::new(
                    &connection,
                    "org.a11y.atspi.Registry",
                    "/org/a11y/atspi/accessible/root",
                    "org.a11y.atspi.Accessible",
                )
                .await
                .unwrap();
                type Objects = Vec<(String, zbus::zvariant::OwnedObjectPath)>;
                let mut logged = false;
                let apps: Objects = loop {
                    match desktop.call::<_, _, Objects>("GetChildren", &()).await {
                        Ok(children) if !children.is_empty() => break children,
                        result if !logged => {
                            eprintln!("Waiting for exported application: {result:?}; registry process: {:?}", registry_process.0.try_wait());
                            logged = true;
                        }
                        _ => {}
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                };
                let app = zbus::Proxy::new(
                    &connection,
                    apps[0].0.as_str(),
                    apps[0].1.as_str(),
                    "org.a11y.atspi.Accessible",
                )
                .await
                .unwrap();
                let windows: Objects = app.call("GetChildren", &()).await.unwrap();
                let window = zbus::Proxy::new(
                    &connection,
                    windows[0].0.as_str(),
                    windows[0].1.as_str(),
                    "org.a11y.atspi.Accessible",
                )
                .await
                .unwrap();
                assert_eq!(window.get_property::<String>("Name").await.unwrap(), "Barre Milotic — DP-1");
                let second = Bridge::new();
                second.describe("Barre Milotic — DP-2".into(), vec!["12:59".into()]);
                second.update(vec![]);
                loop {
                    let roots: Objects = app.call("GetChildren", &()).await.unwrap();
                    if roots.len()==2 {
                        assert_ne!(roots[0].1,roots[1].1);
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                drop(second);
                loop {
                    let roots: Objects = app.call("GetChildren", &()).await.unwrap();
                    if roots.len()==1 {break;}
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                let buttons: Objects = window.call("GetChildren", &()).await.unwrap();
                assert_eq!(buttons.len(), 3);
                let clock_node = zbus::Proxy::new(&connection, buttons[1].0.as_str(), buttons[1].1.as_str(), "org.a11y.atspi.Accessible").await.unwrap();
                assert_eq!(clock_node.get_property::<String>("Name").await.unwrap(), "12:59");
                let button = zbus::Proxy::new(
                    &connection,
                    buttons[0].0.as_str(),
                    buttons[0].1.as_str(),
                    "org.a11y.atspi.Accessible",
                )
                .await
                .unwrap();
                assert_eq!(
                    button.get_property::<String>("Name").await.unwrap(),
                    "Confirmer"
                );
                let role: u32 = button.call("GetRole", &()).await.unwrap();
                // AT-SPI Role::Button is protocol value 43.
                assert_eq!(role, 43);
                let states: Vec<u32> = button.call("GetState", &()).await.unwrap();
                // AT-SPI Enabled and Focused are bits 8 and 12.
                assert_ne!(states[0] & (1 << 8), 0);
                assert_ne!(states[0] & (1 << 12), 0);
                let action = zbus::Proxy::new(
                    &connection,
                    buttons[0].0.as_str(),
                    buttons[0].1.as_str(),
                    "org.a11y.atspi.Action",
                )
                .await
                .unwrap();
                let count: i32 = action.get_property("NActions").await.unwrap();
                let mut index = None;
                for i in 0..count {
                    let name: String = action.call("GetName", &(i,)).await.unwrap();
                    if name.to_lowercase() == "click" {
                        index = Some(i);
                    }
                }
                assert!(
                    action
                        .call::<_, _, bool>("DoAction", &(index.expect("Click action"),))
                        .await
                        .unwrap()
                );
                let mut requests = bridge.0.actions.lock().unwrap().take().unwrap();
                let request = requests.next().await.unwrap();
                assert_eq!(request.action, Action::Click);
                assert_eq!(request.target_tree, TreeId::ROOT);
                assert_eq!(bridge.target(&request),Some(Id::from("transport".to_string())));
                let component=zbus::Proxy::new(&connection,buttons[0].0.as_str(),buttons[0].1.as_str(),"org.a11y.atspi.Component").await.unwrap();
                assert!(component.call::<_,_,bool>("GrabFocus",&()).await.unwrap());
                let focus_request=requests.next().await.unwrap();
                assert_eq!(focus_request.action,Action::Focus);
                assert_eq!(bridge.target(&focus_request),Some(Id::from("transport".to_string())));

                bridge.update(vec![ButtonNode { id: Id::from("transport".to_string()), label: "Confirmer".into(), bounds: iced::Rectangle::with_size(iced::Size::new(100.,40.)), enabled: false, focused: false, pressed: false }]);
                loop {
                    let states: Vec<u32> = button.call("GetState", &()).await.unwrap();
                    if states[0] & (1 << 8) == 0 { assert_eq!(states[0] & (1 << 12), 0); break; }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                assert!(!action.call::<_,_,bool>("DoAction", &(index.unwrap(),)).await.unwrap_or(false));

                assert!(
                    bridge
                        .0
                        .model
                        .lock()
                        .unwrap()
                        .ids
                        .values()
                        .any(|(id, _)| *id == request.target_node)
                );
            })
            .await
        });
        result.expect("Isolated AT-SPI round trip timed out");
    }
}
