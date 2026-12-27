use greninja::{
    control::{Command, ControlEvent, Server, Service, client, decode, parse},
    notifications::{
        CloseReason, DBUS_NAME, DBUS_PATH, DbusEvent, DbusStatus, IncomingNotification,
        NotifAction, NotificationStore, Urgency, start_on_connection,
    },
    osd::{OSD_TIMEOUT_MS, OsdEvent, OsdKind, OsdPhase, OsdState},
};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader},
    process::{Child, Command as ProcessCommand, Stdio},
    sync::{Arc, atomic::AtomicU32},
    time::{Duration, Instant},
};

fn args(s: &[&str]) -> Vec<String> {
    s.iter().map(|s| (*s).to_string()).collect()
}

#[test]
fn osd_trigger_resets_timer_and_folds_back_to_zero_cpu() {
    let t0 = Instant::now();
    let mut osd = OsdState::default();
    assert!(!osd.is_visible());
    assert!(!osd.needs_frames(false));

    // Déclenchement initial Volume 64 %
    let s1 = osd.trigger(
        OsdEvent {
            kind: OsdKind::Volume,
            value: 64,
            muted: false,
            subtitle: None,
        },
        t0,
        false,
    );
    assert_eq!(osd.phase, OsdPhase::Entering);
    assert!(osd.is_visible());
    assert!(osd.needs_frames(false));
    assert_eq!(osd.title_label(), "VOLUME");
    assert_eq!(
        osd.hide_deadline,
        Some(t0 + Duration::from_millis(OSD_TIMEOUT_MS))
    );

    // Fin de l'entrée (200 ms) -> Visible, puis fin des reflets (300 ms) -> 0 % CPU
    assert!(!osd.tick(t0 + Duration::from_millis(200), false));
    assert_eq!(osd.phase, OsdPhase::Visible);
    assert!(!osd.tick(t0 + Duration::from_millis(320), false));
    assert!(!osd.needs_frames(false));

    // Nouvel événement avant expiration -> réinitialise le timer et incrémente le serial
    let t1 = t0 + Duration::from_millis(900);
    let s2 = osd.trigger(
        OsdEvent {
            kind: OsdKind::Volume,
            value: 74,
            muted: false,
            subtitle: None,
        },
        t1,
        false,
    );
    assert_ne!(s1, s2);
    // L'ancien timer s1 est ignoré
    assert!(!osd.expire(s1, t1 + Duration::from_millis(600), false));
    assert_eq!(osd.phase, OsdPhase::Visible);

    // Le timer s2 déclenche le repli (Leaving)
    let t2 = t1 + Duration::from_millis(OSD_TIMEOUT_MS);
    assert!(osd.expire(s2, t2, false));
    assert_eq!(osd.phase, OsdPhase::Leaving);
    assert!(osd.needs_frames(false));

    // Un événement pendant le repli interrompt immédiatement la sortie
    let t3 = t2 + Duration::from_millis(50);
    let s3 = osd.trigger(
        OsdEvent {
            kind: OsdKind::Volume,
            value: 74,
            muted: true,
            subtitle: None,
        },
        t3,
        false,
    );
    assert_eq!(osd.phase, OsdPhase::Entering);
    assert!(osd.is_muted());
    assert_eq!(osd.remembered_volume, 74);
    assert_eq!(osd.title_label(), "SOURDINE");
    assert!(osd.subtitle_label().contains("74%"));

    // Expiration finale jusqu'à Hidden -> 0 % CPU/GPU
    let t4 = t3 + Duration::from_millis(OSD_TIMEOUT_MS);
    assert!(osd.expire(s3, t4, false));
    assert!(osd.tick(t4 + Duration::from_millis(200), false));
    assert_eq!(osd.phase, OsdPhase::Hidden);
    assert!(!osd.is_visible());
    assert!(!osd.needs_frames(false));

    // Luminosité en mouvement réduit -> zéro trame demandée
    let s4 = osd.trigger(
        OsdEvent {
            kind: OsdKind::Brightness,
            value: 78,
            muted: false,
            subtitle: None,
        },
        t4 + Duration::from_secs(1),
        true,
    );
    assert_eq!(osd.phase, OsdPhase::Visible);
    assert_eq!(osd.title_label(), "LUMINOSITÉ");
    assert!(!osd.needs_frames(true));
    assert!(osd.expire(s4, t4 + Duration::from_secs(3), true));
    assert_eq!(osd.phase, OsdPhase::Hidden);
}

#[test]
fn notifications_stack_urgency_actions_timeouts_hover_and_dnd() {
    let t0 = Instant::now();
    let mut store = NotificationStore::default();
    assert!(!store.is_overlay_visible());
    assert!(!store.has_active_timeouts());

    // 1. Normale passive (expire en 5000 ms)
    let (id_normal, _) = store.notify(
        IncomingNotification {
            app_name: "Element".into(),
            summary: "Lina · #milotic-dev".into(),
            body: "Captures vertes.".into(),
            urgency: Urgency::Normal,
            ..Default::default()
        },
        t0,
    );

    // 2. Normale avec actions inline
    let (id_actions, _) = store.notify(
        IncomingNotification {
            app_name: "GitHub".into(),
            summary: "PR #142".into(),
            body: "Pipeline SDF prêt.".into(),
            urgency: Urgency::Normal,
            actions: vec![
                NotifAction {
                    key: "open".into(),
                    label: "Ouvrir".into(),
                    primary: true,
                },
                NotifAction {
                    key: "ignore".into(),
                    label: "Ignorer".into(),
                    primary: false,
                },
            ],
            ..Default::default()
        },
        t0,
    );

    // 3. Critique (jamais d'auto-dismiss même si un timeout est fourni)
    let (id_crit, _) = store.notify(
        IncomingNotification {
            app_name: "Système".into(),
            summary: "Batterie critique — 7 %".into(),
            body: "Branchez le secteur.".into(),
            urgency: Urgency::Critical,
            expire_timeout_ms: Some(1000),
            ..Default::default()
        },
        t0,
    );

    assert_eq!(store.visible_items().len(), 3);
    assert!(store.has_active_timeouts());
    let crit = store.items.iter().find(|n| n.id == id_crit).unwrap();
    assert_eq!(crit.expire_timeout_ms, 0);
    assert_eq!(crit.timeout_progress(), None);

    // Survol met en pause la barre de timeout de id_normal
    store.set_hovered(id_normal, true);
    let expired = store.tick_timeouts(3000, t0 + Duration::from_secs(3));
    assert!(expired.is_empty());
    assert_eq!(
        store
            .items
            .iter()
            .find(|n| n.id == id_normal)
            .unwrap()
            .elapsed_ms,
        0
    );
    assert_eq!(
        store
            .items
            .iter()
            .find(|n| n.id == id_actions)
            .unwrap()
            .elapsed_ms,
        3000
    );

    // Déclencher une action ferme la notif et renvoie la clé
    let invoked = store.invoke_action(id_actions, "open");
    assert_eq!(
        invoked,
        Some((id_actions, "open".into(), CloseReason::Dismissed))
    );
    assert_eq!(store.visible_items().len(), 2);

    // Mode Ne pas déranger : masque les normales, laisse passer la critique
    store.toggle_dnd();
    assert!(store.dnd);
    assert_eq!(store.visible_items().len(), 1);
    assert_eq!(store.visible_items()[0].id, id_crit);
    assert_eq!(store.hidden_dnd_count(), 1);

    // Nouvelle notif normale en DND -> retenue
    let (_id_held, _) = store.notify(
        IncomingNotification {
            app_name: "Kitty".into(),
            summary: "Build fini".into(),
            urgency: Urgency::Low,
            ..Default::default()
        },
        t0 + Duration::from_secs(4),
    );
    assert_eq!(store.visible_items().len(), 1);
    assert_eq!(store.hidden_dnd_count(), 2);

    // La critique ne s'auto-ferme jamais même après 60 s
    let expired = store.tick_timeouts(60_000, t0 + Duration::from_secs(64));
    assert!(expired.is_empty());
    assert_eq!(store.visible_items().len(), 1);

    // Désactiver DND réaffiche les notifs normales retenues
    store.toggle_dnd();
    assert!(!store.dnd);
    assert_eq!(store.visible_items().len(), 3);

    // Fin du survol sur id_normal puis expiration
    store.set_hovered(id_normal, false);
    let expired = store.tick_timeouts(5000, t0 + Duration::from_secs(70));
    assert!(expired.contains(&(id_normal, CloseReason::Expired)));
    // Critique toujours présente
    assert!(store.items.iter().any(|n| n.id == id_crit));
}

#[test]
fn notifications_animated_hover_and_mouse_swipe_to_dismiss() {
    let t0 = Instant::now();
    let mut store = NotificationStore::default();
    let (id, _) = store.notify(
        IncomingNotification {
            app_name: "Element".into(),
            summary: "Swipe test".into(),
            urgency: Urgency::Critical,
            ..Default::default()
        },
        t0,
    );
    store.set_settled_for_snapshot();
    assert!(!store.needs_frames(false));

    // Hover animé (0 -> 1 en 180 ms)
    let t1 = t0 + Duration::from_secs(1);
    store.set_hovered_at(id, true, t1, false);
    assert!(store.needs_frames(false));
    let mid = store.items[0].hover_amount(t1 + Duration::from_millis(90));
    assert!(
        mid > 0.1 && mid < 0.99,
        "mid hover should interpolate: {mid}"
    );
    store.tick_frame(t1 + Duration::from_millis(200), false);
    assert!((store.items[0].hover_amount(store.now) - 1.0).abs() < 0.001);
    assert!(!store.needs_frames(false));

    // Swipe à gauche (résistance 0.22x) puis relâchement sous le seuil -> retour sans fermer
    let t2 = t1 + Duration::from_millis(300);
    store.swipe_start(id, 200.0, t2);
    store.swipe_move(100.0, t2 + Duration::from_millis(20));
    assert!((store.swipe.as_ref().unwrap().dx - (-22.0)).abs() < 0.1);
    assert!(
        store
            .swipe_end(t2 + Duration::from_millis(40), false)
            .is_none()
    );
    assert_eq!(store.items.len(), 1);
    assert!(store.items[0].swipe_return_start.is_some());

    // Swipe à droite au-delà du seuil (105 px) -> swipe_ready + expulsion au relâchement
    let t3 = t2 + Duration::from_millis(300);
    store.swipe_start(id, 100.0, t3);
    store.swipe_move(230.0, t3 + Duration::from_millis(40));
    let (_, dx, _, _, swipe_ready) =
        store.items[0].motion_state(t3 + Duration::from_millis(40), store.swipe.as_ref());
    assert!(dx >= 129.0);
    assert!(swipe_ready);
    assert!(
        store
            .swipe_end(t3 + Duration::from_millis(50), false)
            .is_none()
    );
    let closed = store.tick_frame(t3 + Duration::from_millis(220), false);
    assert_eq!(closed, vec![(id, CloseReason::Dismissed)]);
    assert!(store.items.is_empty());
}

#[test]
fn cli_and_control_wire_support_osd_notify_and_dnd() {
    assert_eq!(
        parse(&args(&["osd", "--kind", "volume", "--value", "64"])).unwrap(),
        Command::Osd {
            kind: OsdKind::Volume,
            value: 64,
            muted: false,
            subtitle: None,
            output: None,
        }
    );
    assert_eq!(
        parse(&args(&[
            "osd", "--value", "64", "--kind", "volume", "--muted"
        ]))
        .unwrap(),
        Command::Osd {
            kind: OsdKind::Volume,
            value: 64,
            muted: true,
            subtitle: None,
            output: None,
        }
    );
    assert_eq!(
        parse(&args(&[
            "notify",
            "--title",
            "Batterie",
            "--body",
            "7 %",
            "--urgency",
            "critical",
            "--action",
            "eco:Mode éco",
        ]))
        .unwrap(),
        Command::Notify {
            title: "Batterie".into(),
            body: "7 %".into(),
            app: None,
            urgency: Urgency::Critical,
            actions: vec![("eco".into(), "Mode éco".into())],
            timeout_ms: None,
        }
    );
    assert_eq!(parse(&args(&["dnd"])).unwrap(), Command::Dnd(None));
    assert_eq!(
        parse(&args(&["dnd", "on"])).unwrap(),
        Command::Dnd(Some(true))
    );
    assert_eq!(
        parse(&args(&["--no-notifications-dbus"])).unwrap(),
        Command::RunNoDbus
    );

    for bad in [
        &["osd", "--kind", "volume", "--value", "101"][..],
        &["osd", "--kind", "bogus", "--value", "50"],
        &["notify", "--body", "sans titre"],
        &["notify", "--title", "x", "--urgency", "ultra"],
    ] {
        assert!(parse(&args(bad)).is_err());
    }

    // Roundtrip sur socket privé
    use iced::futures::StreamExt;
    use std::os::unix::fs::DirBuilderExt;
    let dir = std::env::temp_dir().join(format!("greninja-lot4-ipc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let path = dir.join("greninja/control.sock");
    let service = Service::new(Server::bind(&path).unwrap());
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let recipe = iced::advanced::subscription::into_recipes(service.subscription())
            .pop()
            .unwrap();
        let mut events = recipe.stream(Box::pin(iced::futures::stream::pending()));
        let osd_cmd = Command::Osd {
            kind: OsdKind::Brightness,
            value: 78,
            muted: false,
            subtitle: None,
            output: None,
        };
        let app = async {
            match events.next().await.unwrap() {
                ControlEvent::Request(req) => {
                    assert_eq!(req.command, osd_cmd);
                    req.respond(None);
                }
                _ => panic!("Expected OSD request"),
            }
        };
        let (resp, ()) = tokio::join!(client(&path, &osd_cmd), app);
        assert_eq!(resp.unwrap()["ok"], true);
    });
    assert!(
        decode(br#"{"version":1,"command":"notify","title":"Test","urgency":"critical"}"#).is_ok()
    );
    drop(service);
    let _ = std::fs::remove_dir_all(dir);
}

struct BusGuard(Child, std::path::PathBuf);
impl Drop for BusGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let _ = std::fs::remove_dir_all(&self.1);
    }
}

/// Test D-Bus strictement isolé sur un bus privé `dbus-daemon` (jamais sur le bus de session réel).
#[test]
fn dbus_notifications_isolated_on_private_bus_and_graceful_fallback() {
    let config = std::env::var("GRENINJA_DBUS_CONFIG").expect("Run in devenv shell");
    let sock_dir = std::env::temp_dir().join(format!("greninja-dbus-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&sock_dir);
    std::fs::create_dir_all(&sock_dir).unwrap();
    let listen_addr = format!("unix:path={}/bus.sock", sock_dir.display());
    let mut daemon = ProcessCommand::new("dbus-daemon")
        .args([
            "--config-file",
            &config,
            "--address",
            &listen_addr,
            "--print-address=1",
            "--nofork",
        ])
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .env_remove("XDG_RUNTIME_DIR")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn private dbus-daemon");

    let mut addr = String::new();
    {
        let stdout = daemon.stdout.take().expect("dbus-daemon stdout");
        let mut reader = BufReader::new(stdout);
        reader.read_line(&mut addr).expect("read bus address");
    }
    let addr = addr.trim().to_string();
    assert!(!addr.is_empty(), "private dbus-daemon address empty");
    let _guard = BusGuard(daemon, sock_dir);

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();

    rt.block_on(async move {
        // 1. Première instance : devient propriétaire de org.freedesktop.Notifications
        let conn1 = zbus::connection::Builder::address(addr.as_str())
            .unwrap()
            .build()
            .await
            .unwrap();
        let (tx1, mut rx1) = tokio::sync::mpsc::unbounded_channel();
        let (status1, emitter1, task1) =
            start_on_connection(conn1, tx1, Arc::new(AtomicU32::new(1)))
                .await
                .unwrap();
        assert_eq!(status1, DbusStatus::Active);

        // 2. Seconde instance sur le même bus privé (simule Caelestia déjà actif) :
        // dégradation propre sans erreur fatale !
        let conn2 = zbus::connection::Builder::address(addr.as_str())
            .unwrap()
            .build()
            .await
            .unwrap();
        let (tx2, _rx2) = tokio::sync::mpsc::unbounded_channel();
        let (status2, _emitter2, task2) =
            start_on_connection(conn2, tx2, Arc::new(AtomicU32::new(1)))
                .await
                .unwrap();
        assert_eq!(status2, DbusStatus::AlreadyOwned);

        // 3. Client D-Bus appelle GetCapabilities, GetServerInformation, Notify, CloseNotification
        let client_conn = zbus::connection::Builder::address(addr.as_str())
            .unwrap()
            .build()
            .await
            .unwrap();
        let proxy = zbus::Proxy::new(&client_conn, DBUS_NAME, DBUS_PATH, DBUS_NAME)
            .await
            .unwrap();

        let caps: Vec<String> = proxy.call("GetCapabilities", &()).await.unwrap();
        assert!(caps.contains(&"actions".to_string()));
        assert!(caps.contains(&"body".to_string()));

        let info: (String, String, String, String) =
            proxy.call("GetServerInformation", &()).await.unwrap();
        assert_eq!(info.0, "greninja");
        assert_eq!(info.3, "1.2");

        // Souscription aux signaux avant d'émettre
        use iced::futures::StreamExt;
        let mut action_stream = proxy.receive_signal("ActionInvoked").await.unwrap();
        let mut closed_stream = proxy.receive_signal("NotificationClosed").await.unwrap();

        let mut hints: HashMap<&str, zbus::zvariant::Value<'_>> = HashMap::new();
        hints.insert("urgency", zbus::zvariant::Value::U8(2));
        let id: u32 = proxy
            .call(
                "Notify",
                &(
                    "Système",
                    0u32,
                    "battery-caution",
                    "Batterie critique",
                    "Branchez le secteur",
                    vec!["eco", "Mode éco", "dismiss", "Ignorer"],
                    hints,
                    -1i32,
                ),
            )
            .await
            .unwrap();
        assert_eq!(id, 1);

        // Vérifier que l'événement DbusEvent::Notify est bien reçu côté app
        let ev1 = tokio::time::timeout(Duration::from_secs(2), rx1.recv())
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(ev1, DbusEvent::Status(DbusStatus::Active)));
        let ev2 = tokio::time::timeout(Duration::from_secs(2), rx1.recv())
            .await
            .unwrap()
            .unwrap();
        match ev2 {
            DbusEvent::Notify(n) => {
                assert_eq!(n.id_override, Some(1));
                assert_eq!(n.urgency, Urgency::Critical);
                assert_eq!(n.summary, "Batterie critique");
                assert_eq!(n.actions.len(), 2);
                assert!(n.actions[0].primary);
                assert_eq!(n.actions[0].key, "eco");
            }
            other => panic!("Expected Notify, got {other:?}"),
        }

        // Émission des signaux ActionInvoked et NotificationClosed
        emitter1.emit_action_invoked(id, "eco".into());
        emitter1.emit_closed(id, CloseReason::Dismissed);

        let sig_action = tokio::time::timeout(Duration::from_secs(2), action_stream.next())
            .await
            .unwrap()
            .unwrap();
        let (aid, akey): (u32, String) = sig_action.body().deserialize().unwrap();
        assert_eq!((aid, akey), (1, "eco".to_string()));

        let sig_closed = tokio::time::timeout(Duration::from_secs(2), closed_stream.next())
            .await
            .unwrap()
            .unwrap();
        let (cid, reason): (u32, u32) = sig_closed.body().deserialize().unwrap();
        assert_eq!((cid, reason), (1, CloseReason::Dismissed.as_u32()));

        // Appel CloseNotification
        let _: () = proxy.call("CloseNotification", &(id,)).await.unwrap();
        let ev3 = tokio::time::timeout(Duration::from_secs(2), rx1.recv())
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(ev3, DbusEvent::Close(1)));

        task1.abort();
        task2.abort();
    });
}

#[test]
fn long_notifications_reflow_pause_and_resume() {
    let now = Instant::now();
    let mut store = NotificationStore::default();
    let notify = |body: &str| IncomingNotification {
        summary: "Journal".into(),
        body: body.into(),
        expire_timeout_ms: Some(5000),
        ..Default::default()
    };
    store.notify(notify("é"), now);
    let short = store.overlay_input_height();
    let (id, _) = store.notify(notify("un\ndeux\ntrois\nquatre"), now);
    store.set_settled_for_snapshot();
    let folded = store.overlay_input_height();
    assert!(folded > short);
    let previous_y = store.items[1].y_to;
    store.toggle_expanded(id, now, true);
    assert!(store.items[1].y_to > previous_y);
    assert!(store.overlay_input_height() > folded);
    store.tick_timeouts(6000, now + Duration::from_secs(6));
    assert_eq!(store.items[0].elapsed_ms, 0);
    store.toggle_expanded(id, now + Duration::from_secs(6), true);
    assert_eq!(
        store
            .tick_timeouts(5000, now + Duration::from_secs(11))
            .len(),
        1
    );
}
