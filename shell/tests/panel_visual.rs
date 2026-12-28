mod support;
use greninja::tokens::Design;
use greninja::{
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
            "Greninja",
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
    system_motion.sync(&state, false, start + std::time::Duration::from_millis(641));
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

#[test]
fn system_entrance_and_input_animation_render_between_keyframes() {
    if support::isolated("system_entrance_and_input_animation_render_between_keyframes") {
        return;
    }
    let mut state = overview_state();
    state.panel = Some((1, Edge::Top));
    let mut design = Design::brand().unwrap();
    design.reduced = false;
    let mut motion = panel::Motion::default();
    let start = std::time::Instant::now();
    motion.sync(&state, false, start);
    let metrics = SystemMetrics::realistic_fixture();
    let clock = Clock {
        label: "20:08".into(),
        date: "vendredi".into(),
    };
    let mut frames = Vec::new();
    for ms in [90, 225, 640] {
        motion.sync(&state, false, start + std::time::Duration::from_millis(ms));
        let view = panel::animated_system("DP-1", &clock, &design, &metrics, None, None, &motion);
        frames.push(support::render(view, 960., 540., 1., None).rgba);
    }
    assert!(frames.windows(2).all(|pair| pair[0] != pair[1]));
    motion.mark_input("Éé", "Été");
    let field = |motion: &panel::Motion| {
        support::render(
            panel::input("", "", "Été", &design, motion),
            960.,
            540.,
            1.,
            Some("generic-input".into()),
        )
        .rgba
    };
    let first = field(&motion);
    motion.sync(&state, false, start + std::time::Duration::from_millis(730));
    let middle = field(&motion);
    motion.sync(&state, false, start + std::time::Duration::from_millis(861));
    assert!(
        first != middle,
        "Inserted grapheme stayed still through the first 90 ms"
    );
    assert!(
        field(&motion) != middle,
        "Insertion effect persisted after 220 ms"
    );
}

#[test]
fn system_icons_keep_the_play_tip_and_keyhole_at_native_size() {
    use greninja::icons::Icon;
    if support::isolated("system_icons_keep_the_play_tip_and_keyhole_at_native_size") {
        return;
    }
    let view = iced::widget::row![
        Icon::Play.image(32.),
        Icon::Lock.image(32.),
        Icon::Lock.tinted(32., iced::Color::WHITE),
    ];
    let shot = support::render::<()>(view.into(), 96., 32., 1., None);
    let pixel = |x: usize, y: usize| {
        let start = (y * 96 + x) * 4;
        &shot.rgba[start..start + 3]
    };
    // Both ends of the vertical edge extend to the same distance from the centre.
    assert!(pixel(6, 3)[1] > 100 && pixel(6, 28)[1] > 100);
    assert!(pixel(27, 16)[1] > 100);
    assert_eq!(pixel(32 + 9, 19), &[0x45, 0xfa, 0xff]);
    assert_eq!(pixel(64 + 9, 19), &[255, 255, 255]);
    for left in [32, 64] {
        assert_eq!(pixel(left + 16, 19), &[0, 0, 0]);
    }
}

#[test]
fn metric_curves_keep_the_latest_sample_on_the_right() {
    if support::isolated("metric_curves_keep_the_latest_sample_on_the_right") {
        return;
    }
    let graph = |samples: &[f32]| {
        greninja::icon_raster::metric_graph_widget::<()>(
            &samples.iter().copied().collect(),
            iced::Color::WHITE,
            1.,
            128.,
            48.,
            1.,
            4,
        )
    };
    let view = iced::widget::column![graph(&[]), graph(&[0.]), graph(&[0., 100.])];
    let shot = support::render(view.into(), 128., 144., 1., None);
    let brightness = |x: usize, y: usize| shot.rgba[(y * 128 + x) * 4];
    assert_eq!(brightness(124, 44), 0);
    assert_eq!(brightness(84, 48 + 44), 0);
    assert!(brightness(124, 48 + 44) > 200);
    // The two samples occupy only the final interval, joined at half height.
    assert_eq!(brightness(64, 96 + 24), 0);
    assert!(brightness(104, 96 + 24) > 150);
    assert!(brightness(124, 96 + 4) > 200);
}

#[test]
fn system_input_sheet() {
    if support::isolated("system_input_sheet") {
        return;
    }
    use greninja::{media::Player, system::SessionAction};
    let design = Design::brand().unwrap();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/visual-candidates");
    std::fs::create_dir_all(&dir).unwrap();
    let metrics = SystemMetrics::realistic_fixture();

    // Cast is a simulated MPRIS image. Crop the left and middle
    // portraits to distinguish the two tracks in the visual review.
    let mut png = png::Decoder::new(std::io::Cursor::new(include_bytes!(
        "../../docs/design/ligne-de-nuit/assets/cast.png"
    )))
    .read_info()
    .unwrap();
    let mut buffer = vec![0; png.output_buffer_size().unwrap()];
    let info = png.next_frame(&mut buffer).unwrap();
    let artwork = |next: bool| {
        let side = info.width as usize / 5;
        let start = if next { 2 * side } else { 0 };
        let rgba = buffer
            .chunks_exact(info.width as usize * 3)
            .take(side)
            .flat_map(|line| {
                line[3 * start..3 * (start + side)]
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .flat_map(|px| [px[0], px[1], px[2], 255])
            })
            .collect::<Vec<_>>();
        greninja::media::cover_texture(side as u32, rgba)
    };
    let covers = [artwork(false), artwork(true)];
    for name in [
        "system", "hover", "paused", "confirm", "muted", "next", "empty", "filled",
    ] {
        let clock = Clock {
            date: "samedi 26 décembre 2026".into(),
            label: match name {
                "hover" => "00:00",
                "next" => "20:58",
                "paused" => "23:59",
                "confirm" => "22:22",
                _ => "08:38",
            }
            .into(),
        };
        let mut motion = panel::Motion::default();
        let mut metrics = metrics.clone();
        metrics.audio.muted = name == "muted";
        motion.hover(panel::Action::Reboot, name == "hover", true);
        let changed = name == "next";
        let player = Player {
            title: if changed {
                "Horizon pâle"
            } else {
                "Ligne de nuit"
            }
            .into(),
            artist: if changed { "Nacelle" } else { "Ondée" }.into(),
            playing: name != "paused",
            duration: Some(if changed { 192_000_000 } else { 244_000_000 }),
            position: Some(if changed { 0 } else { 96_000_000 }),
            previous: true,
            next: true,
            toggle: true,
            seek: true,
            track: Some(if changed { "/track/2" } else { "/track/1" }.into()),
            art: Some(covers[usize::from(changed)].clone()),
            ..Player::default()
        };
        let view = if matches!(name, "empty" | "filled") {
            panel::input(
                "RENOMMER L’ESPACE",
                "NOM DE L’ESPACE…",
                if name == "filled" {
                    "Été à Montréal"
                } else {
                    ""
                },
                &design,
                &motion,
            )
        } else {
            panel::system_view(
                "GARDEVOIR",
                &clock,
                &design,
                &metrics,
                (name == "confirm").then_some(SessionAction::PowerOff),
                None,
                &motion,
                Some(&player),
                0.7,
            )
        };
        let shot = support::render(view, 1920., 1080., 1., None);
        if name == "filled" {
            let blurred = support::render(
                panel::input(
                    "RENOMMER L’ESPACE",
                    "NOM DE L’ESPACE…",
                    "Été à Montréal",
                    &design,
                    &motion,
                ),
                1920.,
                1080.,
                1.,
                Some("no-such-widget".into()),
            );
            assert!(
                shot.rgba == blurred.rgba,
                "Focus painted an unexpected caret"
            );
        }
        let mut png = png::Encoder::new(
            std::fs::File::create(dir.join(format!("system-input-{name}.png"))).unwrap(),
            1920,
            1080,
        );
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.set_compression(png::Compression::Fastest);
        png.write_header()
            .unwrap()
            .write_image_data(&shot.rgba)
            .unwrap();
    }
}

#[test]
#[ignore = "requires a Vulkan adapter (software is sufficient)"]
fn system_gpu_smoke() {
    if support::isolated_backend("system_gpu_smoke", "wgpu") {
        return;
    }
    let mut design = Design::brand().unwrap();
    design.gpu_aa = true;
    let view = panel::system(
        "DP-1",
        &Clock::default(),
        &design,
        &SystemMetrics::realistic_fixture(),
        None,
        None,
    );
    let shot = support::render(view, 1280., 720., 1., None);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/visual-candidates");
    std::fs::create_dir_all(&dir).unwrap();
    let mut png = png::Encoder::new(
        std::fs::File::create(dir.join("system-gpu.png")).unwrap(),
        shot.size.width,
        shot.size.height,
    );
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()
        .unwrap()
        .write_image_data(&shot.rgba)
        .unwrap();
    assert!(
        shot.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[1] > 200 && p[2] > 200)
    );
}
