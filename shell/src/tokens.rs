use iced::Color;
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct Tokens(Value);

impl Tokens {
    pub fn parse(json: &str) -> Result<Self, String> {
        serde_json::from_str(json)
            .map(Self)
            .map_err(|e| e.to_string())
    }
    pub fn brand() -> Result<Self, String> {
        Self::parse(include_str!("../../tokens/brand.tokens.json"))
    }
    pub fn resolve(&self, path: &str) -> Result<Value, String> {
        self.resolve_path(path, &mut Vec::new())
    }
    fn resolve_path(&self, path: &str, stack: &mut Vec<String>) -> Result<Value, String> {
        if stack.iter().any(|p| p == path) {
            return Err(format!("Cycle de tokens : {} → {path}", stack.join(" → ")));
        }
        let mut node = &self.0;
        for segment in path.split('.') {
            node = node
                .get(segment)
                .ok_or_else(|| format!("Token absent : {path}"))?;
        }
        let value = node
            .get("$value")
            .ok_or_else(|| format!("Valeur absente : {path}"))?;
        stack.push(path.into());
        let result = self.resolve_value(value, stack);
        stack.pop();
        result
    }
    fn resolve_value(&self, value: &Value, stack: &mut Vec<String>) -> Result<Value, String> {
        match value {
            Value::String(s) if s.starts_with('{') && s.ends_with('}') => {
                self.resolve_path(&s[1..s.len() - 1], stack)
            }
            Value::Object(m) => m
                .iter()
                .map(|(k, v)| Ok((k.clone(), self.resolve_value(v, stack)?)))
                .collect::<Result<serde_json::Map<_, _>, String>>()
                .map(Value::Object),
            Value::Array(a) => a
                .iter()
                .map(|v| self.resolve_value(v, stack))
                .collect::<Result<Vec<_>, _>>()
                .map(Value::Array),
            _ => Ok(value.clone()),
        }
    }
    pub fn kind(&self, path: &str) -> Result<String, String> {
        let mut node = &self.0;
        let mut inherited = node.get("$type").and_then(Value::as_str);
        for segment in path.split('.') {
            node = node
                .get(segment)
                .ok_or_else(|| format!("Token absent : {path}"))?;
            inherited = node.get("$type").and_then(Value::as_str).or(inherited);
        }
        inherited
            .map(str::to_owned)
            .ok_or_else(|| format!("Type absent : {path}"))
    }
    pub fn dimension(&self, path: &str, scale: f32) -> Result<f32, String> {
        if self.kind(path)? != "dimension" {
            return Err(format!("Type de dimension incorrect : {path}"));
        }
        let v = self.resolve(path)?;
        let number = v["value"]
            .as_f64()
            .ok_or_else(|| format!("Dimension invalide : {path}"))? as f32;
        match v["unit"].as_str() {
            Some("rem") => Ok(number * 16.0),
            Some("px") if scale.is_finite() && scale > 0.0 => Ok(number / scale),
            _ => Err(format!("Unité invalide : {path}")),
        }
    }
    pub fn color(&self, path: &str) -> Result<Color, String> {
        if self.kind(path)? != "color" {
            return Err(format!("Type de couleur incorrect : {path}"));
        }
        let v = self.resolve(path)?;
        if v["colorSpace"] != "oklch" {
            return Err(format!("Couleur invalide : {path}"));
        }
        let c = v["components"]
            .as_array()
            .filter(|a| a.len() == 3)
            .ok_or_else(|| format!("OKLCH invalide : {path}"))?;
        let n = |i: usize| {
            c[i].as_f64()
                .ok_or_else(|| format!("Composante invalide : {path}"))
        };
        let (l, c, h) = (n(0)?, n(1)?, n(2)?.to_radians());
        let (a, b) = (c * h.cos(), c * h.sin());
        let ll = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
        let mm = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
        let ss = (l - 0.0894841775 * a - 1.2914855480 * b).powi(3);
        let srgb = |x: f64| {
            (if x <= 0.0031308 {
                12.92 * x
            } else {
                1.055 * x.powf(1.0 / 2.4) - 0.055
            })
            .clamp(0.0, 1.0) as f32
        };
        Ok(Color {
            r: srgb(4.0767416621 * ll - 3.3077115913 * mm + 0.2309699292 * ss),
            g: srgb(-1.2684380046 * ll + 2.6097574011 * mm - 0.3413193965 * ss),
            b: srgb(-0.0041960863 * ll - 0.7034186147 * mm + 1.7076147010 * ss),
            a: v["alpha"].as_f64().unwrap_or(1.0).clamp(0.0, 1.0) as f32,
        })
    }
}

/// Alpha-composited WCAG luminance ratio.
pub fn contrast(foreground: Color, background: Color) -> f32 {
    let channel = |x: f32| {
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance =
        |c: Color| 0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b);
    let c = Color {
        r: foreground.r * foreground.a + background.r * (1.0 - foreground.a),
        g: foreground.g * foreground.a + background.g * (1.0 - foreground.a),
        b: foreground.b * foreground.a + background.b * (1.0 - foreground.a),
        a: 1.0,
    };
    let (a, b) = (luminance(c), luminance(background));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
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
