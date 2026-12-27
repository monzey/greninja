use greninja::{
    Edge, Effect, Event, Gesture, Output, ShellState, Snapshot, Window, Workspace,
    card_panel::{CardPanelSpec, CardPanelState, Outcome, PickerResult},
    control::{self, Command, ControlEvent, Server, Service, client},
    launcher::{
        self, AppRunner, ExternalPanelConfig, ExternalPanelRunner, LauncherAction, LauncherIndex,
    },
    wayland,
};
use iced::keyboard::{Key, Modifiers, key::Named};
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
    sync::{Arc, Mutex},
};

#[derive(Default)]
struct FakeAppRunner {
    launched: Mutex<Vec<(Vec<String>, bool)>>,
}

impl AppRunner for FakeAppRunner {
    fn launch(&self, argv: &[String], terminal: bool) -> Result<(), String> {
        self.launched
            .lock()
            .unwrap()
            .push((argv.to_vec(), terminal));
        Ok(())
    }
}

#[derive(Default)]
struct FakeExternalRunner {
    fetched: Mutex<Vec<String>>,
    activated: Mutex<Vec<(String, String)>>,
}

impl ExternalPanelRunner for FakeExternalRunner {
    fn fetch_spec(
        &self,
        config: &ExternalPanelConfig,
        host_label: &str,
    ) -> Result<CardPanelSpec, String> {
        self.fetched.lock().unwrap().push(config.id.clone());
        let mut spec = CardPanelSpec::from_json(
            br#"{
                "id": "ext-demo",
                "eyebrow": "PANEL EXTERNE TEST",
                "title": "Outil",
                "title_accent": "Externe",
                "cta_label": "Ouvrir",
                "items": [
                    { "id": "item-1", "title": "Premier", "subtitle": "Description 1", "badge": "ACTIF", "is_active": true, "live": true, "meta": "~/proj" }
                ]
            }"#,
        )?;
        spec.host_label = host_label.into();
        Ok(spec)
    }

    fn activate(&self, config: &ExternalPanelConfig, selected_id: &str) -> Result<(), String> {
        self.activated
            .lock()
            .unwrap()
            .push((config.id.clone(), selected_id.to_owned()));
        Ok(())
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("milotic-lot3-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn desktop_entry_parsing_field_codes_and_xdg_priority() {
    assert_eq!(
        launcher::parse_exec_argv("firefox --new-window %U"),
        vec!["firefox", "--new-window"]
    );
    assert_eq!(
        launcher::parse_exec_argv(r#"kitty -e "nvim --clean" %f %%literal"#),
        vec!["kitty", "-e", "nvim --clean", "%literal"]
    );

    let root = temp_dir("desktop");
    let user_dir = root.join("user/applications");
    let sys_dir = root.join("sys/applications");
    fs::create_dir_all(&user_dir).unwrap();
    fs::create_dir_all(&sys_dir).unwrap();

    fs::write(
        sys_dir.join("firefox.desktop"),
        "[Desktop Entry]\nType=Application\nName=Firefox System\nComment=Browser\nExec=firefox %u\nCategories=Network;WebBrowser;\n",
    )
    .unwrap();
    fs::write(
        user_dir.join("firefox.desktop"),
        "[Desktop Entry]\nType=Application\nName=Firefox User\nComment=Custom user browser\nExec=firefox --private-window %u\nCategories=Network;WebBrowser;\n",
    )
    .unwrap();
    fs::write(
        sys_dir.join("hidden.desktop"),
        "[Desktop Entry]\nType=Application\nName=Hidden\nExec=true\nNoDisplay=true\n",
    )
    .unwrap();
    fs::write(
        sys_dir.join("link.desktop"),
        "[Desktop Entry]\nType=Link\nName=Doc\nURL=https://example.org\n",
    )
    .unwrap();
    fs::write(
        sys_dir.join("btop.desktop"),
        "[Desktop Entry]\nType=Application\nName=Moniteur (btop)\nComment=CPU RAM\nExec=btop\nTerminal=true\nCategories=System;Monitor;\n",
    )
    .unwrap();

    let apps = launcher::index_applications_from_dirs(&[user_dir, sys_dir]);
    assert_eq!(apps.len(), 2);
    assert_eq!(apps[0].name, "Firefox User");
    assert_eq!(apps[0].exec_argv, vec!["firefox", "--private-window"]);
    assert_eq!(apps[0].category_badge, "WEB");
    assert_eq!(apps[1].name, "Moniteur (btop)");
    assert!(apps[1].terminal);
    assert_eq!(apps[1].category_badge, "SYSTÈME");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn launcher_combines_apps_and_hyprland_workspaces_safely() {
    let app = launcher::parse_desktop_entry(
        "kitty.desktop",
        "[Desktop Entry]\nType=Application\nName=Kitty\nComment=Terminal GPU\nExec=kitty --single-instance\nCategories=System;TerminalEmulator;\n",
    )
    .unwrap();
    let snapshot = Snapshot {
        generation: 1,
        active: [("DP-1".into(), 2.into())].into(),
        workspaces: vec![
            Workspace {
                id: 1.into(),
                name: "Web".into(),
                output: "DP-1".into(),
            },
            Workspace {
                id: 2.into(),
                name: "Greninja".into(),
                output: "DP-1".into(),
            },
        ],
        windows: vec![Window {
            workspace: 2.into(),
            title: "Neovide · card_panel.rs".into(),
            class: "neovide".into(),
        }],
        ..Default::default()
    };

    let (index, spec) = LauncherIndex::build("GARDEVOIR", vec![app], &snapshot);
    assert_eq!(spec.tabs.len(), 3);
    assert_eq!(spec.items.len(), 4);

    let mut panel = CardPanelState::new(spec);
    // Filter to Kitty and activate via mock runner (never spawns real binary)
    panel.set_query("kitty".into(), true);
    assert_eq!(panel.visible_items().len(), 1);
    let outcome = panel.handle_key(&Key::Named(Named::Enter), Modifiers::empty(), None, true);
    let Outcome::Activated(item) = outcome else {
        panic!("expected activation");
    };
    let runner = Arc::new(FakeAppRunner::default());
    match index.resolve(&item.id).unwrap() {
        LauncherAction::LaunchApp { argv, terminal, .. } => {
            runner.launch(argv, *terminal).unwrap();
        }
        other => panic!("expected LaunchApp, got {other:?}"),
    }
    assert_eq!(
        runner.launched.lock().unwrap().as_slice(),
        &[(vec!["kitty".into(), "--single-instance".into()], false)]
    );

    // Cycle tabs with Tab -> apps -> workspaces
    panel.set_query(String::new(), true);
    panel.handle_key(&Key::Named(Named::Tab), Modifiers::empty(), None, true);
    assert_eq!(panel.active_tab_id(), Some("apps"));
    assert_eq!(panel.visible_items().len(), 1);
    panel.handle_key(&Key::Named(Named::Tab), Modifiers::empty(), None, true);
    assert_eq!(panel.active_tab_id(), Some("workspaces"));
    assert_eq!(panel.visible_items().len(), 3);

    // Filter window and check workspace activation
    panel.set_query("neovide".into(), true);
    let Outcome::Activated(win_item) =
        panel.handle_key(&Key::Named(Named::Enter), Modifiers::empty(), None, true)
    else {
        panic!("expected window activation");
    };
    assert_eq!(
        index.resolve(&win_item.id),
        Some(&LauncherAction::FocusWorkspace {
            workspace: 2.into(),
            output: "DP-1".into(),
        })
    );
}

#[test]
fn card_panel_navigation_escape_and_look_ahead_scroll() {
    let items_json: Vec<_> = (0..12)
        .map(|i| {
            serde_json::json!({
                "id": format!("item-{i}"),
                "title": format!("App {i}"),
                "subtitle": format!("Description {i}"),
                "badge": "OUTILS",
                "meta": format!("cmd-{i}"),
                "icon": "terminal"
            })
        })
        .collect();
    let spec = CardPanelSpec::from_value(&serde_json::json!({
        "title": "Applications",
        "items": items_json
    }))
    .unwrap();
    let mut panel = CardPanelState::new(spec);
    panel.viewport_height = 720.0;

    let ctrl = Modifiers::CTRL;
    // Ctrl+K wraps from 0 to 11
    panel.handle_key(&Key::Character("k".into()), ctrl, None, true);
    assert_eq!(panel.selected, 11);
    assert!(panel.scroll_offset > 0.0);

    // Ctrl+J wraps back to 0 and scrolls back to top
    panel.handle_key(&Key::Character("j".into()), ctrl, None, true);
    assert_eq!(panel.selected, 0);
    assert_eq!(panel.scroll_offset, 0.0);

    // Stepping down to index 6 with Ctrl+J triggers look-ahead scroll (keeping 2-3 items visible below)
    for _ in 0..6 {
        panel.handle_key(&Key::Character("j".into()), ctrl, None, true);
    }
    assert_eq!(panel.selected, 6);
    assert!(
        panel.scroll_offset > 0.0,
        "look-ahead scroll should advance before reaching the bottom"
    );

    // Escape clears query first, second Escape dismisses
    panel.set_query("zzzz".into(), true);
    assert!(panel.visible_items().is_empty());
    assert_eq!(
        panel.handle_key(&Key::Named(Named::Escape), Modifiers::empty(), None, true),
        Outcome::None
    );
    assert!(panel.query.is_empty());
    assert_eq!(
        panel.handle_key(&Key::Named(Named::Escape), Modifiers::empty(), None, true),
        Outcome::Dismissed
    );
}

#[test]
fn edge_bottom_and_right_respect_120ms_delay_and_mutual_exclusion() {
    let mut state = ShellState::default();
    state.apply(
        Event::Outputs(vec![Output {
            key: 1,
            name: "DP-1".into(),
            scale: 1,
        }]),
        40,
    );

    // Bottom strip settings have exclusive_zone = Some(0) and 4px height
    let strip = wayland::bottom_strip("DP-1".into(), wayland::strip_px(1));
    assert_eq!(strip.exclusive_zone, Some(0));
    assert_eq!(strip.size, Some((0, 4)));

    // Hover bottom -> leave before 120ms cancels
    assert!(
        state
            .gesture(Gesture::Enter {
                output: 1,
                edge: Edge::Bottom,
                at: 1,
            })
            .is_empty()
    );
    state.gesture(Gesture::Leave {
        output: 1,
        edge: Edge::Bottom,
    });
    assert!(state.gesture(Gesture::Due { at: 1 }).is_empty());
    assert!(state.panel.is_none());

    // Hover bottom -> due opens Edge::Bottom and engages keyboard
    state.gesture(Gesture::Enter {
        output: 1,
        edge: Edge::Bottom,
        at: 2,
    });
    let effects = state.gesture(Gesture::Due { at: 2 });
    assert!(effects.contains(&Effect::Panel {
        output: 1,
        edge: Edge::Bottom,
        open: true,
    }));
    assert!(effects.contains(&Effect::Keyboard {
        output: 1,
        engaged: true,
    }));

    // Mutual exclusion: opening Edge::Top closes Edge::Bottom
    let switched = state.gesture(Gesture::Open {
        output: 1,
        edge: Edge::Top,
    });
    assert!(switched.contains(&Effect::Panel {
        output: 1,
        edge: Edge::Bottom,
        open: false,
    }));
    assert!(switched.contains(&Effect::Panel {
        output: 1,
        edge: Edge::Top,
        open: true,
    }));
}

#[test]
fn panels_json_config_loading_and_empty_fallback() {
    let root = temp_dir("panels-cfg");
    let missing = root.join("missing.json");
    assert!(launcher::load_panels_config(&missing).unwrap().is_empty());

    let fallback = launcher::empty_external_panel_spec("GARDEVOIR");
    assert!(fallback.items.is_empty());
    assert!(
        fallback
            .empty_message
            .as_deref()
            .unwrap()
            .contains("panels.json")
    );

    let cfg_path = root.join("panels.json");
    fs::write(
        &cfg_path,
        r#"[
            {
                "id": "sets",
                "label": "Mes Sets",
                "icon": "folder-git-2",
                "command": ["my-tool", "--json"]
            }
        ]"#,
    )
    .unwrap();
    let loaded = launcher::load_panels_config(&cfg_path).unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].id, "sets");
    assert_eq!(loaded[0].label, "Mes Sets");
    assert_eq!(loaded[0].command, vec!["my-tool", "--json"]);

    let runner = FakeExternalRunner::default();
    let spec = runner.fetch_spec(&loaded[0], "GARDEVOIR").unwrap();
    assert_eq!(spec.items.len(), 1);
    runner.activate(&loaded[0], &spec.items[0].id).unwrap();
    assert_eq!(
        runner.activated.lock().unwrap().as_slice(),
        &[("sets".into(), "item-1".into())]
    );

    let _ = fs::remove_dir_all(root);
}

#[test]
fn picker_cli_and_ipc_roundtrip_return_selected_or_cancelled() {
    use iced::futures::StreamExt;
    let args = |s: &[&str]| s.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        control::parse(&args(&["launcher"])).unwrap(),
        Command::Launcher(None)
    );
    assert_eq!(
        control::parse(&args(&["launcher", "--output", "DP-1"])).unwrap(),
        Command::Launcher(Some("DP-1".into()))
    );
    assert_eq!(
        control::parse(&args(&["picker"])).unwrap(),
        Command::Picker {
            output: None,
            spec: None,
        }
    );
    assert_eq!(
        control::parse(&args(&["picker", "--spec", r#"{"items":[]}"#])).unwrap(),
        Command::Picker {
            output: None,
            spec: Some(r#"{"items":[]}"#.into()),
        }
    );

    let dir = std::env::temp_dir().join(format!("milotic-picker-ipc-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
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
        let spec_json = r#"{"title":"Test","items":[{"id":"alpha","title":"Alpha"}]}"#.to_owned();

        let server_task = async {
            // First request -> Selected("alpha")
            match events.next().await.unwrap() {
                ControlEvent::Request(req) => {
                    assert!(matches!(req.command, Command::Picker { .. }));
                    req.respond_value(PickerResult::Selected("alpha".into()).to_json());
                }
                other => panic!("unexpected event {other:?}"),
            }
            // Second request -> Cancelled
            match events.next().await.unwrap() {
                ControlEvent::Request(req) => {
                    req.respond_value(PickerResult::Cancelled.to_json());
                }
                other => panic!("unexpected event {other:?}"),
            }
            drop(events);
        };

        let client_task = async {
            let r1 = client(
                &path,
                &Command::Picker {
                    output: None,
                    spec: Some(spec_json.clone()),
                },
            )
            .await
            .unwrap();
            assert_eq!(
                PickerResult::from_json(&r1).unwrap(),
                PickerResult::Selected("alpha".into())
            );
            let r2 = client(
                &path,
                &Command::Picker {
                    output: None,
                    spec: Some(spec_json),
                },
            )
            .await
            .unwrap();
            assert_eq!(
                PickerResult::from_json(&r2).unwrap(),
                PickerResult::Cancelled
            );
        };
        tokio::join!(client_task, server_task);
    });
    drop(service);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn workspace_switcher_search_and_horizontal_look_ahead_scroll() {
    let mut state = ShellState::default();
    state.apply(
        Event::Outputs(vec![Output {
            key: 1,
            name: "DP-1".into(),
            scale: 1,
        }]),
        40,
    );
    let mut snapshot = Snapshot {
        generation: 1,
        active: [("DP-1".into(), 1.into())].into(),
        ..Default::default()
    };
    for i in 1..=10 {
        snapshot.workspaces.push(Workspace {
            id: i.into(),
            name: format!("Espace {i}"),
            output: "DP-1".into(),
        });
    }
    snapshot.windows.push(Window {
        workspace: 7.into(),
        title: "Neovide · card_panel.rs".into(),
        class: "neovide".into(),
    });
    state.apply(Event::Snapshot(snapshot), 40);

    // Search matches window title on workspace 7
    state.spaces_query = "neovide".into();
    let matches = state.filtered_workspaces(1);
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].id, 7);

    // Clear search and test horizontal look-ahead scroll
    state.spaces_query.clear();
    assert_eq!(state.filtered_workspaces(1).len(), 10);
    state.focused_workspace = Some((1, 5.into()));
    let track = greninja::panel::SpacesTrack::new(1920., 1080., 10);
    state.ensure_spaces_look_ahead(1, &track);
    assert!(
        state.spaces_scroll > 0.0,
        "horizontal look-ahead scroll should advance before reaching the right edge"
    );
    state.focused_workspace = Some((1, 10.into()));
    for (width, height) in [(1920., 1080.), (1366., 768.), (3440., 1440.)] {
        let track = greninja::panel::SpacesTrack::new(width, height, 10);
        state.ensure_spaces_look_ahead(1, &track);
        let right = width * 0.05 + 9. * track.step + track.card_w - state.spaces_scroll;
        assert!(
            (right - width * 0.95).abs() < 0.01,
            "right edge at {right} for {width}"
        );
    }
}
