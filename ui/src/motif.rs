//! Signature de trois traits à 31 degrés. Le dessin est décoratif : il ne reçoit pas de pointeur.
use iced::widget::canvas::{self, Frame, Path};
use iced::{Color, Point};

pub use crate::chrome::MARKS_DEGREES as ANGLE_DEGREES;
/// Parts of the mark width, read from the prototype gradient: three steel bands, ink in the gaps.
pub const BANDS: [(f32, f32); 3] = [(0.07, 0.11), (0.15, 0.23), (0.27, 1.)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Globe,
    Code,
    Flask,
    Messages,
    Terminal,
}
/// Inventaire ordonné des glyphes publics.
pub const ALL: &[Icon] = &[
    Icon::Globe,
    Icon::Code,
    Icon::Flask,
    Icon::Messages,
    Icon::Terminal,
];

pub fn icon_for(index: usize) -> Icon {
    match index % 5 {
        0 => Icon::Globe,
        1 => Icon::Code,
        2 => Icon::Flask,
        3 => Icon::Messages,
        _ => Icon::Terminal,
    }
}

pub fn icon(frame: &mut Frame, kind: Icon, color: Color) {
    let side = frame.width().min(frame.height()).max(1.);
    let u = side / 24.;
    let p = |x: f32, y: f32| Point::new(x * u, y * u);
    let stroke = canvas::Stroke::default()
        .with_width(2.15 * u)
        .with_color(color);
    let path = Path::new(|builder| match kind {
        Icon::Globe => {
            circle(builder, p(12., 12.), 10. * u);
            builder.move_to(p(2., 12.));
            builder.line_to(p(22., 12.));
            // Curved Lucide meridians: M12 2 a14.5 14.5 ...
            builder.move_to(p(12., 2.));
            builder.quadratic_curve_to(p(19.5, 12.), p(12., 22.));
            builder.move_to(p(12., 2.));
            builder.quadratic_curve_to(p(4.5, 12.), p(12., 22.));
        }
        Icon::Code => {
            builder.move_to(p(18., 16.));
            builder.line_to(p(22., 12.));
            builder.line_to(p(18., 8.));
            builder.move_to(p(6., 8.));
            builder.line_to(p(2., 12.));
            builder.line_to(p(6., 16.));
            builder.move_to(p(14.5, 4.));
            builder.line_to(p(9.5, 20.));
        }
        Icon::Flask => {
            builder.move_to(p(8.5, 2.));
            builder.line_to(p(15.5, 2.));
            builder.move_to(p(10., 2.));
            builder.line_to(p(10., 8.));
            builder.line_to(p(4.5, 19.));
            builder.line_to(p(6., 22.));
            builder.line_to(p(18., 22.));
            builder.line_to(p(19.5, 19.));
            builder.line_to(p(14., 8.));
            builder.line_to(p(14., 2.));
            builder.move_to(p(6.45, 15.));
            builder.line_to(p(17.55, 15.));
        }
        Icon::Messages => {
            // Front bubble
            builder.move_to(p(16., 10.));
            builder.line_to(p(16., 4.));
            builder.line_to(p(14., 2.));
            builder.line_to(p(4., 2.));
            builder.line_to(p(2., 4.));
            builder.line_to(p(2., 14.3));
            builder.line_to(p(6.8, 12.));
            builder.line_to(p(14., 12.));
            builder.close();
            // Back bubble
            builder.move_to(p(20., 9.));
            builder.line_to(p(22., 11.));
            builder.line_to(p(22., 21.3));
            builder.line_to(p(17.2, 19.));
            builder.line_to(p(10., 19.));
            builder.line_to(p(8., 17.));
            builder.line_to(p(8., 16.));
        }
        Icon::Terminal => {
            builder.move_to(p(3., 3.));
            builder.line_to(p(21., 3.));
            builder.line_to(p(21., 21.));
            builder.line_to(p(3., 21.));
            builder.close();
            builder.move_to(p(7., 11.));
            builder.line_to(p(9., 9.));
            builder.line_to(p(7., 7.));
            builder.move_to(p(11., 13.));
            builder.line_to(p(15., 13.));
        }
    });
    frame.stroke(&path, stroke);
}

fn circle(builder: &mut canvas::path::Builder, center: Point, radius: f32) {
    builder.circle(center, radius);
}

pub fn draw_tiny_skia(pm: &mut tiny_skia::Pixmap, kind: Icon, px: f32) {
    use tiny_skia::{LineCap, LineJoin, PathBuilder, Transform};

    let u = px / 24.0;
    let mut pb = PathBuilder::new();
    match kind {
        Icon::Globe => {
            pb.push_circle(12.0 * u, 12.0 * u, 10.0 * u);
            crate::icon_raster::push_line(&mut pb, 2.0 * u, 12.0 * u, 22.0 * u, 12.0 * u);
            pb.move_to(12.0 * u, 2.0 * u);
            pb.quad_to(19.5 * u, 12.0 * u, 12.0 * u, 22.0 * u);
            pb.move_to(12.0 * u, 2.0 * u);
            pb.quad_to(4.5 * u, 12.0 * u, 12.0 * u, 22.0 * u);
        }
        Icon::Code => {
            pb.move_to(18.0 * u, 16.0 * u);
            pb.line_to(22.0 * u, 12.0 * u);
            pb.line_to(18.0 * u, 8.0 * u);
            pb.move_to(6.0 * u, 8.0 * u);
            pb.line_to(2.0 * u, 12.0 * u);
            pb.line_to(6.0 * u, 16.0 * u);
            crate::icon_raster::push_line(&mut pb, 14.5 * u, 4.0 * u, 9.5 * u, 20.0 * u);
        }
        Icon::Flask => {
            crate::icon_raster::push_line(&mut pb, 8.5 * u, 2.0 * u, 15.5 * u, 2.0 * u);
            pb.move_to(10.0 * u, 2.0 * u);
            pb.line_to(10.0 * u, 8.0 * u);
            pb.line_to(4.5 * u, 19.0 * u);
            pb.line_to(6.0 * u, 22.0 * u);
            pb.line_to(18.0 * u, 22.0 * u);
            pb.line_to(19.5 * u, 19.0 * u);
            pb.line_to(14.0 * u, 8.0 * u);
            pb.line_to(14.0 * u, 2.0 * u);
            crate::icon_raster::push_line(&mut pb, 6.45 * u, 15.0 * u, 17.55 * u, 15.0 * u);
        }
        Icon::Messages => {
            pb.move_to(16.0 * u, 10.0 * u);
            pb.line_to(16.0 * u, 4.0 * u);
            pb.line_to(14.0 * u, 2.0 * u);
            pb.line_to(4.0 * u, 2.0 * u);
            pb.line_to(2.0 * u, 4.0 * u);
            pb.line_to(2.0 * u, 14.3 * u);
            pb.line_to(6.8 * u, 12.0 * u);
            pb.line_to(14.0 * u, 12.0 * u);
            pb.close();
            pb.move_to(20.0 * u, 9.0 * u);
            pb.line_to(22.0 * u, 11.0 * u);
            pb.line_to(22.0 * u, 21.3 * u);
            pb.line_to(17.2 * u, 19.0 * u);
            pb.line_to(10.0 * u, 19.0 * u);
            pb.line_to(8.0 * u, 17.0 * u);
            pb.line_to(8.0 * u, 16.0 * u);
        }
        Icon::Terminal => {
            crate::icon_raster::push_rect(&mut pb, 3.0 * u, 3.0 * u, 18.0 * u, 18.0 * u);
            pb.move_to(7.0 * u, 11.0 * u);
            pb.line_to(9.0 * u, 9.0 * u);
            pb.line_to(7.0 * u, 7.0 * u);
            crate::icon_raster::push_line(&mut pb, 11.0 * u, 13.0 * u, 15.0 * u, 13.0 * u);
        }
    }
    if let Some(path) = pb.finish() {
        crate::icon_raster::stroke_path(
            pm,
            &path,
            2.15 * u,
            LineCap::Butt,
            LineJoin::Miter,
            Transform::identity(),
        );
    }
}

pub fn raster_icon<'a, M: 'a>(kind: Icon, color: Color, side: f32) -> iced::Element<'a, M> {
    let key = 0x4D4F_5449_4600_0000_u64 | (kind as u64);
    crate::icon_raster::icon_widget(key, side, color, |pm, px| draw_tiny_skia(pm, kind, px))
}
