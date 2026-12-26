mod support;
use chrono::DateTime;
use greninja::tokens::Design;
use greninja::{
    ConnectionState, Edge, Effect, Event, Gesture, Output, ShellState, Snapshot, Window, Workspace,
    WorkspaceId, bar, clock::Clock, hyprland, ligne, panel, wayland,
};
use iced::keyboard::{Key, Modifiers, key::Named};
use iced_test::selector;

fn output(key: u32) -> Output {
    Output {
        key,
        name: format!("DP-{key}"),
        scale: 1,
    }
}

fn ready() -> ShellState {
    let mut state = ShellState::default();
    state.apply(Event::Outputs(vec![output(1), output(2)]), 40);
    state.apply(
        Event::Snapshot(Snapshot {
            generation: 1,
            active: [("DP-1".into(), 2.into()), ("DP-2".into(), 1.into())].into(),
            workspaces: vec![
                Workspace {
                    id: 1.into(),
                    name: "Un".into(),
                    output: "DP-1".into(),
                },
                Workspace {
                    id: 2.into(),
                    name: "Deux".into(),
                    output: "DP-1".into(),
                },
                Workspace {
                    id: 10.into(),
                    name: "M".into(),
                    output: "DP-1".into(),
                },
            ],
            windows: vec![
                Window {
                    workspace: 2.into(),
                    title: "Terminal".into(),
                    class: "foot".into(),
                },
                Window {
                    workspace: 1.into(),
                    title: String::new(),
                    class: "code".into(),
                },
            ],
            ..Default::default()
        }),
        40,
    );
    state
}

#[test]
fn hover_cancels_click_opens_and_panels_exclude_each_other() {
    let mut state = ready();
    assert!(
        state
            .gesture(Gesture::Enter {
                output: 1,
                edge: Edge::Top,
                at: 1,
            })
            .is_empty()
    );
    state.gesture(Gesture::Leave {
        output: 1,
        edge: Edge::Top,
    });
    assert!(state.gesture(Gesture::Due { at: 1 }).is_empty());
    assert!(state.panel.is_none());
    state.gesture(Gesture::Enter {
        output: 1,
        edge: Edge::Top,
        at: 2,
    });
    let opened = state.gesture(Gesture::Due { at: 2 });
    assert!(opened.contains(&Effect::Panel {
        output: 1,
        edge: Edge::Top,
        open: true,
    }));
    assert_eq!(state.engaged, Some(1));
    assert!(
        state
            .gesture(Gesture::Enter {
                output: 1,
                edge: Edge::Left,
                at: 3,
            })
            .is_empty()
    );
    assert!(
        state
            .gesture(Gesture::Click {
                output: 1,
                edge: Edge::Left,
            })
            .is_empty()
    );
    assert_eq!(state.panel, Some((1, Edge::Top)));
    state.gesture(Gesture::Dismiss);
    assert!(state.panel.is_none());
    assert!(state.engaged.is_none());
    state.gesture(Gesture::Enter {
        output: 1,
        edge: Edge::Top,
        at: 4,
    });
    assert!(state.arm.is_none(), "hold blocks the same edge");
    state.gesture(Gesture::Leave {
        output: 1,
        edge: Edge::Top,
    });
    let clicked = state.gesture(Gesture::Click {
        output: 1,
        edge: Edge::Left,
    });
    assert!(clicked.contains(&Effect::Panel {
        output: 1,
        edge: Edge::Left,
        open: true,
    }));
    let switched = state.gesture(Gesture::Open {
        output: 1,
        edge: Edge::Top,
    });
    assert!(switched.contains(&Effect::Panel {
        output: 1,
        edge: Edge::Left,
        open: false,
    }));
    assert_eq!(state.panel, Some((1, Edge::Top)));
    assert!(
        state
            .gesture(Gesture::Open {
                output: 1,
                edge: Edge::Top,
            })
            .is_empty()
    );
}

#[test]
fn local_selection_is_not_activation_and_validation_closes_the_panel() {
    let mut state = ready();
    state.gesture(Gesture::Open {
        output: 1,
        edge: Edge::Left,
    });
    assert!(
        state
            .gesture(Gesture::Select {
                output: 1,
                workspace: 1.into(),
            })
            .is_empty()
    );
    assert_eq!(state.focused_workspace, Some((1, WorkspaceId::from(1))));
    assert_eq!(state.snapshot.active["DP-1"], 2);
    let effects = state.apply(
        Event::Activate {
            output: 1,
            workspace: 1.into(),
        },
        40,
    );
    assert!(effects.contains(&Effect::Activate {
        output: 1,
        workspace: 1.into(),
        generation: 1,
    }));
    assert!(effects.contains(&Effect::Panel {
        output: 1,
        edge: Edge::Left,
        open: false,
    }));
    assert!(effects.contains(&Effect::Keyboard {
        output: 1,
        engaged: false,
    }));
    assert!(state.panel.is_none());
    assert_eq!(state.snapshot.active["DP-1"], 2);
    assert!(state.pending.is_some());
}

#[test]
fn engage_without_a_panel_keeps_the_previous_contract() {
    let mut state = ready();
    let effects = state.apply(Event::Engage(1), 40);
    assert_eq!(
        effects,
        vec![Effect::Keyboard {
            output: 1,
            engaged: true,
        }]
    );
    assert!(state.panel.is_none());
}

#[test]
fn removing_an_output_drops_its_panel_without_a_second_close() {
    let mut state = ready();
    state.gesture(Gesture::Open {
        output: 2,
        edge: Edge::Top,
    });
    let effects = state.apply(Event::Outputs(vec![output(1)]), 40);
    assert!(effects.contains(&Effect::Remove(2)));
    assert!(
        effects
            .iter()
            .all(|effect| !matches!(effect, Effect::Panel { output: 2, .. }))
    );
    assert!(state.panel.is_none());
}

#[test]
fn a_system_panel_survives_empty_workspaces() {
    let mut state = ready();
    state.gesture(Gesture::Open {
        output: 1,
        edge: Edge::Top,
    });
    state.focused_workspace = Some((1, 1.into()));
    let mut snapshot = state.snapshot.clone();
    snapshot.generation = 2;
    snapshot.workspaces.clear();
    snapshot.active.insert("DP-1".into(), 0.into());
    let effects = state.apply(Event::Snapshot(snapshot), 40);
    assert!(
        effects
            .iter()
            .all(|effect| !matches!(effect, Effect::Keyboard { engaged: false, .. }))
    );
    assert_eq!(state.panel, Some((1, Edge::Top)));
    assert_eq!(state.engaged, Some(1));
}

#[test]
fn strip_width_is_four_physical_pixels() {
    assert_eq!(wayland::strip_px(1), 4);
    assert_eq!(wayland::strip_px(2), 2);
    assert_eq!(wayland::strip_px(0), 4);
    for scale in [1, 2, 4] {
        let px = wayland::strip_px(scale);
        let top = wayland::top_strip("DP-1".into(), px);
        let left = wayland::left_strip("DP-1".into(), px);
        assert_eq!(top.size, Some((0, px)));
        assert_eq!(left.size, Some((px, 0)));
        assert_eq!(top.exclusive_zone, Some(0));
        assert_eq!(left.exclusive_zone, Some(0));
        assert!(!top.events_transparent && !left.events_transparent);
    }
}

#[test]
fn direct_keys_match_the_whole_id_or_name() {
    assert_eq!(
        bar::navigation(&Key::Named(Named::ArrowRight), Modifiers::empty(), false),
        Some(bar::Navigation::Next(true))
    );
    assert_eq!(
        bar::navigation(&Key::Named(Named::ArrowLeft), Modifiers::empty(), false),
        Some(bar::Navigation::Next(false))
    );
    assert_eq!(
        bar::navigation(&Key::Character("1".into()), Modifiers::empty(), false),
        Some(bar::Navigation::Direct('1'))
    );
    assert_eq!(
        bar::navigation(&Key::Named(Named::Enter), Modifiers::empty(), false),
        None
    );
    assert_eq!(
        bar::navigation(&Key::Named(Named::Space), Modifiers::empty(), false),
        None
    );
    let mut state = ready();
    state.gesture(Gesture::Open {
        output: 1,
        edge: Edge::Left,
    });
    let names: Vec<_> = state
        .snapshot
        .workspaces
        .iter()
        .filter(|workspace| workspace.output == "DP-1")
        .filter(|workspace| workspace.id.to_string() == "1" || workspace.name == "1")
        .map(|workspace| workspace.id.clone())
        .collect();
    assert_eq!(names, vec![WorkspaceId::from(1)]);
    assert!(
        state
            .snapshot
            .workspaces
            .iter()
            .any(|workspace| workspace.id == 10 && workspace.id.to_string() != "1")
    );
}

#[test]
fn clients_keep_ordinary_titles_and_drop_hidden_or_special() {
    let windows = hyprland::parse_clients(
        br#"[{"title":"Terminal","class":"foot","workspace":{"id":2,"name":"2"}},{"title":"cachee","class":"ghost","hidden":true,"workspace":{"id":2,"name":"2"}},{"title":"outils","class":"kit","workspace":{"id":-4,"name":"special:kit"}},{"title":"","class":"","workspace":{"id":1,"name":"1"}}]"#,
    )
    .unwrap();
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0].title, "Terminal");
    assert_eq!(windows[0].workspace, 2);
    assert!(hyprland::invalidates("openwindow>>1"));
    assert!(hyprland::invalidates("windowtitle>>1"));
    assert!(!hyprland::invalidates("unknown>>1"));
}

#[test]
fn uniform_is_64_bytes_and_reduced_motion_hides_the_rain() {
    let bytes = ligne::pack(
        [1920., 1080.],
        1.5,
        0.25,
        [0., 0., 0., 1.],
        [1., 0., 0., 1.],
        [0., 1., 0., 1.],
    );
    assert_eq!(bytes.len(), 64);
    assert_eq!(f32::from_ne_bytes(bytes[0..4].try_into().unwrap()), 1920.);
    assert_eq!(f32::from_ne_bytes(bytes[8..12].try_into().unwrap()), 1.5);
    assert_eq!(f32::from_ne_bytes(bytes[12..16].try_into().unwrap()), 0.25);
    assert_eq!(f32::from_ne_bytes(bytes[16..20].try_into().unwrap()), 0.);
    assert_eq!(f32::from_ne_bytes(bytes[32..36].try_into().unwrap()), 1.);
    assert_eq!(f32::from_ne_bytes(bytes[48..52].try_into().unwrap()), 0.);
    assert!(!ligne::shown(true));
    assert!(ligne::shown(false));
    let (width, height, pixels) = ligne::decode_mask().unwrap();
    assert_eq!((width, height), (1672, 941));
    assert_eq!(pixels.len(), (width * height * 4) as usize);
    assert!(
        pixels
            .chunks(4)
            .any(|pixel| pixel[3] > 0 && pixel[..3] != [0, 0, 0])
    );
}

#[test]
fn panels_show_real_clock_active_badge_and_window_titles() {
    if support::isolated("panels_show_real_clock_active_badge_and_window_titles") {
        return;
    }
    let mut state = ready();
    state.gesture(Gesture::Select {
        output: 1,
        workspace: 1.into(),
    });
    let design = Design::brand().unwrap();
    let mut clock = Clock::default();
    clock.sample(DateTime::parse_from_rfc3339("2026-11-10T08:05:00+01:00").unwrap());
    let mut spaces = support::ui(panel::spaces(&state, 1, &design), 960., 420.);
    spaces.find("ACTIF").unwrap();
    spaces.find("Terminal").unwrap();
    spaces.find("DEUX").unwrap();
    spaces.find("code").unwrap();
    spaces.click(selector::id("workspace-1-1")).unwrap();
    let messages: Vec<_> = spaces.into_messages().collect();
    assert_eq!(
        messages,
        vec![panel::Message::Activate {
            output: 1,
            workspace: 1.into(),
        }]
    );
    assert_eq!(state.snapshot.active["DP-1"], 2);
    assert_eq!(state.connection, ConnectionState::Ready);
    let image = support::ui(panel::spaces(&state, 1, &design), 960., 420.)
        .snapshot(&design.theme())
        .unwrap();
    assert!(
        image
            .matches_image(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
                    "../target/visual-candidates/ligne-de-nuit/simulator-{}/spaces.png",
                    std::process::id()
                ))
            )
            .unwrap()
    );
    let empty_metrics = greninja::system::SystemMetrics::default();
    let mut system = support::ui(
        panel::system("DP-1", &clock, &design, &empty_metrics, None, None),
        1280.,
        720.,
    );
    system.find("08:05").unwrap();
    system.find("Mardi 10 novembre 2026").unwrap();
    system.find("DP-1").unwrap();
    system.find("indisponible").unwrap();
    system.find("CPU").unwrap();
    system.find("—").unwrap();
    system.click(selector::id("session-poweroff")).unwrap();
    assert_eq!(
        system.into_messages().collect::<Vec<_>>(),
        vec![panel::Message::Session(
            greninja::system::SessionAction::PowerOff
        )]
    );
    let mut confirm = support::ui(
        panel::system(
            "DP-1",
            &clock,
            &design,
            &empty_metrics,
            Some(greninja::system::SessionAction::PowerOff),
            None,
        ),
        1280.,
        720.,
    );
    confirm.click(selector::id("session-poweroff")).unwrap();
    assert_eq!(
        confirm.into_messages().collect::<Vec<_>>(),
        vec![panel::Message::Session(
            greninja::system::SessionAction::PowerOff
        )]
    );
    let mut error_view = support::ui(
        panel::system(
            "DP-1",
            &clock,
            &design,
            &empty_metrics,
            None,
            Some("Échec simulé"),
        ),
        1280.,
        720.,
    );
    error_view.find("Échec simulé").unwrap();
    let noted_image = error_view.snapshot(&design.theme()).unwrap();
    assert!(
        noted_image
            .matches_image(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
                    "../target/visual-candidates/ligne-de-nuit/simulator-{}/system.png",
                    std::process::id()
                ))
            )
            .unwrap()
    );
}

#[test]
fn skewed_cards_resolve_overlaps_gaps_and_cross_card_drags() {
    use iced::{Point, mouse};
    if support::isolated("skewed_cards_resolve_overlaps_gaps_and_cross_card_drags") {
        return;
    }
    let state = ready();
    let design = Design::brand().unwrap();
    let build = || support::ui(panel::spaces(&state, 1, &design), 1920., 1080.);
    let mut ui = build();
    let first = ui
        .find(selector::id("workspace-1-1"))
        .unwrap()
        .visible_bounds()
        .unwrap();
    let second = ui
        .find(selector::id("workspace-1-2"))
        .unwrap()
        .visible_bounds()
        .unwrap();
    let click = |where_at: Point| {
        let mut ui = build();
        ui.point_at(where_at);
        ui.simulate(iced_test::simulator::click());
        ui.into_messages().collect::<Vec<_>>()
    };
    let actions = |id: i64| {
        vec![panel::Message::Activate {
            output: 1,
            workspace: id.into(),
        }]
    };
    let top = first.y + 20.;
    let bottom = first.y + first.height - 20.;
    // Same x, different card at each end of the slanted seam.
    let x = (first.x + first.width + second.x) / 2.;
    assert_eq!(click(Point::new(x, top)), actions(1));
    assert_eq!(click(Point::new(x, bottom)), actions(2));
    assert!(click(Point::new(first.x + 10., top)).is_empty());
    assert_eq!(
        click(Point::new(second.x + second.width - 10., bottom)),
        actions(10)
    );
    let last = ui
        .find(selector::id("workspace-1-10"))
        .unwrap()
        .visible_bounds()
        .unwrap();
    assert!(click(Point::new(last.x + last.width - 10., bottom)).is_empty());
    assert!(click(Point::new(x, first.center_y())).is_empty());
    let mut moved = build();
    for y in [top, top, first.center_y(), bottom] {
        let position = Point::new(x, y);
        moved.point_at(position);
        moved.simulate([iced::Event::Mouse(mouse::Event::CursorMoved { position })]);
    }
    assert_eq!(
        moved.into_messages().collect::<Vec<_>>(),
        [1, 2].map(|id| panel::Message::Select {
            output: 1,
            workspace: id.into()
        })
    );
    ui.point_at(Point::new(x, top));
    ui.simulate([iced::Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))]);
    ui.point_at(Point::new(x, bottom));
    ui.simulate([iced::Event::Mouse(mouse::Event::ButtonReleased(
        mouse::Button::Left,
    ))]);
    assert!(ui.into_messages().next().is_none());
}

#[test]
fn panels_animate_close_with_motion_and_return_immediately_when_reduced() {
    use std::time::{Duration, Instant};
    let mut state = ready();
    let mut motion = panel::Motion::default();
    let start = Instant::now();
    let sample = |motion: &mut panel::Motion, ms, reduced, state: &ShellState| {
        motion.sync(state, reduced, start + Duration::from_millis(ms));
    };
    let top = (1, Edge::Top);
    state.gesture(Gesture::Open {
        output: 1,
        edge: Edge::Top,
    });
    sample(&mut motion, 0, false, &state);
    sample(&mut motion, 700, false, &state);
    state.gesture(Gesture::Dismiss);
    sample(&mut motion, 700, false, &state);
    assert_eq!(state.panel, None);
    assert_eq!(motion.visible(), Some(top));
    assert!(motion.is_closing());
    assert!(motion.needs_frames(false));
    sample(&mut motion, 760, false, &state);
    assert_eq!(motion.visible(), Some(top));
    assert!(motion.is_closing());
    sample(&mut motion, 820, false, &state);
    assert_eq!(motion.visible(), None);
    assert!(!motion.is_closing());
    assert!(!motion.needs_frames(false));

    // Reduced motion still returns to idle immediately.
    state.gesture(Gesture::Open {
        output: 1,
        edge: Edge::Top,
    });
    sample(&mut motion, 1000, true, &state);
    assert_eq!(motion.visible(), Some(top));
    state.gesture(Gesture::Dismiss);
    sample(&mut motion, 1001, true, &state);
    assert_eq!(motion.visible(), None);
    assert!(!motion.needs_frames(true));
}

#[test]
fn background_syncing_never_flickers_spaces_panel() {
    let mut state = ready();
    state.gesture(Gesture::Open {
        output: 1,
        edge: Edge::Left,
    });
    assert!(state.available(1));
    state.apply(Event::Syncing, 40);
    assert_eq!(state.connection, ConnectionState::Ready);
    assert!(state.available(1));
    let same = state.snapshot.clone();
    state.apply(Event::Snapshot(same), 40);
    assert!(state.available(1));
}
