mod support;

use greninja::{
    edge_hint::{Action, DEFAULT_TRIGGER_DELAY_MS, Hint, Label, Side},
    tokens::Design,
    wayland,
};
use std::time::{Duration, Instant};

#[test]
fn withdrawal_cancels_the_deadline_and_reentry_starts_a_new_one() {
    let now = Instant::now();
    let mut hint = Hint::default();
    let close = Some(Action::system_close(1));
    hint.update(close.clone(), false, now, false);
    assert!(hint.needs_frames(now, false));
    let contact = now + Duration::from_millis(130);
    assert!(!hint.needs_frames(contact, false));
    hint.update(close.clone(), true, contact, false);
    hint.update(
        close.clone(),
        true,
        contact + Duration::from_millis(25),
        false,
    );
    assert_eq!(hint.contact(), Some(contact));
    hint.update(
        close.clone(),
        false,
        contact + Duration::from_millis(50),
        false,
    );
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
    hint.update(Some(Action::system_open(2, "22:40")), true, now, true);
    assert!(!hint.needs_frames(now, true));
    let ws = Action::workspace_open(4, Label::for_workspace(Some(2), Some("greninja")));
    hint.update(Some(ws.clone()), false, now, true);
    assert_eq!(hint.visible(now), Some(ws));
    assert_eq!(hint.contact(), None);
    hint.update(None, false, now, true);
    assert_eq!(hint.visible(now), None);

    let top = wayland::hint_surface_for("DP-1".into(), Side::Top);
    assert!(top.events_transparent);
    assert_eq!(top.exclusive_zone, Some(0));
    assert_eq!(top.anchor, iced_layershell::reexport::Anchor::Top);

    let bottom = wayland::hint_surface_for("DP-1".into(), Side::Bottom);
    assert!(bottom.events_transparent);
    assert_eq!(bottom.exclusive_zone, Some(0));
    assert_eq!(bottom.anchor, iced_layershell::reexport::Anchor::Bottom);
}

fn write_png(path: &std::path::Path, width: u32, height: u32, rgba: &[u8]) {
    let mut png = png::Encoder::new(std::fs::File::create(path).unwrap(), width, height);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header().unwrap().write_image_data(rgba).unwrap();
}

fn count_cyan(rgba: &[u8], width: usize, y: usize) -> usize {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .skip(y * width)
        .take(width)
        .filter(|p| p[1] > 200 && p[2] > 200 && p[3] > 200)
        .count()
}

fn blit(
    dst: &mut [u8],
    dst_w: usize,
    src: &[u8],
    src_w: usize,
    src_h: usize,
    ox: usize,
    oy: usize,
) {
    for y in 0..src_h {
        for x in 0..src_w {
            let si = (y * src_w + x) * 4;
            let di = ((oy + y) * dst_w + (ox + x)) * 4;
            let a = src[si + 3] as f32 / 255.0;
            for c in 0..3 {
                let bg = dst[di + c] as f32;
                let fg = src[si + c] as f32;
                dst[di + c] = (fg * a + bg * (1.0 - a)).round() as u8;
            }
            dst[di + 3] = 255;
        }
    }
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
    let delay = Duration::from_millis(DEFAULT_TRIGGER_DELAY_MS);
    for (action, name) in [
        (Action::system_open(1, "22:40"), "systeme"),
        (Action::system_close(1), "fermer"),
    ] {
        let start = Instant::now();
        hint.update(Some(action.clone()), false, start, false);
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
            write_png(
                &dir.join(format!("{name}-{ms}.png")),
                shot.size.width,
                shot.size.height,
                &shot.rgba,
            );
            let (gauge, marks) = if name == "systeme" { (1, 29) } else { (78, 50) };
            assert!(
                (count_cyan(&shot.rgba, 320, gauge) as i32
                    - (196 * ms / DEFAULT_TRIGGER_DELAY_MS) as i32)
                    .abs()
                    <= 4
            );
            assert!(count_cyan(&shot.rgba, 320, marks) > 25);
        }
    }
}

#[test]
fn workspace_edge_candidates() {
    if support::isolated("workspace_edge_candidates") {
        return;
    }
    let mut design = Design::brand().unwrap();
    design.reduced = false;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../target/visual-candidates/edge-hint");
    std::fs::create_dir_all(&dir).unwrap();
    let delay = Duration::from_millis(280);

    // 1. Dynamic contact progression on 02 / GRENINJA (0 ms, 140 ms, 279 ms)
    let ws_default = Action::workspace_open(1, Label::for_workspace(Some(2), Some("greninja")));
    let mut hint = Hint::default();
    let start = Instant::now();
    hint.update(Some(ws_default.clone()), false, start, false);
    let edge = start + Duration::from_millis(150);
    hint.update(Some(ws_default.clone()), true, edge, false);
    for ms in [0, 140, 279] {
        let at = edge + Duration::from_millis(ms);
        let shot = support::render_on(
            hint.view::<()>(&design, at, delay),
            400.,
            80.,
            1.,
            None,
            iced::Color::TRANSPARENT,
        );
        write_png(
            &dir.join(format!("workspace-{ms}.png")),
            shot.size.width,
            shot.size.height,
            &shot.rgba,
        );
        // Bottom edge gauge sits at y = 78, inner 31° speed marks sit at y = 50..54
        assert!((count_cyan(&shot.rgba, 400, 78) as i32 - (196 * ms / 280) as i32).abs() <= 4);
        assert!(count_cyan(&shot.rgba, 400, 51) > 25);
    }

    // 2. Scale 200% capture for crispness verification
    let shot_2x = support::render_on(
        hint.view::<()>(&design, edge + Duration::from_millis(140), delay),
        400.,
        80.,
        2.,
        None,
        iced::Color::from_rgb8(0x07, 0x12, 0x1f),
    );
    write_png(
        &dir.join("workspace-2x.png"),
        shot_2x.size.width,
        shot_2x.size.height,
        &shot_2x.rgba,
    );

    // 3. Full matrix of variants for visual verification against docs/design/workspace-edge-hint/closeup-matrix.png
    let cases: [(&str, Action, u64, bool, iced::Color); 12] = [
        (
            "ws-approach",
            Action::workspace_open(1, Label::for_workspace(Some(2), Some("greninja"))),
            0,
            false,
            iced::Color::from_rgb8(0x07, 0x12, 0x1f),
        ),
        (
            "ws-mid",
            Action::workspace_open(1, Label::for_workspace(Some(2), Some("greninja"))),
            140,
            false,
            iced::Color::from_rgb8(0x07, 0x12, 0x1f),
        ),
        (
            "ws-full",
            Action::workspace_open(1, Label::for_workspace(Some(2), Some("greninja"))),
            280,
            false,
            iced::Color::from_rgb8(0x07, 0x12, 0x1f),
        ),
        (
            "ws-short",
            Action::workspace_open(1, Label::for_workspace(Some(1), Some("web"))),
            98,
            false,
            iced::Color::from_rgb8(0x07, 0x12, 0x1f),
        ),
        (
            "ws-long",
            Action::workspace_open(
                1,
                Label::for_workspace(Some(5), Some("infrastructure-prod")),
            ),
            98,
            false,
            iced::Color::from_rgb8(0x07, 0x12, 0x1f),
        ),
        (
            "ws-trunc",
            Action::workspace_open(
                1,
                Label::for_workspace(Some(6), Some("architecture-distribuée-production")),
            ),
            98,
            false,
            iced::Color::from_rgb8(0x07, 0x12, 0x1f),
        ),
        (
            "ws-named",
            Action::workspace_open(1, Label::for_workspace(None, Some("name:milotic"))),
            0,
            false,
            iced::Color::from_rgb8(0x07, 0x12, 0x1f),
        ),
        (
            "ws-fallback",
            Action::workspace_open(1, Label::for_workspace(None, None)),
            0,
            false,
            iced::Color::from_rgb8(0x07, 0x12, 0x1f),
        ),
        (
            "ws-close",
            Action::workspace_close(1),
            154,
            false,
            iced::Color::from_rgb8(0x07, 0x12, 0x1f),
        ),
        (
            "sys-ref",
            Action::system_open(1, "22:40"),
            154,
            false,
            iced::Color::from_rgb8(0x07, 0x12, 0x1f),
        ),
        (
            "ws-light",
            Action::workspace_open(1, Label::for_workspace(Some(2), Some("greninja"))),
            168,
            false,
            iced::Color::from_rgb8(0xee, 0xf2, 0xf6),
        ),
        (
            "ws-reduced",
            Action::workspace_open(1, Label::for_workspace(Some(3), Some("3"))),
            70,
            true,
            iced::Color::from_rgb8(0x07, 0x12, 0x1f),
        ),
    ];

    let cell_w = 380usize;
    let cell_h = 64usize;
    let cols = 3usize;
    let rows = 4usize;
    let pad = 16usize;
    let sheet_w = cols * cell_w + (cols + 1) * pad;
    let sheet_h = rows * cell_h + (rows + 1) * pad;
    let mut sheet = vec![0u8; sheet_w * sheet_h * 4];
    for px in sheet.as_chunks_mut::<4>().0 {
        *px = [0x03, 0x0b, 0x17, 0xff];
    }

    for (idx, (slug, action, contact_ms, reduced, bg)) in cases.iter().enumerate() {
        let mut d = design.clone();
        d.reduced = *reduced;
        let mut h = Hint::default();
        let t0 = Instant::now();
        h.update(Some(action.clone()), false, t0, *reduced);
        let t_edge = t0 + Duration::from_millis(360);
        let touching = *contact_ms > 0;
        h.update(Some(action.clone()), touching, t_edge, *reduced);
        let at = t_edge + Duration::from_millis(*contact_ms);
        let shot = support::render_on(
            h.view::<()>(&d, at, delay),
            cell_w as f32,
            cell_h as f32,
            1.,
            None,
            *bg,
        );
        write_png(
            &dir.join(format!("{slug}.png")),
            shot.size.width,
            shot.size.height,
            &shot.rgba,
        );
        // Verify truncated long workspace gauge spans wider than 200 px (336 px inner width at 35% -> ~117 px)
        if *slug == "ws-trunc" {
            let cyan_px = count_cyan(&shot.rgba, cell_w, cell_h - 2);
            assert!(
                (cyan_px as i32 - 118).abs() <= 8,
                "expected ~118 cyan px on 340px truncated bar at 35%, got {cyan_px}"
            );
        }
        // Verify reduced motion shows full static bar immediately on contact
        if *slug == "ws-reduced" {
            let cyan_px = count_cyan(&shot.rgba, cell_w, cell_h - 2);
            assert!(
                (cyan_px as i32 - 196).abs() <= 4,
                "expected full 196 cyan px in reduced motion, got {cyan_px}"
            );
        }
        let col = idx % cols;
        let row = idx / cols;
        let ox = pad + col * (cell_w + pad);
        let oy = pad + row * (cell_h + pad);
        blit(&mut sheet, sheet_w, &shot.rgba, cell_w, cell_h, ox, oy);
    }

    write_png(
        &dir.join("native-sheet.png"),
        sheet_w as u32,
        sheet_h as u32,
        &sheet,
    );
}

#[test]
#[ignore = "requiert un adaptateur Vulkan hors écran pour le shader SDF WGPU"]
fn edge_hint_sdf_wgpu() {
    if support::isolated_backend("edge_hint_sdf_wgpu", "wgpu") {
        return;
    }
    let mut design = Design::brand().unwrap();
    design.reduced = false;
    design.gpu_aa = true;
    // Load local brand fonts into cosmic-text before `Hint::view` measures text width.
    let _ = support::render_on::<()>(
        iced::widget::Space::new().into(),
        16.,
        16.,
        1.,
        None,
        iced::Color::TRANSPARENT,
    );
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../target/visual-candidates/edge-hint");
    std::fs::create_dir_all(&dir).unwrap();
    let delay = Duration::from_millis(280);

    let cases: [(&str, Action, u64, iced::Color); 6] = [
        (
            "wgpu-ws-mid",
            Action::workspace_open(1, Label::for_workspace(Some(2), Some("greninja"))),
            140,
            iced::Color::from_rgb8(0x07, 0x12, 0x1f),
        ),
        (
            "wgpu-ws-long",
            Action::workspace_open(
                1,
                Label::for_workspace(Some(5), Some("infrastructure-prod")),
            ),
            98,
            iced::Color::from_rgb8(0x07, 0x12, 0x1f),
        ),
        (
            "wgpu-ws-trunc",
            Action::workspace_open(
                1,
                Label::for_workspace(Some(6), Some("architecture-distribuée-production")),
            ),
            98,
            iced::Color::from_rgb8(0x07, 0x12, 0x1f),
        ),
        (
            "wgpu-ws-light",
            Action::workspace_open(1, Label::for_workspace(Some(2), Some("greninja"))),
            168,
            iced::Color::from_rgb8(0xee, 0xf2, 0xf6),
        ),
        (
            "wgpu-sys-open",
            Action::system_open(1, "22:40"),
            154,
            iced::Color::from_rgb8(0x07, 0x12, 0x1f),
        ),
        (
            "wgpu-ws-close",
            Action::workspace_close(1),
            154,
            iced::Color::from_rgb8(0x07, 0x12, 0x1f),
        ),
    ];

    let cell_w = 380usize;
    let cell_h = 64usize;
    let cols = 3usize;
    let rows = 2usize;
    let pad = 16usize;
    let sheet_w = cols * cell_w + (cols + 1) * pad;
    let sheet_h = rows * cell_h + (rows + 1) * pad;
    let mut sheet = vec![0u8; sheet_w * sheet_h * 4];
    for px in sheet.as_chunks_mut::<4>().0 {
        *px = [0x03, 0x0b, 0x17, 0xff];
    }

    for (idx, (slug, action, contact_ms, bg)) in cases.iter().enumerate() {
        let mut h = Hint::default();
        let t0 = Instant::now();
        h.update(Some(action.clone()), false, t0, false);
        let t_edge = t0 + Duration::from_millis(360);
        h.update(Some(action.clone()), true, t_edge, false);
        let at = t_edge + Duration::from_millis(*contact_ms);
        let shot = support::render_on(
            h.view::<()>(&design, at, delay),
            cell_w as f32,
            cell_h as f32,
            1.,
            None,
            *bg,
        );
        write_png(
            &dir.join(format!("{slug}.png")),
            shot.size.width,
            shot.size.height,
            &shot.rgba,
        );
        if *slug == "wgpu-ws-mid" {
            let gauge_cyan = count_cyan(&shot.rgba, cell_w, cell_h - 2);
            assert!(
                (gauge_cyan as i32 - 98).abs() <= 6,
                "expected ~98 cyan px on WGPU 50% gauge, got {gauge_cyan}"
            );
            assert!(count_cyan(&shot.rgba, cell_w, cell_h - 29) > 25);
        }
        let col = idx % cols;
        let row = idx / cols;
        blit(
            &mut sheet,
            sheet_w,
            &shot.rgba,
            cell_w,
            cell_h,
            pad + col * (cell_w + pad),
            pad + row * (cell_h + pad),
        );
    }

    write_png(
        &dir.join("wgpu-sheet.png"),
        sheet_w as u32,
        sheet_h as u32,
        &sheet,
    );

    // 200% scale WGPU SDF crispness captures (workspace + system clock/donuts)
    let mut h = Hint::default();
    let t0 = Instant::now();
    let ws = Action::workspace_open(1, Label::for_workspace(Some(2), Some("greninja")));
    h.update(Some(ws.clone()), false, t0, false);
    let t_edge = t0 + Duration::from_millis(150);
    h.update(Some(ws), true, t_edge, false);
    let shot_2x = support::render_on(
        h.view::<()>(&design, t_edge + Duration::from_millis(140), delay),
        400.,
        80.,
        2.,
        None,
        iced::Color::from_rgb8(0x07, 0x12, 0x1f),
    );
    write_png(
        &dir.join("wgpu-workspace-2x.png"),
        shot_2x.size.width,
        shot_2x.size.height,
        &shot_2x.rgba,
    );

    let mut sys_h = Hint::default();
    let sys_t0 = Instant::now();
    let sys_act = Action::system_open(1, "22:40");
    sys_h.update(Some(sys_act.clone()), false, sys_t0, false);
    let sys_edge = sys_t0 + Duration::from_millis(150);
    sys_h.update(Some(sys_act), true, sys_edge, false);
    let sys_2x = support::render_on(
        sys_h.view::<()>(&design, sys_edge + Duration::from_millis(140), delay),
        400.,
        80.,
        2.,
        None,
        iced::Color::from_rgb8(0x07, 0x12, 0x1f),
    );
    write_png(
        &dir.join("wgpu-system-2x.png"),
        sys_2x.size.width,
        sys_2x.size.height,
        &sys_2x.rgba,
    );
}
