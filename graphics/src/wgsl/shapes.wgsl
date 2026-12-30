fn paint_wedge(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let inset = u.metrics.y;
    let line = u.metrics.z;
    let scale = u.color.w;
    let tint = u.color.rgb;
    let border = u.pose.x;
    let edge_t = u.pose.z;
    let brightness = u.pose.w;
    let lit = clamp(u.mode.y, 0.0, 1.0);
    let is_power = u.mode.w;
    let remaining = u.extra.x;
    let d = sd_para(p, size, inset);
    let fill_cov = cov_fill(d);
    let focus_k = max(border, lit);
    var out = paint_cutout_shell_bg(p, size, inset, line, s, scale, alpha, focus_k, tint);

    if fill_cov > 0.001 {
        let left_at_y = inset + (size.y - inset - p.y) * LEAN;
        let right_at_y = size.x - inset - (p.y - inset) * LEAN;
        let inner_w = max(right_at_y - left_at_y, 1.0);
        let inner_h = max(size.y - 2.0 * inset, 1.0);

        if is_power > 0.5 && lit < 0.99 {
            let u_local = clamp((p.x - left_at_y) / inner_w, 0.0, 1.0);
            let v_local = clamp((p.y - inset) / inner_h, 0.0, 1.0);
            let grad = max(0.0, 1.0 - (u_local * 0.42 + v_local * 0.90) / 0.55) * 0.042;
            out = over(out, tint, grad * (1.0 - lit) * fill_cov * alpha);
        }

        // Directional bottom-up fill clipped to exact sd_para inset
        if lit > 0.001 {
            let bottom = size.y - inset;
            let top = bottom - inner_h * lit;
            let d_fill = max(d, top - p.y);
            out = over(out, tint, cov_fill(d_fill) * alpha);
        }

        // Full-bleed -7deg skewed 6px confirmation countdown bar flush with bottom edge
        if remaining >= 0.0 {
            let bottom = size.y - inset;
            let bar_h = 6.0 * s;
            let bar_top = bottom - bar_h;
            let d_track = max(d, bar_top - p.y);
            out = over(out, ink, cov_fill(d_track) * alpha);
            let frac = clamp(remaining, 0.0, 1.0);
            if frac > 0.001 {
                let x_end = left_at_y + inner_w * frac;
                let d_prog = max(d_track, (p.x - x_end) * COS7);
                let text_col = vec3f(0.9333, 0.9804, 1.0);
                out = over(out, text_col, cov_fill(d_prog) * alpha);
            }
        }
    }

    let idle_rim = select(steel_rim, mix(steel_rim, tint, 0.78), is_power > 0.5);
    let rim_rgb = mix(idle_rim, tint, focus_k);
    let band_w = min(44.0 * s, size.x * 0.42);
    return paint_cutout_shell_fg(
        out, p, size, inset, line, s, alpha, focus_k, edge_t, brightness,
        rim_rgb, tint, band_w, 8.0 * s, 10.0 * s,
    );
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
