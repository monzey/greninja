use greninja::control::{self, Command, ControlEvent, Server, Service};
use iced::futures::StreamExt;
use std::{
    io::Write,
    os::unix::{ffi::OsStrExt, fs::DirBuilderExt},
    process::{Command as Process, Stdio},
    time::Duration,
};

fn client() -> Process {
    let mut command = Process::new(env!("CARGO_BIN_EXE_greninja"));
    command
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .env_remove("XDG_RUNTIME_DIR")
        .arg("loading");
    command
}

#[test]
fn arguments_and_exit_status_are_local_even_without_a_shell() {
    let mut child = client()
        .args([
            "--texte",
            "Tâche",
            "--",
            "sh",
            "-c",
            "cat; printf '%s' \"$1\"; printf erreur >&2; exit 23",
            "sh",
        ])
        .arg(std::ffi::OsStr::from_bytes(b"--\xff $HOME ;"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"{\"ok\":true}\n")
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert_eq!(result.stdout, b"{\"ok\":true}\n--\xff $HOME ;");
    assert_eq!(result.stderr, b"erreur");
    assert_eq!(result.status.code(), Some(23));
    for args in [
        vec![],
        vec!["--"],
        vec!["--texte", "x", "true"],
        vec!["--bad", "--", "true"],
    ] {
        assert_eq!(client().args(args).output().unwrap().status.code(), Some(2));
    }
    assert_eq!(
        client()
            .args(["--", "commande-introuvable-greninja-test"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(127)
    );
    assert_eq!(
        client()
            .args(["--", "sh", "-c", "kill -TERM $$"])
            .status()
            .unwrap()
            .code(),
        Some(143)
    );
}

#[test]
fn loading_protocol_accepts_only_a_short_label() {
    let frame = |label: &str| {
        serde_json::json!({"version":1,"command":"loading","label":label}).to_string()
    };
    assert_eq!(
        control::decode(frame("").as_bytes()),
        Ok(Command::Loading(String::new()))
    );
    assert!(control::decode(frame(&"x".repeat(513)).as_bytes()).is_err());
    assert!(
        control::decode(br#"{"version":1,"command":"loading","label":"A","argv":["true"]}"#)
            .is_err()
    );
}

#[test]
fn loading_socket_is_scoped_to_the_command() {
    let dir = std::env::temp_dir().join(format!("greninja-loading-{}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let path = dir.join("greninja/control.sock");
    let service = Service::new(Server::bind(&path).unwrap());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        use rustix::process::{Pid, Signal, kill_process};
        let recipe = iced::advanced::subscription::into_recipes(service.subscription())
            .pop()
            .unwrap();
        let mut events = recipe.stream(Box::pin(iced::futures::stream::pending()));
        async fn next(
            events: &mut (impl iced::futures::Stream<Item = ControlEvent> + Unpin),
        ) -> ControlEvent {
            tokio::time::timeout(Duration::from_secs(4), events.next())
                .await
                .unwrap()
                .unwrap()
        }
        // Une session déjà fermée pendant le délai ne doit produire aucun événement.
        let quick = async {
            drop(control::loading_session(&path, "Éclair").await.unwrap());
        };
        tokio::select! {
            _ = quick => {}
            event = events.next() => panic!("affichage prématuré : {event:?}"),
        }
        let mut child = client()
            .env("XDG_RUNTIME_DIR", &dir)
            .args([
                "--texte",
                "Génération de la scène",
                "--",
                "sh",
                "-c",
                "read -r line; printf '%s' \"$line\"; exit 7",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let ControlEvent::LoadingStarted { serial, label } = next(&mut events).await else {
            panic!("session absente")
        };
        assert_eq!(label, "Génération de la scène");
        // La session doit survivre au délai de transport.
        assert!(
            tokio::time::timeout(control::TRANSPORT, events.next())
                .await
                .is_err()
        );
        child.stdin.take().unwrap().write_all(b"json\n").unwrap();
        let result = child.wait_with_output().unwrap();
        assert_eq!(result.stdout, b"json");
        assert_eq!(result.status.code(), Some(7));
        assert!(matches!(next(&mut events).await,ControlEvent::LoadingEnded(id) if id==serial));

        let mut other = client()
            .env("XDG_RUNTIME_DIR", &dir)
            .args(["--", "sleep", "10"])
            .spawn()
            .unwrap();
        let ControlEvent::LoadingStarted { serial, label } = next(&mut events).await else {
            panic!("session par défaut absente")
        };
        assert!(label.is_empty());
        kill_process(Pid::from_child(&other), Signal::TERM).unwrap();
        assert_eq!(other.wait().unwrap().code(), Some(143));
        assert!(matches!(next(&mut events).await,ControlEvent::LoadingEnded(id) if id==serial));
    });
    drop(service);
    std::fs::remove_dir_all(dir).unwrap();
}
