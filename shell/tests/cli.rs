use greninja::control::{Command, parse};
fn args(s: &[&str]) -> Vec<String> {
    s.iter().map(|s| s.to_string()).collect()
}
#[test]
fn cli_accepts_only_explicit_supported_commands() {
    assert_eq!(parse(&args(&[])).unwrap(), Command::Run);
    assert_eq!(
        parse(&args(&["--reduced-motion"])).unwrap(),
        Command::RunReduced
    );
    assert_eq!(parse(&args(&["--help"])).unwrap(), Command::Help);
    assert_eq!(parse(&args(&["--version"])).unwrap(), Command::Version);
    assert_eq!(parse(&args(&["quit"])).unwrap(), Command::Quit);
    assert_eq!(
        parse(&args(&["focus", "--output", "DP-1"])).unwrap(),
        Command::Focus("DP-1".into())
    );
    for a in [
        &["--bogus"][..],
        &["focus"],
        &["focus", "--output", ""],
        &["quit", "--all"],
    ] {
        assert!(parse(&args(a)).is_err());
    }
}
#[test]
fn help_version_and_absent_display_do_not_connect_to_the_desktop() {
    let binary = env!("CARGO_BIN_EXE_greninja");
    for arg in ["--help", "--version"] {
        let output = std::process::Command::new(binary)
            .arg(arg)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("XDG_RUNTIME_DIR")
            .env_remove("DBUS_SESSION_BUS_ADDRESS")
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(!output.stdout.is_empty());
    }
    let output = std::process::Command::new(binary)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("XDG_RUNTIME_DIR")
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Wayland indisponible"));
}
#[test]
fn control_frames_and_private_socket_are_validated_and_cleaned() {
    use greninja::control::{Server, decode};
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    assert_eq!(
        decode(br#"{"version":1,"command":"quit"}"#).unwrap(),
        Command::Quit
    );
    assert_eq!(
        decode(br#"{"version":2,"command":"quit"}"#),
        Err("unsupported-version")
    );
    assert_eq!(
        decode(br#"{"version":1,"command":"focus","output":""}"#),
        Err("invalid-request")
    );
    assert!(decode(&vec![b' '; 4097]).is_err());
    let dir = std::env::temp_dir().join(format!("greninja-control-{}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let path = dir.join("greninja/control.sock");
    let server = Server::bind(&path).unwrap();
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(Server::bind(&path).is_err());
    drop(server);
    assert!(!path.exists());
    std::fs::create_dir(dir.join("greninja")).unwrap();
    std::fs::set_permissions(dir.join("greninja"), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(Server::bind(&path).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
#[test]
fn quit_roundtrip_closes_the_private_endpoint() {
    use greninja::control::{ControlEvent, Server, Service, client};
    use iced::futures::StreamExt;
    use std::os::unix::fs::DirBuilderExt;
    let dir = std::env::temp_dir().join(format!("milotic-roundtrip-{}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let path = dir.join("greninja/control.sock");
    let service = Service::new(Server::bind(&path).unwrap());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let recipe = iced::advanced::subscription::into_recipes(service.subscription())
            .pop()
            .unwrap();
        let mut events = recipe.stream(Box::pin(iced::futures::stream::pending()));
        let app = async {
            match events.next().await.unwrap() {
                ControlEvent::Request(request) => {
                    assert_eq!(request.command, Command::Quit);
                    request.respond(None);
                }
                _ => panic!("Expected quit request"),
            }
            assert!(matches!(events.next().await, Some(ControlEvent::Stopped)));
            drop(events);
        };
        let (response, ()) = tokio::join!(client(&path, &Command::Quit), app);
        assert_eq!(response.unwrap()["ok"], true);
    });
    drop(service);
    assert!(!path.exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn shutdown_signals_are_received_only_by_the_isolated_worker() {
    use std::io::{BufRead, Write};
    if std::env::var("MILOTIC_SIGNAL_WORKER").as_deref() == Ok("1") {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let wait = greninja::control::shutdown_signal().unwrap();
            println!("MILOTIC_SIGNAL_READY");
            std::io::stdout().flush().unwrap();
            wait.await;
        });
        return;
    }
    for signal in ["-TERM", "-INT"] {
        let mut worker = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "shutdown_signals_are_received_only_by_the_isolated_worker",
                "--nocapture",
            ])
            .env("MILOTIC_SIGNAL_WORKER", "1")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DBUS_SESSION_BUS_ADDRESS")
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut reader = std::io::BufReader::new(worker.stdout.take().unwrap());
        for line in (&mut reader).lines() {
            if line.unwrap() == "MILOTIC_SIGNAL_READY" {
                break;
            }
        }
        assert!(
            std::process::Command::new("kill")
                .args([signal, &worker.id().to_string()])
                .status()
                .unwrap()
                .success()
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            if let Some(status) = worker.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            if std::time::Instant::now() > deadline {
                let _ = worker.kill();
                let _ = worker.wait();
                panic!("Shutdown signal not received");
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}

#[test]
fn input_cli_preserves_accents_and_empty_labels() {
    let parsed = parse(&args(&[
        "input",
        "--title",
        "Été à Montréal",
        "--output",
        "DP-1",
        "--placeholder",
        "",
    ]))
    .unwrap();
    assert_eq!(parsed,greninja::control::decode(r#"{"version":1,"command":"input","output":"DP-1","title":"Été à Montréal","placeholder":""}"#.as_bytes()).unwrap());
    assert!(parse(&args(&["input", "--title"])).is_err());
    assert!(parse(&args(&["input", "--output", ""])).is_err());
    assert!(parse(&args(&["input", "--title", "a", "--title", "b"])).is_err());
    assert!(
        greninja::control::decode(
            br#"{"version":1,"command":"input","title":"Test","placeholder":"","output":""}"#
        )
        .is_err()
    );
}

#[test]
fn input_socket_returns_value_or_cancellation() {
    use greninja::control::{ControlEvent, Server, Service, client};
    use iced::futures::StreamExt;
    use std::os::unix::fs::DirBuilderExt;
    let dir = std::env::temp_dir().join(format!("system-input-{}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let path = dir.join("greninja/control.sock");
    let service = Service::new(Server::bind(&path).unwrap());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let recipe = iced::advanced::subscription::into_recipes(service.subscription())
            .pop()
            .unwrap();
        let mut events = recipe.stream(Box::pin(iced::futures::stream::pending()));
        let command = parse(&args(&[
            "input",
            "--title",
            "Renommer l’espace",
            "--placeholder",
            "Été…",
            "--output",
            "DP-1",
        ]))
        .unwrap();
        for answer in [
            serde_json::json!({"value":" Étage inférieur "}),
            serde_json::json!({"value":""}),
            serde_json::json!({"cancelled":true}),
        ] {
            let app = async {
                let Some(ControlEvent::Request(request)) = events.next().await else {
                    panic!("Requête de saisie absente")
                };
                assert_eq!(request.command, command);
                request.respond_value(answer.clone());
            };
            let (response, ()) = tokio::join!(client(&path, &command), app);
            assert_eq!(response.unwrap(), answer);
        }
    });
    drop(service);
    std::fs::remove_dir_all(dir).unwrap();
}
