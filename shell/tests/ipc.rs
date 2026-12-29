use greninja::{Effect, Event, Output, ShellState, hyprland::parse_snapshot};
fn snapshot() -> greninja::Snapshot {
    parse_snapshot(
        include_bytes!("fixtures/hyprland/monitors.json"),
        include_bytes!("fixtures/hyprland/workspaces.json"),
        1,
    )
    .unwrap()
}
#[test]
fn snapshots_preserve_names_and_ordinary_workspaces() {
    let snapshot = snapshot();
    assert_eq!(
        snapshot
            .workspaces
            .iter()
            .map(|w| w.id.clone())
            .collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    assert_eq!(snapshot.workspaces[1].name, "Deux, avec virgule");
    for (monitors, workspaces) in [
        (b"null".as_slice(), b"[]".as_slice()),
        (b"[]", b"[{\"id\":1,\"name\":\"Un\"}]"),
    ] {
        assert!(parse_snapshot(monitors, workspaces, 1).is_err());
    }
    assert!(
        parse_snapshot(
            b"[]",
            br#"[{"id":1,"name":"A","monitor":"DP-1"},{"id":1,"name":"B","monitor":"DP-1"}]"#,
            1
        )
        .is_err()
    );
}
#[test]
fn active_workspace_changes_only_after_confirmation_and_association_is_local() {
    let mut state = ShellState::default();
    state.apply(
        Event::Outputs(vec![
            Output {
                key: 1,
                name: "DP-1".into(),
                scale: 1,
            },
            Output {
                key: 2,
                name: "Unknown".into(),
                scale: 1,
            },
        ]),
        40,
    );
    state.apply(Event::Snapshot(snapshot()), 40);
    let effects = state.apply(
        Event::Activate {
            output: 1,
            workspace: 1.into(),
        },
        40,
    );
    assert_eq!(
        effects,
        vec![Effect::Activate {
            output: 1,
            workspace: 1.into(),
            generation: 1
        }]
    );
    assert_eq!(state.snapshot.active["DP-1"], 2);
    assert!(
        state
            .apply(
                Event::Activate {
                    output: 2,
                    workspace: 3.into()
                },
                40
            )
            .is_empty()
    );
    let mut confirmed = snapshot();
    confirmed.active.insert("DP-1".into(), 1.into());
    state.apply(Event::Snapshot(confirmed), 40);
    assert_eq!(state.snapshot.active["DP-1"], 1);
    state.apply(Event::IpcLost("perdu".into()), 40);
    state.apply(Event::Snapshot(snapshot()), 40);
    assert_ne!(state.connection, greninja::ConnectionState::Ready);
}
#[test]
fn real_fake_sockets_confirm_activation_and_reconnect_with_a_new_generation() {
    use greninja::hyprland::{IpcEvent, Service};
    use iced::futures::StreamExt;
    use std::{
        os::unix::fs::DirBuilderExt,
        sync::{
            Arc,
            atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering},
        },
        time::Duration,
    };
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    for lua in [false, true] {
        let directory =
            std::env::temp_dir().join(format!("greninja-ipc-session-{}-{lua}", std::process::id()));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&directory)
            .unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
        let queries=tokio::net::UnixListener::bind(directory.join(".socket.sock")).unwrap();
        let event_listener=tokio::net::UnixListener::bind(directory.join(".socket2.sock")).unwrap();
        let active=Arc::new(AtomicI64::new(2));let query_active=active.clone();
        let pause=Arc::new(AtomicBool::new(false));let server_pause=pause.clone();
        let reject=Arc::new(AtomicBool::new(false));let server_reject=reject.clone();
        let stall=Arc::new(AtomicBool::new(false));let server_stall=stall.clone();
        let count=Arc::new(AtomicUsize::new(0));let server_count=count.clone();
        let (reading,mut read_started)=tokio::sync::mpsc::channel(1);
        let resume=Arc::new(tokio::sync::Notify::new());let server_resume=resume.clone();
        let server=tokio::spawn(async move {
            while let Ok((mut socket,_))=queries.accept().await {
                let stall=server_stall.clone();let active=query_active.clone();let pause=server_pause.clone();let reject=server_reject.clone();let count=server_count.clone();let reading=reading.clone();let resume=server_resume.clone();
                tokio::spawn(async move {
                    let mut bytes=[0;128];let n=socket.read(&mut bytes).await.unwrap();
                    let command=std::str::from_utf8(&bytes[..n]).unwrap();
                    let response=match command {
                        "j/monitors"=>{
                            if stall.swap(false,Ordering::SeqCst){tokio::time::sleep(Duration::from_millis(600)).await;}
                            let raced=pause.swap(false,Ordering::SeqCst);count.fetch_add(1,Ordering::SeqCst);
                            let observed=if raced {2}else{active.load(Ordering::SeqCst)};
                            let mut monitors=serde_json::json!([{"name":"DP-1","activeWorkspace":{"id":observed}},{"name":"HDMI-A-1","activeWorkspace":{"id":3}}]);
                            if lua {monitors[0]["activeWorkspace"]["address"]=observed.to_string().into();monitors[1]["activeWorkspace"]["address"]="3".into();}
                            if raced {reading.send(()).await.unwrap();resume.notified().await;}
                            serde_json::to_vec(&monitors).unwrap()
                        },
                        "j/workspaces"=>include_bytes!("fixtures/hyprland/workspaces.json").to_vec(),
                        "j/clients"=>br#"[{"class":"foot","title":"Terminal","workspace":{"id":2,"name":"2"}},{"class":"special","title":"cachee","hidden":true,"workspace":{"id":2,"name":"2"}},{"class":"kit","title":"outils","workspace":{"name":"special:kit","id":-99}}]"#.to_vec(),
                        _=>{let selector=if lua {command.strip_prefix("dispatch hl.dsp.focus({ workspace = \"").unwrap().strip_suffix("\" })").unwrap()}else{command.strip_prefix("dispatch workspace ").unwrap()};
                            let id=selector.parse().unwrap();if reject.swap(false,Ordering::SeqCst){b"refused".to_vec()}else{active.store(id,Ordering::SeqCst);b"ok".to_vec()}},
                    };
                    let middle=response.len()/2;
                    if socket.write_all(&response[..middle]).await.is_err(){return;}tokio::task::yield_now().await;
                    let _=socket.write_all(&response[middle..]).await;
                });
            }
        });
        let service=Service::for_instance(directory.clone());
        let recipe=iced::advanced::subscription::into_recipes(service.subscription()).pop().unwrap();
        let mut messages=recipe.stream(Box::pin(iced::futures::stream::pending()));
        let first=async {loop{if let IpcEvent::Snapshot(snapshot)=messages.next().await.unwrap(){break snapshot;}}};
        let ((mut event_socket,_),snapshot)=tokio::join!(async {event_listener.accept().await.unwrap()},first);
        assert_eq!(snapshot.generation,1);assert_eq!(snapshot.active["DP-1"],2);
        assert_eq!(snapshot.windows.len(),1);assert_eq!(snapshot.windows[0].title,"Terminal");
        pause.store(true,Ordering::SeqCst);
        service.activate(1,1,"DP-1").unwrap();
        let invalidate=async {read_started.recv().await.unwrap();event_socket.write_all(b"workspacev2>>1,Un\n").await.unwrap();tokio::time::sleep(Duration::from_millis(50)).await;resume.notify_one();};
        let confirm=async {tokio::time::timeout(Duration::from_secs(2),async {loop{if let IpcEvent::Snapshot(snapshot)=messages.next().await.unwrap(){break snapshot;}}}).await.unwrap()};
        let (confirmed,())=tokio::join!(confirm,invalidate);
        assert_eq!(confirmed.active["DP-1"],1,"Snapshot invalidated during its read must not be published");
        assert!(count.load(Ordering::SeqCst)>=3);
        reject.store(true,Ordering::SeqCst);service.activate(2,1,"DP-1").unwrap();
        tokio::time::timeout(Duration::from_secs(1),async {loop{if let IpcEvent::Rejected(error)=messages.next().await.unwrap(){assert_eq!(error,"refused");break;}}}).await.unwrap();
        assert_eq!(active.load(Ordering::SeqCst),1);
        assert_eq!(confirmed.generation,1);
        drop(event_socket);
        let lost=tokio::time::timeout(Duration::from_secs(1),async {loop{if let IpcEvent::Lost(error)=messages.next().await.unwrap(){break error;}}}).await.unwrap();
        assert!(!lost.is_empty());
        let reconnect=async {loop{if let IpcEvent::Snapshot(snapshot)=messages.next().await.unwrap(){break snapshot;}}};
        let ((_event_socket,_),snapshot)=tokio::time::timeout(Duration::from_secs(3),async {tokio::join!(async{event_listener.accept().await.unwrap()},reconnect)}).await.unwrap();
        assert_eq!(snapshot.generation,2);assert_eq!(snapshot.active["DP-1"],1);
        service.activate(2,1,"DP-1").unwrap();
        assert!(matches!(tokio::time::timeout(Duration::from_secs(1),messages.next()).await.unwrap(),Some(IpcEvent::Rejected(_))));
        if !lua {
            stall.store(true,Ordering::SeqCst);
            let start=std::time::Instant::now();
            let error=tokio::time::timeout(Duration::from_secs(3),async {loop{if let IpcEvent::Lost(error)=messages.next().await.unwrap(){break error;}}}).await.unwrap();
            assert!(error.contains("Délai IPC"));assert!(start.elapsed()<Duration::from_secs(3));
        }
        drop(messages);server.abort();
    });
        std::fs::remove_dir_all(directory).unwrap();
    }
}
#[test]
fn modern_addresses_and_lua_dispatch_preserve_named_workspace_identity() {
    use greninja::{WorkspaceId, hyprland::activation_command};
    let monitors=br#"[{"name":"DP-1","activeWorkspace":{"address":"name:work","type":"named","name":"Travail"}}]"#;
    let spaces=br#"[{"address":"name:work","type":"named","name":"Travail","monitor":"DP-1"},{"address":"special:tools","type":"special","name":"Outils","monitor":"DP-1"}]"#;
    let snapshot = parse_snapshot(monitors, spaces, 1).unwrap();
    assert_eq!(snapshot.workspaces.len(), 1);
    assert_eq!(
        snapshot.workspaces[0].id,
        WorkspaceId::Named("name:work".into())
    );
    assert_eq!(snapshot.active["DP-1"], snapshot.workspaces[0].id);
    assert_eq!(
        activation_command(&3.into(), true).unwrap(),
        "dispatch hl.dsp.focus({ workspace = \"3\" })"
    );
    assert_eq!(
        activation_command(&WorkspaceId::Named("name:work".into()), true).unwrap(),
        "dispatch hl.dsp.focus({ workspace = \"name:work\" })"
    );
    assert_eq!(
        activation_command(&3.into(), false).unwrap(),
        "dispatch workspace 3"
    );
    let dangerous = WorkspaceId::Named("name:\"\n\\\0".into());
    let command = activation_command(&dangerous, true).unwrap();
    assert!(!command.contains('\n'));
    assert!(!command.contains('\0'));
}

#[test]
fn legacy_named_ids_are_not_sent_as_relative_numeric_selectors() {
    use greninja::{WorkspaceId, hyprland::activation_command};
    let snapshot = parse_snapshot(
        br#"[{"name":"DP-1","activeWorkspace":{"id":-1337,"name":"web"}}]"#,
        br#"[{"id":-1337,"name":"web","monitor":"DP-1"}]"#,
        1,
    )
    .unwrap();
    let id = WorkspaceId::Named("name:web".into());
    assert_eq!(snapshot.workspaces[0].id, id);
    assert_eq!(snapshot.active["DP-1"], id);
    assert_eq!(
        activation_command(&id, false).unwrap(),
        "dispatch workspace name:web"
    );
}

#[test]
fn deferred_title_tracking_skips_idle_snapshots_and_flushes_on_resume() {
    use greninja::hyprland::{IpcEvent, Service};
    use iced::futures::StreamExt;
    use std::{
        os::unix::fs::DirBuilderExt,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::Duration,
    };
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let directory =
        std::env::temp_dir().join(format!("greninja-ipc-titles-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&directory)
        .unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let queries = tokio::net::UnixListener::bind(directory.join(".socket.sock")).unwrap();
        let event_listener =
            tokio::net::UnixListener::bind(directory.join(".socket2.sock")).unwrap();
        let updated_title = Arc::new(AtomicBool::new(false));
        let server_title = Arc::clone(&updated_title);
        let server = tokio::spawn(async move {
            while let Ok((mut socket, _)) = queries.accept().await {
                let title_flag = Arc::clone(&server_title);
                tokio::spawn(async move {
                    let mut bytes = [0; 128];
                    let n = socket.read(&mut bytes).await.unwrap();
                    let command = std::str::from_utf8(&bytes[..n]).unwrap();
                    let response = match command {
                        "j/monitors" => {
                            br#"[{"name":"DP-1","activeWorkspace":{"id":1}}]"#.to_vec()
                        }
                        "j/workspaces" => {
                            br#"[{"id":1,"name":"1","monitor":"DP-1"}]"#.to_vec()
                        }
                        "j/clients" => {
                            let title = if title_flag.load(Ordering::SeqCst) {
                                "Compile"
                            } else {
                                "Shell"
                            };
                            format!(
                                r#"[{{"class":"foot","title":"{title}","workspace":{{"id":1,"name":"1"}}}}]"#
                            )
                            .into_bytes()
                        }
                        _ => b"ok".to_vec(),
                    };
                    let _ = socket.write_all(&response).await;
                });
            }
        });

        let service = Service::for_instance(directory.clone());
        service.set_track_titles(false);
        let recipe = iced::advanced::subscription::into_recipes(service.subscription())
            .pop()
            .unwrap();
        let mut messages = recipe.stream(Box::pin(iced::futures::stream::pending()));
        let first = async {
            loop {
                if let IpcEvent::Snapshot(snapshot) = messages.next().await.unwrap() {
                    break snapshot;
                }
            }
        };
        let ((mut event_socket, _), initial) =
            tokio::join!(async { event_listener.accept().await.unwrap() }, first);
        assert_eq!(initial.windows[0].title, "Shell");

        updated_title.store(true, Ordering::SeqCst);
        event_socket
            .write_all(b"activewindow>>foot,Compile\nwindowtitle>>1234\n")
            .await
            .unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(250), messages.next())
                .await
                .is_err(),
            "activewindow et windowtitle ne doivent pas émettre de snapshot quand track_titles=false"
        );

        service.set_track_titles(true);
        let refreshed = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                if let IpcEvent::Snapshot(snapshot) = messages.next().await.unwrap() {
                    break snapshot;
                }
            }
        })
        .await
        .unwrap();
        assert_eq!(refreshed.windows[0].title, "Compile");

        drop(messages);
        server.abort();
    });
    let _ = std::fs::remove_dir_all(directory);
}
