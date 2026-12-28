fn paint_wedge(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let inset = u.metrics.y;
    let scale = u.color.w;
    let tint = u.color.rgb;
    let border = u.pose.x;
    let lit = u.mode.y;
    let d = sd_para(p, size, inset);
    var out = vec4f(0.0);
    // Power button: drop shadow, warm dark/lit fill, 2px #944b4c border, 2px #ff887f top rule.
    let sh = 0.0022 * 1920.0 * s;
    let d_sh = sd_para(p - vec2f(-sh, sh), size, inset);
    out = over(out, shadow_sys, cov_fill(d_sh) * alpha);

    let rest_rgb = vec3f(30.0, 21.0, 32.0) / 255.0;
    let hot_rgb = vec3f(1.0, 136.0 / 255.0, 127.0 / 255.0);
    let fill_rgb = mix(rest_rgb, hot_rgb, lit);
    let fill_cov = cov_fill(d);
    out = over(out, fill_rgb, fill_cov * alpha);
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
            mix(rest_rgb, hot_rgb, 0.7),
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
    return out;
}

fn paint_skew_pill(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let inset = u.metrics.y;
    let line = u.metrics.z;
    let tint = u.color.rgb;
    let lit = u.mode.y;
    let d = sd_para(p, size, inset);
    var out = vec4f(0.0);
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
    return out;
}

fn paint_action_fill(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let inset = u.metrics.y;
    let tint = u.color.rgb;
    let lit = u.mode.y;
    let d = sd_para(p, size, inset);
    var out = vec4f(0.0);
    let level = clamp(lit, 0.0, 1.0);
    if level > 0.0 {
        let bottom = size.y - inset;
        let top = bottom - (bottom - inset) * level;
        let d_fill = max(d, top - p.y);
        out = over(out, tint, cov_fill(d_fill) * alpha);
    }
    return out;
}

fn paint_arrow(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let inset = u.metrics.y;
    let line = u.metrics.z;
    let tint = u.color.rgb;
    let lit = u.mode.y;
    let is_active = u.mode.w;
    var out = vec4f(0.0);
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
    return out;
}
