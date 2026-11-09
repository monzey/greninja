use iced::{Settings, Size, keyboard::key::Named};
use iced_test::{Simulator, selector};
use milotic_shell::{Message, ShellPreview};
use std::{borrow::Cow, path::Path};

fn fonts(path: &Path, output: &mut Vec<Cow<'static, [u8]>>) {
    for entry in std::fs::read_dir(path).expect("Read devenv fonts") {
        let path = entry.unwrap().path();
        if path.is_dir() {
            fonts(&path, output);
        } else if path.extension().is_some_and(|extension| extension == "ttf") {
            output.push(Cow::Owned(std::fs::read(path).unwrap()));
        }
    }
}

#[test]
fn milotic_controls_update_and_recompose_the_shell() {
    const WORKER: &str = "MILOTIC_SHELL_HEADLESS_WORKER";
    if std::env::var_os(WORKER).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "milotic_controls_update_and_recompose_the_shell",
                "--nocapture",
            ])
            .env(WORKER, "1")
            .env("ICED_TEST_BACKEND", "tiny-skia")
            .env("WGPU_BACKEND", "")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DBUS_SESSION_BUS_ADDRESS")
            .status()
            .expect("Start isolated shell test");
        assert!(status.success(), "Headless shell integration failed");
        return;
    }
    let mut loaded = Vec::new();
    fonts(
        Path::new(&std::env::var("MILOTIC_SANS_DIR").expect("Run from devenv shell")),
        &mut loaded,
    );
    assert!(!loaded.is_empty(), "Brand fonts must be available");
    let settings = Settings {
        default_font: iced::Font::with_name("Instrument Sans"),
        fonts: loaded,
        ..Settings::default()
    };
    let mut shell = ShellPreview::new().expect("Load real Milotic tokens");
    assert!(!shell.settings_open);
    let mut ui = Simulator::with_size(settings.clone(), Size::new(640., 240.), shell.view());
    assert!(ui.find("Réglages du shell — démonstration").is_err());
    ui.click(selector::id("shell-settings")).unwrap();
    let messages: Vec<_> = ui.into_messages().collect();
    assert_eq!(messages, [Message::ToggleSettings]);
    for message in messages {
        shell.update(message);
    }
    assert!(shell.settings_open);

    let mut ui = Simulator::with_size(settings.clone(), Size::new(640., 240.), shell.view());
    ui.find("Réglages du shell — démonstration").unwrap();
    ui.find("Fermer les réglages").unwrap();
    ui.click(selector::id("shell-settings")).unwrap();
    ui.tap_key(Named::Enter);
    let messages: Vec<_> = ui.into_messages().collect();
    assert_eq!(messages, [Message::ToggleSettings, Message::ToggleSettings]);
    for message in messages {
        let was_open = shell.settings_open;
        shell.update(message);
        assert_ne!(shell.settings_open, was_open);
        let mut recomposed =
            Simulator::with_size(settings.clone(), Size::new(640., 240.), shell.view());
        assert_eq!(
            recomposed.find("Réglages du shell — démonstration").is_ok(),
            shell.settings_open
        );
    }
    assert!(shell.settings_open);
}
