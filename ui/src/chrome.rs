//! Géométrie partagée et adaptation des matériaux aux widgets Iced.
use crate::plate_shader::{Mode, PlateProgram};
use iced::Color;

pub use greninja_tokens::{LEAN, MARKS_DEGREES, STANDARD, TAN_MARKS};
/// Pastille inclinée. Le shader lit le fond dans `border` / `slice` / `edge` /
/// `brightness` et le filet dans `color`.
#[derive(Debug, Clone, Copy)]
pub struct SkewPill {
    pub fill: Color,
    pub border: Color,
    pub s: f32,
    pub inset: f32,
    pub line: f32,
    pub alpha: f32,
    pub shadow_px: f32,
}

impl SkewPill {
    pub fn program(self) -> PlateProgram {
        PlateProgram {
            color: self.border,
            s: self.s,
            inset: self.inset,
            line: self.line,
            alpha: self.alpha,
            border: self.fill.r,
            slice: self.fill.g,
            edge: self.fill.b,
            brightness: self.fill.a,
            active: false,
            mode: Mode::SkewPill {
                shadow_px: self.shadow_px,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LEAN, MARKS_DEGREES, STANDARD, TAN_MARKS};
    use crate::tokens::Tokens;

    #[test]
    fn shared_geometry_matches_the_tokens_and_the_shader() {
        let tokens = Tokens::brand().unwrap();
        assert_eq!(tokens.number("shape.angle").unwrap(), MARKS_DEGREES as f64);
        assert!((LEAN - 7.0f32.to_radians().tan()).abs() < 1e-6);
        assert!((TAN_MARKS - MARKS_DEGREES.to_radians().tan()).abs() < 1e-6);
        let ease = tokens.cubic_bezier("motion.easing.standard").unwrap();
        assert_eq!(
            [
                ease[0] as f32,
                ease[1] as f32,
                ease[2] as f32,
                ease[3] as f32
            ],
            STANDARD
        );
        let wgsl = greninja_graphics::PLATE;
        assert!(
            wgsl.contains("const LEAN: f32 = 0.12278456;"),
            "greninja_graphics::PLATE a divergé de chrome::LEAN"
        );
        assert!(
            wgsl.contains("const TAN31: f32 = 0.60086062;"),
            "greninja_graphics::PLATE a divergé de chrome::TAN_MARKS"
        );
        let slope = wgsl
            .lines()
            .find_map(|line| line.strip_prefix("const TAN31: f32 = "))
            .unwrap();
        assert_eq!(
            TAN_MARKS.to_bits(),
            slope
                .trim_end_matches(';')
                .parse::<f32>()
                .unwrap()
                .to_bits()
        );
    }

    #[test]
    fn tokens_css_matches_the_checked_in_file() {
        let generated = Tokens::brand().unwrap().css_custom_properties().unwrap();
        let checked = include_str!("../../docs/design/tokens.css");
        assert_eq!(
            generated, checked,
            "docs/design/tokens.css ne suit plus les tokens"
        );
        assert!(generated.contains("--ink: #030b17;"));
        assert!(!generated.contains("--ink: #07121f;"));
    }
}
