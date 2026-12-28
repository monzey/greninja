//! Cached 256-level antialiased CPU rasterizer (`tiny-skia`) for vector icons
//! and system metric curves for Iced.
//!
//! Each icon is rasterized once at 2x resolution into a straight-RGBA
//! `image::Handle` keyed by `(source, px)`. Opacity is applied on GPU
//! via `image::Image::opacity`, so fade animations never invalidate the cache.

use iced::{Color, Element, Length, widget::image};
use std::{
    collections::{HashMap, VecDeque},
    hash::{Hash, Hasher},
    sync::{LazyLock, Mutex},
};
use tiny_skia::{
    FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path, PathBuilder, Pixmap,
    Point, Rect, SpreadMode, Stroke, Transform,
};

const ICON_CACHE_CAP: usize = 256;
const GRAPH_CACHE_CAP: usize = 32;

#[derive(Hash, PartialEq, Eq, Clone, Copy)]
struct IconCacheKey {
    source: Source,
    px: u32,
}

#[derive(Hash, PartialEq, Eq, Clone, Copy)]
pub(crate) enum Source {
    Mask(u64, [u8; 3]),
    Glyph(crate::icons::Icon, Option<[u8; 3]>),
}

static ICON_CACHE: LazyLock<Mutex<HashMap<IconCacheKey, image::Handle>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Hash, PartialEq, Eq, Clone, Copy)]
struct GraphCacheKey {
    w_px: u32,
    h_px: u32,
    rgb: [u8; 3],
    slots: usize,
    radius: u32,
    values_hash: u64,
}

static GRAPH_CACHE: LazyLock<Mutex<HashMap<GraphCacheKey, image::Handle>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(crate) fn rgb8(c: Color) -> [u8; 3] {
    [
        (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

fn white_paint() -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(tiny_skia::Color::WHITE);
    paint.anti_alias = true;
    paint
}

/// Rasterizes a monochrome vector icon at 2x resolution with full tiny-skia AA,
/// caches the resulting straight-RGBA handle, and applies `color.a` on GPU.
pub fn icon_widget<'a, M: 'a>(
    kind: u64,
    side: f32,
    color: Color,
    draw: impl FnOnce(&mut Pixmap, f32),
) -> Element<'a, M> {
    cached_image(Source::Mask(kind, rgb8(color)), side, draw)
        .opacity(color.a.clamp(0.0, 1.0))
        .into()
}

/// Convert tiny-skia premultiplied pixels to Iced straight RGBA once per cache miss.
pub(crate) fn cached_image(
    source: Source,
    side: f32,
    draw: impl FnOnce(&mut Pixmap, f32),
) -> image::Image {
    let px = (side * 2.0).ceil().clamp(16.0, 256.0) as u32;
    let key = IconCacheKey { source, px };
    let handle = if let Some(cached) = ICON_CACHE.lock().ok().and_then(|c| c.get(&key).cloned()) {
        cached
    } else {
        let mut pm = Pixmap::new(px, px).expect("non-zero icon pixmap");
        draw(&mut pm, px as f32);
        let mut rgba = Vec::with_capacity(pm.data().len());
        for pixel in pm.pixels() {
            let rgb = match source {
                Source::Mask(_, rgb) => rgb,
                Source::Glyph(..) => {
                    let c = pixel.demultiply();
                    [c.red(), c.green(), c.blue()]
                }
            };
            rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], pixel.alpha()]);
        }
        let handle = image::Handle::from_rgba(px, px, rgba);
        if let Ok(mut cache) = ICON_CACHE.lock() {
            if cache.len() >= ICON_CACHE_CAP {
                cache.clear();
            }
            cache.insert(key, handle.clone());
        }
        handle
    };

    image(handle)
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
}

pub fn push_line(pb: &mut PathBuilder, x0: f32, y0: f32, x1: f32, y1: f32) {
    pb.move_to(x0, y0);
    pb.line_to(x1, y1);
}

pub fn push_rect(pb: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32) {
    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
        pb.push_rect(rect);
    }
}

pub fn push_polygon(pb: &mut PathBuilder, pts: &[(f32, f32)]) {
    if let Some(&(x0, y0)) = pts.first() {
        pb.move_to(x0, y0);
        for &(x, y) in &pts[1..] {
            pb.line_to(x, y);
        }
        pb.close();
    }
}

/// Appends a circular arc (clockwise in y-down coordinates) using cubic Bezier segments.
pub fn push_arc(pb: &mut PathBuilder, cx: f32, cy: f32, r: f32, start: f32, end: f32) {
    let sweep = end - start;
    if sweep.abs() < 1e-5 || r <= 0.0 {
        return;
    }
    let segs = (sweep.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let dt = sweep / segs as f32;
    let k = (4.0 / 3.0) * (dt * 0.25).tan();
    let sx = cx + r * start.cos();
    let sy = cy + r * start.sin();
    pb.move_to(sx, sy);
    for i in 0..segs {
        let t0 = start + i as f32 * dt;
        let t1 = t0 + dt;
        let (s0, c0) = t0.sin_cos();
        let (s1, c1) = t1.sin_cos();
        let p0x = cx + r * c0;
        let p0y = cy + r * s0;
        let p3x = cx + r * c1;
        let p3y = cy + r * s1;
        let p1x = p0x - k * r * s0;
        let p1y = p0y + k * r * c0;
        let p2x = p3x + k * r * s1;
        let p2y = p3y - k * r * c1;
        pb.cubic_to(p1x, p1y, p2x, p2y, p3x, p3y);
    }
}

pub fn stroke_path(
    pm: &mut Pixmap,
    path: &Path,
    width: f32,
    cap: LineCap,
    join: LineJoin,
    transform: Transform,
) {
    let paint = white_paint();
    let stroke = Stroke {
        width,
        line_cap: cap,
        line_join: join,
        ..Stroke::default()
    };
    pm.stroke_path(path, &paint, &stroke, transform, None);
}

pub fn fill_path(pm: &mut Pixmap, path: &Path, transform: Transform) {
    let paint = white_paint();
    pm.fill_path(path, &paint, FillRule::Winding, transform, None);
}

/// Draw the newest reading on the right, keeping the time scale fixed during startup.
pub fn metric_graph_widget<'a, M: 'a>(
    values: &VecDeque<f32>,
    color: Color,
    s: f32,
    width: f32,
    height: f32,
    alpha: f32,
    slots: usize,
) -> Element<'a, M> {
    if alpha <= 0.0 || values.is_empty() || width <= 1.0 || height <= 1.0 {
        return iced::widget::Space::new()
            .width(Length::Fixed(width.max(0.0)))
            .height(Length::Fixed(height.max(0.0)))
            .into();
    }
    let scale = 2.0_f32;
    let w_px = (width * scale).ceil().clamp(2.0, 1024.0) as u32;
    let h_px = (height * scale).ceil().clamp(2.0, 512.0) as u32;
    let rgb = rgb8(color);

    let radius = (4. * s * scale).max(2.).min(w_px.min(h_px) as f32 * 0.25);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for &v in values {
        let q = (v.clamp(0.0, 100.0) * 4.0).round() as u16;
        q.hash(&mut hasher);
    }
    let key = GraphCacheKey {
        w_px,
        h_px,
        rgb,
        slots,
        radius: radius.to_bits(),
        values_hash: hasher.finish(),
    };

    let handle = if let Some(cached) = GRAPH_CACHE.lock().ok().and_then(|c| c.get(&key).cloned()) {
        cached
    } else {
        let mut pm = Pixmap::new(w_px, h_px).expect("non-zero graph pixmap");
        draw_curve(&mut pm, values, slots, radius);
        // Only opacity varies across the gradient and antialiased edges.
        let mut rgba = pm.take();
        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel[..3].copy_from_slice(&rgb);
        }
        let handle = image::Handle::from_rgba(w_px, h_px, rgba);
        if let Ok(mut cache) = GRAPH_CACHE.lock() {
            if cache.len() >= GRAPH_CACHE_CAP {
                cache.clear();
            }
            cache.insert(key, handle.clone());
        }
        handle
    };

    image(handle)
        .width(Length::Fixed(width))
        .height(Length::Fixed(height))
        .opacity(alpha.clamp(0.0, 1.0))
        .into()
}

fn draw_curve(pm: &mut Pixmap, values: &VecDeque<f32>, slots: usize, radius: f32) {
    let w = pm.width() as f32;
    let h = pm.height() as f32;
    let bottom = h - radius;
    let span = w - 2. * radius;
    let step = span / (slots.max(values.len()) - 1).max(1) as f32;
    let last_x = w - radius;
    let start_x = last_x - step * (values.len() - 1) as f32;
    let y = |value: f32| bottom - (bottom - radius) * value.clamp(0., 100.) / 100.;
    let paint = white_paint();
    let transform = Transform::identity();
    let mut path = PathBuilder::new();
    let mut prev_y = y(values[0]);
    path.move_to(start_x, prev_y);
    for (i, &value) in values.iter().enumerate().skip(1) {
        let x = start_x + i as f32 * step;
        let next_y = y(value);
        // Horizontal tangents keep every segment between its two samples.
        path.cubic_to(x - 0.6 * step, prev_y, x - 0.4 * step, next_y, x, next_y);
        prev_y = next_y;
    }

    if values.len() > 1 {
        let curve = path.clone().finish().expect("at least two readings");
        path.line_to(last_x, h);
        path.line_to(start_x, h);
        path.close();
        if let Some(area) = path.finish()
            && let Some(shader) = LinearGradient::new(
                Point::from_xy(0., 0.),
                Point::from_xy(0., h),
                vec![
                    GradientStop::new(0., tiny_skia::Color::from_rgba8(255, 255, 255, 107)),
                    GradientStop::new(1., tiny_skia::Color::TRANSPARENT),
                ],
                SpreadMode::Pad,
                transform,
            )
        {
            let fill = Paint {
                shader,
                ..Paint::default()
            };
            pm.fill_path(&area, &fill, FillRule::Winding, transform, None);
        }
        let stroke = Stroke {
            width: radius * 0.7,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        pm.stroke_path(&curve, &paint, &stroke, transform, None);
    }
    if let Some(dot) = PathBuilder::from_circle(last_x, prev_y, radius) {
        pm.fill_path(&dot, &paint, FillRule::Winding, transform, None);
    }
}
