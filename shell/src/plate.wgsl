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
        let fill_rgb = vec3f(8.0 / 255.0, 19.0 / 255.0, 35.0 / 255.0);
        out = over(out, fill_rgb, fill_cov * alpha);

        // Linearly-sampled cast.png portrait masked directly by analytic SDF fill_cov
        let art_h = size.y * ART;
        let v = (p.y - inset) / max(art_h, 1.0);
        if fill_cov > 0.001 && v >= 0.0 && v <= 1.0 {
            let slot = u.extra.x;
            let zoom_f = 1.0 + 0.07 * u.extra.y;
            let filt = u.extra.z;
            let inner_w = max(size.x - 2.0 * inset, 1.0);
            let u_norm = (p.x - inset) / inner_w;

            let dims = vec2f(textureDimensions(cast_tex));
            let slice_w = dims.x / 5.0;
            let slice_h = slice_w * 1.30;
            let y_off = (dims.y - slice_h) * 0.28;

            let tex_u = (slot + clamp(0.5 + (u_norm - 0.55) / zoom_f, 0.0, 1.0)) / 5.0;
            let tex_v = clamp((y_off + slice_h * (0.5 + (v - 0.5) / zoom_f)) / dims.y, 0.0, 1.0);
            let raw = textureSampleLevel(cast_tex, linear_clamp, vec2f(tex_u, tex_v), 0.0).rgb;

            let gray = dot(raw, vec3f(0.2126, 0.7152, 0.0722));
            let sat = mix(vec3f(gray), raw, 0.58 + 0.42 * filt);
            let shade = 1.0 - 0.55 * max(1.0 - v / 0.32, 0.0);
            let lit_rgb = sat * shade * (0.77 + 0.23 * filt);

            let left = inset + (size.y - inset - p.y) * LEAN;
            let right = size.x - inset - (p.y - inset) * LEAN;
            let local = clamp((p.x - left) / max(right - left, 1.0), 0.0, 1.0);
            let scrim = clamp(1.0 - (local + v) * 0.5 / 0.44, 0.0, 1.0) * 0.48;
            let scrim_rgb = vec3f(4.0 / 255.0, 19.0 / 255.0, 35.0 / 255.0);
            let portrait = mix(lit_rgb, scrim_rgb, scrim);
            let fade = clamp((1.0 - v) / 0.42, 0.0, 1.0);
            out = over(out, portrait, fade * fill_cov * alpha);
        }

        // Active badge flush-right inside the -7deg card
        if is_active > 0.5 {
            let b_top = inset + 24.0 * s;
            let b_h = 30.0 * s;
            let b_w = 82.0 * s;
            let right_at_y = size.x - inset - (p.y - inset) * LEAN;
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
        out = over(out, fill_rgb, cov_fill(d) * 0.96 * alpha);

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
        out = over(out, fill_rgb, cov_fill(d) * fill_a * alpha);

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
        out = over(out, fill_rgb, cov_fill(d) * 0.94 * alpha);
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
        let fill_rgb = vec3f(8.0 / 255.0, 22.0 / 255.0, 35.0 / 255.0);
        out = over(out, fill_rgb, fill_cov * 0.96 * alpha);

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
        out = over(out, fill_rgb, cov_fill(d) * 0.94 * alpha);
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
    }

    return out;
}
