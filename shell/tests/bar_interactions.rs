mod support;
use greninja::tokens::Design;
use greninja::{Event, Output, ShellState, bar, hyprland};
use iced::keyboard::key::Named;
use iced_test::selector;
#[test]
fn workspace_click_and_enter_request_without_optimistic_selection() {
    if support::isolated("workspace_click_and_enter_request_without_optimistic_selection") {
        return;
    }
    let mut state = ShellState::default();
    state.apply(
        Event::Outputs(vec![Output {
            key: 1,
            name: "DP-1".into(),
            scale: 1,
        }]),
        40,
    );
    state.apply(
        Event::Snapshot(
            hyprland::parse_snapshot(
                include_bytes!("fixtures/hyprland/monitors.json"),
                include_bytes!("fixtures/hyprland/workspaces.json"),
                1,
            )
            .unwrap(),
        ),
        40,
    );
    let design = Design::brand().unwrap();
    let mut ui = support::ui(bar::view_for(&state, 1, &design, "12:59"), 640., 60.);
    ui.find("Deux, avec virgule · actif").unwrap();
    ui.click(selector::id("workspace-1-1")).unwrap();
    ui.tap_key(Named::Enter);
    let messages: Vec<_> = ui.into_messages().collect();
    assert_eq!(
        messages,
        vec![
            bar::Message::Activate {
                output: 1,
                workspace: 1.into()
            };
            2
        ]
    );
    assert_eq!(state.snapshot.active["DP-1"], 2);
}
#[test]
fn overflowing_workspace_names_keep_the_clock_visible() {
    if support::isolated("overflowing_workspace_names_keep_the_clock_visible") {
        return;
    }
    let mut state = ShellState::default();
    state.apply(
        Event::Outputs(vec![Output {
            key: 1,
            name: "DP-1".into(),
            scale: 1,
        }]),
        40,
    );
    state.apply(
        Event::Snapshot(greninja::Snapshot {
            generation: 1,
            windows: vec![],
            active: [("DP-1".into(), 1.into())].into(),
            workspaces: (1..=20)
                .map(|id| greninja::Workspace {
                    id: id.into(),
                    name: format!("Espace {id} — un nom particulièrement long et complet"),
                    output: "DP-1".into(),
                })
                .collect(),
            ..Default::default()
        }),
        40,
    );
    let design = Design::brand().unwrap();
    let mut ui = support::ui(
        bar::view_for(&state, 1, &design, "12:59"),
        640.,
        bar::height(&design) as f32,
    );
    let bounds = ui
        .find("12:59")
        .unwrap()
        .visible_bounds()
        .expect("Clock is visible");
    let image = ui.snapshot(&iced::Theme::Dark).unwrap();
    assert!(
        image
            .matches_image(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
                    "../target/visual-candidates/shell-bar/simulator-{}/overflow.png",
                    std::process::id()
                ))
            )
            .unwrap()
    );
    assert!(
        bounds.x >= 0. && bounds.x + bounds.width <= 640.,
        "Clock bounds {bounds:?}"
    );
    let first = ui
        .find(selector::id("workspace-1-1"))
        .unwrap()
        .visible_bounds()
        .unwrap();
    assert!(
        first.height >= design.label * design.control_line_height,
        "Control vertically clipped: {first:?}"
    );
}

#[test]
fn keyboard_navigation_preserves_activation_keys_and_ignores_repeats() {
    use iced::keyboard::{Key, Modifiers, key::Named};
    assert_eq!(
        bar::navigation(&Key::Named(Named::Tab), Modifiers::empty(), false),
        Some(bar::Navigation::Next(true))
    );
    assert_eq!(
        bar::navigation(&Key::Named(Named::Tab), Modifiers::SHIFT, false),
        Some(bar::Navigation::Next(false))
    );
    assert_eq!(
        bar::navigation(&Key::Named(Named::Escape), Modifiers::empty(), false),
        Some(bar::Navigation::Release)
    );
    assert_eq!(
        bar::navigation(&Key::Named(Named::Tab), Modifiers::empty(), true),
        None
    );
    assert_eq!(
        bar::navigation(&Key::Named(Named::Enter), Modifiers::empty(), false),
        None
    );
    assert_eq!(
        bar::navigation(&Key::Named(Named::Space), Modifiers::empty(), false),
        None
    );
}
