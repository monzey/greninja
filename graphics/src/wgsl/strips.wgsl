fn paint_metric(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let inset = u.metrics.y;
    let scale = u.color.w;
    let tint = u.color.rgb;
    let border = u.pose.x;
    let edge_t = u.pose.z;
    let d = sd_para(p, size, inset);
    var out = vec4f(0.0);
    // Metric tile: drop shadow, opaque ink fill, subtle grid lines, 135deg gradient border, 31deg speed marks.
    let sh = 0.0024 * 1920.0 * s;
    let d_sh = sd_para(p - vec2f(-sh, sh), size, inset);
    out = over(out, shadow_sys, cov_fill(d_sh) * alpha);

    let fill_cov = cov_fill(d);
    out = over(out, ink, fill_cov * alpha);
    let metric_seed = tint.r * 3.1 + tint.g * 5.7 + tint.b * 7.3;
    out = apply_all_out_cutout(out, p, size, inset, s, scale, fill_cov, alpha, ink, mix(ink, tint, 0.7), 0.0, edge_t, 0.0, 0.0, 0.0, metric_seed);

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
    return out;
}

fn paint_strip(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let inset = u.metrics.y;
    let line = u.metrics.z;
    let scale = u.color.w;
    let tint = u.color.rgb;
    let border = u.pose.x;
    let slice_t = u.pose.y;
    let edge_t = u.pose.z;
    let is_active = u.mode.w;
    let d = sd_para(p, size, inset);
    var out = vec4f(0.0);
    // Strip tile: drop shadow, opaque ink fill, 2px #7192ab border, 2px top accent rule.
    let sh = 0.0022 * 1920.0 * s;
    let d_sh = sd_para(p - vec2f(-sh, sh), size, inset);
    out = over(out, shadow_sys, cov_fill(d_sh) * alpha);
    let thick_outline = line > 2.5 * s;
    if thick_outline {
        let echo = sd_para(p - vec2f(-6.0, 6.0) * s, size, inset);
        out = over(out, tint, cov_stroke(echo, 2.0 * s) * 0.55 * alpha);
    }

    let fill_cov = cov_fill(d);
    out = over(out, ink, fill_cov * alpha);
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
        ink,
        mix(ink, tint, 0.7),
        select(0.0, 0.32, thick_outline || is_active > 0.5),
        max(edge_t, slice_t),
        0.0,
        0.0,
        select(0.0, 1.0, thick_outline),
        strip_seed,
    );

    let rim = vec3f(113.0 / 255.0, 146.0 / 255.0, 171.0 / 255.0);
    out = over(out, select(rim, tint, thick_outline), cov_stroke(d, select(2.0 * scale, line, thick_outline)) * alpha);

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
    return out;
}

fn paint_glint_rule(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let line = u.metrics.z;
    let tint = u.color.rgb;
    let slice_t = u.pose.y;
    var out = vec4f(0.0);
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
    return out;
}

fn paint_sweep_rule(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let line = u.metrics.z;
    let tint = u.color.rgb;
    let slice_t = u.pose.y;
    var out = vec4f(0.0);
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
    return out;
}

fn paint_rail(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let tint = u.color.rgb;
    var out = vec4f(0.0);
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
    return out;
}

fn paint_marks(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let tint = u.color.rgb;
    var out = vec4f(0.0);
    // EmptyMarks: 3 oblique 31deg speed marks with ink shadow.
    let band_w = size.x;
    let band_h = 7.0 * s;
    let d_sh = sd_speed_marks(p - vec2f(2.0 * s, 2.0 * s), band_w, band_h);
    out = over(out, ink, cov_fill(d_sh) * alpha);
    let d_mk = sd_speed_marks(p, band_w, band_h);
    out = over(out, tint, cov_fill(d_mk) * alpha);
    return out;
}

fn paint_framed_strip(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let inset = u.metrics.y;
    let line = u.metrics.z;
    let scale = u.color.w;
    let tint = u.color.rgb;
    let is_active = u.mode.w;
    let d = sd_para(p, size, inset);
    var out = vec4f(0.0);
    let half_line = line * 0.5;
    let is_highlight = is_active > 0.5;
    if is_highlight {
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
    return out;
}

fn paint_striped_banner(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let inset = u.metrics.y;
    let line = u.metrics.z;
    let scale = u.color.w;
    let tint = u.color.rgb;
    let d = sd_para(p, size, inset);
    var out = vec4f(0.0);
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
    return out;
}

fn paint_progress(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let tint = u.color.rgb;
    let lit = u.mode.y;
    var out = vec4f(0.0);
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
    return out;
}
