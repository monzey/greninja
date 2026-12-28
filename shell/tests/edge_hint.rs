mod support;

use greninja::{
    edge_hint::{Action, Hint},
    tokens::Design,
    wayland,
};
use std::time::{Duration, Instant};

#[test]
fn withdrawal_cancels_the_deadline_and_reentry_starts_a_new_one() {
    let now = Instant::now();
    let mut hint = Hint::default();
    let close = Some(Action::Close(1));
    hint.update(close, false, now, false);
    assert!(hint.needs_frames(now, false));
    let contact = now + Duration::from_millis(130);
    assert!(!hint.needs_frames(contact, false));
    hint.update(close, true, contact, false);
    hint.update(close, true, contact + Duration::from_millis(25), false);
    assert_eq!(hint.contact(), Some(contact));
    hint.update(close, false, contact + Duration::from_millis(50), false);
    assert_eq!(hint.contact(), None);
    let next = contact + Duration::from_millis(100);
    hint.update(close, true, next, false);
    assert_eq!(hint.contact(), Some(next));
    hint.update(None, false, next, false);
    assert_eq!(hint.contact(), None);
    assert_eq!(hint.visible(next + Duration::from_millis(121)), None);
}

#[test]
fn reduced_motion_and_output_switch() {
    let mut hint = Hint::default();
    let now = Instant::now();
    hint.update(Some(Action::Open(2)), true, now, true);
    assert!(!hint.needs_frames(now, true));
    hint.update(Some(Action::Open(4)), false, now, true);
    assert_eq!(hint.visible(now), Some(Action::Open(4)));
    assert_eq!(hint.contact(), None);
    hint.update(None, false, now, true);
    assert_eq!(hint.visible(now), None);
    let surface = wayland::hint_surface("DP-1".into());
    assert!(surface.events_transparent);
    assert_eq!(surface.exclusive_zone, Some(0));
    assert_eq!(surface.anchor, iced_layershell::reexport::Anchor::Top);
}

#[test]
fn system_edge_candidates() {
    if support::isolated("system_edge_candidates") {
        return;
    }
    let mut design = Design::brand().unwrap();
    design.reduced = false;
    let mut hint = Hint::default();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../target/visual-candidates/edge-hint");
    std::fs::create_dir_all(&dir).unwrap();
    let delay = Duration::from_millis(280);
    for (action, name) in [(Action::Open(1), "systeme"), (Action::Close(1), "fermer")] {
        let start = Instant::now();
        hint.update(Some(action), false, start, false);
        let edge = start + Duration::from_millis(150);
        hint.update(Some(action), true, edge, false);
        for ms in [0, 140, 279] {
            let at = edge + Duration::from_millis(ms);
            let shot = support::render_on(
                hint.view::<()>(&design, at, delay),
                320.,
                80.,
                1.,
                None,
                iced::Color::TRANSPARENT,
            );
            let mut png = png::Encoder::new(
                std::fs::File::create(dir.join(format!("{name}-{ms}.png"))).unwrap(),
                shot.size.width,
                shot.size.height,
            );
            png.set_color(png::ColorType::Rgba);
            png.set_depth(png::BitDepth::Eight);
            png.write_header()
                .unwrap()
                .write_image_data(&shot.rgba)
                .unwrap();
            let cyan = |y: usize| {
                shot.rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .skip(y * 320)
                    .take(320)
                    .filter(|p| p[1] > 200 && p[2] > 200 && p[3] > 200)
                    .count()
            };
            let (gauge, marks) = if name == "systeme" { (1, 29) } else { (78, 50) };
            assert!((cyan(gauge) as i32 - (196 * ms / 280) as i32).abs() <= 3);
            assert!(cyan(marks) > 25);
        }
    }
}
