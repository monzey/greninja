use greninja_tokens as core_tokens;
pub use greninja_tokens::{CARD_BLEED, CARD_HEIGHT};
use iced::Color;
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct Tokens(core_tokens::Tokens);

impl std::ops::Deref for Tokens {
    type Target = core_tokens::Tokens;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl Tokens {
    pub fn parse(json: &str) -> Result<Self, String> {
        core_tokens::Tokens::parse(json).map(Self)
    }
    pub fn brand() -> Result<Self, String> {
        core_tokens::Tokens::brand().map(Self)
    }
    pub fn color(&self, path: &str) -> Result<Color, String> {
        let c = self.0.color(path)?;
        Ok(Color::from_rgba(c.r, c.g, c.b, c.a))
    }
}
fn rgba(c: Color) -> core_tokens::Color {
    core_tokens::Color {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}
pub fn contrast(foreground: Color, background: Color) -> f32 {
    core_tokens::contrast(rgba(foreground), rgba(background))
}
pub fn font_weight(value: u64) -> iced::font::Weight {
    match value {
        500 => iced::font::Weight::Medium,
        600 => iced::font::Weight::Semibold,
        700 => iced::font::Weight::Bold,
        800 => iced::font::Weight::ExtraBold,
        900 => iced::font::Weight::Black,
        _ => iced::font::Weight::Normal,
    }
}

pub fn brand_font(family: &str, weight: u64, italic: bool) -> iced::Font {
    let name = match family {
        "Barlow Condensed" => "Barlow Condensed",
        "IBM Plex Mono" => "IBM Plex Mono",
        "Instrument Sans" => "Instrument Sans",
        _ => "Chakra Petch",
    };
    iced::Font {
        weight: font_weight(weight),
        style: if italic {
            iced::font::Style::Italic
        } else {
            iced::font::Style::Normal
        },
        ..iced::Font::with_name(name)
    }
}

fn typography_font(value: &Value) -> iced::Font {
    brand_font(
        value["fontFamily"].as_str().unwrap_or("Chakra Petch"),
        value["fontWeight"].as_u64().unwrap_or(400),
        value.get("fontStyle").and_then(Value::as_str) == Some("italic"),
    )
}

#[derive(Debug, Clone)]
pub struct Design {
    pub tokens: Tokens,
    pub canvas: Color,
    pub surface: Color,
    pub raised: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub error: Color,
    pub frame_ink: Color,
    pub frame_idle: Color,
    pub cool: Color,
    pub compact: f32,
    pub radius: f32,
    pub label: f32,
    pub hairline: f32,
    pub control_font: iced::Font,
    pub display_font: iced::Font,
    pub mono_font: iced::Font,
    pub control_line_height: f32,
    pub reduced: bool,
    pub gpu_aa: bool,
}
impl Design {
    pub fn brand() -> Result<Self, String> {
        let t = Tokens::brand()?;
        Ok(Self {
            hairline: t.dimension("border.width.hairline", 1.)?,
            control_font: typography_font(&t.resolve("font.label")?),
            display_font: typography_font(&t.resolve("font.display")?),
            mono_font: typography_font(&t.resolve("font.caption")?),
            frame_ink: t.color("color.frame.ink")?,
            frame_idle: t.color("color.frame.idle")?,
            cool: t.color("color.etat.succes")?,
            control_line_height: t.resolve("font.label")?["lineHeight"]
                .as_f64()
                .ok_or("Interligne invalide")? as f32,
            reduced: true,
            gpu_aa: false,
            canvas: t.color("color.canvas.default")?,
            surface: t.color("color.surface.default")?,
            raised: t.color("color.surface.raised")?,
            text: t.color("color.text.primary")?,
            muted: t.color("color.text.muted")?,
            accent: t.color("color.accent.default")?,
            error: t.color("color.etat.erreur")?,
            compact: t.dimension("space.compact", 1.0)?,
            radius: t.dimension("radius.compact", 1.0)?,
            label: t.resolve("font.label")?["fontSize"]["value"]
                .as_f64()
                .ok_or("font.label invalide")? as f32
                * 16.0,
            tokens: t,
        })
    }
    pub fn set_device_scale(&mut self, scale: f32) {
        let scale = if scale.is_finite() && scale > 0. {
            scale
        } else {
            1.
        };
        if let Ok(value) = self.tokens.dimension("border.width.hairline", scale) {
            self.hairline = value;
        }
    }
    pub fn theme(&self) -> iced::Theme {
        iced::Theme::custom(
            "Greninja",
            iced::theme::Palette {
                background: self.canvas,
                text: self.text,
                primary: self.accent,
                success: self
                    .tokens
                    .color("color.etat.succes")
                    .unwrap_or(self.accent),
                warning: self
                    .tokens
                    .color("color.etat.avertissement")
                    .unwrap_or(self.accent),
                danger: self.error,
            },
        )
    }
}

/// Polices de la session native et des outils hors écran.
pub fn fonts(
    path: &std::path::Path,
    loaded: &mut Vec<std::borrow::Cow<'static, [u8]>>,
) -> Result<(), String> {
    for entry in std::fs::read_dir(path).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_dir() {
            fonts(&path, loaded)?;
        } else if path.extension().is_some_and(|e| e == "ttf") {
            loaded.push(std::borrow::Cow::Owned(
                std::fs::read(path).map_err(|e| e.to_string())?,
            ));
        }
    }
    Ok(())
}
