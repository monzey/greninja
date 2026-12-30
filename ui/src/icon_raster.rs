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
    scale_q: u32,
    reveal_q: u16,
    zoom_q: u8,
    filter_q: u8,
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
    metric_graph_revealed(values, color, s, width, height, alpha, slots, 1.0, 0.0, 0.0)
}

/// Courbe système All-Out Cutout : segments nets (LineJoin::Miter, zéro glow),
/// grille pointillée 25/50/75, aire dégradée (vers transparent), point terminal carré,
/// révélation horizontale synchronisée `reveal`, et pistes continues `zoom` (1 -> 1.028)
/// et `filter` (contraste/luminosité) au survol.
#[allow(clippy::too_many_arguments)]
pub fn metric_graph_revealed<'a, M: 'a>(
    values: &VecDeque<f32>,
    color: Color,
    s: f32,
    width: f32,
    height: f32,
    alpha: f32,
    slots: usize,
    reveal: f32,
    zoom: f32,
    filter: f32,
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
    let reveal_clamped = reveal.clamp(0.0, 1.0);
    let zoom_clamped = zoom.clamp(0.0, 1.0);
    let filter_clamped = filter.clamp(0.0, 1.0);
    let reveal_q = (reveal_clamped * 200.0).round() as u16;
    let zoom_q = (zoom_clamped * 50.0).round() as u8;
    let filter_q = (filter_clamped * 50.0).round() as u8;
    let scale_q = (s * 100.0).round().max(1.0) as u32;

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
        scale_q,
        reveal_q,
        zoom_q,
        filter_q,
        values_hash: hasher.finish(),
    };

    let handle = if let Some(cached) = GRAPH_CACHE.lock().ok().and_then(|c| c.get(&key).cloned()) {
        cached
    } else {
        let mut pm = Pixmap::new(w_px, h_px).expect("non-zero graph pixmap");
        draw_curve(
            &mut pm,
            values,
            slots,
            s * scale,
            rgb,
            reveal_clamped,
            zoom_clamped,
            filter_clamped,
        );
        let mut rgba = Vec::with_capacity(pm.data().len());
        for pixel in pm.pixels() {
            let c = pixel.demultiply();
            rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), pixel.alpha()]);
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

#[allow(clippy::too_many_arguments)]
fn draw_curve(
    pm: &mut Pixmap,
    values: &VecDeque<f32>,
    slots: usize,
    px_scale: f32,
    rgb: [u8; 3],
    reveal: f32,
    zoom: f32,
    filter: f32,
) {
    let w = pm.width() as f32;
    let h = pm.height() as f32;
    let pad_top = (14.0 * px_scale).min(h * 0.22);
    let pad_bot = (10.0 * px_scale).min(h * 0.18);
    let pad_right = (6.0 * px_scale).min(w * 0.08);
    let pad_left = 2.0 * px_scale;
    let plot_w = (w - pad_left - pad_right).max(1.0);
    let span_y = (h - pad_top - pad_bot).max(1.0);
    let y_of = |value: f32| h - pad_bot - (value.clamp(0., 100.) / 100.) * span_y;
    let z = 1.0 + 0.028 * zoom;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let transform = Transform::from_translate(cx * (1.0 - z), cy * (1.0 - z)).pre_scale(z, z);

    // 1. Grille horizontale discrète 25 / 50 / 75 (pointillés 4 / 4, #7192AB à 28%)
    let mut grid_paint = Paint::default();
    grid_paint.set_color_rgba8(0x71, 0x92, 0xab, (72.0 + 24.0 * filter).round() as u8);
    grid_paint.anti_alias = true;
    let grid_stroke = Stroke {
        width: (1.0 * px_scale).max(1.0),
        dash: tiny_skia::StrokeDash::new(vec![4.0 * px_scale, 4.0 * px_scale], 0.0),
        ..Stroke::default()
    };
    for level in [25.0, 50.0, 75.0] {
        let gy = y_of(level);
        let mut gp = PathBuilder::new();
        gp.move_to(pad_left, gy);
        gp.line_to(w - pad_right, gy);
        if let Some(path) = gp.finish() {
            pm.stroke_path(&path, &grid_paint, &grid_stroke, transform, None);
        }
    }

    if reveal <= 0.001 {
        return;
    }

    let step = plot_w / (slots.max(values.len()) - 1).max(1) as f32;
    let last_x = pad_left + plot_w;
    let start_x = last_x - step * (values.len() - 1) as f32;
    let clip_right = pad_left + plot_w * reveal + 4.0 * px_scale;

    let mut mask = tiny_skia::Mask::new(pm.width(), pm.height()).expect("curve reveal mask");
    if let Some(clip_rect) = Rect::from_xywh(0.0, 0.0, clip_right.clamp(1.0, w), h) {
        let clip_path = PathBuilder::from_rect(clip_rect);
        mask.fill_path(&clip_path, FillRule::Winding, false, Transform::identity());
    }

    // 2. Tracé anguleux net (LineJoin::Miter, aucun glow ni flou) + aire dégradée
    let mut path = PathBuilder::new();
    let mut last_y = y_of(values[0]);
    path.move_to(start_x, last_y);
    for (i, &value) in values.iter().enumerate().skip(1) {
        let x = start_x + i as f32 * step;
        last_y = y_of(value);
        path.line_to(x, last_y);
    }

    let mix_u8 = |a: u8, b: u8, t: f32| -> u8 {
        (f32::from(a) + (f32::from(b) - f32::from(a)) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    let line_rgb = [
        mix_u8(rgb[0], 255, 0.14 * filter),
        mix_u8(rgb[1], 255, 0.14 * filter),
        mix_u8(rgb[2], 255, 0.14 * filter),
    ];

    if values.len() > 1 {
        let curve = path.clone().finish().expect("at least two readings");
        let base_y = (h - 4.0 * px_scale).max(pad_top);
        path.line_to(last_x, base_y);
        path.line_to(start_x, base_y);
        path.close();
        let top_a = (84.0 + 28.0 * filter).round() as u8;
        let mid_a = (20.0 + 8.0 * filter).round() as u8;
        if let Some(area) = path.finish()
            && let Some(shader) = LinearGradient::new(
                Point::from_xy(0., pad_top),
                Point::from_xy(0., base_y),
                vec![
                    GradientStop::new(
                        0.,
                        tiny_skia::Color::from_rgba8(line_rgb[0], line_rgb[1], line_rgb[2], top_a),
                    ),
                    GradientStop::new(
                        0.72,
                        tiny_skia::Color::from_rgba8(line_rgb[0], line_rgb[1], line_rgb[2], mid_a),
                    ),
                    GradientStop::new(
                        1.,
                        tiny_skia::Color::from_rgba8(line_rgb[0], line_rgb[1], line_rgb[2], 0),
                    ),
                ],
                SpreadMode::Pad,
                transform,
            )
        {
            let fill = Paint {
                shader,
                anti_alias: true,
                ..Paint::default()
            };
            pm.fill_path(&area, &fill, FillRule::Winding, transform, Some(&mask));
        }
        let mut line_paint = Paint::default();
        line_paint.set_color_rgba8(line_rgb[0], line_rgb[1], line_rgb[2], 255);
        line_paint.anti_alias = true;
        let stroke = Stroke {
            width: (2.6 + 0.6 * filter) * px_scale,
            line_cap: LineCap::Square,
            line_join: LineJoin::Miter,
            ..Stroke::default()
        };
        pm.stroke_path(&curve, &line_paint, &stroke, transform, Some(&mask));
    }

    // 3. Point terminal carré (7×7 #EEFAFF + bordure #030B17, accentué en continu au focus)
    if reveal >= 0.85 {
        let pop = ((reveal - 0.85) / 0.15).clamp(0.0, 1.0);
        let side = 7.0 * px_scale * pop * (1.0 + 0.42 * filter);
        if let Some(dot_rect) =
            Rect::from_xywh(last_x - side * 0.5, last_y - side * 0.5, side, side)
        {
            let dot_path = PathBuilder::from_rect(dot_rect);
            let mut dot_fill = Paint::default();
            dot_fill.set_color_rgba8(
                mix_u8(0xee, 0x45, filter),
                mix_u8(0xfa, 0xfa, filter),
                mix_u8(0xff, 0xff, filter),
                255,
            );
            dot_fill.anti_alias = true;
            pm.fill_path(&dot_path, &dot_fill, FillRule::Winding, transform, None);

            let mut dot_ink = Paint::default();
            dot_ink.set_color_rgba8(0x03, 0x0b, 0x17, 255);
            dot_ink.anti_alias = true;
            let dot_stroke = Stroke {
                width: (1.5 * px_scale).max(1.0),
                ..Stroke::default()
            };
            pm.stroke_path(&dot_path, &dot_ink, &dot_stroke, transform, None);
        }
    }
}
