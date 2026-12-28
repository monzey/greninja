pub mod geometry;
mod material;
pub mod motion;
pub mod rain;
pub use greninja_tokens as tokens;
pub use material::{Material, Paint, Surface};

pub const SDF: &str = include_str!("wgsl/sdf.wgsl");
pub const RAIN: &str = include_str!("../../docs/design/ligne-de-nuit/Ligne.wgsl");
pub const PLATE: &str = concat!(
    include_str!("wgsl/bindings.wgsl"),
    include_str!("../../tokens/plate.wgsl"),
    include_str!("wgsl/geometry.wgsl"),
    include_str!("wgsl/compositing.wgsl"),
    include_str!("wgsl/cutout.wgsl"),
    include_str!("wgsl/fold.wgsl"),
    include_str!("wgsl/panels.wgsl"),
    include_str!("wgsl/strips.wgsl"),
    include_str!("wgsl/shapes.wgsl"),
    include_str!("wgsl/overlays.wgsl"),
    include_str!("wgsl/surfaces.wgsl"),
);
