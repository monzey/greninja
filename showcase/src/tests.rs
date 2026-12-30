use super::*;
use iced_test::Simulator;

#[test]
fn navigation_and_layout() {
    let mut c = Catalog::default();
    let mut seen = Vec::new();
    for section in SECTIONS {
        for &(story, label) in section.entries {
            assert!(!seen.contains(&story));
            seen.push(story);
            let mut sim = Simulator::with_size(
                iced::Settings::default(),
                iced::Size::new(1366., 960.),
                c.view(),
            );
            sim.click(label).unwrap();
            let action = sim
                .into_messages()
                .find(|msg| matches!(msg, Message::Select(_)))
                .unwrap();
            c.update(action);
            assert_eq!(c.story, story);
            for variant in 0..story.variants().len().max(1) {
                c.update(Message::Variant(variant));
                let end = c.duration();
                assert!(end.is_finite() && end >= 0.);
                for phase in [0., 0.35, 1.] {
                    c.update(Message::Seek(phase * end));
                    let _preview = c.preview();
                }
            }
        }
    }
}

#[test]
fn player_preserves_remainder_and_stops_requesting_frames() {
    let mut c = Catalog::default();
    c.update(Message::Select(Loader));
    let end = c.duration();
    c.update(Message::Rate(0.25));
    c.update(Message::Replay);
    let at = c.player.last.unwrap();
    c.update(Message::Tick(at + Duration::from_secs(1)));
    assert_eq!(c.player.position, 0.25);
    c.update(Message::Play);
    assert!(c.player.last.is_none());
    c.update(Message::Seek(end / 2.));
    c.update(Message::Tick(at + Duration::from_secs(40)));
    assert_eq!(c.player.position, end / 2.);
    c.update(Message::Loop);
    c.update(Message::Replay);
    let at = c.player.last.unwrap();
    c.update(Message::Tick(at + Duration::from_secs(7)));
    assert!((c.player.position - (1.75 - end)).abs() < 1e-6);
    c.update(Message::Loop);
    c.update(Message::Tick(at + Duration::from_secs(13)));
    assert_eq!(c.player.position, end);
    assert!(c.player.last.is_none());
    c.update(Message::Play);
    c.update(Message::Reduced);
    c.update(Message::Replay);
    assert!(c.player.last.is_none());
    c.update(Message::Select(Tokens));
    assert_eq!(c.player.position, 0.);
}

#[test]
fn every_material_has_one_distinct_story() {
    let mut c = Catalog::default();
    c.update(Message::Select(Plate));
    let mut seen = std::collections::BTreeSet::new();
    for (i, label) in materials::NAMES.iter().enumerate() {
        c.update(Message::Variant(i));
        let mode = c.material(0.25);
        assert!(format!("{mode:?}").starts_with(label), "{label}: {mode:?}");
        assert!(
            seen.insert(
                mode.paint(true, [0.; 4], |color| [color.r, color.g, color.b, color.a])
                    .kind as u8
            )
        );
    }
    assert_eq!(seen.len(), 23);
}

#[test]
fn all_tokens_resolve_and_motion_uses_brand_timings() {
    let mut c = Catalog::default();
    for path in &c.paths {
        c.design.tokens.resolve(path).unwrap();
    }
    c.update(Message::Select(Curve));
    for path in c
        .paths
        .clone()
        .into_iter()
        .filter(|p| p.starts_with("motion.duration."))
    {
        c.update(Message::Inspect(path.clone()));
        assert_eq!(
            c.duration(),
            c.design.tokens.duration_ms(&path).unwrap() / 1000.
        );
    }
    c.update(Message::Select(Plate));
    c.update(Message::Set(Knob::Line, 5.));
    c.update(Message::Reset);
    assert_eq!(c.settings.line, Settings::default().line);
    c.update(Message::Select(Card));
    assert_eq!(c.panel.spec.items.len(), 8);
}

#[test]
fn transitions_and_component_triggers_seek_backwards() {
    let mut c = Catalog::default();
    c.update(Message::Select(Card));
    c.update(Message::Variant(4));
    let duration = c.duration();
    c.update(Message::Seek(0.080));
    let pose = c.panel.motion.confirm_x_offset("card", false);
    assert!(pose > 0.);
    c.update(Message::Seek(duration));
    assert_eq!(c.panel.motion.confirm_x_offset("card", false), 0.);
    c.update(Message::Seek(0.080));
    assert_eq!(c.panel.motion.confirm_x_offset("card", false), pose);
    c.update(Message::Reduced);
    assert_eq!(c.panel.motion.confirm_x_offset("card", true), 0.);
    assert!(c.player.last.is_none());
}

#[test]
fn material_and_icon_inventory_tracks_production_sources() {
    let source = include_str!("../../graphics/src/material.rs");
    let variants = source
        .split("pub enum Material")
        .nth(1)
        .unwrap()
        .split_once("\n}")
        .unwrap()
        .0;
    let names = variants
        .lines()
        .filter_map(|line| {
            let name = line.strip_prefix("    ")?;
            if !name.starts_with(char::is_uppercase) {
                return None;
            }
            Some(name.split([' ', ',']).next().unwrap())
        })
        .collect::<Vec<_>>();
    assert_eq!(names, materials::NAMES);
    for (source, count) in [
        (
            include_str!("../../ui/src/icons.rs"),
            greninja_ui::icons::ALL.len(),
        ),
        (
            include_str!("../../ui/src/motif.rs"),
            greninja_ui::motif::ALL.len(),
        ),
    ] {
        let icons = source
            .split("pub enum Icon {")
            .nth(1)
            .unwrap()
            .split_once("\n}")
            .unwrap()
            .0;
        assert_eq!(
            icons
                .lines()
                .filter(|l| l.trim_end().ends_with(','))
                .count(),
            count
        );
    }
}

#[test]
fn native_candidates() {
    // Mêmes polices que la recette du Shell. Isoler le moteur de rendu des autres tests.
    if std::env::var_os("GRENINJA_SHOWCASE_SHOTS").is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "tests::native_candidates", "--nocapture"])
            .env("GRENINJA_SHOWCASE_SHOTS", "1")
            .env("ICED_TEST_BACKEND", "tiny-skia")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DBUS_SESSION_BUS_ADDRESS")
            .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../target/visual-candidates/showcase");
    let mut c = Catalog::default();
    let mut before = None;
    // Différencier un instant figé d’un composant animé sans lire l’étiquette de temps.
    for (story, variant, at) in [(Loader, 0, 0.14), (Osd, 0, 0.10), (Lock, 0, 0.15)] {
        c.update(Message::Select(story));
        c.update(Message::Variant(variant));
        c.design.gpu_aa = false;
        for (name, t) in [("debut", 0.), ("milieu", at), ("repos", 0.56)] {
            c.update(Message::Seek(t));
            let size = iced::Size::new(1366., 920.);
            let mut sim = Simulator::with_size(app_settings().unwrap(), size, c.view());
            let shot = sim.snapshot(&c.design.theme()).unwrap();
            let target = dir.join(format!("{story:?}-{name}"));
            // Chaque lancement produit des candidats neufs sans écraser un témoin approuvé.
            let dest = dir.join(format!("{story:?}-{name}-tiny-skia.png"));
            if dest.exists() {
                std::fs::remove_file(dest).unwrap();
            }
            assert!(shot.matches_image(&target).unwrap());
            if story == Loader {
                let mut stage = Simulator::with_size(
                    app_settings().unwrap(),
                    iced::Size::new(800., 320.),
                    c.preview(),
                );
                let frame = stage.snapshot(&c.design.theme()).unwrap();
                let key = dir.join(format!("pose-{}", std::process::id()));
                if let Some(first) = &before {
                    assert!(!frame.matches_image(first).unwrap());
                } else {
                    assert!(frame.matches_image(&key).unwrap());
                    before = Some(key);
                }
            }
        }
        c.update(Message::Seek(at));
        let snap = Simulator::with_size(
            app_settings().unwrap(),
            iced::Size::new(1366., 920.),
            c.view(),
        )
        .snapshot(&c.design.theme())
        .unwrap();
        assert!(
            snap.matches_image(dir.join(format!("{story:?}-milieu")))
                .unwrap()
        );
    }
    if let Some(key) = before {
        let stem = key.file_name().unwrap().to_string_lossy();
        std::fs::remove_file(dir.join(format!("{stem}-tiny-skia.png"))).unwrap();
    }
}

#[test]
fn coverage_follows_sources() {
    for file in
        std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../graphics/src/wgsl")).unwrap()
    {
        let path = file.unwrap().path();
        let data = std::fs::read_to_string(&path).unwrap();
        assert!(
            (0..preview::SOURCES.len()).any(|i| preview::shader_source(i) == data),
            "Shader absent : {path:?}"
        );
    }
    let modules = include_str!("../../ui/src/lib.rs");
    let index = include_str!("../../shell/README.md");
    for name in modules
        .lines()
        .filter_map(|line| line.strip_prefix("pub mod "))
        .map(|name| name.trim_end_matches(';'))
    {
        assert!(
            index.contains(&format!("`{name}`")),
            "Module absent du catalogue : {name}"
        );
    }
}

#[test]
fn interactions_run_the_real_reducer_and_switch_stories_without_leaking_state() {
    use greninja_ui::card_panel::Message as Action;
    let mut c = Catalog::default();
    c.update(Message::Select(Card));
    c.update(Message::PanelEvent(Action::QueryChanged("Terr".into())));
    assert_eq!(c.panel.query, "Terr");
    c.update(Message::Select(Toast));
    c.update(Message::PanelEvent(Action::ClearQuery));
    c.update(Message::Select(Card));
    assert!(c.panel.query.is_empty());
    c.update(Message::Variant(usize::MAX));
    assert_eq!(c.variant, 0);
    c.update(Message::Seek(10.));
    assert_eq!(c.player.position, c.duration());
    c.update(Message::Reduced);
    c.update(Message::Play);
    assert!(c.player.last.is_none());
}

#[test]
fn every_native_trigger_has_documented_timing_and_reduced_preview() {
    let mut c = Catalog::default();
    for section in SECTIONS {
        for &(story, _) in section.entries {
            c.update(Message::Select(story));
            for i in 0..story.variants().len().max(1) {
                c.update(Message::Variant(i));
                let span = c.duration();
                if span > 0. {
                    assert!(!c.trigger().is_empty(), "{story:?} / {i}");
                    c.update(Message::Seek(span / 2.));
                    let mid = c.player.position;
                    c.update(Message::Reduced);
                    c.update(Message::Seek(0.));
                    assert_eq!(c.player.position, mid);
                    drop(c.preview());
                    c.update(Message::Reduced);
                    assert_eq!(c.player.position, mid);
                }
            }
        }
    }
}
