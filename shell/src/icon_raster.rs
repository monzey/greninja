//! Cached 256-level antialiased CPU rasterizer (`tiny-skia`) for vector icons
//! and `MetricGraph` histograms when Iced's global MSAA4 is disabled (`gpu_aa: true`).
//!
//! Each icon is rasterized once at 2x resolution into a straight-RGBA
//! `image::Handle` keyed by `(icon_key, px, rgb8)`. Opacity is applied on GPU
//! via `image::Image::opacity`, so fade animations never invalidate the cache.

use iced::{Color, Element, Length, widget::image};
use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    sync::{LazyLock, Mutex},
};
use tiny_skia::{
    FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path, PathBuilder, Pixmap,
    Point, Rect, SpreadMode, Stroke, Transform,
};

const ICON_CACHE_CAP: usize = 256;
const GRAPH_CACHE_CAP: usize = 32;
const LEAN: f32 = 0.122_784_56;

#[derive(Hash, PartialEq, Eq, Clone, Copy)]
struct IconCacheKey {
    kind: u64,
    px: u32,
    rgb: [u8; 3],
}

static ICON_CACHE: LazyLock<Mutex<HashMap<IconCacheKey, image::Handle>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Hash, PartialEq, Eq, Clone, Copy)]
struct GraphCacheKey {
    w_px: u32,
    h_px: u32,
    rgb: [u8; 3],
    slots: usize,
    values_hash: u64,
}

static GRAPH_CACHE: LazyLock<Mutex<HashMap<GraphCacheKey, image::Handle>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn rgb8(c: Color) -> [u8; 3] {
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
    let px = (side * 2.0).ceil().clamp(16.0, 256.0) as u32;
    let rgb = rgb8(color);
    let key = IconCacheKey { kind, px, rgb };

    let handle = if let Some(cached) = ICON_CACHE.lock().ok().and_then(|c| c.get(&key).cloned()) {
        cached
    } else {
        let mut pm = Pixmap::new(px, px).expect("non-zero icon pixmap");
        draw(&mut pm, px as f32);
        let src = pm.data();
        let mut rgba = vec![0u8; src.len()];
        for (dst_px, src_px) in rgba
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(src.as_chunks::<4>().0)
        {
            let a = src_px[3];
            if a > 0 {
                dst_px[0] = rgb[0];
                dst_px[1] = rgb[1];
                dst_px[2] = rgb[2];
                dst_px[3] = a;
            }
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
        .opacity(color.a.clamp(0.0, 1.0))
        .into()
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

/// Rasterizes the skewed `-7 deg` `MetricGraph` histogram with tiny-skia AA
/// and vertical gradients, cached by quantized values (1 Hz updates, 0 cost on fade).
pub fn metric_graph_widget<'a, M: 'a>(
    values: &[f32],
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
        values_hash: hasher.finish(),
    };

    let handle = if let Some(cached) = GRAPH_CACHE.lock().ok().and_then(|c| c.get(&key).cloned()) {
        cached
    } else {
        let mut pm = Pixmap::new(w_px, h_px).expect("non-zero graph pixmap");
        let w = w_px as f32;
        let h = h_px as f32;
        let s_px = s * scale;
        let total_slots = slots.max(values.len());
        let gap = (3.2 * s_px).max(1.0);
        let skew_max = h * LEAN;
        let usable_w = (w - skew_max).max(1.0);
        let bar_w = ((usable_w - gap * (total_slots.saturating_sub(1)) as f32)
            / total_slots as f32)
            .max(1.5);
        let offset_slots = total_slots.saturating_sub(values.len());
        let cap_h = (2.4 * s_px).max(1.5);

        let bright = tiny_skia::Color::from_rgba(color.r, color.g, color.b, 1.0)
            .unwrap_or(tiny_skia::Color::WHITE);
        let dark_r = color.r + (7.0 / 255.0 - color.r) * 0.76;
        let dark_g = color.g + (21.0 / 255.0 - color.g) * 0.76;
        let dark_b = color.b + (35.0 / 255.0 - color.b) * 0.76;
        let base_dark = tiny_skia::Color::from_rgba(dark_r, dark_g, dark_b, 1.0)
            .unwrap_or(tiny_skia::Color::BLACK);

        // 1px baseline (2px at 2x)
        if let Some(rect) = Rect::from_xywh(0.0, (h - scale).max(0.0), usable_w, scale) {
            let mut pb = PathBuilder::new();
            pb.push_rect(rect);
            if let Some(path) = pb.finish() {
                let mut paint = Paint::default();
                paint.set_color(
                    tiny_skia::Color::from_rgba(color.r, color.g, color.b, 0.32)
                        .unwrap_or(tiny_skia::Color::WHITE),
                );
                paint.anti_alias = true;
                pm.fill_path(
                    &path,
                    &paint,
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        }

        let mut cap_paint = Paint::default();
        cap_paint.set_color(bright);
        cap_paint.anti_alias = true;

        for (i, &raw) in values.iter().enumerate() {
            let pct = raw.clamp(0.0, 100.0) / 100.0;
            let bar_h = if pct > 0.005 {
                (pct * h).max(cap_h + 1.0)
            } else {
                0.0
            };
            if bar_h <= 0.0 {
                continue;
            }
            let slot = offset_slots + i;
            let x_bot = slot as f32 * (bar_w + gap);
            let y_top = h - bar_h;
            let x_top = x_bot + bar_h * LEAN;

            let mut pb = PathBuilder::new();
            push_polygon(
                &mut pb,
                &[
                    (x_top, y_top),
                    (x_top + bar_w, y_top),
                    (x_bot + bar_w, h),
                    (x_bot, h),
                ],
            );
            if let Some(bar_path) = pb.finish() {
                let mut paint = Paint {
                    anti_alias: true,
                    ..Paint::default()
                };
                if let Some(shader) = LinearGradient::new(
                    Point::from_xy(0.0, y_top),
                    Point::from_xy(0.0, h),
                    vec![
                        GradientStop::new(0.0, bright),
                        GradientStop::new(1.0, base_dark),
                    ],
                    SpreadMode::Pad,
                    Transform::identity(),
                ) {
                    paint.shader = shader;
                } else {
                    paint.set_color(bright);
                }
                pm.fill_path(
                    &bar_path,
                    &paint,
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }

            let cap_bot = (y_top + cap_h).min(h);
            let cap_dx = (cap_bot - y_top) * LEAN;
            let mut cpb = PathBuilder::new();
            push_polygon(
                &mut cpb,
                &[
                    (x_top, y_top),
                    (x_top + bar_w, y_top),
                    (x_top - cap_dx + bar_w, cap_bot),
                    (x_top - cap_dx, cap_bot),
                ],
            );
            if let Some(cap_path) = cpb.finish() {
                pm.fill_path(
                    &cap_path,
                    &cap_paint,
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        }

        // Unpremultiply tiny-skia premultiplied RGBA into straight RGBA for Iced.
        let src = pm.data();
        let mut rgba = vec![0u8; src.len()];
        for (dst_px, src_px) in rgba
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(src.as_chunks::<4>().0)
        {
            let a = src_px[3];
            if a == 255 {
                dst_px.copy_from_slice(src_px);
            } else if a > 0 {
                let a16 = u16::from(a);
                let half = a16 / 2;
                dst_px[0] = ((u16::from(src_px[0]) * 255 + half) / a16).min(255) as u8;
                dst_px[1] = ((u16::from(src_px[1]) * 255 + half) / a16).min(255) as u8;
                dst_px[2] = ((u16::from(src_px[2]) * 255 + half) / a16).min(255) as u8;
                dst_px[3] = a;
            }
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
