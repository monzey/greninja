// Analytic SDF WGSL renderer for Milotic ("Ligne de nuit").
// Renders -7 deg parallelograms, 31 deg speed marks, and GPU-sampled cast.png portraits
// with smoothstep + fwidth subpixel antialiasing (256 alpha levels, zero MSAA4 staircase).

struct Uniforms {
    bounds: vec4f,   // (x, y, width, height) in physical pixels
    metrics: vec4f,  // (s_phys, inset_phys, line_phys, alpha)
    color: vec4f,    // (r, g, b, scale)
    pose: vec4f,     // (border, slice, edge, brightness) OR (fill.r, fill.g, fill.b, fill.a)
    mode: vec4f,     // (kind, lit, is_srgb, is_active)
    extra: vec4f,    // (portrait_slot, zoom, filter, reserved)
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var cast_tex: texture_2d<f32>;
@group(0) @binding(2) var linear_clamp: sampler;

const LEAN: f32 = 0.12278456;
const COS7: f32 = 0.99254615;
const TAN31: f32 = 0.60086062;
const COS31: f32 = 0.85716730;
const TAN20: f32 = 0.36397023;
const ART: f32 = 0.67;

@vertex fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let v = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(v * 2.0 - 1.0, 0.0, 1.0);
}

fn sd_para(p: vec2f, size: vec2f, inset: f32) -> f32 {
    let left = inset + (size.y - inset - p.y) * LEAN;
    let right = size.x - inset - (p.y - inset) * LEAN;
    let dl = (left - p.x) * COS7;
    let dr = (p.x - right) * COS7;
    let dt = inset - p.y;
    let db = p.y - (size.y - inset);
    return max(max(dl, dr), max(dt, db));
}

fn sd_band(p: vec2f, x0: f32, x1: f32, h: f32) -> f32 {
    let left = x0 - p.y * TAN31;
    let right = x1 - p.y * TAN31;
    let dl = (left - p.x) * COS31;
    let dr = (p.x - right) * COS31;
    let dt = -p.y;
    let db = p.y - h;
    return max(max(dl, dr), max(dt, db));
}

fn sd_speed_marks(p: vec2f, band_w: f32, band_h: f32) -> f32 {
    let d0 = sd_band(p, 0.07 * band_w, 0.11 * band_w, band_h);
    let d1 = sd_band(p, 0.15 * band_w, 0.23 * band_w, band_h);
    let d2 = sd_band(p, 0.27 * band_w, 1.00 * band_w, band_h);
    return min(d0, min(d1, d2));
}

fn cov_fill(d: f32) -> f32 {
    let aa = max(fwidth(d) * 0.5, 0.5);
    return 1.0 - smoothstep(-aa, aa, d);
}

fn ease_out3(x: f32) -> f32 {
    let c = clamp(x, 0.0, 1.0);
    return 1.0 - (1.0 - c) * (1.0 - c) * (1.0 - c);
}

fn cov_stroke(d: f32, width: f32) -> f32 {
    let sd = abs(d) - width * 0.5;
    let aa = max(fwidth(sd) * 0.5, 0.5);
    return 1.0 - smoothstep(-aa, aa, sd);
}

fn srgb_channel(c: f32) -> f32 {
    if c <= 0.04045 {
        return c / 12.92;
    }
    return pow((c + 0.055) / 1.055, 2.4);
}

fn to_target(rgb: vec3f) -> vec3f {
    if u.mode.z > 0.5 {
        return vec3f(srgb_channel(rgb.x), srgb_channel(rgb.y), srgb_channel(rgb.z));
    }
    return rgb;
}

fn over(dst: vec4f, rgb: vec3f, a: f32) -> vec4f {
    let c = clamp(a, 0.0, 1.0);
    let lin = to_target(rgb);
    return vec4f(lin * c + dst.rgb * (1.0 - c), c + dst.a * (1.0 - c));
}

// Distance from point p to segment a..b (used for razor-sharp All-Out Cutout zigzag edges)
fn sd_seg(p: vec2f, a: vec2f, b: vec2f) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0.0, 1.0);
    return length(pa - ba * h);
}

// Piecewise-linear torn-paper zigzag X coordinate (in right-anchored isotropic units)
// as a function of normalized vertical position v in [0, 1].
// Uses 2 crisp bold kinks on low cards (iso_h < 100) and 4 kinks on tall cards.
fn cutout_zigzag_x(v: f32, shift: f32, low_card: bool, amp: f32) -> f32 {
    if low_card {
        let x0 = -118.0 + shift;
        let x1 = x0 - 24.0 * amp;
        let x2 = x0 + 6.0 * amp;
        let x3 = x0 - 34.0 * amp;
        if v < 0.42 {
            return mix(x0, x1, v / 0.42);
        } else if v < 0.56 {
            return mix(x1, x2, (v - 0.42) / 0.14);
        }
        return mix(x2, x3, (v - 0.56) / 0.44);
    }
    let x0 = -118.0 + shift;
    let x1 = x0 - 16.0 * amp;
    let x2 = x0 + 12.0 * amp;
    let x3 = x0 - 34.0 * amp;
    let x4 = x0 - 6.0 * amp;
    let x5 = x0 - 40.0 * amp;
    if v < 0.255 {
        return mix(x0, x1, v / 0.255);
    } else if v < 0.311 {
        return mix(x1, x2, (v - 0.255) / 0.056);
    } else if v < 0.622 {
        return mix(x2, x3, (v - 0.311) / 0.311);
    } else if v < 0.700 {
        return mix(x3, x4, (v - 0.622) / 0.078);
    }
    return mix(x4, x5, (v - 0.700) / 0.300);
}

// Distance to the zigzag polyline in right-anchored isotropic coordinates.
fn sd_cutout_zigzag(q: vec2f, h: f32, shift: f32, low_card: bool, amp: f32) -> f32 {
    if low_card {
        let x0 = -118.0 + shift;
        let p0 = vec2f(x0, 0.0);
        let p1 = vec2f(x0 - 24.0 * amp, h * 0.42);
        let p2 = vec2f(x0 + 6.0 * amp, h * 0.56);
        let p3 = vec2f(x0 - 34.0 * amp, h);
        return min(min(sd_seg(q, p0, p1), sd_seg(q, p1, p2)), sd_seg(q, p2, p3));
    }
    let x0 = -118.0 + shift;
    let p0 = vec2f(x0, 0.0);
    let p1 = vec2f(x0 - 16.0 * amp, h * 0.255);
    let p2 = vec2f(x0 + 12.0 * amp, h * 0.311);
    let p3 = vec2f(x0 - 34.0 * amp, h * 0.622);
    let p4 = vec2f(x0 - 6.0 * amp, h * 0.700);
    let p5 = vec2f(x0 - 40.0 * amp, h);
    let d0 = sd_seg(q, p0, p1);
    let d1 = sd_seg(q, p1, p2);
    let d2 = sd_seg(q, p2, p3);
    let d3 = sd_seg(q, p3, p4);
    let d4 = sd_seg(q, p4, p5);
    return min(min(min(d0, d1), min(d2, d3)), d4);
}

// Procedural "All-Out Cutout" (Persona 5 x Milotic) background with its 5 animations:
// 1. Cutout Snap-In & zigzag trace on card entrance (alpha < 1.0)
// 2. Paper-lift ink shadow shift + +15deg diamond snap on focus/hover (focus_t)
// 3. All-Out Slash mint/accent sweep on activation (slash_t > 0)
// 4. Zigzag glint pulse on focus change / volume / track updates (glint_t)
// 5. Compact corner wedge expansion on square session buttons (size.x < size.y * 1.45)
// vignette_mode: 0.0 = standard, 1.0 = volume/OSD right-readout protection, 2.0 = notif top-right protection.
fn apply_all_out_cutout(
    dst: vec4f,
    p: vec2f,
    size: vec2f,
    inset: f32,
    s: f32,
    scale: f32,
    fill_cov: f32,
    alpha: f32,
    base_ink: vec3f,
    accent: vec3f,
    focus_t: f32,
    glint_t: f32,
    slash_t: f32,
    danger_stripes: f32,
    vignette_mode: f32,
    card_seed: f32,
) -> vec4f {
    if fill_cov <= 0.001 || alpha <= 0.001 {
        return dst;
    }
    let ink = vec3f(3.0 / 255.0, 11.0 / 255.0, 23.0 / 255.0);
    let inner_w = max(size.x - 2.0 * inset, 1.0);
    let inner_h = max(size.y - 2.0 * inset, 1.0);
    let left_x = inset + (size.y - inset - p.y) * LEAN;
    let right_x = size.x - inset - (p.y - inset) * LEAN;
    let u_local = clamp((p.x - left_x) / max(right_x - left_x, 1.0), 0.0, 1.0);
    let v_local = clamp((p.y - inset) / inner_h, 0.0, 1.0);

    // Role-tinted shard colors matching the All-Out Cutout mockup punch (slightly calmer on notifications)
    let color_k = select(1.0, 0.68, vignette_mode > 1.5);
    let shard2 = mix(base_ink, accent, 0.085 * color_k);
    let shard1 = mix(base_ink, accent, 0.165 * color_k);

    // 5. Compact square cards (Lock, Restart, Power): crisp corner wedge + optional 31deg stripes
    if inner_w < inner_h * 1.45 {
        let expand = 1.0 + 0.35 * focus_t;
        let corner = (u_local + v_local) - (1.28 / expand);
        let d_w = -corner * inner_h * 0.5;
        var out = over(dst, shard1, cov_fill(d_w) * 0.94 * fill_cov * alpha);

        let d_edge = abs(d_w - 6.0 * s) - 2.0 * scale;
        out = over(out, accent, cov_fill(d_edge) * (0.28 + 0.16 * danger_stripes) * fill_cov * alpha);

        if danger_stripes > 0.5 {
            let lp = p / max(scale, 1.0);
            let phase = fract((lp.x + lp.y * TAN31) / 12.0);
            if phase < 0.34 {
                out = over(out, accent, cov_fill(d_w) * 0.24 * fill_cov * alpha);
            }
        }
        return out;
    }

    // Motion-invariant horizontal shift per card (never uses u.bounds.xy)
    let h = fract(sin(card_seed * 12.9898 + 1.234) * 43758.5453);
    // Right-anchored isotropic coordinate system (px divided by s)
    let unit = max(s, 0.5);
    let iso_h = inner_h / unit;
    let iso_w = inner_w / unit;
    // Place the zigzag cutout proportionally further left on wide/metric cards
    // while keeping compact network tiles, OSD labels, and notification text bodies fully clear.
    let low_card = iso_h < 105.0;
    var amp = 1.0;
    var max_cut = min(iso_w * 0.48, 250.0);
    if vignette_mode > 1.5 {
        // Notifications: bring the zigzag cleanly into the right third (~68-72%)
        max_cut = min(iso_w * 0.30, 130.0);
        amp = 0.78;
    } else if vignette_mode > 0.5 && iso_w < 540.0 {
        // OSD Volume: sit cleanly between 'SORTIE · CASQUE' and '64 %'
        max_cut = min(iso_w * 0.22, 100.0);
        amp = 0.62;
    } else if iso_w > 560.0 {
        // Launcher / Openvide / Media / wide Volume strip
        max_cut = min(iso_w * 0.42, 315.0);
    } else if low_card && iso_w < 460.0 {
        // Compact network tiles (Ethernet / Wi-Fi): keep 'Connecté · 1 Gbit/s' completely clear
        max_cut = min(iso_w * 0.17, 58.0);
        amp = 0.50;
    } else if low_card {
        max_cut = min(iso_w * 0.34, 165.0);
    }
    let shift = (h - 0.5) * 20.0 * amp + (158.0 - max_cut);

    // Entrance snap-in delayed onto the upper half of the eased entrance curve (0.50 -> 0.999)
    // with a gentler power curve so the shard slam and blade trace unfold crisply after the card appears.
    let entering = alpha < 0.999;
    let t_raw = select(1.0, smoothstep(0.50, 0.999, alpha), entering);
    let t_in = pow(t_raw, 1.35);
    let enter_slide = (1.0 - t_in) * (1.0 - t_in) * 148.0;
    let q = vec2f((p.x - right_x) / unit - enter_slide, (p.y - inset) / unit);

    // Local calm mask for Volume/OSD readouts and Notification top-right timestamps
    var calm = 1.0;
    if vignette_mode > 1.5 {
        let top_right = smoothstep(0.50, 0.95, u_local) * (1.0 - smoothstep(0.0, 0.38, v_local));
        calm = 1.0 - 0.78 * top_right;
    } else if vignette_mode > 0.5 {
        let right_readout = smoothstep(0.72, 0.96, u_local);
        calm = 1.0 - 0.68 * right_readout;
    }

    let zx = cutout_zigzag_x(v_local, shift, low_card, amp);
    let enter_lift = select(0.0, (1.0 - t_in) * 12.0, entering);
    let ink_shift = mix(13.0, 22.0, clamp(focus_t, 0.0, 1.0)) + enter_lift;

    // 1. Bold Persona 5 paper-lift dark ink shadow behind the torn zigzag
    let d_ink = (zx - ink_shift) - q.x;
    var out = over(dst, ink, cov_fill(d_ink * unit) * 0.94 * calm * fill_cov * alpha);

    // 2. Main torn shard (shard2)
    let d_main = zx - q.x;
    out = over(out, shard2, cov_fill(d_main * unit) * 0.96 * calm * fill_cov * alpha);

    // 3. Secondary angular facet cutting across the right flank (shard1)
    let fx = mix(-56.0 + shift * 0.65, -92.0 + shift * 0.65, v_local) - abs(v_local - 0.52) * 18.0 * amp;
    let d_facet = fx - q.x;
    out = over(out, shard1, cov_fill(d_facet * unit) * 0.90 * calm * fill_cov * alpha);

    // 4. Subtle bottom-right corner dark ink wedge (q.y grows downward -> true bottom-right corner)
    let wedge_shift = mix(0.0, -7.0, clamp(glint_t * (1.0 - glint_t) * 4.0, 0.0, 1.0));
    let wx = 42.0 + wedge_shift - q.y * 0.65;
    let d_wedge = wx - q.x;
    out = over(out, ink, cov_fill(d_wedge * unit) * 0.58 * calm * fill_cov * alpha);

    let ax = 66.0 + wedge_shift - q.y * 0.65;
    let d_acc_w = ax - q.x;
    out = over(out, accent, cov_fill(d_acc_w * unit) * (0.10 + 0.08 * focus_t) * color_k * calm * fill_cov * alpha);

    // 5. Isotropic Persona 5 diamond cutout in bottom-right (tall cards only, snaps +15deg on focus)
    if iso_h >= 120.0 && vignette_mode < 0.5 {
        let d_center = vec2f(-26.0, iso_h * 0.82);
        let rel = q - d_center;
        let ang = mix(0.0, 0.2618, clamp(focus_t, 0.0, 1.0)) + select(0.0, (1.0 - t_in) * 0.45, entering);
        let ca = cos(ang);
        let sa = sin(ang);
        let rr = vec2f(rel.x * ca - rel.y * sa, rel.x * sa + rel.y * ca);
        let dia_r = clamp(iso_h * 0.11, 10.0, 18.0);
        let d_dia = (abs(rr.x) / 1.15 + abs(rr.y)) - dia_r;
        out = over(out, ink, cov_fill(d_dia * unit) * 0.78 * calm * fill_cov * alpha);
        out = over(out, accent, cov_stroke(d_dia * unit, 2.0 * scale) * (0.30 + 0.36 * focus_t) * calm * fill_cov * alpha);
    }

    // 6. Double-inked razor accent polyline along the zigzag + entrance blade trace + glint pulse
    let d_zig = sd_cutout_zigzag(q, iso_h, shift, low_card, amp) * unit;
    let zig_w = mix(2.4, 3.4, clamp(focus_t, 0.0, 1.0)) * scale;
    let trace_mask = select(1.0, smoothstep(v_local - 0.14, v_local + 0.02, t_in * 1.16), entering);
    let enter_flash = select(0.0, 1.0 - smoothstep(0.65, 0.995, t_in), entering);
    let zig_rgb = mix(accent, vec3f(1.0), enter_flash * 0.85);
    out = over(
        out,
        zig_rgb,
        cov_fill(d_zig - zig_w * 0.5) * (0.42 + 0.34 * focus_t + 0.32 * enter_flash) * color_k * trace_mask * calm * fill_cov * alpha,
    );

    // Bright white blade tip descending the zigzag during card entrance
    if entering && t_in > 0.01 && t_in < 0.995 {
        let tip = t_in * 1.12 - 0.06;
        let tip_band = max(0.0, 1.0 - abs(v_local - tip) / 0.28);
        out = over(out, vec3f(1.0), cov_fill(d_zig - zig_w * 1.1) * tip_band * 0.95 * fill_cov * alpha);
    }

    // Travelling white glint down the zigzag on focus change / volume / track update
    if glint_t > 0.001 && glint_t < 0.999 {
        let g_slow = pow(glint_t, 1.25);
        let head = g_slow * 1.20 - 0.10;
        let band = max(0.0, 1.0 - abs(v_local - head) / 0.26);
        let fade = 1.0 - g_slow * 0.78;
        out = over(out, vec3f(1.0), cov_fill(d_zig - zig_w * 0.90) * band * fade * 0.95 * fill_cov * alpha);
    }

    // 7. All-Out Slash sweep on validation/activation (mint #73F9BC or danger coral)
    if slash_t > 0.001 && slash_t < 0.999 {
        let slash_x = mix(40.0, -iso_w * 1.05, slash_t);
        let sw = iso_w * (0.24 + 0.22 * slash_t);
        let sl_skew = (q.y - iso_h * 0.5) * 0.35;
        let d_sl = abs((q.x + sl_skew) - slash_x) - sw * 0.5;
        let sl_fade = (1.0 - slash_t) * 0.65;
        out = over(out, accent, cov_fill(d_sl * unit) * sl_fade * fill_cov * alpha);
    }

    // Optional 31deg diagonal stripes on urgent notifications / danger cards (right edge only)
    if danger_stripes > 0.5 {
        let lp = p / max(scale, 1.0);
        let phase = fract((lp.x + lp.y * TAN31) / 13.0);
        if phase < 0.34 {
            let s_mask = smoothstep(0.72, 0.98, u_local) * calm;
            out = over(out, accent, s_mask * 0.08 * fill_cov * alpha);
        }
    }

    return out;
}

// Piecewise-linear horizontal torn-paper zigzag Y coordinate (un-skewed isotropic units)
// for WorkspaceCard (kind == 0), sweeping diagonally from left (yL) to right (yR).
fn ws_zigzag_y(qx: f32, yL: f32, yR: f32) -> f32 {
    if qx < 78.0 {
        return mix(yL, yL - 12.0, clamp(qx / 78.0, 0.0, 1.0));
    } else if qx < 96.0 {
        return mix(yL - 12.0, yL + 10.0, (qx - 78.0) / 18.0);
    } else if qx < 178.0 {
        return mix(yL + 10.0, yL - 22.0, (qx - 96.0) / 82.0);
    } else if qx < 200.0 {
        return mix(yL - 22.0, yL + 2.0, (qx - 178.0) / 22.0);
    } else if qx < 274.0 {
        return mix(yL + 2.0, yR + 8.0, (qx - 200.0) / 74.0);
    } else if qx < 296.0 {
        return mix(yR + 8.0, yR - 14.0, (qx - 274.0) / 22.0);
    }
    return mix(yR - 14.0, yR - 20.0, clamp((qx - 296.0) / 74.0, 0.0, 1.0));
}

fn sd_ws_zigzag(q: vec2f, yL: f32, yR: f32) -> f32 {
    let p0 = vec2f(0.0, yL);
    let p1 = vec2f(78.0, yL - 12.0);
    let p2 = vec2f(96.0, yL + 10.0);
    let p3 = vec2f(178.0, yL - 22.0);
    let p4 = vec2f(200.0, yL + 2.0);
    let p5 = vec2f(274.0, yR + 8.0);
    let p6 = vec2f(296.0, yR - 14.0);
    let p7 = vec2f(370.0, yR - 20.0);
    var d = sd_seg(q, p0, p1);
    d = min(d, sd_seg(q, p1, p2));
    d = min(d, sd_seg(q, p2, p3));
    d = min(d, sd_seg(q, p3, p4));
    d = min(d, sd_seg(q, p4, p5));
    d = min(d, sd_seg(q, p5, p6));
    d = min(d, sd_seg(q, p6, p7));
    return d;
}

@fragment fn fragment(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let alpha = u.metrics.w;
    if alpha <= 0.0 {
        return vec4f(0.0);
    }
    let p = pos.xy - u.bounds.xy;
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let inset = u.metrics.y;
    let line = u.metrics.z;
    let scale = u.color.w;
    let tint = u.color.rgb;
    let border = u.pose.x;
    let slice_t = u.pose.y;
    let edge_t = u.pose.z;
    let brightness = u.pose.w;
    let kind = i32(u.mode.x + 0.5);
    let lit = u.mode.y;
    let is_active = u.mode.w;

    let d = sd_para(p, size, inset);
    var out = vec4f(0.0);

    let ink = vec3f(3.0 / 255.0, 11.0 / 255.0, 23.0 / 255.0);
    let shadow_sys = vec3f(2.0 / 255.0, 9.0 / 255.0, 20.0 / 255.0);
    let cyan = vec3f(69.0 / 255.0, 250.0 / 255.0, 1.0);

    if kind == 0 {
        // Unified WorkspaceCard: shadows + 2px ink halo + dark fill + GPU cast.png portrait
        // masked by analytic SDF + ACTIF badge + 2px/4px border + slice sheen + drawEdge + 31deg marks.
        let half_line = line * 0.5;
        if border > 0.01 {
            let far = 8.5 * s;
            let d_far = sd_para(p - vec2f(-far, far), size, inset) - half_line;
            out = over(out, ink, cov_fill(d_far) * alpha * border);

            let echo = 6.2 * s;
            let d_echo = sd_para(p - vec2f(-echo, echo), size, inset) - half_line;
            out = over(out, cyan, cov_fill(d_echo) * alpha * border);
        }
        if border < 0.99 {
            let idle_d = 4.8 * s;
            let d_idle = sd_para(p - vec2f(-idle_d, idle_d), size, inset) - half_line;
            out = over(out, ink, cov_fill(d_idle) * alpha * (1.0 - border));
        }

        let d_halo = d - (half_line + 2.0 * scale);
        out = over(out, ink, cov_fill(d_halo) * alpha);

        let fill_cov = cov_fill(d);
        let fill_rgb = vec3f(8.0 / 255.0, 22.0 / 255.0, 35.0 / 255.0);
        out = over(out, fill_rgb, fill_cov * alpha);

        // Isotropic 1:1 GPU-sampled cast.png portrait (zero squashing) masked by analytic SDF fill_cov
        let inner_h = max(size.y - 2.0 * inset, 1.0);
        let lean_inner = inner_h * LEAN;
        let visible_w = max(size.x - 2.0 * inset - lean_inner, 1.0);
        let art_h = inner_h * 0.79;
        let v = (p.y - inset) / max(art_h, 1.0);
        if fill_cov > 0.001 && v >= 0.0 && v <= 1.0 {
            let slot = u.extra.x;
            let zoom_f = 1.0 + 0.055 * u.extra.y;
            let filt = u.extra.z;
            let unskew_w = visible_w + art_h * LEAN;
            let x_mid = inset + (inner_h - art_h * 0.5) * LEAN + visible_w * 0.5;
            let u_norm = (p.x - (x_mid - unskew_w * 0.5)) / max(unskew_w, 1.0);

            let dims = vec2f(textureDimensions(cast_tex));
            let slice_w = dims.x / 5.0;
            let tex_per_px = slice_w / max(unskew_w, 1.0);
            let slice_h = min(art_h * tex_per_px, dims.y);
            let y_off = (dims.y - slice_h) * 0.13;

            let tex_u = (slot + clamp(0.5 + (u_norm - 0.5) / zoom_f, 0.0, 1.0)) / 5.0;
            let tex_v = clamp((y_off + slice_h * (0.28 + (v - 0.28) / zoom_f)) / dims.y, 0.0, 1.0);
            let raw = textureSampleLevel(cast_tex, linear_clamp, vec2f(tex_u, tex_v), 0.0).rgb;

            let gray = dot(raw, vec3f(0.2126, 0.7152, 0.0722));
            let sat = mix(vec3f(gray), raw, 0.58 + 0.46 * filt);
            let lit_rgb = sat * (0.76 + 0.26 * filt);

            let left = inset + (size.y - inset - p.y) * LEAN;
            let right = size.x - inset - (p.y - inset) * LEAN;
            let local = clamp((p.x - left) / max(right - left, 1.0), 0.0, 1.0);
            let top_scrim = clamp(1.0 - (local + v * 1.15) * 0.5 / 0.36, 0.0, 1.0) * 0.52;
            let bot_scrim = smoothstep(0.56, 0.96, v) * 0.72;
            let scrim_rgb = vec3f(3.0 / 255.0, 11.0 / 255.0, 23.0 / 255.0);
            let portrait = mix(lit_rgb, scrim_rgb, max(top_scrim, bot_scrim));
            out = over(out, portrait, fill_cov * alpha);
        }

        // All-Out Cutout lower panel: double-inked zigzag tear, faceted shards, bottom-right wedge + hollow diamond,
        // entrance trace and focus lightning (éclair) animation along the zigzag seam.
        if fill_cov > 0.001 {
            let unit = max(s, 0.5);
            let iso_h = inner_h / unit;
            let iso_w = visible_w / unit;
            let q = vec2f((p.x - inset) / unit, (p.y - inset) / unit);

            // Subtle dark ink bevel behind top-left workspace number
            let d_bevel = (q.x + q.y * 0.72) - 184.0;
            out = over(out, ink, cov_fill(d_bevel * unit) * 0.44 * fill_cov * alpha);

            // Deterministic per-card zigzag vertical offset
            let card_seed = u.extra.w;
            let h_seed = fract(sin(card_seed * 12.9898 + 1.234) * 43758.5453);
            let dy = (h_seed - 0.5) * 14.0;
            let yL = iso_h * 0.756 + dy;
            let yR = iso_h * 0.692 + dy;

            let entering = alpha < 0.999;
            let t_in = select(1.0, pow(smoothstep(0.50, 0.999, alpha), 1.3), entering);

            // 1. Paper-lift double-ink shadow behind the torn zigzag
            let ink_dx = mix(-4.0, -10.0, border);
            let ink_dy = mix(-11.0, -16.0, border);
            let d_ink = (ws_zigzag_y(q.x - ink_dx, yL, yR) + ink_dy) - q.y;
            out = over(out, ink, cov_fill(d_ink * unit) * 0.94 * fill_cov * alpha);

            // 2. Main dark surface below the zigzag
            let zy = ws_zigzag_y(q.x, yL, yR);
            let d_main = zy - q.y;
            let lower_cov = cov_fill(d_main * unit);
            let base_low = vec3f(8.0 / 255.0, 22.0 / 255.0, 35.0 / 255.0);
            out = over(out, base_low, lower_cov * 0.98 * fill_cov * alpha);

            // 3. Secondary angular shards (#0E2338 & #163652) on the right half (left stays calm for window titles)
            let v_low = clamp((q.y - yR) / max(iso_h - yR, 1.0), 0.0, 1.0);
            let s2_x = mix(204.0, 166.0, v_low) - abs(v_low - 0.55) * 14.0;
            let d_s2 = max(d_main, s2_x - q.x);
            let shard2 = vec3f(14.0 / 255.0, 35.0 / 255.0, 56.0 / 255.0);
            out = over(out, shard2, cov_fill(d_s2 * unit) * 0.96 * fill_cov * alpha);

            let s1_x = mix(252.0, 214.0, v_low) - abs(v_low - 0.45) * 16.0;
            let d_s1 = max(d_main, s1_x - q.x);
            let shard1 = vec3f(22.0 / 255.0, 54.0 / 255.0, 82.0 / 255.0);
            out = over(out, shard1, cov_fill(d_s1 * unit) * 0.96 * fill_cov * alpha);

            // 4. Bottom-right dark ink wedge + subtle accent wedge (100% inside visible skewed corner)
            let wedge_pulse = select(0.0, -7.0 * clamp(edge_t * (1.0 - edge_t) * 4.0, 0.0, 1.0), edge_t > 0.001 && edge_t < 0.999);
            let right_iso = (size.x - inset - (p.y - inset) * LEAN - inset) / unit;
            let qr_x = q.x - right_iso;
            let qr_y = iso_h - q.y;
            let d_w_ink = max(d_main, -(qr_x + (96.0 + wedge_pulse) - qr_y * 1.12));
            out = over(out, ink, cov_fill(d_w_ink * unit) * 0.92 * fill_cov * alpha);

            let d_w_acc = max(d_main, -(qr_x + (58.0 + wedge_pulse) - qr_y * 1.12));
            out = over(out, tint, cov_fill(d_w_acc * unit) * (0.14 + 0.16 * border) * fill_cov * alpha);

            // 5. Isotropic hollow rotated Persona 5 diamond in bottom-right corner
            let d_center = vec2f(iso_w - 36.0, iso_h - 46.0);
            let rel = q - d_center;
            let ang = mix(0.0, 0.2618, border) + select(0.0, (1.0 - t_in) * 0.45, entering);
            let ca = cos(ang);
            let sa = sin(ang);
            let rr = vec2f(rel.x * ca - rel.y * sa, rel.x * sa + rel.y * ca);
            let dia_r = mix(13.0, 14.6, border);
            let d_dia = (abs(rr.x) / 1.12 + abs(rr.y)) - dia_r;
            out = over(out, ink, cov_fill(d_dia * unit) * 0.88 * lower_cov * fill_cov * alpha);
            out = over(out, tint, cov_stroke(d_dia * unit, 2.2 * scale) * (0.52 + 0.40 * border) * lower_cov * fill_cov * alpha);

            // 6. Crisp zigzag accent edge + entrance blade trace + lightning (éclair) sweep on focus change
            let d_zig = sd_ws_zigzag(q, yL, yR) * unit;
            let zig_w = mix(2.2, 3.2, border) * scale;
            let u_zig = clamp(q.x / max(iso_w + 30.0, 1.0), 0.0, 1.0);
            let trace_mask = select(1.0, smoothstep(u_zig - 0.14, u_zig + 0.02, t_in * 1.16), entering);
            let enter_flash = select(0.0, 1.0 - smoothstep(0.65, 0.995, t_in), entering);
            let zig_rgb = mix(tint, vec3f(1.0), enter_flash * 0.85);
            out = over(
                out,
                zig_rgb,
                cov_fill(d_zig - zig_w * 0.5) * (0.54 + 0.42 * border + 0.30 * enter_flash) * trace_mask * fill_cov * alpha,
            );

            // Entrance white lightning tip tracing across the zigzag
            if entering && t_in > 0.01 && t_in < 0.995 {
                let tip = t_in * 1.14 - 0.07;
                let tip_band = max(0.0, 1.0 - abs(u_zig - tip) / 0.24);
                out = over(out, cyan, cov_fill(d_zig - zig_w * 2.6) * tip_band * 0.55 * fill_cov * alpha);
                out = over(out, vec3f(1.0), cov_fill(d_zig - zig_w * 1.15) * tip_band * 0.98 * fill_cov * alpha);
            }

            // Focus lightning (éclair) travelling rapidly across the zigzag tear
            if edge_t > 0.001 && edge_t < 0.999 {
                let g_t = pow(edge_t, 1.15);
                let head = g_t * 1.24 - 0.12;
                let band = max(0.0, 1.0 - abs(u_zig - head) / 0.24);
                let fade = 1.0 - g_t * 0.72;
                out = over(out, cyan, cov_fill(d_zig - zig_w * 2.8) * band * fade * 0.65 * fill_cov * alpha);
                out = over(out, vec3f(1.0), cov_fill(d_zig - zig_w * 1.15) * band * fade * 0.98 * fill_cov * alpha);
            }
        }

        // Active badge flush-right inside the -7deg card (with crisp ink breathing margin on focus)
        if is_active > 0.5 {
            let b_pad = (4.0 + 4.0 * border) * s;
            let b_top = inset + 24.0 * s + b_pad;
            let b_h = 30.0 * s;
            let b_w = 82.0 * s;
            let right_at_y = size.x - inset - (p.y - inset) * LEAN - b_pad;
            let dl = ((right_at_y - b_w) - p.x) * COS7;
            let dr = (p.x - right_at_y) * COS7;
            let dt = b_top - p.y;
            let db = p.y - (b_top + b_h);
            let d_badge = max(max(dl, dr), max(dt, db));
            out = over(out, cyan, cov_fill(d_badge) * fill_cov * alpha);
        }

        // Crisp analytic 2px / 4px border
        out = over(out, tint, cov_stroke(d, line) * alpha);

        // Diagonal slice sheen
        if slice_t > 0.0 && slice_t < 1.0 && fill_cov > 0.0 {
            let skew = size.y * TAN20;
            let center_x = size.x * (2.6 * slice_t - 0.8) - skew * 0.5;
            let extent = (size.x + skew) * 0.1;
            let nx = 0.9396926;
            let ny = 0.3420201;
            let dist = abs((p.x - center_x) * nx + p.y * ny);
            let sheen_a = max(0.0, 1.0 - dist / max(extent, 1.0)) * (122.0 / 255.0);
            let sheen_rgb = vec3f(209.0 / 255.0, 1.0, 1.0);
            out = over(out, sheen_rgb, sheen_a * fill_cov * alpha);
        }

        // Top-edge white glint
        if edge_t > 0.0 && edge_t < 1.0 {
            let lean = size.y * LEAN;
            let span = size.x - lean - 2.0 * inset;
            let ex0 = lean + inset + span * edge_t * 0.38 * 1.42;
            let ew = span * 0.38;
            if p.x >= ex0 && p.x <= min(size.x - inset, ex0 + ew) {
                let ey = abs(p.y - inset) - half_line;
                let y_cov = cov_fill(ey);
                let t = (p.x - ex0) / max(ew, 1.0);
                let tri = 1.0 - abs(2.0 * t - 1.0);
                out = over(out, vec3f(1.0), tri * y_cov * brightness * alpha);
            }
        }

        // 3 oblique 31deg speed marks on focused card
        if border > 0.01 {
            let band_w = 64.0 * s;
            let band_h = 9.6 * s;
            let top_y = inset - half_line - 2.0 * s;
            let origin = vec2f(size.x - inset - 20.0 * s - band_w, top_y);
            let mp = p - origin;
            let d_sh = sd_speed_marks(mp - vec2f(2.0 * s, 2.0 * s), band_w, band_h);
            out = over(out, ink, cov_fill(d_sh) * alpha * border);
            let d_mk = sd_speed_marks(mp, band_w, band_h);
            out = over(out, tint, cov_fill(d_mk) * alpha * border);
        }
    } else if kind == 2 {
        // Metric tile: drop shadow, solid #081623f5 fill, subtle grid lines, 135deg gradient border, 31deg speed marks.
        let sh = 0.0024 * 1920.0 * s;
        let d_sh = sd_para(p - vec2f(-sh, sh), size, inset);
        out = over(out, shadow_sys, cov_fill(d_sh) * alpha);

        let base = vec3f(8.0, 22.0, 35.0) / 255.0;
        let fill_cov = cov_fill(d);
        out = over(out, base, fill_cov * 0.96 * alpha);
        let metric_seed = tint.r * 3.1 + tint.g * 5.7 + tint.b * 7.3;
        out = apply_all_out_cutout(out, p, size, inset, s, scale, fill_cov, alpha, base, tint, 0.0, edge_t, 0.0, 0.0, 0.0, metric_seed);

        if fill_cov > 0.0 && p.x >= 44.0 * s && p.x <= size.x - 44.0 * s {
            for (var n = 0; n <= 4; n = n + 1) {
                let gy = size.y * (0.36 + f32(n) * 0.10);
                let g_cov = cov_fill(abs(p.y - gy) - 0.5);
                if g_cov > 0.0 {
                    out = over(out, tint, g_cov * 0.16 * fill_cov * alpha);
                }
            }
        }

        let end_pt = vec2f(size.x * 0.65, size.y * 0.65);
        let gt = clamp(dot(p, end_pt) / max(dot(end_pt, end_pt), 1.0), 0.0, 1.0);
        let rim_rgb = mix(tint, vec3f(66.0 / 255.0, 89.0 / 255.0, 118.0 / 255.0), gt);
        out = over(out, rim_rgb, cov_stroke(d, 2.0 * scale) * alpha);

        let band_w = min(66.0 * s, size.x * 0.48);
        let band_h = 8.0 * s;
        let marks_y = inset - scale - 2.0 * s;
        let origin = vec2f(size.x - inset - 20.0 * s - band_w, marks_y);
        let d_mk = sd_speed_marks(p - origin, band_w, band_h);
        out = over(out, tint, cov_fill(d_mk) * alpha);
    } else if kind == 3 {
        // Strip tile: drop shadow, solid #081623f5 fill, 2px #7192ab border, 2px top accent rule.
        let sh = 0.0022 * 1920.0 * s;
        let d_sh = sd_para(p - vec2f(-sh, sh), size, inset);
        out = over(out, shadow_sys, cov_fill(d_sh) * alpha);
        let volume = line > 2.5 * s;
        if volume {
            let echo = sd_para(p - vec2f(-6.0, 6.0) * s, size, inset);
            out = over(out, tint, cov_stroke(echo, 2.0 * s) * 0.55 * alpha);
        }

        let fill_rgb = vec3f(8.0, 22.0, 35.0) / 255.0;
        let fill_cov = cov_fill(d);
        out = over(out, fill_rgb, fill_cov * 0.96 * alpha);
        let strip_seed = round(size.x / max(s, 1.0) * 0.1) * 0.073 + tint.r * 2.3 + is_active * 4.1;
        out = apply_all_out_cutout(
            out,
            p,
            size,
            inset,
            s,
            scale,
            fill_cov,
            alpha,
            fill_rgb,
            tint,
            select(0.0, 0.32, volume || is_active > 0.5),
            max(edge_t, slice_t),
            0.0,
            0.0,
            select(0.0, 1.0, volume),
            strip_seed,
        );

        let rim = vec3f(113.0 / 255.0, 146.0 / 255.0, 171.0 / 255.0);
        out = over(out, select(rim, tint, volume), cov_stroke(d, select(2.0 * scale, line, volume)) * alpha);

        let left = inset + (size.y - 2.0 * inset) * LEAN;
        let right = size.x - inset;
        let top_x = cov_fill(max(left - p.x, p.x - right));
        let top_y = cov_fill(abs(p.y - inset) - 1.0 * scale);
        out = over(out, tint, top_x * top_y * alpha);
        if is_active > 0.5 {
            let dx = p.x - inset - (size.y - inset - p.y) * LEAN;
            out = over(out, tint, cov_fill(abs(dx) - 2.0 * s) * cov_fill(d) * alpha);
        }
        let band_w = min(66.0 * s, size.x * 0.48);
        let band_h = 8.0 * s;
        let marks_y = inset - scale - 2.0 * s;
        let origin = vec2f(size.x - inset - 20.0 * s - band_w, marks_y);
        let d_mk = sd_speed_marks(p - origin, band_w, band_h);
        out = over(out, tint, cov_fill(d_mk) * alpha);

    } else if kind == 4 {
        // Power button: drop shadow, warm dark/lit fill, 2px #944b4c border, 2px #ff887f top rule.
        let sh = 0.0022 * 1920.0 * s;
        let d_sh = sd_para(p - vec2f(-sh, sh), size, inset);
        out = over(out, shadow_sys, cov_fill(d_sh) * alpha);

        let rest_rgb = vec3f(41.0 / 255.0, 25.0 / 255.0, 36.0 / 255.0);
        let hot_rgb = vec3f(1.0, 136.0 / 255.0, 127.0 / 255.0);
        let fill_rgb = mix(rest_rgb, hot_rgb, lit);
        let fill_a = mix(250.0 / 255.0, 1.0, lit);
        let fill_cov = cov_fill(d);
        out = over(out, fill_rgb, fill_cov * fill_a * alpha);
        if lit < 0.85 {
            out = apply_all_out_cutout(
                out,
                p,
                size,
                inset,
                s,
                scale,
                fill_cov,
                alpha * (1.0 - lit),
                rest_rgb,
                hot_rgb,
                lit,
                0.0,
                0.0,
                1.0,
                0.0,
                9.2,
            );
        }

        let rim = vec3f(148.0 / 255.0, 75.0 / 255.0, 76.0 / 255.0);
        out = over(out, rim, cov_stroke(d, 2.0 * scale) * alpha);

        let left = inset + (size.y - 2.0 * inset) * LEAN;
        let right = size.x - inset;
        let top_x = cov_fill(max(left - p.x, p.x - right));
        let top_y = cov_fill(abs(p.y - inset) - 1.0 * scale);
        out = over(out, hot_rgb, top_x * top_y * alpha);
        let band_w = min(66.0 * s, size.x * 0.48);
        let band_h = 8.0 * s;
        let marks_y = inset - scale - 2.0 * s;
        let origin = vec2f(size.x - inset - 20.0 * s - band_w, marks_y);
        let d_mk = sd_speed_marks(p - origin, band_w, band_h);
        out = over(out, tint, cov_fill(d_mk) * alpha);

    } else if kind == 5 {
        // LauncherCard: -7deg card with double ink outline, offset shadow, cyan/green echo,
        // cardSlice/activateSlash sheen, drawEdge top glint, and 31deg speed marks.
        let half_line = line * 0.5;
        let selected = is_active > 0.5;
        let activating = lit > 0.5;
        let green = vec3f(115.0 / 255.0, 249.0 / 255.0, 188.0 / 255.0);
        let accent_rgb = select(cyan, green, activating);

        if selected || activating {
            let far = 7.0 * s;
            let d_far = sd_para(p - vec2f(-far, far), size, inset) - half_line;
            out = over(out, ink, cov_fill(d_far) * alpha);

            let echo = 4.0 * s;
            let d_echo = sd_para(p - vec2f(-echo, echo), size, inset) - half_line;
            out = over(out, accent_rgb, cov_fill(d_echo) * alpha);
        } else {
            let sh = 5.0 * s;
            let d_sh = sd_para(p - vec2f(-sh, sh), size, inset) - half_line;
            out = over(out, ink, cov_fill(d_sh) * alpha);
        }

        let d_halo = d - (half_line + 2.0 * scale);
        out = over(out, ink, cov_fill(d_halo) * alpha);

        let fill_rgb = select(
            select(
                vec3f(8.0 / 255.0, 22.0 / 255.0, 35.0 / 255.0),
                vec3f(13.0 / 255.0, 37.0 / 255.0, 56.0 / 255.0),
                selected,
            ),
            vec3f(12.0 / 255.0, 43.0 / 255.0, 53.0 / 255.0),
            activating,
        );
        let fill_a = select(0.95, 0.98, selected || activating);
        let fill_cov = cov_fill(d);
        out = over(out, fill_rgb, fill_cov * fill_a * alpha);
        let launcher_seed = u.extra.x * 1.618034 + 0.37;
        out = apply_all_out_cutout(
            out,
            p,
            size,
            inset,
            s,
            scale,
            fill_cov,
            alpha,
            fill_rgb,
            select(tint, accent_rgb, selected || activating),
            select(0.0, 0.65, selected || activating),
            max(edge_t, select(slice_t, 0.0, activating)),
            select(0.0, slice_t, activating),
            0.0,
            0.0,
            launcher_seed,
        );

        if slice_t > 0.0 && slice_t < 1.0 && fill_cov > 0.0 {
            let skew = size.y * 0.364;
            let center_x = size.x * (1.55 * slice_t - 0.35) + skew * 0.5;
            let extent = size.x * 0.18;
            let nx = 0.9396926;
            let ny = 0.3420201;
            let dist = abs((p.x - center_x) * nx + p.y * ny);
            let band = max(0.0, 1.0 - dist / max(extent, 1.0));
            let fade = select(1.0 - 0.8 * slice_t, 1.0 - slice_t, activating);
            let sheen_rgb = select(
                mix(cyan, vec3f(238.0 / 255.0, 250.0 / 255.0, 1.0), band),
                mix(green, vec3f(238.0 / 255.0, 250.0 / 255.0, 1.0), band),
                activating,
            );
            let sheen_peak = select(0.30, 0.52, activating);
            out = over(out, sheen_rgb, band * sheen_peak * fade * fill_cov * alpha);
        }

        out = over(out, tint, cov_stroke(d, line) * alpha);

        if edge_t > 0.0 && edge_t < 1.0 {
            let lean = (size.y - 2.0 * inset) * LEAN;
            let span = size.x - lean - 2.0 * inset;
            let ew = span * 0.40;
            let ex0 = lean + inset + span * edge_t * 0.85;
            if p.x >= ex0 && p.x <= min(size.x - inset, ex0 + ew) {
                let ey = abs(p.y - inset) - half_line;
                let y_cov = cov_fill(ey);
                let t = (p.x - ex0) / max(ew, 1.0);
                let tri = 1.0 - abs(2.0 * t - 1.0);
                let peak = select(1.0 - (edge_t - 0.55) / 0.45, edge_t / 0.55, edge_t < 0.55);
                out = over(out, vec3f(1.0), tri * y_cov * peak * alpha);
            }
        }

        if selected || activating {
            let band_w = 66.0 * s;
            let band_h = 8.0 * s;
            let top_y = inset - half_line - 3.5 * s;
            let origin = vec2f(size.x - inset - 20.0 * s - band_w, top_y);
            let mp = p - origin;
            let d_sh = sd_speed_marks(mp - vec2f(2.0 * s, 2.0 * s), band_w, band_h);
            out = over(out, ink, cov_fill(d_sh) * alpha);
            let d_mk = sd_speed_marks(mp, band_w, band_h);
            out = over(out, accent_rgb, cov_fill(d_mk) * alpha);
        }
    } else if kind == 6 {
        // SkewPill: analytic SDF -7deg icon tile / tag pill / CTA button / reset button.
        if lit > 0.1 {
            let sh = lit * s;
            let d_sh = sd_para(p - vec2f(-sh, sh), size, inset);
            out = over(out, ink, cov_fill(d_sh) * alpha);
        }
        if u.pose.w > 0.001 {
            out = over(out, u.pose.xyz, cov_fill(d) * u.pose.w * alpha);
        }
        if line > 0.05 {
            out = over(out, tint, cov_stroke(d, line) * alpha);
        }
    } else if kind == 7 {
        // SearchRule: bottom 3px cyan rule + typing glint + 3 oblique 31deg speed marks.
        let rule_y = size.y - 6.0 * s - line;
        let d_rule = max(abs(p.y - (rule_y + line * 0.5)) - line * 0.5, max(-p.x, p.x - size.x));
        out = over(out, tint, cov_fill(d_rule) * alpha);

        if slice_t > 0.0 && slice_t < 1.0 {
            let gw = size.x * 0.36;
            let gx = slice_t * (size.x * 0.9);
            if p.x >= gx && p.x <= gx + gw {
                let t = (p.x - gx) / max(gw, 1.0);
                let tri = 1.0 - abs(2.0 * t - 1.0);
                out = over(out, vec3f(1.0), tri * (1.0 - slice_t) * 0.95 * cov_fill(d_rule) * alpha);
            }
        }

        let band_w = 72.0 * s;
        let band_h = 8.0 * s;
        let origin = vec2f(size.x - band_w, rule_y + line - 3.0 * s);
        let mp = p - origin;
        let d_sh = sd_speed_marks(mp - vec2f(2.0 * s, 2.0 * s), band_w, band_h);
        out = over(out, ink, cov_fill(d_sh) * alpha);
        let d_mk = sd_speed_marks(mp, band_w, band_h);
        out = over(out, tint, cov_fill(d_mk) * alpha);
    } else if kind == 19 {
        // LockRule: 3px tone rule + typing glint (searchTypeGlint) + PAM sweep (verifySweep)
        // + 3 oblique 31deg speed marks. extra.x = sweep progress (< 0 = none).
        let rule_y = size.y - 6.0 * s - line;
        let d_rule = max(abs(p.y - (rule_y + line * 0.5)) - line * 0.5, max(-p.x, p.x - size.x));
        let rule_cov = cov_fill(d_rule);
        out = over(out, tint, rule_cov * alpha);

        if slice_t > 0.0 && slice_t < 1.0 {
            let gw = size.x * 0.36;
            let gx = slice_t * gw * 1.9;
            let gt = (p.x - gx) / max(gw, 1.0);
            if gt >= 0.0 && gt <= 1.0 {
                let tri = 1.0 - abs(2.0 * gt - 1.0);
                out = over(out, vec3f(1.0), tri * (1.0 - slice_t) * 0.95 * rule_cov * alpha);
            }
        }

        let sweep = u.extra.x;
        if sweep >= 0.0 {
            let sw = size.x * 0.42;
            let sx = (-0.8 + 3.4 * sweep) * sw;
            let st = (p.x - sx) / max(sw, 1.0);
            if st >= 0.0 && st <= 1.0 {
                var srgb = vec3f(1.0);
                var sa = 0.0;
                if st < 0.3333 {
                    sa = st / 0.3333;
                } else if st < 0.6667 {
                    srgb = mix(vec3f(1.0), cyan, (st - 0.3333) / 0.3334);
                    sa = 1.0;
                } else {
                    srgb = cyan;
                    sa = 1.0 - (st - 0.6667) / 0.3333;
                }
                out = over(out, srgb, sa * rule_cov * alpha);
            }
        }

        let band_w = 72.0 * s;
        let band_h = 8.0 * s;
        let origin = vec2f(size.x - band_w, rule_y + line - 3.0 * s);
        let mp = p - origin;
        let d_sh = sd_speed_marks(mp - vec2f(2.0 * s, 2.0 * s), band_w, band_h);
        out = over(out, ink, cov_fill(d_sh) * alpha);
        let d_mk = sd_speed_marks(mp, band_w, band_h);
        out = over(out, tint, cov_fill(d_mk) * alpha);
    } else if kind == 20 {
        // LockPips: masked password glyphs, 11x18 parallelograms at -7deg with 2px ink shadow,
        // pipSlashIn on new glyphs (white -> cyan -> tone, +8/-7 px offset, scale 1.28 -> 1)
        // and the 3x28 caret. extra = (count, new_from, raw_t, caret_alpha), lit = eased t,
        // pose.rgb = caret color, tint = glyph color.
        let pip_w = 11.0 * s;
        let pip_h = 18.0 * s;
        let gap = 8.0 * s;
        let lean = pip_h * LEAN;
        let step = pip_w + gap;
        let count = i32(u.extra.x + 0.5);
        let new_from = i32(u.extra.y + 0.5);
        let raw_t = clamp(u.extra.z, 0.0, 1.0);
        let ease_t = clamp(lit, 0.0, 1.0);
        let caret_a = u.extra.w;
        let y0 = (size.y - pip_h) * 0.5;
        let max_vis = i32(max(floor((size.x - 10.0 * s) / step), 0.0));
        let shown = min(min(count, max_vis), 96);
        let box_size = vec2f(pip_w + lean, pip_h);
        for (var i = 0; i < shown; i = i + 1) {
            var off = vec2f(0.0);
            var sc = 1.0;
            var pa = 1.0;
            var prgb = tint;
            if i >= new_from && raw_t < 1.0 {
                let k = 1.0 - ease_t;
                off = vec2f(8.0 * s, -7.0 * s) * k;
                sc = 1.0 + 0.28 * k;
                if raw_t < 0.45 {
                    let f = ease_out3(raw_t / 0.45);
                    pa = f;
                    prgb = mix(vec3f(1.0), cyan, f);
                } else {
                    prgb = mix(cyan, tint, ease_out3((raw_t - 0.45) / 0.55));
                }
            }
            let center = vec2f(f32(i) * step, y0) + box_size * 0.5 + off;
            let q = (p - center) / sc + box_size * 0.5;
            let d_sh = sd_para(q - vec2f(2.0 * s, 2.0 * s), box_size, 0.0) * sc;
            out = over(out, ink, cov_fill(d_sh) * pa * alpha);
            let d_pip = sd_para(q, box_size, 0.0) * sc;
            out = over(out, prgb, cov_fill(d_pip) * pa * alpha);
        }
        if caret_a > 0.001 {
            let cx = f32(shown) * step + 2.0 * s;
            let ch = 28.0 * s;
            let cy = (size.y - ch) * 0.5;
            let d_c = max(max(cx - p.x, p.x - (cx + 3.0 * s)), max(cy - p.y, p.y - (cy + ch)));
            out = over(out, u.pose.xyz, cov_fill(d_c) * caret_a * alpha);
        }
    } else if kind == 8 {
        // EmptyRail: -7deg slanted vertical signal bar with smooth gradient + ink shadow.
        let bar_w = 4.0 * s;
        let x0 = size.x - bar_w - 2.0 * s;
        let left_s = x0 - p.y * LEAN;
        let right_s = left_s + bar_w;
        let d_sh = max(max((left_s - 3.0 * s - p.x) * COS7, (p.x - (right_s - 3.0 * s)) * COS7), max(3.0 * s - p.y, p.y - size.y));
        out = over(out, ink, cov_fill(d_sh) * 0.85 * alpha);

        let d_bar = max(max((left_s - p.x) * COS7, (p.x - right_s) * COS7), max(-p.y, p.y - size.y));
        let vy = clamp(p.y / max(size.y, 1.0), 0.0, 1.0);
        let steel = vec3f(113.0 / 255.0, 146.0 / 255.0, 171.0 / 255.0);
        let bar_rgb = mix(tint, steel, clamp(vy / 0.75, 0.0, 1.0));
        let bar_a = select(mix(1.0, 0.35, vy / 0.75), mix(0.35, 0.0, (vy - 0.75) / 0.25), vy > 0.75);
        out = over(out, bar_rgb, cov_fill(d_bar) * bar_a * alpha);
    } else if kind == 9 {
        // EmptyMarks: 3 oblique 31deg speed marks with ink shadow.
        let band_w = size.x;
        let band_h = 7.0 * s;
        let d_sh = sd_speed_marks(p - vec2f(2.0 * s, 2.0 * s), band_w, band_h);
        out = over(out, ink, cov_fill(d_sh) * alpha);
        let d_mk = sd_speed_marks(p, band_w, band_h);
        out = over(out, tint, cov_fill(d_mk) * alpha);
    } else if kind == 10 {
        // OsdCard: -7deg card with 3px border, 2px ink halo, -4px tone echo, -6px ink echo,
        // 0.96 #081623 fill, diagonal slice sheen, top glint, optional scaleX, and 31deg speed marks.
        let sx = max(u.extra.x, 0.5);
        let p_osd = vec2f((p.x - size.x * 0.5) / sx + size.x * 0.5, p.y);
        let d_osd = sd_para(p_osd, size, inset);
        let half_line = line * 0.5;
        let far = 6.0 * s;
        let d_far = sd_para(p_osd - vec2f(-far, far), size, inset) - half_line;
        out = over(out, ink, cov_fill(d_far) * alpha);

        let echo = 4.0 * s;
        let d_echo = sd_para(p_osd - vec2f(-echo, echo), size, inset) - half_line;
        out = over(out, tint, cov_fill(d_echo) * alpha);

        let d_halo = d_osd - (half_line + 2.0 * scale);
        out = over(out, ink, cov_fill(d_halo) * alpha);

        let fill_cov = cov_fill(d_osd);
        let fill_rgb = vec3f(8.0 / 255.0, 22.0 / 255.0, 35.0 / 255.0);
        out = over(out, fill_rgb, fill_cov * 0.96 * alpha);
        out = apply_all_out_cutout(out, p_osd, size, inset, s, scale, fill_cov, alpha, fill_rgb, tint, 0.35, max(edge_t, slice_t), 0.0, 0.0, 1.0, 3.4);

        // Diagonal slice sheen (osdSlice)
        if slice_t > 0.0 && slice_t < 1.0 && fill_cov > 0.0 {
            let skew = size.y * TAN20;
            let center_x = size.x * (2.3 * slice_t - 0.65) - skew * 0.5;
            let extent = (size.x + skew) * 0.14;
            let nx = 0.9396926;
            let ny = 0.3420201;
            let dist = abs((p_osd.x - center_x) * nx + p_osd.y * ny);
            let band = max(0.0, 1.0 - dist / max(extent, 1.0));
            let sheen_rgb = mix(tint, vec3f(238.0 / 255.0, 250.0 / 255.0, 1.0), band);
            out = over(out, sheen_rgb, band * 0.30 * (1.0 - slice_t) * fill_cov * alpha);
        }

        // Crisp analytic 3px border
        out = over(out, tint, cov_stroke(d_osd, line) * alpha);

        // Top-edge glint (osdGlint)
        if edge_t > 0.0 && edge_t < 1.0 {
            let lean = (size.y - 2.0 * inset) * LEAN;
            let span = size.x - lean - 2.0 * inset;
            let ew = span * 0.48;
            let ex0 = lean + inset + span * (edge_t * 1.15 - 0.15);
            if p_osd.x >= ex0 && p_osd.x <= min(size.x - inset, ex0 + ew) {
                let ey = abs(p_osd.y - inset) - half_line;
                let y_cov = cov_fill(ey);
                let t = (p_osd.x - ex0) / max(ew, 1.0);
                let tri = 1.0 - abs(2.0 * t - 1.0);
                out = over(out, vec3f(1.0), tri * y_cov * (1.0 - edge_t) * 0.95 * alpha);
            }
        }

        // 3 oblique 31deg speed marks matching LauncherCard / WorkspaceCard (no black backing box)
        let band_w = 66.0 * s;
        let band_h = 8.0 * s;
        let top_y = inset - half_line - 3.5 * s;
        let origin = vec2f(size.x - inset - 20.0 * s - band_w, top_y);
        let mp = p_osd - origin;
        let d_sh = sd_speed_marks(mp - vec2f(2.0 * s, 2.0 * s), band_w, band_h);
        out = over(out, ink, cov_fill(d_sh) * alpha);
        let d_mk = sd_speed_marks(mp, band_w, band_h);
        out = over(out, tint, cov_fill(d_mk) * alpha);
    } else if kind == 11 {
        // NotifToolbar: -7deg bar, 2px border (steel or warn when DND), 2px ink halo, shadow/echo.
        let half_line = line * 0.5;
        let is_dnd = is_active > 0.5;
        if is_dnd {
            let far = 5.0 * s;
            let d_far = sd_para(p - vec2f(-far, far), size, inset) - half_line;
            out = over(out, ink, cov_fill(d_far) * alpha);
            let echo = 3.0 * s;
            let d_echo = sd_para(p - vec2f(-echo, echo), size, inset) - half_line;
            out = over(out, tint, cov_fill(d_echo) * alpha);
        } else {
            let sh = 3.0 * s;
            let d_sh = sd_para(p - vec2f(-sh, sh), size, inset) - half_line;
            out = over(out, ink, cov_fill(d_sh) * alpha);
        }
        let d_halo = d - (half_line + 2.0 * scale);
        out = over(out, ink, cov_fill(d_halo) * alpha);
        let fill_rgb = vec3f(8.0 / 255.0, 22.0 / 255.0, 35.0 / 255.0);
        let fill_cov = cov_fill(d);
        out = over(out, fill_rgb, fill_cov * 0.94 * alpha);
        out = apply_all_out_cutout(out, p, size, inset, s, scale, fill_cov, alpha, fill_rgb, tint, 0.0, 0.0, 0.0, 0.0, 2.0, 6.1);
        out = over(out, tint, cov_stroke(d, line) * alpha);
    } else if kind == 12 {
        // NotifToast: 3-tier -7deg notification card (passive steel, interactive cyan, urgent #ff887f).
        let urgency = i32(u.extra.x + 0.5);
        let timeout_prog = u.extra.y;
        let has_actions = u.extra.z > 0.5;
        let confirming = u.extra.w > 0.5;
        let is_urgent = urgency >= 2;
        let half_line = line * 0.5;

        let steel = vec3f(113.0 / 255.0, 146.0 / 255.0, 171.0 / 255.0);
        let err = vec3f(1.0, 136.0 / 255.0, 127.0 / 255.0);
        let green = vec3f(115.0 / 255.0, 249.0 / 255.0, 188.0 / 255.0);
        let swipe_ready = is_active > 0.5 && !is_urgent;
        let hover_t = clamp(lit, 0.0, 1.0);

        let hover_border_target = select(vec3f(165.0 / 255.0, 191.0 / 255.0, 212.0 / 255.0), cyan, has_actions);
        let normal_border = mix(steel, hover_border_target, hover_t);
        let border_rgb = select(
            select(
                select(normal_border, err, is_urgent),
                err,
                swipe_ready,
            ),
            green,
            confirming,
        );
        let left_rgb = select(
            select(
                select(select(steel, cyan, has_actions), err, is_urgent),
                err,
                swipe_ready,
            ),
            green,
            confirming,
        );

        if is_urgent || swipe_ready {
            let far = 6.0 * s;
            let d_far = sd_para(p - vec2f(-far, far), size, inset) - half_line;
            out = over(out, ink, cov_fill(d_far) * alpha);
            let echo = 4.0 * s;
            let d_echo = sd_para(p - vec2f(-echo, echo), size, inset) - half_line;
            out = over(out, err, cov_fill(d_echo) * alpha);
        } else {
            let sh = 4.0 * s;
            let d_sh = sd_para(p - vec2f(-sh, sh), size, inset) - half_line;
            out = over(out, ink, cov_fill(d_sh) * alpha);
        }

        let d_halo = d - (half_line + 2.0 * scale);
        out = over(out, ink, cov_fill(d_halo) * alpha);

        let fill_cov = cov_fill(d);
        let fill_rgb = select(
            vec3f(8.0 / 255.0, 22.0 / 255.0, 35.0 / 255.0),
            vec3f(30.0 / 255.0, 14.0 / 255.0, 22.0 / 255.0),
            is_urgent,
        );
        out = over(out, fill_rgb, fill_cov * 0.96 * alpha);
        let notif_seed = f32(urgency) * 2.7 + select(0.0, 1.3, has_actions) + 0.9;
        out = apply_all_out_cutout(
            out,
            p,
            size,
            inset,
            s,
            scale,
            fill_cov,
            alpha,
            fill_rgb,
            left_rgb,
            hover_t,
            select(slice_t, 0.0, confirming),
            select(0.0, slice_t, confirming),
            select(0.0, 1.0, is_urgent),
            2.0,
            notif_seed,
        );

        // Diagonal slice sheen (toastSlice)
        if slice_t > 0.0 && slice_t < 1.0 && fill_cov > 0.0 {
            let skew = size.y * TAN20;
            let center_x = size.x * (2.3 * slice_t - 0.65) - skew * 0.5;
            let extent = (size.x + skew) * 0.16;
            let nx = 0.9396926;
            let ny = 0.3420201;
            let dist = abs((p.x - center_x) * nx + p.y * ny);
            let band = max(0.0, 1.0 - dist / max(extent, 1.0));
            let sheen_base = select(select(cyan, err, is_urgent), green, confirming);
            let sheen_rgb = mix(sheen_base, vec3f(238.0 / 255.0, 250.0 / 255.0, 1.0), band);
            out = over(out, sheen_rgb, band * 0.28 * (1.0 - slice_t) * fill_cov * alpha);
        }

        // Bottom 2px timeout rail for non-critical notifications (inset above bottom border)
        if !is_urgent && timeout_prog >= 0.0 && fill_cov > 0.0 {
            let rail_h = 2.0 * scale;
            let rail_bot = size.y - inset - half_line - 1.0 * scale;
            let rail_top = rail_bot - rail_h;
            let d_rail_y = max(rail_top - p.y, p.y - rail_bot);
            let rail_cov = cov_fill(d_rail_y) * fill_cov;
            if rail_cov > 0.001 {
                let left_at_y = inset + (size.y - inset - p.y) * LEAN;
                let right_at_y = size.x - inset - (p.y - inset) * LEAN;
                let u_x = clamp((p.x - left_at_y) / max(right_at_y - left_at_y, 1.0), 0.0, 1.0);
                let rail_bg = vec3f(16.0 / 255.0, 36.0 / 255.0, 54.0 / 255.0);
                out = over(out, rail_bg, rail_cov * alpha);
                if u_x <= timeout_prog {
                    let bar_rgb = mix(cyan, vec3f(1.0), hover_t);
                    out = over(out, bar_rgb, rail_cov * alpha);
                }
            }
        }

        // Outer border
        out = over(out, border_rgb, cov_stroke(d, line) * alpha);

        // Thicker left accent bar (4px normal/actions, 5px urgent)
        let left_w = select(4.0, 5.0, is_urgent) * scale;
        let left_at_y = inset + (size.y - inset - p.y) * LEAN;
        let d_left_x = max((left_at_y - half_line - p.x) * COS7, (p.x - (left_at_y - half_line + left_w)) * COS7);
        let d_left_y = max(inset - half_line - p.y, p.y - (size.y - inset + half_line));
        let d_left = max(d_left_x, d_left_y);
        out = over(out, left_rgb, cov_fill(d_left) * alpha);

        // Top-right 31deg 3-bar speed marks matching LauncherCard / WorkspaceCard (no black backing box)
        if is_urgent {
            let band_w = 66.0 * s;
            let band_h = 8.0 * s;
            let top_y = inset - half_line - 3.5 * s;
            let origin = vec2f(size.x - inset - 20.0 * s - band_w, top_y);
            let mp = p - origin;
            let d_sh = sd_speed_marks(mp - vec2f(2.0 * s, 2.0 * s), band_w, band_h);
            out = over(out, ink, cov_fill(d_sh) * alpha);
            let d_mk = sd_speed_marks(mp, band_w, band_h);
            out = over(out, err, cov_fill(d_mk) * alpha);
        }
    } else if kind == 13 {
        // DndBanner: -7deg amber card, 2px #ffbf65 border, 4px left bar, 2px ink halo, -3px shadow.
        let half_line = line * 0.5;
        let sh = 3.0 * s;
        let d_sh = sd_para(p - vec2f(-sh, sh), size, inset) - half_line;
        out = over(out, ink, cov_fill(d_sh) * alpha);

        let d_halo = d - (half_line + 2.0 * scale);
        out = over(out, ink, cov_fill(d_halo) * alpha);

        let fill_rgb = vec3f(8.0 / 255.0, 22.0 / 255.0, 35.0 / 255.0);
        let fill_cov = cov_fill(d);
        out = over(out, fill_rgb, fill_cov * 0.94 * alpha);
        out = apply_all_out_cutout(out, p, size, inset, s, scale, fill_cov, alpha, fill_rgb, tint, 0.0, 0.0, 0.0, 0.0, 2.0, 6.1);
        out = over(out, tint, cov_stroke(d, line) * alpha);

        let left_w = 4.0 * scale;
        let left_at_y = inset + (size.y - inset - p.y) * LEAN;
        let d_left_x = max((left_at_y - half_line - p.x) * COS7, (p.x - (left_at_y - half_line + left_w)) * COS7);
        let d_left_y = max(inset - half_line - p.y, p.y - (size.y - inset + half_line));
        let d_left = max(d_left_x, d_left_y);
        out = over(out, tint, cov_fill(d_left) * alpha);
    } else if kind == 14 {
        // Fullscreen backdrop veil + procedural 6px halftone dots (replaces CPU Canvas + dots_texture).
        // lit == 0.0 -> Spaces/Left, 1.0 -> System/Top, 2.0 -> Launcher/CardPanel.
        let variant = i32(lit + 0.5);
        let vis = alpha;
        if variant == 0 {
            let axis = vec2f(0.93969262, 0.34202014); // cos/sin 20 deg
            let span = max(size.x * axis.x + size.y * axis.y, 1.0);
            let t = clamp(dot(p, axis) / span, 0.0, 1.0);
            let c0 = vec3f(4.0, 12.0, 23.0) / 255.0;
            let c1 = vec3f(8.0, 22.0, 36.0) / 255.0;
            var rgb: vec3f;
            var a: f32;
            if t < 0.58 {
                let f = t / 0.58;
                rgb = mix(c0, c1, f);
                a = mix(252.0 / 255.0, 237.0 / 255.0, f);
            } else {
                let f = (t - 0.58) / 0.42;
                rgb = c1;
                a = mix(237.0 / 255.0, 189.0 / 255.0, f);
            }
            out = over(out, rgb, a * vis);
        } else if variant == 1 {
            // System vertical + horizontal gradients
            let tv = clamp((size.y - p.y) / max(0.58 * size.y, 1.0), 0.0, 1.0);
            let cv = vec3f(2.0, 11.0, 25.0) / 255.0;
            out = over(out, cv, (232.0 / 255.0) * (1.0 - tv) * vis);

            let th = clamp(p.x / max(size.x, 1.0), 0.0, 1.0);
            let h0 = vec3f(3.0, 13.0, 27.0) / 255.0;
            let h1 = vec3f(4.0, 17.0, 33.0) / 255.0;
            let h2 = vec3f(7.0, 23.0, 41.0) / 255.0;
            let h3 = vec3f(1.0, 10.0, 22.0) / 255.0;
            var rgb: vec3f;
            var a: f32;
            if th < 0.33 {
                let f = th / 0.33;
                rgb = mix(h0, h1, f);
                a = mix(247.0 / 255.0, 235.0 / 255.0, f);
            } else if th < 0.56 {
                let f = (th - 0.33) / 0.23;
                rgb = mix(h1, h2, f);
                a = mix(235.0 / 255.0, 138.0 / 255.0, f);
            } else if th < 0.80 {
                let f = (th - 0.56) / 0.24;
                rgb = mix(h2, h3, f);
                a = mix(138.0 / 255.0, 37.0 / 255.0, f);
            } else {
                rgb = h3;
                a = 37.0 / 255.0;
            }
            out = over(out, rgb, a * vis);
        } else if variant == 3 {
            // Lock screen veil: dual radial gradients + vertical gradient matching prototype-source.html #veil
            let uv = p / max(size, vec2f(1.0, 1.0));
            // 1) linear-gradient(180deg, rgba(3,11,23,0.62) 0%, transparent 32%, transparent 72%, rgba(3,11,23,0.78) 100%)
            let lin_a = select(
                select(0.0, 0.78 * clamp((uv.y - 0.72) / 0.28, 0.0, 1.0), uv.y > 0.72),
                0.62 * clamp(1.0 - uv.y / 0.32, 0.0, 1.0),
                uv.y < 0.32,
            );
            out = over(out, ink, lin_a * vis);

            // 2) radial-gradient(circle at 50% 48%, rgba(3,11,23,0.80) 0%, rgba(4,15,28,0.72) 48%, rgba(3,11,23,0.88) 100%)
            let d_circ = length(p - vec2f(size.x * 0.50, size.y * 0.48))
                / max(length(vec2f(size.x * 0.50, size.y * 0.52)), 1.0);
            let mid_rgb = vec3f(4.0, 15.0, 28.0) / 255.0;
            var r2_rgb: vec3f;
            var r2_a: f32;
            if d_circ < 0.48 {
                let f = d_circ / 0.48;
                r2_rgb = mix(ink, mid_rgb, f);
                r2_a = mix(0.80, 0.72, f);
            } else {
                let f = clamp((d_circ - 0.48) / 0.52, 0.0, 1.0);
                r2_rgb = mix(mid_rgb, ink, f);
                r2_a = mix(0.72, 0.88, f);
            }
            out = over(out, r2_rgb, r2_a * vis);

            // 3) radial-gradient(ellipse 60% 45% at 50% 34%, rgba(3,11,23,0.72) 0%, transparent 72%)
            let e_pos = (uv - vec2f(0.50, 0.34)) / vec2f(0.60, 0.45);
            let d_ell = length(e_pos);
            let e_a = 0.72 * clamp(1.0 - d_ell / 0.72, 0.0, 1.0);
            out = over(out, ink, e_a * vis);
        } else {
            // Launcher / CardPanel horizontal + vertical gradients
            let th = clamp(p.x / max(size.x, 1.0), 0.0, 1.0);
            let h0 = vec3f(3.0, 13.0, 27.0) / 255.0;
            let h1 = vec3f(4.0, 17.0, 33.0) / 255.0;
            let h2 = vec3f(7.0, 23.0, 41.0) / 255.0;
            let h3 = vec3f(1.0, 10.0, 22.0) / 255.0;
            var rgb: vec3f;
            var a: f32;
            if th < 0.46 {
                let f = th / 0.46;
                rgb = mix(h0, h1, f);
                a = mix(250.0 / 255.0, 242.0 / 255.0, f);
            } else if th < 0.68 {
                let f = (th - 0.46) / 0.22;
                rgb = mix(h1, h2, f);
                a = mix(242.0 / 255.0, 181.0 / 255.0, f);
            } else if th < 0.89 {
                let f = (th - 0.68) / 0.21;
                rgb = mix(h2, h3, f);
                a = mix(181.0 / 255.0, 38.0 / 255.0, f);
            } else {
                rgb = h3;
                a = 38.0 / 255.0;
            }
            out = over(out, rgb, a * vis);

            let tv = clamp((size.y - p.y) / max(0.40 * size.y, 1.0), 0.0, 1.0);
            let cv = vec3f(2.0, 11.0, 25.0) / 255.0;
            out = over(out, cv, (214.0 / 255.0) * (1.0 - tv) * vis);
        }

        // Procedural 6px halftone dots in logical pixels
        let lp = p / max(scale, 1.0);
        let lsize = size / max(scale, 1.0);
        let cell = floor(lp) - floor(floor(lp) / 6.0) * 6.0;
        if cell.x >= 2.0 && cell.x < 4.0 && cell.y >= 2.0 && cell.y < 4.0 {
            let dot_pos = floor(lp / 6.0) * 6.0 + vec2f(3.0, 3.0);
            if variant == 1 {
                let dx = 0.90630779; // sin 65 deg
                let dy = 0.42261826; // cos 65 deg
                let len = max(lsize.x * dx + lsize.y * dy, 1.0);
                let td = (dot_pos.x * dx + (lsize.y - dot_pos.y) * dy) / len;
                let mask = max(1.0 - td / 0.56, 0.0);
                let dot_rgb = vec3f(145.0, 218.0, 255.0) / 255.0;
                out = over(out, dot_rgb, mask * (47.0 * 0.785 / 255.0) * vis);
            } else {
                let dx = 0.42261826; // sin 25 deg
                let dy = 0.90630779; // cos 25 deg
                let len = max(lsize.x * dx + lsize.y * dy, 1.0);
                let td = (dot_pos.x * dx + (lsize.y - dot_pos.y) * dy) / len;
                let mask = select((td - 0.55) / 0.45, 1.0 - td / 0.55, td < 0.55);
                let dot_rgb = vec3f(122.0, 206.0, 232.0) / 255.0;
                out = over(out, dot_rgb, clamp(mask, 0.0, 1.0) * (43.0 * 0.785 / 255.0) * vis);
            }
        }
    } else if kind == 15 {
        // ActionFill: rising skewed parallelogram fill inside session action tile.
        let level = clamp(lit, 0.0, 1.0);
        if level > 0.0 {
            let bottom = size.y - inset;
            let top = bottom - (bottom - inset) * level;
            let d_fill = max(d, top - p.y);
            out = over(out, tint, cov_fill(d_fill) * alpha);
        }
    } else if kind == 16 {
        // Playhead: 40 skewed -7 deg progress bars.
        let h = 10.0 * s;
        let lean = h * LEAN;
        let spacing = 3.0 * s;
        let step = (size.x - lean + spacing) / 40.0;
        let y0 = (size.y - h) * 0.5;
        let x_bot = p.x - (y0 + h - p.y) * LEAN;
        let idx = clamp(floor((x_bot + spacing * 0.5) / max(step, 1e-4)), 0.0, 39.0);
        let left = idx * step + (y0 + h - p.y) * LEAN;
        let right = left + max(step - spacing, 0.0);
        let d_bar = max(
            max((left - p.x) * COS7, (p.x - right) * COS7),
            max(y0 - p.y, p.y - (y0 + h)),
        );
        let is_elapsed = idx * 100.0 < lit * 40.0;
        let bar_rgb = select(u.extra.rgb, tint, is_elapsed);
        let bar_a = select(u.extra.w, alpha, is_elapsed);
        out = over(out, bar_rgb, cov_fill(d_bar) * bar_a);
    } else if kind == 17 {
        // TransportPlate: skewed media transport button with directional hover fill + 3*s border.
        let base_rgb = u.pose.rgb;
        let base_a = u.pose.w;
        let edge_rgb = u.extra.rgb;
        let direction = is_active;
        let d_plate = sd_para(p, size, inset);
        out = over(out, base_rgb, cov_fill(d_plate) * base_a);
        if lit > 0.0 {
            let skew = (size.y - 2.0 * inset) * LEAN;
            let width = max(size.x - 2.0 * inset - skew, 1.0);
            let x_bot = p.x - inset - (size.y - inset - p.y) * LEAN;
            let start = select(0.0, width * (1.0 - lit), direction < 0.0);
            let end = start + width * lit;
            let d_lit = max(d_plate, max((start - x_bot) * COS7, (x_bot - end) * COS7));
            out = over(out, tint, cov_fill(d_lit) * alpha);
        }
        let stroke_rgb = mix(edge_rgb, tint, lit);
        out = over(out, stroke_rgb, cov_stroke(d_plate, line) * alpha);
    } else if kind == 18 {
        // LockBanner: -7deg card with 2px ink halo, -5px 5px ink shadow, 2px border,
        // 5px left bar, and top-right 31deg 3-bar speed marks.
        let half_line = line * 0.5;
        let sh = 5.0 * s;
        let d_sh = sd_para(p - vec2f(-sh, sh), size, inset) - half_line;
        out = over(out, ink, cov_fill(d_sh) * alpha);

        let d_halo = d - (half_line + 2.0 * scale);
        out = over(out, ink, cov_fill(d_halo) * alpha);

        let fill_rgb = u.extra.rgb;
        let fill_a = u.extra.w;
        out = over(out, fill_rgb, cov_fill(d) * fill_a * alpha);
        out = over(out, tint, cov_stroke(d, line) * alpha);

        let left_w = 5.0 * scale;
        let left_at_y = inset + (size.y - inset - p.y) * LEAN;
        let d_left_x = max(
            (left_at_y - half_line - p.x) * COS7,
            (p.x - (left_at_y - half_line + left_w)) * COS7,
        );
        let d_left_y = max(inset - half_line - p.y, p.y - (size.y - inset + half_line));
        let d_left = max(d_left_x, d_left_y);
        out = over(out, tint, cov_fill(d_left) * alpha);

        // Top-right 31deg 3-bar speed marks
        let band_w = 62.0 * s;
        let band_h = 7.0 * s;
        let top_y = inset - half_line - 3.5 * s;
        let origin = vec2f(size.x - inset - 18.0 * s - band_w, top_y);
        let mp = p - origin;
        let d_mk_sh = sd_speed_marks(mp - vec2f(2.0 * s, 2.0 * s), band_w, band_h);
        out = over(out, ink, cov_fill(d_mk_sh) * alpha);
        let d_mk = sd_speed_marks(mp, band_w, band_h);
        out = over(out, tint, cov_fill(d_mk) * alpha);
    }

    return out;
}
