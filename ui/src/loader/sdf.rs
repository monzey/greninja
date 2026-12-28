//! Couches communes au shader WGPU et au rendu logiciel hors écran.
//! Les coordonnées et distances sont en pixels logiques.
use super::{LABEL_X, label::Field};
use iced::{
    Color, Point, Rectangle, Size,
    advanced::image::{self, Renderer as _},
};
use std::sync::Arc;

#[derive(Debug)]
pub struct Layer {
    pub bounds: Rectangle,
    pub color: Color,
    pub end_color: Color,
    pub points: [[f32; 2]; 8],
    pub count: usize,
    pub radius: f32,
}

#[derive(Debug)]
pub struct Scene {
    pub size: Size,
    pub layers: Vec<Layer>,
    pub label: Arc<Field>,
    pub exit: f32,
    pub offset: f32,
    pub overflow: f32,
}

impl Scene {
    pub fn new(size: Size, label: Arc<Field>, exit: f32) -> Self {
        Self {
            size,
            label,
            exit,
            layers: Vec::with_capacity(14),
            offset: 0.,
            overflow: 0.,
        }
    }

    pub fn fill(&mut self, points: &[Point], color: Color) {
        self.push(points, color, color, 0.);
    }

    pub fn stroke(&mut self, points: &[Point], color: Color, width: f32) {
        self.push(points, color, color, width * 0.5);
    }

    fn push(&mut self, points: &[Point], color: Color, end_color: Color, radius: f32) {
        if color.a <= 0. {
            return;
        }
        let mut vertices = [[0.; 2]; 8];
        for (vertex, point) in vertices.iter_mut().zip(points) {
            *vertex = xy(*point);
        }
        let mut bounds = Rectangle::new(points[0], Size::ZERO);
        for p in points {
            bounds = bounds.union(&Rectangle::new(*p, Size::ZERO));
        }
        self.layers.push(Layer {
            bounds: bounds.expand(radius + 1.),
            color,
            end_color,
            points: vertices,
            count: points.len(),
            radius,
        });
    }

    pub fn gradient(&mut self, points: &[Point], start: Color, end: Color) {
        self.push(points, start, end, 0.);
    }

    pub fn text(&mut self, width: f32, offset: f32, overflow: f32, color: Color) {
        self.offset = offset;
        self.overflow = overflow;
        let bounds = Rectangle {
            x: LABEL_X,
            y: 16.,
            width,
            height: self.size.height - 32.,
        };
        self.layers.push(Layer {
            bounds,
            color,
            end_color: color,
            points: [[0.; 2]; 8],
            count: 0,
            radius: 0.,
        });
    }

    pub fn cutoff(&self) -> f32 {
        self.size.width + 12. - (self.size.width + 24.) * self.exit
    }

    pub fn draw(self, renderer: &mut iced::Renderer, card: Rectangle) {
        let bounds = Rectangle {
            x: card.x - 12.,
            y: card.y - 2.,
            width: card.width + 24.,
            height: card.height + 8.,
        };
        if let iced::Renderer::Primary(gpu) = renderer {
            use iced_wgpu::primitive::Renderer;
            gpu.draw_primitive(bounds, super::gpu::Primitive::new(self));
        } else {
            let rgba = self.raster(bounds.size());
            let handle = image::Handle::from_rgba(bounds.width as u32, bounds.height as u32, rgba);
            renderer.draw_image(image::Image::new(handle), bounds, bounds);
        }
    }

    // Le moteur tiny-skia ne prend pas de primitives WGSL. Il évalue les mêmes
    // distances au centre de chaque pixel avant composition en RGBA droit.
    fn raster(&self, size: Size) -> Vec<u8> {
        let w = size.width as usize;
        let mut rgba = vec![0; 4 * w * size.height as usize];
        let right = self.cutoff();
        for layer in &self.layers {
            let b = layer.bounds;
            let x0 = (b.x + 12.).floor() as usize;
            let x1 = ((b.x + b.width + 12.).ceil() as usize).min(w);
            let y0 = (b.y + 2.).floor() as usize;
            let y1 = ((b.y + b.height + 2.).ceil() as usize).min(size.height as usize);
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = Point::new(x as f32 - 11.5, y as f32 - 1.5);
                    let mut color = layer.color;
                    let distance = if layer.count == 0 {
                        let local = Point::new(p.x - b.x, p.y - b.y);
                        let fade = |v: f32, hidden: f32| {
                            ((v + 8. - hidden.max(0.)).max(v) / 8.).clamp(0., 1.)
                        };
                        color.a *= fade(local.x, self.offset)
                            * fade(b.width - local.x, self.overflow - self.offset);
                        self.label
                            .sample(Point::new(local.x + self.offset, local.y))
                    } else {
                        if layer.color != layer.end_color {
                            let t = (p.x * self.size.width + p.y * self.size.height)
                                / (self.size.width.powi(2) + self.size.height.powi(2));
                            let g = layer.end_color;
                            let mix = |a: f32, b: f32| a + (b - a) * t.clamp(0., 1.);
                            color = Color::from_rgba(
                                mix(color.r, g.r),
                                mix(color.g, g.g),
                                mix(color.b, g.b),
                                color.a,
                            );
                        }
                        layer.distance(p)
                    };
                    let coverage = (0.5 - distance.max(p.x - right)).clamp(0., 1.);
                    let a = color.a * coverage;
                    if a <= 0. {
                        continue;
                    }
                    let index = (y * w + x) * 4;
                    let dst = &mut rgba[index..index + 4];
                    let rest = (1. - a) * dst[3] as f32 / 255.;
                    for (c, v) in dst[..3].iter_mut().zip([color.r, color.g, color.b]) {
                        *c = ((v * a * 255. + *c as f32 * rest) / (a + rest)).round() as u8;
                    }
                    dst[3] = ((a + rest) * 255.).round() as u8;
                }
            }
        }
        rgba
    }
}

fn xy(point: Point) -> [f32; 2] {
    [point.x, point.y]
}
pub(super) fn segment_squared(p: Point, a: Point, b: Point) -> f32 {
    greninja_graphics::geometry::segment_squared(xy(p), xy(a), xy(b))
}

impl Layer {
    fn distance(&self, p: Point) -> f32 {
        greninja_graphics::geometry::distance(&self.points[..self.count], self.radius, xy(p))
    }
}
