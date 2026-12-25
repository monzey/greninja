#![allow(dead_code)]
use iced::{Settings, Size};
use iced_test::Simulator;
use std::{borrow::Cow, path::Path};

pub fn isolated(test: &str) -> bool {
    isolated_backend(test, "tiny-skia")
}
pub fn isolated_backend(test: &str, backend: &str) -> bool {
    if std::env::var("MILOTIC_SHELL_TEST").as_deref() == Ok(test) {
        return false;
    }
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--include-ignored", "--nocapture"])
        .env("MILOTIC_SHELL_TEST", test)
        .env("ICED_TEST_BACKEND", backend)
        .env(
            "WGPU_BACKEND",
            if backend == "wgpu" { "vulkan" } else { "" },
        )
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .status()
        .unwrap();
    assert!(status.success(), "Isolated test failed: {test}");
    true
}
pub fn settings() -> Settings {
    fn fonts(path: &Path, loaded: &mut Vec<Cow<'static, [u8]>>) {
        for e in std::fs::read_dir(path).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                fonts(&p, loaded);
            } else if p.extension().is_some_and(|e| e == "ttf") {
                loaded.push(Cow::Owned(std::fs::read(p).unwrap()));
            }
        }
    }
    let mut loaded = vec![];
    fonts(
        Path::new(&std::env::var("MILOTIC_SANS_DIR").expect("Run in devenv shell")),
        &mut loaded,
    );
    Settings {
        fonts: loaded,
        default_font: iced::Font::with_name("Chakra Petch"),
        ..Settings::default()
    }
}
pub fn ui<'a, M: Clone + 'static>(
    view: iced::Element<'a, M>,
    width: f32,
    height: f32,
) -> Simulator<'a, M> {
    Simulator::with_size(settings(), Size::new(width, height), view)
}
pub fn render<'a, M: Clone + 'static>(
    view: iced::Element<'a, M>,
    width: f32,
    height: f32,
    scale: f32,
    focus: Option<String>,
) -> iced::window::Screenshot {
    render_on(view, width, height, scale, focus, iced::Color::BLACK)
}

pub fn render_on<'a, M: Clone + 'static>(
    view: iced::Element<'a, M>,
    width: f32,
    height: f32,
    scale: f32,
    focus: Option<String>,
    clear: iced::Color,
) -> iced::window::Screenshot {
    use iced::advanced::{
        renderer::Headless,
        widget::operation::Focusable,
        widget::{Id, Operation},
    };
    static FONTS: std::sync::Once = std::sync::Once::new();
    FONTS.call_once(|| {
        for font in settings().fonts {
            iced_test::renderer::graphics::text::font_system()
                .write()
                .unwrap()
                .load_font(font);
        }
    });
    let backend = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
    let mut renderer = iced::futures::executor::block_on(iced::Renderer::new(
        iced::Font::with_name("Chakra Petch"),
        16.into(),
        Some(&backend),
    ))
    .unwrap();
    assert_eq!(renderer.name(), backend);
    let mut ui = iced_test::runtime::UserInterface::build(
        view,
        Size::new(width, height),
        Default::default(),
        &mut renderer,
    );
    struct Focus(Id);
    impl Operation for Focus {
        fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation)) {
            f(self);
        }
        fn focusable(&mut self, id: Option<&Id>, _: iced::Rectangle, state: &mut dyn Focusable) {
            if id == Some(&self.0) {
                state.focus();
            } else {
                state.unfocus();
            }
        }
    }
    struct Visit;
    impl Operation for Visit {
        fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation)) {
            f(self);
        }
    }
    ui.operate(&renderer, &mut Visit);
    if let Some(id) = focus {
        ui.operate(&renderer, &mut Focus(Id::from(id)));
    }
    ui.update(
        &[iced::Event::Window(iced::window::Event::RedrawRequested(
            std::time::Instant::now(),
        ))],
        iced::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced::advanced::clipboard::Null,
        &mut vec![],
    );
    ui.draw(
        &mut renderer,
        &iced::Theme::Dark,
        &iced::advanced::renderer::Style {
            text_color: iced::Color::WHITE,
        },
        iced::mouse::Cursor::Unavailable,
    );
    let size = Size::new((width * scale) as u32, (height * scale) as u32);
    let bytes = renderer.screenshot(size, scale, clear);
    iced::window::Screenshot::new(bytes, size, scale)
}
