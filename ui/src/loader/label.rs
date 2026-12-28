//! Champ de distance du paragraphe façonné par Iced, indépendant du défilement.
use super::Label;
use iced::{
    Point,
    advanced::graphics::text::{
        self,
        cosmic_text::{CacheKeyFlags, Command, SwashCache},
    },
    widget::canvas::path::lyon_path::{self, iterator::PathIterator},
};

// Les distances sont exprimées en pixels logiques. La bande de 2 px suffit au
// filtre de reconstruction, même durant une translation fractionnaire.
pub(super) const DENSITY: f32 = 3.;
const RANGE: f32 = 2.;

#[derive(Debug)]
pub(super) struct Field {
    pub width: usize,
    pub height: usize,
    pub values: Vec<f32>,
}

impl Field {
    pub fn new(label: &Label) -> Self {
        let width = ((label.min_width().ceil() * DENSITY) as usize).max(1);
        let height = ((label.min_height().ceil() * DENSITY) as usize).max(1);
        let mut field = Self {
            width,
            height,
            values: vec![RANGE; width * height],
        };
        let mut paths = Vec::new();
        let mut cache = SwashCache::new();
        let mut fonts = text::font_system().write().expect("polices du shell");
        for line in label.raw().buffer().layout_runs() {
            for glyph in line.glyphs {
                let mut key = glyph.physical((0., 0.), 1.).cache_key;
                key.flags.insert(CacheKeyFlags::DISABLE_HINTING);
                let origin = Point::new(
                    glyph.x + glyph.font_size * glyph.x_offset,
                    line.line_y + glyph.y - glyph.font_size * glyph.y_offset,
                );
                let Some(commands) = cache.get_outline_commands(fonts.raw(), key) else {
                    continue;
                };
                let mut path = lyon_path::Path::builder().with_svg();
                let point = |x: f32, y: f32| lyon_path::math::point(origin.x + x, origin.y - y);
                for cmd in commands {
                    match *cmd {
                        Command::MoveTo(p) => path.move_to(point(p.x, p.y)),
                        Command::LineTo(p) => path.line_to(point(p.x, p.y)),
                        Command::QuadTo(a, p) => {
                            path.quadratic_bezier_to(point(a.x, a.y), point(p.x, p.y))
                        }
                        Command::CurveTo(a, b, p) => {
                            path.cubic_bezier_to(point(a.x, a.y), point(b.x, b.y), point(p.x, p.y))
                        }
                        Command::Close => {
                            path.close();
                            continue;
                        }
                    };
                }
                paths.push(path.build());
            }
        }
        // Les autres surfaces Iced peuvent accéder aux polices pendant le calcul du champ.
        drop(fonts);
        for path in paths {
            field.add_glyph(&path);
        }
        field
    }

    fn add_glyph(&mut self, path: &lyon_path::Path) {
        use lyon_path::Event;
        let mut edges = Vec::new();
        let mut min = Point::new(f32::INFINITY, f32::INFINITY);
        let mut max = Point::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
        for event in path.iter().flattened(0.04) {
            let (a, b) = match event {
                Event::Line { from, to } => (from, to),
                Event::End { last, first, .. } => (last, first),
                _ => continue,
            };
            if a == b {
                continue;
            }
            min.x = min.x.min(a.x).min(b.x);
            min.y = min.y.min(a.y).min(b.y);
            max.x = max.x.max(a.x).max(b.x);
            max.y = max.y.max(a.y).max(b.y);
            edges.push((Point::new(a.x, a.y), Point::new(b.x, b.y)));
        }
        // Le signe vient du nombre d'enroulements, trous des lettres inclus.
        let range = |a: f32, b: f32, limit: usize| {
            ((a - RANGE) * DENSITY) as usize..(((b + RANGE) * DENSITY).ceil() as usize).min(limit)
        };
        for y in range(min.y, max.y, self.height) {
            for x in range(min.x, max.x, self.width) {
                let p = Point::new((x as f32 + 0.5) / DENSITY, (y as f32 + 0.5) / DENSITY);
                let mut d = RANGE * RANGE;
                let mut winding = 0;
                for &(a, b) in &edges {
                    if (a.y > p.y) != (b.y > p.y)
                        && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y)
                    {
                        winding += if b.y > a.y { 1 } else { -1 };
                    }
                    if p.y >= a.y.min(b.y) - RANGE && p.y <= a.y.max(b.y) + RANGE {
                        d = d.min(super::sdf::segment_squared(p, a, b));
                    }
                }
                let index = y * self.width + x;
                let distance = if winding == 0 { d.sqrt() } else { -d.sqrt() };
                self.values[index] = self.values[index].min(distance);
            }
        }
    }

    pub fn sample(&self, p: Point) -> f32 {
        let x = p.x * DENSITY - 0.5;
        let y = p.y * DENSITY - 0.5;
        let at = |x: i32, y: i32| {
            if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
                RANGE
            } else {
                self.values[y as usize * self.width + x as usize]
            }
        };
        let (i, j) = (x.floor() as i32, y.floor() as i32);
        let row = |j| at(i, j) + (at(i + 1, j) - at(i, j)) * (x - i as f32);
        row(j) + (row(j + 1) - row(j)) * (y - j as f32)
    }
}
