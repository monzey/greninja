#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}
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
    /// Feuilles DTCG et valeurs déclarées, alias compris.
    pub fn entries(&self) -> Vec<(String, &Value)> {
        fn visit<'a>(node: &'a Value, path: &str, out: &mut Vec<(String, &'a Value)>) {
            if let Some(value) = node.get("$value") {
                out.push((path.to_owned(), value));
            } else if let Some(group) = node.as_object() {
                for (key, child) in group {
                    if !key.starts_with('$') {
                        let name = if path.is_empty() {
                            key.clone()
                        } else {
                            format!("{path}.{key}")
                        };
                        visit(child, &name, out);
                    }
                }
            }
        }
        let mut entries = Vec::new();
        visit(&self.0, "", &mut entries);
        entries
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
    pub fn duration_ms(&self, path: &str) -> Result<f64, String> {
        if self.kind(path)? != "duration" {
            return Err(format!("Type de durée incorrect : {path}"));
        }
        let v = self.resolve(path)?;
        let number = v["value"]
            .as_f64()
            .ok_or_else(|| format!("Durée invalide : {path}"))?;
        match v["unit"].as_str() {
            Some("ms") => Ok(number),
            _ => Err(format!("Unité de durée invalide : {path}")),
        }
    }
    pub fn number(&self, path: &str) -> Result<f64, String> {
        if self.kind(path)? != "number" {
            return Err(format!("Type de nombre incorrect : {path}"));
        }
        self.resolve(path)?
            .as_f64()
            .ok_or_else(|| format!("Nombre invalide : {path}"))
    }
    pub fn cubic_bezier(&self, path: &str) -> Result<[f64; 4], String> {
        if self.kind(path)? != "cubicBezier" {
            return Err(format!("Type de courbe incorrect : {path}"));
        }
        let v = self.resolve(path)?;
        let curve = v
            .as_array()
            .filter(|a| a.len() == 4)
            .ok_or_else(|| format!("Courbe invalide : {path}"))?;
        let n = |i: usize| {
            curve[i]
                .as_f64()
                .ok_or_else(|| format!("Point de courbe invalide : {path}"))
        };
        Ok([n(0)?, n(1)?, n(2)?, n(3)?])
    }
    pub fn font_family(&self, path: &str) -> Result<String, String> {
        if self.kind(path)? != "fontFamily" {
            return Err(format!("Type de famille incorrect : {path}"));
        }
        self.resolve(path)?
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("Famille invalide : {path}"))
    }
    /// Variables CSS des maquettes. Les replis `sans-serif` et `monospace`
    /// ne sont pas des tokens : ils n'existent que pour le navigateur.
    /// `--warn` et `--err` sont les noms historiques des lots, alias des rôles.
    pub fn css_custom_properties(&self) -> Result<String, String> {
        let color = |path: &str| css_color(self, path);
        let ms = |path: &str| -> Result<String, String> {
            let n = self.duration_ms(path)?;
            if n.fract() == 0.0 {
                Ok(format!("{}ms", n as u64))
            } else {
                Ok(format!("{n}ms"))
            }
        };
        let curve = |path: &str| -> Result<String, String> {
            let c = self.cubic_bezier(path)?;
            Ok(format!(
                "cubic-bezier({}, {}, {}, {})",
                css_num(c[0]),
                css_num(c[1]),
                css_num(c[2]),
                css_num(c[3])
            ))
        };
        let display = self.font_family("font.family.display")?;
        let ui = self.font_family("font.family.ui")?;
        let mono = self.font_family("font.family.mono")?;
        Ok(format!(
            "\
/* Traduit depuis tokens/brand.tokens.json par Tokens::css_custom_properties. Ne pas éditer. */
:root {{
  --n1: {n1};
  --n2: {n2};
  --n3: {n3};
  --n4: {n4};
  --n5: {n5};
  --n6: {n6};
  --ink: {ink};
  --accent: {accent};
  --accent-soft: {accent_soft};
  --succes: {succes};
  --avertissement: {avertissement};
  --warn: var(--avertissement);
  --erreur: {erreur};
  --err: var(--erreur);
  --display: '{display}', sans-serif;
  --ui: '{ui}', sans-serif;
  --mono: '{mono}', monospace;
  --ease: {ease};
  --ease-direct: {ease_direct};
  --t-feedback: {feedback};
  --t-transition: {transition};
  --t-travel: {travel};
  --t-reveal: {reveal};
  --t-glint: {glint};
}}
",
            n1 = color("color.ramp.n1")?,
            n2 = color("color.ramp.n2")?,
            n3 = color("color.ramp.n3")?,
            n4 = color("color.ramp.n4")?,
            n5 = color("color.ramp.n5")?,
            n6 = color("color.ramp.n6")?,
            ink = color("color.ramp.encre")?,
            accent = color("color.accent.default")?,
            accent_soft = color("color.accent.quiet")?,
            succes = color("color.etat.succes")?,
            avertissement = color("color.etat.avertissement")?,
            erreur = color("color.etat.erreur")?,
            ease = curve("motion.easing.standard")?,
            ease_direct = curve("motion.easing.direct")?,
            feedback = ms("motion.duration.feedback")?,
            transition = ms("motion.duration.transition")?,
            travel = ms("motion.duration.travel")?,
            reveal = ms("motion.duration.reveal")?,
            glint = ms("motion.duration.glint")?,
        ))
    }
}

fn css_color(tokens: &Tokens, path: &str) -> Result<String, String> {
    if tokens.kind(path)? != "color" {
        return Err(format!("Type de couleur incorrect : {path}"));
    }
    let v = tokens.resolve(path)?;
    let hex = v["hex"]
        .as_str()
        .ok_or_else(|| format!("Hex absent : {path}"))?
        .to_ascii_lowercase();
    let alpha = v["alpha"].as_f64().unwrap_or(1.0);
    if (alpha - 1.0).abs() < 1e-9 {
        return Ok(hex);
    }
    let rgb = u32::from_str_radix(hex.trim_start_matches('#'), 16)
        .map_err(|_| format!("Hex invalide : {path}"))?;
    Ok(format!(
        "rgba({}, {}, {}, {})",
        (rgb >> 16) & 255,
        (rgb >> 8) & 255,
        rgb & 255,
        css_num(alpha)
    ))
}

fn css_num(n: f64) -> String {
    let text = format!("{n:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text.is_empty() || text == "-" {
        "0".to_owned()
    } else {
        text.to_owned()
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

/// tan(7°). Pente des cartes : x diminue quand y augmente.
pub const LEAN: f32 = 0.12278456;
/// Angle des trois traits. Doit rester égal à `shape.angle`.
pub const MARKS_DEGREES: f32 = 31.;
/// tan(31°), littéral des replis logiciels.
pub const TAN_MARKS: f32 = 0.6008606;
/// `motion.easing.standard`.
pub const STANDARD: [f32; 4] = [0.15, 0.82, 0.22, 1.];

/// Dimensions en pixels logiques et durées en secondes du chargement.
pub mod loader {
    pub const HEIGHT: f32 = 56.;
    pub const LABEL_X: f32 = 74.;
    pub const RIGHT: f32 = 76.;
    pub const SIDE_MARGIN: f32 = 15.;
    pub const MAX_LABEL: f32 = 310.;

    pub const CYCLE: f32 = 1.44;
    pub const EXIT: f32 = 0.24;
    pub use super::STANDARD as EASE;
}

pub const CARD_HEIGHT: f32 = 78.;
pub const CARD_BLEED: f32 = 12.;

/// Paramètres du voile et de la trame halftone partagés par tous les panneaux
/// (GPU `tokens/plate.wgsl` et repli logiciel).
pub mod veil {
    pub const COS20: f32 = 0.939_692_6;
    pub const SIN20: f32 = 0.34202014;
    pub const MID_STOP: f32 = 0.58;
    pub const DARK_RGB: [u8; 3] = [3, 10, 20];
    pub const MID_RGB: [u8; 3] = [6, 17, 29];
    pub const A0: f32 = 253.0 / 255.0;
    pub const A1: f32 = 244.0 / 255.0;
    pub const A2: f32 = 214.0 / 255.0;

    pub const DOTS_SIN25: f32 = 0.42261826;
    pub const DOTS_COS25: f32 = 0.906_307_8;
    pub const DOTS_SPLIT: f32 = 0.55;
    pub const DOTS_RGB: [u8; 3] = [122, 206, 232];
    pub const DOTS_ALPHA: f32 = 43.0 * 0.785 / 255.0;
}
