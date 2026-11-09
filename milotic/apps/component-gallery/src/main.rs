use component_gallery::{
    fonts::collect_fonts,
    gallery::{Gallery, Message},
    settings,
};
use iced::Event;
use std::{borrow::Cow, path::Path};

fn main() -> iced::Result {
    let mut data = Vec::new();
    let mut diagnostics = String::new();
    match std::env::var("MILOTIC_SANS_DIR") {
        Ok(path) => {
            if let Err(e) = collect_fonts(Path::new(&path), &mut data) {
                diagnostics = format!("Polices indisponibles : {e}");
            }
        }
        Err(_) => {
            diagnostics = "Polices Milotic non déclarées : lancer depuis devenv shell.".into()
        }
    }
    let mut app = iced::application(
        move || {
            (
                Gallery::with_diagnostics(diagnostics.clone()),
                iced::system::information().map(Message::Graphics),
            )
        },
        Gallery::update,
        Gallery::view,
    )
    .title("Milotic — Component Gallery")
    .theme(Gallery::theme)
    .subscription(|s: &Gallery| {
        iced::Subscription::batch([
            iced::event::listen_with(|e, _, _| {
                if matches!(e, Event::Window(iced::window::Event::RedrawRequested(_))) {
                    None
                } else {
                    Some(Message::Event(e))
                }
            }),
            settings::subscription(s.retry()).map(Message::System),
            s.accessibility_subscription(),
        ])
    })
    .scale_factor(Gallery::scale_factor)
    .default_font(iced::Font::with_name("Instrument Sans"));
    for bytes in data {
        app = app.font(Cow::Owned(bytes));
    }
    app.run()
}
