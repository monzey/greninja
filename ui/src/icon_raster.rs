//! Cached 256-level antialiased CPU rasterizer (`tiny-skia`) for vector icons
//! and system metric curves for Iced.
//!
//! Each icon is rasterized once at 2x resolution into a straight-RGBA
//! `image::Handle` keyed by `(source, px)`. Opacity is applied on GPU
//! via `image::Image::opacity`, so fade animations never invalidate the cache.

use iced::{
    Color, Element, Length,
    widget::{container, image, pin, scrollable, stack},
};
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
const GRAPH_CACHE_CAP: usize = 16;
const GRID_CACHE_CAP: usize = 8;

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
struct GridCacheKey {
    w_px: u32,
    h_px: u32,
    scale_q: u32,
}

static GRID_CACHE: LazyLock<Mutex<HashMap<GridCacheKey, image::Handle>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Hash, PartialEq, Eq, Clone, Copy)]
struct GraphCacheKey {
    w_px: u32,
    h_px: u32,
    rgb: [u8; 3],
    slots: usize,
    scale_q: u32,
    focused: bool,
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

/// État d'animation d'une courbe métrique (ouverture, focus et mise à jour en direct).
#[derive(Debug, Clone, Copy)]
pub struct CurveState {
    pub reveal: f32,
    pub zoom: f32,
    pub filter: f32,
    pub update: f32,
    pub dropped: Option<f32>,
    pub focus: f32,
}

impl Default for CurveState {
    fn default() -> Self {
        Self {
            reveal: 1.0,
            zoom: 0.0,
            filter: 0.0,
            update: 1.0,
            dropped: None,
            focus: 0.0,
        }
    }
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
    metric_graph_animated(
        values,
        color,
        s,
        width,
        height,
        alpha,
        slots,
        CurveState::default(),
    )
}

/// Raccourci historique sans transition de nouvel échantillon.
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
    metric_graph_animated(
        values,
        color,
        s,
        width,
        height,
        alpha,
        slots,
        CurveState {
            reveal,
            zoom,
            filter,
            focus: filter,
            ..CurveState::default()
        },
    )
}

/// Courbe système All-Out Cutout : segments nets (LineJoin::Miter, zéro glow),
/// grille pointillée 25/50/75 mise en cache statiquement, aire dégradée,
/// transition fluide lors des nouveaux relevés et viseur diamanté courant.
/// Au repos (ou en focus stable), le pixmap de courbe reste en cache sans
/// re-rastérisation CPU.
#[allow(clippy::too_many_arguments)]
pub fn metric_graph_animated<'a, M: 'a>(
    values: &VecDeque<f32>,
    color: Color,
    s: f32,
    width: f32,
    height: f32,
    alpha: f32,
    slots: usize,
    state: CurveState,
) -> Element<'a, M> {
    if alpha <= 0.0 || values.is_empty() || width <= 1.0 || height <= 1.0 {
        return iced::widget::Space::new()
            .width(Length::Fixed(width.max(0.0)))
            .height(Length::Fixed(height.max(0.0)))
            .into();
    }
    let scale = 1.5_f32;
    let w_px = (width * scale).ceil().clamp(2.0, 1024.0) as u32;
    let h_px = (height * scale).ceil().clamp(2.0, 512.0) as u32;
    let rgb = rgb8(color);
    let reveal_clamped = state.reveal.clamp(0.0, 1.0);
    let zoom_clamped = state.zoom.clamp(0.0, 1.0);
    let filter_clamped = state.filter.clamp(0.0, 1.0);
    let update_clamped = state.update.clamp(0.0, 1.0);
    let focus_clamped = state.focus.clamp(0.0, 1.0);
    let scale_q = (s * 100.0).round().max(1.0) as u32;

    let grid_key = GridCacheKey {
        w_px,
        h_px,
        scale_q,
    };
    let grid_handle = if let Some(cached) = GRID_CACHE
        .lock()
        .ok()
        .and_then(|c| c.get(&grid_key).cloned())
    {
        cached
    } else {
        let mut pm = Pixmap::new(w_px, h_px).expect("non-zero grid pixmap");
        draw_grid(&mut pm, s * scale);
        let handle = pixmap_to_handle(&pm);
        if let Ok(mut cache) = GRID_CACHE.lock() {
            if cache.len() >= GRID_CACHE_CAP {
                cache.clear();
            }
            cache.insert(grid_key, handle.clone());
        }
        handle
    };

    let settled = update_clamped >= 0.999 && (focus_clamped <= 0.001 || focus_clamped >= 0.999);
    let curve_handle = if settled {
        let focused = focus_clamped >= 0.5;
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
            focused,
            values_hash: hasher.finish(),
        };
        if let Some(cached) = GRAPH_CACHE.lock().ok().and_then(|c| c.get(&key).cloned()) {
            cached
        } else {
            let mut pm = Pixmap::new(w_px, h_px).expect("non-zero graph pixmap");
            draw_curve(
                &mut pm,
                values,
                slots,
                s * scale,
                rgb,
                1.0,
                None,
                f32::from(focused),
            );
            let handle = pixmap_to_handle(&pm);
            if let Ok(mut cache) = GRAPH_CACHE.lock() {
                if cache.len() >= GRAPH_CACHE_CAP {
                    cache.clear();
                }
                cache.insert(key, handle.clone());
            }
            handle
        }
    } else {
        let mut pm = Pixmap::new(w_px, h_px).expect("non-zero graph pixmap");
        draw_curve(
            &mut pm,
            values,
            slots,
            s * scale,
            rgb,
            update_clamped,
            state.dropped,
            focus_clamped,
        );
        pixmap_to_handle(&pm)
    };

    let z = 1.0 + 0.028 * zoom_clamped;
    let draw_w = width * z;
    let draw_h = height * z;
    let grid_opacity = (alpha * (0.86 + 0.14 * filter_clamped)).clamp(0.0, 1.0);
    let curve_opacity = (alpha * (0.92 + 0.08 * filter_clamped)).clamp(0.0, 1.0);

    let grid_layer: Element<'a, M> = image(grid_handle)
        .width(Length::Fixed(draw_w))
        .height(Length::Fixed(draw_h))
        .opacity(grid_opacity)
        .into();

    let curve_layer: Element<'a, M> = if reveal_clamped <= 0.001 {
        iced::widget::Space::new()
            .width(Length::Fixed(0.0))
            .height(Length::Fixed(draw_h))
            .into()
    } else {
        let img = image(curve_handle)
            .width(Length::Fixed(draw_w))
            .height(Length::Fixed(draw_h))
            .opacity(curve_opacity);
        if reveal_clamped >= 0.999 {
            img.into()
        } else {
            scrollable(img)
                .direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::hidden(),
                ))
                .width(Length::Fixed((draw_w * reveal_clamped).max(0.0)))
                .height(Length::Fixed(draw_h))
                .into()
        }
    };

    let content = stack![grid_layer, curve_layer]
        .width(Length::Fixed(draw_w))
        .height(Length::Fixed(draw_h));

    if zoom_clamped <= 0.001 {
        content.into()
    } else {
        container(
            pin(content)
                .x((width - draw_w) * 0.5)
                .y((height - draw_h) * 0.5),
        )
        .width(Length::Fixed(width))
        .height(Length::Fixed(height))
        .clip(true)
        .into()
    }
}

/// Coordonnées verticales (0..=height) d'un pourcentage sur le graphe métrique,
/// partagées entre la grille et les étiquettes d'axe.
pub fn metric_graph_y(height: f32, s: f32, value: f32) -> f32 {
    let pad_top = (12.0 * s).min(height * 0.22);
    let pad_bot = (10.0 * s).min(height * 0.18);
    let span_y = (height - pad_top - pad_bot).max(1.0);
    height - pad_bot - (value.clamp(0., 100.) / 100.) * span_y
}

fn pixmap_to_handle(pm: &Pixmap) -> image::Handle {
    let mut rgba = Vec::with_capacity(pm.data().len());
    for pixel in pm.pixels() {
        let c = pixel.demultiply();
        rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), pixel.alpha()]);
    }
    image::Handle::from_rgba(pm.width(), pm.height(), rgba)
}

fn plot_margins(w: f32, h: f32, px_scale: f32) -> (f32, f32, f32, f32) {
    let pad_top = (12.0 * px_scale).min(h * 0.22);
    let pad_bot = (10.0 * px_scale).min(h * 0.18);
    let pad_right = (10.0 * px_scale).min(w * 0.05);
    let pad_left = 2.0 * px_scale;
    (pad_left, pad_right, pad_top, pad_bot)
}

fn draw_grid(pm: &mut Pixmap, px_scale: f32) {
    let w = pm.width() as f32;
    let h = pm.height() as f32;
    let (pad_left, pad_right, pad_top, pad_bot) = plot_margins(w, h, px_scale);
    let span_y = (h - pad_top - pad_bot).max(1.0);
    let y_of = |value: f32| h - pad_bot - (value.clamp(0., 100.) / 100.) * span_y;
    let transform = Transform::identity();

    let mut grid_paint = Paint::default();
    grid_paint.set_color_rgba8(0x71, 0x92, 0xab, 78);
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
}

fn diamond_path(cx: f32, cy: f32, r: f32, angle: f32) -> Option<Path> {
    let (sa, ca) = angle.sin_cos();
    let rot = |dx: f32, dy: f32| (cx + dx * ca - dy * sa, cy + dx * sa + dy * ca);
    let mut pb = PathBuilder::new();
    push_polygon(
        &mut pb,
        &[
            rot(0.0, -r),
            rot(r * 1.08, 0.0),
            rot(0.0, r),
            rot(-r * 1.08, 0.0),
        ],
    );
    pb.finish()
}

#[allow(clippy::too_many_arguments)]
fn draw_curve(
    pm: &mut Pixmap,
    values: &VecDeque<f32>,
    slots: usize,
    px_scale: f32,
    rgb: [u8; 3],
    update: f32,
    dropped: Option<f32>,
    focus: f32,
) {
    let w = pm.width() as f32;
    let h = pm.height() as f32;
    let (pad_left, pad_right, pad_top, pad_bot) = plot_margins(w, h, px_scale);
    let plot_w = (w - pad_left - pad_right).max(1.0);
    let span_y = (h - pad_top - pad_bot).max(1.0);
    let y_of = |value: f32| h - pad_bot - (value.clamp(0., 100.) / 100.) * span_y;
    let base_y = (h - 4.0 * px_scale).max(pad_top);
    let transform = Transform::identity();

    let step = plot_w / (slots.max(values.len()) - 1).max(1) as f32;
    let last_x = pad_left + plot_w;
    let start_x = last_x - step * (values.len() - 1) as f32;
    let u = update.clamp(0.0, 1.0);
    let animating = u < 0.999 && values.len() >= 2;

    // 1. Points de la courbe (glissement horizontal continu + élévation du point courant)
    let mut pts: Vec<(f32, f32)> = Vec::with_capacity(values.len() + 1);
    if animating {
        let shift = (1.0 - u) * step;
        if let Some(old_first) = dropped {
            let x_drop = start_x - step + shift;
            let x0 = start_x + shift;
            let y_drop = y_of(old_first);
            let y0 = y_of(values[0]);
            if x0 > pad_left && (x0 - x_drop).abs() > 1e-4 {
                let frac = ((pad_left - x_drop) / (x0 - x_drop)).clamp(0.0, 1.0);
                pts.push((pad_left, y_drop + (y0 - y_drop) * frac));
            }
        }
        for (i, &value) in values.iter().enumerate().take(values.len() - 1) {
            let x = start_x + i as f32 * step + shift;
            if x >= pad_left - 0.5 {
                pts.push((x.max(pad_left), y_of(value)));
            }
        }
        let prev_val = values[values.len() - 2];
        let curr_val = values[values.len() - 1];
        let interp_val = prev_val + (curr_val - prev_val) * u;
        pts.push((last_x, y_of(interp_val)));
    } else {
        for (i, &value) in values.iter().enumerate() {
            pts.push((start_x + i as f32 * step, y_of(value)));
        }
    }

    let first_x = pts[0].0;
    let last_y = pts.last().map_or(y_of(values[0]), |&(_, y)| y);

    // 2. Tracé anguleux net (LineJoin::Miter, aucun glow ni flou) + aire dégradée
    if pts.len() > 1 {
        let mut path = PathBuilder::new();
        path.move_to(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            path.line_to(x, y);
        }
        if let Some(curve) = path.clone().finish() {
            path.line_to(last_x, base_y);
            path.line_to(first_x, base_y);
            path.close();
            if let Some(area) = path.finish()
                && let Some(shader) = LinearGradient::new(
                    Point::from_xy(0., pad_top),
                    Point::from_xy(0., base_y),
                    vec![
                        GradientStop::new(
                            0.,
                            tiny_skia::Color::from_rgba8(rgb[0], rgb[1], rgb[2], 88),
                        ),
                        GradientStop::new(
                            0.72,
                            tiny_skia::Color::from_rgba8(rgb[0], rgb[1], rgb[2], 22),
                        ),
                        GradientStop::new(
                            1.,
                            tiny_skia::Color::from_rgba8(rgb[0], rgb[1], rgb[2], 0),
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
                pm.fill_path(&area, &fill, FillRule::Winding, transform, None);
            }
            let mut line_paint = Paint::default();
            line_paint.set_color_rgba8(rgb[0], rgb[1], rgb[2], 255);
            line_paint.anti_alias = true;
            let stroke = Stroke {
                width: 2.7 * px_scale,
                line_cap: LineCap::Square,
                line_join: LineJoin::Miter,
                ..Stroke::default()
            };
            pm.stroke_path(&curve, &line_paint, &stroke, transform, None);
        }
    }

    // 3. Viseur diamanté All-Out Cutout : filet vertical d'ancrage, onde de mise à jour,
    //    socle encre, cadre losange teinté (+15° au focus), micro-ergots et noyau #EEFAFF.
    let f = focus.clamp(0.0, 1.0);
    let max_r = (pad_right - 1.5 * px_scale).max(3.5 * px_scale);
    let r_outer = ((6.6 + 0.9 * f) * px_scale).min(max_r);
    let r_core = ((3.2 + 0.35 * f) * px_scale).min(r_outer * 0.56);
    let ring_angle = 0.2618 * f; // 0° -> +15° au focus (miroir du losange cutout)

    // Filet vertical discret sous le marqueur courant
    if base_y > last_y + r_outer + 2.0 * px_scale {
        let mut guide = PathBuilder::new();
        guide.move_to(last_x, last_y + r_outer);
        guide.line_to(last_x, base_y);
        if let Some(guide_path) = guide.finish()
            && let Some(shader) = LinearGradient::new(
                Point::from_xy(last_x, last_y + r_outer),
                Point::from_xy(last_x, base_y),
                vec![
                    GradientStop::new(
                        0.0,
                        tiny_skia::Color::from_rgba8(
                            rgb[0],
                            rgb[1],
                            rgb[2],
                            (115.0 + 60.0 * f) as u8,
                        ),
                    ),
                    GradientStop::new(1.0, tiny_skia::Color::from_rgba8(rgb[0], rgb[1], rgb[2], 0)),
                ],
                SpreadMode::Pad,
                transform,
            )
        {
            let paint = Paint {
                shader,
                anti_alias: true,
                ..Paint::default()
            };
            let stroke = Stroke {
                width: (1.25 * px_scale).max(1.0),
                ..Stroke::default()
            };
            pm.stroke_path(&guide_path, &paint, &stroke, transform, None);
        }
    }

    // Onde diamantée pendant une mise à jour en direct
    if u < 0.999 {
        let pulse_r = r_outer + 6.0 * px_scale * u;
        let pulse_a = ((1.0 - u).powf(1.5) * 195.0).round() as u8;
        if pulse_a > 2
            && let Some(pulse_path) = diamond_path(last_x, last_y, pulse_r, ring_angle)
        {
            let mut pulse_paint = Paint::default();
            pulse_paint.set_color_rgba8(rgb[0], rgb[1], rgb[2], pulse_a);
            pulse_paint.anti_alias = true;
            let pulse_stroke = Stroke {
                width: (1.4 * px_scale).max(1.0),
                line_join: LineJoin::Miter,
                ..Stroke::default()
            };
            pm.stroke_path(&pulse_path, &pulse_paint, &pulse_stroke, transform, None);
        }
    }

    // Socle encre sombre (#030B17) pour détacher net le viseur sur la courbe
    if let Some(ink_path) = diamond_path(last_x, last_y, r_outer + 1.5 * px_scale, ring_angle) {
        let mut ink_paint = Paint::default();
        ink_paint.set_color_rgba8(0x03, 0x0b, 0x17, 238);
        ink_paint.anti_alias = true;
        pm.fill_path(&ink_path, &ink_paint, FillRule::Winding, transform, None);
    }

    // Cadre diamanté teinté de la série (+ légère brillance pendant l'impulsion)
    let flash = if u < 0.999 { (1.0 - u) * 0.45 } else { 0.0 };
    let ring_rgb = [
        (f32::from(rgb[0]) + (238.0 - f32::from(rgb[0])) * flash).round() as u8,
        (f32::from(rgb[1]) + (250.0 - f32::from(rgb[1])) * flash).round() as u8,
        (f32::from(rgb[2]) + (255.0 - f32::from(rgb[2])) * flash).round() as u8,
    ];
    if let Some(ring_path) = diamond_path(last_x, last_y, r_outer, ring_angle) {
        let mut ring_paint = Paint::default();
        ring_paint.set_color_rgba8(ring_rgb[0], ring_rgb[1], ring_rgb[2], 255);
        ring_paint.anti_alias = true;
        let ring_stroke = Stroke {
            width: (1.75 * px_scale).max(1.2),
            line_join: LineJoin::Miter,
            ..Stroke::default()
        };
        pm.stroke_path(&ring_path, &ring_paint, &ring_stroke, transform, None);
    }

    // Micro-ergots de réticule aux 4 pointes (hors miniatures très étroites)
    if pad_right >= 8.0 * px_scale {
        let (sa, ca) = ring_angle.sin_cos();
        let tick = (2.3 + 0.7 * f) * px_scale;
        let mut ticks = PathBuilder::new();
        for (ux, uy, rx) in [
            (0.0_f32, -1.0_f32, r_outer),
            (1.0, 0.0, r_outer * 1.08),
            (0.0, 1.0, r_outer),
            (-1.0, 0.0, r_outer * 1.08),
        ] {
            let x0 = last_x + (ux * rx) * ca - (uy * rx) * sa;
            let y0 = last_y + (ux * rx) * sa + (uy * rx) * ca;
            let x1 = last_x + (ux * (rx + tick)) * ca - (uy * (rx + tick)) * sa;
            let y1 = last_y + (ux * (rx + tick)) * sa + (uy * (rx + tick)) * ca;
            push_line(&mut ticks, x0, y0, x1, y1);
        }
        if let Some(ticks_path) = ticks.finish() {
            let mut tick_paint = Paint::default();
            tick_paint.set_color_rgba8(
                ring_rgb[0],
                ring_rgb[1],
                ring_rgb[2],
                (190.0 + 65.0 * f) as u8,
            );
            tick_paint.anti_alias = true;
            let tick_stroke = Stroke {
                width: (1.3 * px_scale).max(1.0),
                line_cap: LineCap::Square,
                ..Stroke::default()
            };
            pm.stroke_path(&ticks_path, &tick_paint, &tick_stroke, transform, None);
        }
    }

    // Noyau diamanté central lumineux (#EEFAFF)
    if let Some(core_path) = diamond_path(last_x, last_y, r_core, 0.0) {
        let mut core_paint = Paint::default();
        core_paint.set_color_rgba8(0xee, 0xfa, 0xff, 255);
        core_paint.anti_alias = true;
        pm.fill_path(&core_path, &core_paint, FillRule::Winding, transform, None);
    }
}
