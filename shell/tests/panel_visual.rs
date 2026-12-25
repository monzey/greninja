mod support;
use milotic_shell::tokens::Design;
use milotic_shell::{
    Edge, Event, Output, ShellState, Snapshot, Window, Workspace, clock::Clock, panel,
    system::SystemMetrics,
};

fn overview_state() -> ShellState {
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
        active: [("DP-1".into(), 2.into())].into(),
        ..Default::default()
    };
    for (index, (name, titles)) in [
        ("Web", vec!["Firefox", "Documentation Rust"]),
        (
            "Milotic",
            vec!["Neovide · panel.rs", "Kitty / nnn", "cargo test"],
        ),
        ("Test", vec!["Chromium · DevTools"]),
        ("Conf", vec!["ChatGPT", "Notes"]),
        ("Agent", vec!["Codex · Kitty"]),
    ]
    .into_iter()
    .enumerate()
    {
        let id = (index as i64 + 1).into();
        snapshot.workspaces.push(Workspace {
            id,
            name: name.into(),
            output: "DP-1".into(),
        });
        for title in titles {
            snapshot.windows.push(Window {
                workspace: (index as i64 + 1).into(),
                title: title.into(),
                class: String::new(),
            });
        }
    }
    state.apply(Event::Snapshot(snapshot), 40);
    state.focused_workspace = Some((1, 4.into()));
    state.panel = Some((1, Edge::Left));
    state
}

#[test]
fn ligne_panels_1920() {
    if support::isolated("ligne_panels_1920") {
        return;
    }
    let mut state = overview_state();
    let design = Design::brand().unwrap();
    let clock = Clock {
        label: "23:24".into(),
        date: "Jeudi 24 décembre 2026".into(),
    };
    let start = std::time::Instant::now();
    let mut motion = panel::Motion::default();
    motion.sync(&state, false, start);
    motion.sync(&state, false, start + std::time::Duration::from_millis(341));
    assert!(!motion.running());
    let mut system_motion = panel::Motion::default();
    state.panel = Some((1, Edge::Top));
    system_motion.sync(&state, false, start);
    system_motion.sync(&state, false, start + std::time::Duration::from_millis(261));
    assert!(!system_motion.running());
    state.panel = Some((1, Edge::Left));
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/visual-candidates");
    std::fs::create_dir_all(&dir).unwrap();
    let metrics = SystemMetrics::realistic_fixture();
    for (name, view) in [
        (
            "overview",
            panel::animated_spaces(&state, 1, &design, &motion),
        ),
        (
            "system",
            panel::animated_system(
                "GARDEVOIR",
                &clock,
                &design,
                &metrics,
                None,
                None,
                &system_motion,
            ),
        ),
    ] {
        let shot = support::render(view, 1920., 1080., 1., None);
        assert_eq!(shot.size, iced::Size::new(1920, 1080));
        if name == "overview" {
            // Scan clear stretches of the two top edges. Allow fractional
            // coverage at both ends of each antialiased stroke.
            for (x, rgb, width) in [(1200, [0x45, 0xfa, 0xff], 4), (1520, [0x71, 0x92, 0xab], 2)] {
                let solid = (280..440)
                    .filter(|y| {
                        let at = (y * 1920 + x) * 4;
                        shot.rgba[at..at + 3] == rgb
                    })
                    .count();
                assert!(
                    (width - 1..=width).contains(&solid),
                    "portrait covered the rim at x={x}: {solid} solid pixels"
                );
            }
        }
        let mut png = png::Encoder::new(
            std::fs::File::create(dir.join(format!("ligne-{name}-1920.png"))).unwrap(),
            1920,
            1080,
        );
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.write_header()
            .unwrap()
            .write_image_data(&shot.rgba)
            .unwrap();
    }
}

/// Offscreen adapter only. Test two settled frames with identical layout and
/// an identical clock. A changing image then comes solely from Ligne.wgsl.
#[test]
#[ignore = "requires a Vulkan adapter (software is sufficient)"]
fn rain_changes_only_with_motion() {
    if support::isolated_backend("rain_changes_only_with_motion", "wgpu") {
        return;
    }
    let state = ShellState {
        panel: Some((1, Edge::Top)),
        ..Default::default()
    };
    let mut design = Design::brand().unwrap();
    let clock = Clock {
        label: "23:24".into(),
        date: "Jeudi 24 décembre 2026".into(),
    };
    let now = std::time::Instant::now();
    for reduced in [false, true] {
        design.reduced = reduced;
        let mut motion = panel::Motion::default();
        motion.sync(&state, reduced, now);
        let mut capture = |ms| {
            motion.sync(&state, reduced, now + std::time::Duration::from_millis(ms));
            assert!(!motion.running());
            let metrics = SystemMetrics::realistic_fixture();
            let view =
                panel::animated_system("DP-1", &clock, &design, &metrics, None, None, &motion);
            support::render(view, 800., 450., 1., None).rgba
        };
        let first = capture(3200);
        let next = capture(3380);
        let changed = first
            .as_chunks::<4>()
            .0
            .iter()
            .zip(next.as_chunks::<4>().0)
            .filter(|(a, b)| a != b)
            .count();
        if reduced {
            assert_eq!(changed, 0);
        } else {
            assert!(changed > 100, "Rain has not moved: {changed} pixels");
        }
    }
}

#[test]
fn strips_and_system_exit_preserve_alpha() {
    use std::time::{Duration, Instant};
    if support::isolated("strips_and_system_exit_preserve_alpha") {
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
    let mut d = Design::brand().unwrap();
    // Exercise the same alpha path without depending on a graphics adapter.
    d.reduced = false;
    let clock = Clock::default();
    let mut motion = panel::Motion::default();
    let start = Instant::now();
    state.panel = Some((1, Edge::Top));
    motion.sync(&state, false, start);
    motion.sync(&state, false, start + Duration::from_secs(1));
    let metrics = SystemMetrics::default();
    let frame = |m: &panel::Motion, w, h| {
        let view = if m.visible().is_some() {
            panel::animated_system("DP-1", &clock, &d, &metrics, None, None, m)
        } else {
            panel::idle_layer()
        };
        support::render_on(view, w, h, 1., None, iced::Color::TRANSPARENT)
    };
    let clear = |shot: iced::window::Screenshot| {
        shot.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[3] == 0)
    };
    assert!(clear(frame(&motion, 800., 4.)));
    state.panel = None;
    motion.sync(&state, false, start + Duration::from_secs(1));
    assert!(motion.is_closing());
    motion.sync(&state, false, start + Duration::from_millis(1130));
    assert_eq!(motion.visible(), None);
    for (width, height) in [(800., 450.), (800., 4.), (4., 450.)] {
        assert!(clear(frame(&motion, width, height)));
    }
}

/// A change of focus can paint a local sheen, but never a new frame of
/// the wallpaper or the full-screen flash at the same rain timestamp.
#[test]
#[ignore = "requires a Vulkan adapter (software is sufficient)"]
fn workspace_hover_keeps_the_same_backdrop() {
    if support::isolated_backend("workspace_hover_keeps_the_same_backdrop", "wgpu") {
        return;
    }
    let mut state = overview_state();
    let mut design = Design::brand().unwrap();
    design.reduced = false;
    design.gpu_aa = true;
    let mut motion = panel::Motion::default();
    let start = std::time::Instant::now();
    motion.sync(&state, false, start);
    let at = start + std::time::Duration::from_secs(2);
    motion.sync(&state, false, at);
    let render = |state: &ShellState, motion: &panel::Motion| {
        support::render(
            panel::animated_spaces(state, 1, &design, motion),
            800.,
            450.,
            1.,
            None,
        )
        .rgba
    };
    let sample = at + std::time::Duration::from_millis(110);
    let mut baseline = motion.clone();
    baseline.sync(&state, false, sample);
    let before = render(&state, &baseline);
    state.focused_workspace = Some((1, 2.into()));
    motion.sync(&state, false, at);
    motion.sync(&state, false, sample);
    let selected = render(&state, &motion);
    assert!(before != selected, "expected a local change over the rail");
    for y in (0..80).chain(400..450) {
        let row = y * 800 * 4..(y + 1) * 800 * 4;
        assert!(
            before[row.clone()] == selected[row],
            "background changed at row {y}"
        );
    }
}
