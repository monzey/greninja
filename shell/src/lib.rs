//! Composition de démonstration du shell, sans connexion au bureau.
use iced::{
    Element,
    widget::{column, text},
};
use milotic_iced::{
    components::{button::button, panel::panel},
    tokens::Design,
};

pub struct ShellPreview {
    design: Design,
    pub settings_open: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    ToggleSettings,
}

impl ShellPreview {
    pub fn new() -> Result<Self, String> {
        let mut design = Design::brand()?;
        // Sans lecture du portail, une préférence inconnue impose le mouvement réduit.
        design.reduced = true;
        Ok(Self {
            design,
            settings_open: false,
        })
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::ToggleSettings => self.settings_open = !self.settings_open,
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let d = &self.design;
        let mut content = column![button(
            "shell-settings",
            if self.settings_open {
                "Fermer les réglages"
            } else {
                "Ouvrir les réglages"
            },
            true,
            Message::ToggleSettings,
            d,
        )]
        .spacing(d.space);
        if self.settings_open {
            content = content.push(
                text("Réglages du shell — démonstration")
                    .font(d.control_font)
                    .size(d.body)
                    .color(d.text),
            );
        }
        panel(content, d)
    }
}
