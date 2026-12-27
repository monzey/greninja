mod support;

use greninja::{loader::Loader, tokens::Design};
use iced::{
    Color,
    widget::{Space, stack},
};
use std::time::{Duration, Instant};

#[test]
fn loader_lifecycle() {
    let now = Instant::now();
    let mut loader = Loader::default();
    assert!(!loader.visible(now, false));
    loader.show("", now);
    assert!(loader.visible(now, true));
    loader.finish(now);
    loader.finish(now + Duration::from_millis(100));
    assert!(!loader.visible(now, true));
    assert!(loader.visible(now + Duration::from_millis(239), false));
    assert!(!loader.visible(now + Duration::from_millis(240), false));
    loader.show("Nouvelle tâche", now + Duration::from_secs(1));
    assert!(loader.visible(now + Duration::from_secs(2), false));
}

#[test]
fn loader_overlay() {
    if support::isolated("loader_overlay") {
        return;
    }
    let mut design = Design::brand().unwrap();
    design.reduced = false;
    let now = Instant::now();
    let mut loader = Loader::default();
    let render = |loader: &Loader, d: &Design, ms: u64, bottom: f32| {
        let view = stack![
            Space::new().width(iced::Fill).height(iced::Fill),
            loader.view_at::<()>(d, bottom, Some(now + Duration::from_millis(ms)))
        ];
        support::render_on(view.into(), 400., 180., 1., None, Color::TRANSPARENT)
    };
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/visual-candidates/loader");
    std::fs::create_dir_all(&dir).unwrap();
    let save = |name: &str, shot: &iced::window::Screenshot| {
        let mut png = png::Encoder::new(
            std::fs::File::create(dir.join(name)).unwrap(),
            shot.size.width,
            shot.size.height,
        );
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.write_header()
            .unwrap()
            .write_image_data(&shot.rgba)
            .unwrap();
    };
    loader.show("", now);
    save("enter.png", &render(&loader, &design, 90, 44.));
    let content = iced::widget::button("Continuer")
        .on_press(())
        .width(iced::Length::Fill)
        .height(iced::Length::Fill);
    let mut ui = support::ui(stack![content, loader.view(&design)].into(), 400., 180.);
    ui.click("Continuer").unwrap();
    assert_eq!(ui.into_messages().count(), 1);
    let normal = render(&loader, &design, 850, 44.);
    save("default.png", &normal);
    let painted = |shot: &iced::window::Screenshot| {
        shot.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(_, p)| p[3] > 0)
            .map(|(i, _)| i / 400)
            .collect::<Vec<_>>()
    };
    let rows = painted(&normal);
    assert_eq!(rows.first(), Some(&80));
    assert_eq!(rows.last(), Some(&139));
    assert_eq!(
        painted(&render(&loader, &design, 850, 64.)).first(),
        Some(&60)
    );
    loader.show("Chargement", now);
    assert_eq!(normal.rgba, render(&loader, &design, 850, 44.).rgba);
    loader.show("Synchronisation des paramètres", now);
    let start = render(&loader, &design, 400, 44.);
    let end = render(&loader, &design, 3000, 44.);
    save("start.png", &start);
    save("end.png", &end);
    // Isoler le texte : les obliques et le reflet bougent même quand le texte est fixe.
    let label_pixels = |shot: &iced::window::Screenshot| {
        shot.rgba
            .as_chunks::<{ 400 * 4 }>()
            .0
            .iter()
            .skip(96)
            .take(24)
            .flat_map(|line| line[89 * 4..309 * 4].iter().copied())
            .collect::<Vec<_>>()
    };
    assert_ne!(label_pixels(&start), label_pixels(&end));
    assert_eq!(
        label_pixels(&start),
        label_pixels(&render(&loader, &design, 800, 44.))
    );
    assert_eq!(
        label_pixels(&end),
        label_pixels(&render(&loader, &design, 3200, 44.))
    );
    loader.show(
        "Actualisation des paramètres",
        now + Duration::from_millis(3000),
    );
    let changed = render(&loader, &design, 3050, 44.);
    assert_eq!(
        label_pixels(&changed),
        label_pixels(&render(&loader, &design, 3500, 44.))
    );
    loader.show(
        "Synchronisation des paramètres",
        now + Duration::from_millis(3500),
    );
    design.reduced = true;
    let still = render(&loader, &design, 400, 44.);
    save("reduced.png", &still);
    assert_eq!(still.rgba, render(&loader, &design, 3280, 44.).rgba);
    design.reduced = false;
    loader.finish(now + Duration::from_secs(4));
    save("exit.png", &render(&loader, &design, 4120, 44.));
    assert!(painted(&render(&loader, &design, 4240, 44.)).is_empty());
}
