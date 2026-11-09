mod support;
use component_gallery::{catalogue::Kind, gallery::Message};
use iced::Size;
use std::{
    fs,
    io::BufReader,
    path::{Path, PathBuf},
};
use support::Recipe;

fn output() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/visual-candidates")
}
fn reference() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/visual")
}
fn render(kind: Kind, scale: f32) -> iced::window::Screenshot {
    let mut app = Recipe::new(Size::new(1000. / scale, 900. / scale));
    app.configure(Message::Select(kind));
    if scale == 2. {
        app.configure(Message::Scale);
    }
    for _ in 0..10 {
        app.step("type tab");
    }
    app.screenshot(scale)
}
fn save(image: &iced::window::Screenshot, path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut encoder = png::Encoder::new(
        fs::File::create(path).unwrap(),
        image.size.width,
        image.size.height,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&image.rgba)
        .unwrap();
}
fn name(kind: Kind, scale: f32) -> String {
    format!(
        "{}-focus-{}-tiny-skia.png",
        kind.name().to_lowercase().replace(' ', "-"),
        (scale * 100.) as u32
    )
}

#[test]
fn render_visual_candidates_deterministically() {
    if support::isolated("render_visual_candidates_deterministically") {
        return;
    }
    for kind in Kind::ALL {
        for scale in [1., 2.] {
            let first = render(kind, scale);
            let second = render(kind, scale);
            assert_eq!(
                first.rgba,
                second.rgba,
                "Unstable render: {} at {scale}",
                kind.name()
            );
            assert_eq!(first.size, Size::new(1000, 900));
            save(&first, &output().join(name(kind, scale)));
        }
    }
}

#[test]
fn compare_approved_visual_references() {
    if support::isolated("compare_approved_visual_references") {
        return;
    }
    for kind in Kind::ALL {
        for scale in [1., 2.] {
            let file = name(kind, scale);
            let actual = render(kind, scale);
            save(&actual, &output().join(&file));
            let baseline = reference().join(&file);
            let decoder=png::Decoder::new(BufReader::new(fs::File::open(&baseline)
                .unwrap_or_else(|_|panic!("Missing approved reference: {}. Review target/visual-candidates first; never auto-approve.",baseline.display()))));
            let mut reader = decoder.read_info().unwrap();
            let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
            let info = reader.next_frame(&mut pixels).unwrap();
            assert_eq!(
                (info.width, info.height),
                (actual.size.width, actual.size.height),
                "Reference dimensions: {file}"
            );
            assert_eq!(
                info.color_type,
                png::ColorType::Rgba,
                "Reference must be RGBA: {file}"
            );
            assert_eq!(
                &pixels[..info.buffer_size()],
                actual.rgba.as_ref(),
                "Visual regression: {file}. Actual saved under target/visual-candidates."
            );
        }
    }
}
