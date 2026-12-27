mod support;
use greninja::{
    ligne,
    notifications::{self, IncomingNotification, NotifAction, NotificationStore, Urgency},
    osd::{self, OSD_BLEED, OSD_BOTTOM_OFFSET, OsdEvent, OsdKind, OsdState},
    tokens::Design,
};
use iced::{
    Alignment, ContentFit, Element, Length, Padding,
    widget::{container, image},
};
use std::time::Instant;

fn save_png(dir: &std::path::Path, filename: &str, shot: &iced::window::Screenshot) {
    let mut png = png::Encoder::new(
        std::fs::File::create(dir.join(filename)).unwrap(),
        shot.size.width,
        shot.size.height,
    );
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()
        .unwrap()
        .write_image_data(&shot.rgba)
        .unwrap();
}

fn save_crop_zoom(
    dir: &std::path::Path,
    filename: &str,
    shot: &iced::window::Screenshot,
    rect: (u32, u32, u32, u32),
    zoom: u32,
) {
    let (x0, y0, w, h) = rect;
    let out_w = w * zoom;
    let out_h = h * zoom;
    let mut rgba = vec![0u8; (out_w * out_h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let src = (((y0 + y) * shot.size.width + (x0 + x)) * 4) as usize;
            let px = &shot.rgba[src..src + 4];
            for zy in 0..zoom {
                for zx in 0..zoom {
                    let dst = (((y * zoom + zy) * out_w + (x * zoom + zx)) * 4) as usize;
                    rgba[dst..dst + 4].copy_from_slice(px);
                }
            }
        }
    }
    let mut png = png::Encoder::new(
        std::fs::File::create(dir.join(filename)).unwrap(),
        out_w,
        out_h,
    );
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header().unwrap().write_image_data(&rgba).unwrap();
}

fn reference_stack_store() -> NotificationStore {
    let now = Instant::now();
    let mut store = NotificationStore::default();
    // Empilées dans l'ordre inverse car notify() insère en tête :
    // résultat visible = [Urgente, Actions, Normale] comme dans final.png / sheet.png
    store.notify(
        IncomingNotification {
            app_name: "Element".into(),
            app_icon: "message-square".into(),
            summary: "Lina · #milotic-dev".into(),
            body: "Les captures iced_test du Lot 3 sont toutes vertes sur gardevoir.".into(),
            urgency: Urgency::Normal,
            expire_timeout_ms: Some(10_000),
            time_label: Some("il y a 3 min".into()),
            ..Default::default()
        },
        now,
    );
    store.items[0].elapsed_ms = 5400; // 46 % restant
    store.items[0].elapsed_secs = 5.4;

    store.notify(
        IncomingNotification {
            app_name: "GitHub".into(),
            app_icon: "git-pull-request".into(),
            summary: "PR #142 prête pour revue".into(),
            body: "feat(shell): pipeline SDF -7° pour OSD et toasts Wayland — CI verte.".into(),
            urgency: Urgency::Normal,
            actions: vec![
                NotifAction {
                    key: "open".into(),
                    label: "Ouvrir".into(),
                    primary: true,
                },
                NotifAction {
                    key: "ignore".into(),
                    label: "Ignorer".into(),
                    primary: false,
                },
            ],
            expire_timeout_ms: Some(10_000),
            time_label: Some("il y a 1 min".into()),
            ..Default::default()
        },
        now,
    );
    store.items[0].elapsed_ms = 2600; // 74 % restant
    store.items[0].elapsed_secs = 2.6;

    store.notify(
        IncomingNotification {
            app_name: "Système".into(),
            app_icon: "triangle-alert".into(),
            summary: "Batterie critique — 7 %".into(),
            body: "Branchez l'alimentation secteur. Mise en veille automatique dans 90 secondes."
                .into(),
            urgency: Urgency::Critical,
            actions: vec![
                NotifAction {
                    key: "power".into(),
                    label: "Mode éco".into(),
                    primary: true,
                },
                NotifAction {
                    key: "dismiss".into(),
                    label: "Ignorer".into(),
                    primary: false,
                },
            ],
            time_label: Some("à l'instant".into()),
            ..Default::default()
        },
        now,
    );
    store.set_settled_for_snapshot();
    store
}

fn compose_desktop<'a>(
    osd_state: Option<&OsdState>,
    notif_store: Option<&NotificationStore>,
    design: &'a Design,
) -> Element<'a, notifications::Message> {
    let backdrop = image(ligne::city())
        .width(Length::Fill)
        .height(Length::Fill)
        .content_fit(ContentFit::Cover);

    let mut layers: Vec<Element<'a, notifications::Message>> = vec![backdrop.into()];

    if let Some(store) = notif_store
        && store.is_overlay_visible()
    {
        layers.push(
            container(notifications::stack_view(store, design))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::End)
                .align_y(Alignment::Start)
                .padding(Padding {
                    top: (notifications::NOTIF_TOP_OFFSET - notifications::NOTIF_BLEED).max(0.0),
                    right: (notifications::NOTIF_RIGHT_OFFSET - notifications::NOTIF_BLEED)
                        .max(0.0),
                    bottom: 0.0,
                    left: 0.0,
                })
                .into(),
        );
    }

    if let Some(osd_st) = osd_state
        && osd_st.is_visible()
    {
        layers.push(
            container(osd::card_view(osd_st, design))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::End)
                .padding(Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: (OSD_BOTTOM_OFFSET - OSD_BLEED).max(0.0),
                    left: 0.0,
                })
                .into(),
        );
    }

    iced::widget::Stack::with_children(layers)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

#[test]
fn lot4_views_render_cleanly_on_tiny_skia() {
    if support::isolated("lot4_views_render_cleanly_on_tiny_skia") {
        return;
    }
    let design = Design::brand().unwrap();
    let now = Instant::now();
    let mut osd_vol = OsdState::default();
    osd_vol.trigger(
        OsdEvent {
            kind: OsdKind::Volume,
            value: 64,
            muted: false,
            subtitle: None,
        },
        now,
        true,
    );
    osd_vol.set_settled_for_snapshot();
    let store = reference_stack_store();

    let shot = support::render(
        compose_desktop(Some(&osd_vol), Some(&store), &design),
        1920.0,
        1080.0,
        1.0,
        None,
    );
    assert_eq!(shot.size, iced::Size::new(1920, 1080));
}

#[test]
#[ignore = "requires a Vulkan adapter (software is sufficient)"]
fn wgpu_lot4_osd_notifications_candidates_1920() {
    if support::isolated_backend("wgpu_lot4_osd_notifications_candidates_1920", "wgpu") {
        return;
    }
    let mut design = Design::brand().unwrap();
    design.gpu_aa = true;
    design.reduced = true;

    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/visual-candidates");
    std::fs::create_dir_all(&dir).unwrap();

    let now = Instant::now();

    // 1. OSD Volume 64 % + Pile ×3 (Urgente + Actions + Normale)
    let mut osd_vol = OsdState::default();
    osd_vol.trigger(
        OsdEvent {
            kind: OsdKind::Volume,
            value: 64,
            muted: false,
            subtitle: None,
        },
        now,
        true,
    );
    osd_vol.set_settled_for_snapshot();
    let store_3 = reference_stack_store();
    let shot_vol = support::render(
        compose_desktop(Some(&osd_vol), Some(&store_3), &design),
        1920.0,
        1080.0,
        1.0,
        None,
    );
    save_png(&dir, "lot4-osd-volume-stack-1920.png", &shot_vol);
    save_crop_zoom(
        &dir,
        "lot4-osd-diag-zoom.png",
        &shot_vol,
        (1060, 935, 160, 110),
        4,
    );
    save_crop_zoom(
        &dir,
        "lot4-urgent-diag-zoom.png",
        &shot_vol,
        (1720, 58, 190, 110),
        4,
    );

    // 2. OSD Volume muet (#FF887F, mém. 64 %) + Pile ×3
    let mut osd_mute = OsdState::default();
    osd_mute.trigger(
        OsdEvent {
            kind: OsdKind::Volume,
            value: 64,
            muted: false,
            subtitle: None,
        },
        now,
        true,
    );
    osd_mute.trigger(
        OsdEvent {
            kind: OsdKind::Volume,
            value: 64,
            muted: true,
            subtitle: None,
        },
        now,
        true,
    );
    osd_mute.set_settled_for_snapshot();
    let shot_mute = support::render(
        compose_desktop(Some(&osd_mute), Some(&store_3), &design),
        1920.0,
        1080.0,
        1.0,
        None,
    );
    save_png(&dir, "lot4-osd-mute-1920.png", &shot_mute);

    // 3. OSD Luminosité 78 % (bureau dégagé)
    let mut osd_bright = OsdState::default();
    osd_bright.trigger(
        OsdEvent {
            kind: OsdKind::Brightness,
            value: 78,
            muted: false,
            subtitle: None,
        },
        now,
        true,
    );
    osd_bright.set_settled_for_snapshot();
    let shot_bright = support::render(
        compose_desktop(Some(&osd_bright), None, &design),
        1920.0,
        1080.0,
        1.0,
        None,
    );
    save_png(&dir, "lot4-osd-brightness-1920.png", &shot_bright);

    // 4. Mode Ne pas déranger (urgente seule + bandeau DND)
    let mut store_dnd = reference_stack_store();
    store_dnd.toggle_dnd();
    store_dnd.set_settled_for_snapshot();
    let shot_dnd = support::render(
        compose_desktop(Some(&osd_vol), Some(&store_dnd), &design),
        1920.0,
        1080.0,
        1.0,
        None,
    );
    save_png(&dir, "lot4-dnd-active-1920.png", &shot_dnd);
}

#[test]
fn long_notifications_overlay() {
    if support::isolated("long_notifications_overlay") {
        return;
    }
    let mut design = Design::brand().unwrap();
    design.reduced = true;
    let now = Instant::now();
    for font in support::settings().fonts {
        iced_test::renderer::graphics::text::font_system()
            .write()
            .unwrap()
            .load_font(font);
    }
    let mut store = NotificationStore::default();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/visual-candidates");
    std::fs::create_dir_all(&dir).unwrap();
    for i in 0..3 {
        store.notify(IncomingNotification {
            app_name: "Messagerie de l’équipe de développement".into(),
            summary: "Publication des résultats de la compilation sur le serveur de développement".into(),
            body: "Compilation terminée. Les rapports sont disponibles dans le dossier de sortie.\n".repeat(10),
            urgency: if i == 2 {Urgency::Critical} else {Urgency::Normal},
            time_label: Some("12:45".into()),
            ..Default::default()
        }, now);
    }
    for (count, name) in ["compact", "expanded", "scroll", "left", "right"]
        .into_iter()
        .enumerate()
    {
        if count == 4 {
            store.swipe_move(640.0, now);
        } else if count == 3 {
            store.swipe_start(store.items[0].id, 500.0, now);
            store.swipe_move(0.0, now);
            assert_eq!(
                store.swipe.as_ref().unwrap().dx,
                -notifications::SWIPE_LEFT_MAX
            );
        } else if count > 0 {
            store.toggle_expanded(store.items[count - 1].id, now, true);
        }
        store.set_settled_for_snapshot();
        let shot = support::render(
            notifications::overlay_view(&store, &design),
            600.,
            900.,
            1.,
            None,
        );
        if count == 4 {
            // Le fond doit être dessiné jusqu’au dernier pixel de la surface.
            let pixel = |x: usize| &shot.rgba[(240 * 600 + x) * 4..][..3];
            assert_eq!(pixel(599), pixel(570));
            assert_ne!(pixel(599), &[0, 0, 0]);
        }
        save_png(&dir, &format!("notifications-{name}.png"), &shot);
        if count == 2 {
            use iced::{Event, mouse};
            let mut ui = support::ui(notifications::overlay_view(&store, &design), 600., 900.);
            ui.point_at(iced::Point::new(280., 210.));
            let wheel = |y| {
                Event::Mouse(mouse::Event::WheelScrolled {
                    delta: mouse::ScrollDelta::Lines { x: 0., y },
                })
            };
            // Le premier cran atteint la fin du texte, le second celle de la pile.
            let states = ui.simulate([wheel(-30.), wheel(-30.), wheel(-30.)]);
            assert_eq!(
                states,
                [
                    iced::event::Status::Captured,
                    iced::event::Status::Captured,
                    iced::event::Status::Ignored
                ]
            );
        }
        if count == 1 {
            use iced::{Event, mouse, window};
            design.reduced = false;
            let mut ui = support::ui(notifications::overlay_view(&store, &design), 600., 600.);
            ui.point_at(iced::Point::new(280., 100.));
            let start = ui.find("URGENT").unwrap().bounds().y;
            ui.simulate([Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Lines { x: 0., y: -1. },
            })]);
            let now = Instant::now();
            let mut y_at = |ms| {
                ui.simulate([Event::Window(window::Event::RedrawRequested(
                    now + std::time::Duration::from_millis(ms),
                ))]);
                ui.find("URGENT").unwrap().bounds().y
            };
            let mid = y_at(50);
            let end = y_at(210);
            assert!(start > mid && mid > end, "{start} → {mid} → {end}");
            assert!((start - end - 48.).abs() < 0.1);
            drop(ui);
            design.reduced = true;
        }
    }
}
