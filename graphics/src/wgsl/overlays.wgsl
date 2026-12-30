fn paint_pips(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let scale = u.color.w;
    let tint = u.color.rgb;
    let lit = u.mode.y;
    var out = vec4f(0.0);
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
    return out;
}

fn paint_veil(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let scale = u.color.w;
    var out = vec4f(0.0);
    // Unified panel backdrop veil + procedural 6px halftone dots (workspaces pattern).
    let axis = vec2f(VEIL_COS20, VEIL_SIN20);
    let span = max(size.x * axis.x + size.y * axis.y, 1.0);
    let t = clamp(dot(p, axis) / span, 0.0, 1.0);
    var rgb: vec3f;
    var a: f32;
    if t < VEIL_MID_STOP {
        let f = t / VEIL_MID_STOP;
        rgb = mix(veil_dark, veil_mid, f);
        a = mix(VEIL_A0, VEIL_A1, f);
    } else {
        let f = (t - VEIL_MID_STOP) / (1.0 - VEIL_MID_STOP);
        rgb = veil_mid;
        a = mix(VEIL_A1, VEIL_A2, f);
    }
    out = over(out, rgb, a * alpha);

    // Procedural 6px halftone dots in logical pixels
    let lp = p / max(scale, 1.0);
    let lsize = size / max(scale, 1.0);
    let cell = floor(lp) - floor(floor(lp) / 6.0) * 6.0;
    if cell.x >= 2.0 && cell.x < 4.0 && cell.y >= 2.0 && cell.y < 4.0 {
        let dot_pos = floor(lp / 6.0) * 6.0 + vec2f(3.0, 3.0);
        let len = max(lsize.x * DOTS_SIN25 + lsize.y * DOTS_COS25, 1.0);
        let td = (dot_pos.x * DOTS_SIN25 + (lsize.y - dot_pos.y) * DOTS_COS25) / len;
        let mask = select(
            (td - DOTS_SPLIT) / (1.0 - DOTS_SPLIT),
            1.0 - td / DOTS_SPLIT,
            td < DOTS_SPLIT,
        );
        out = over(out, veil_dot, clamp(mask, 0.0, 1.0) * DOTS_ALPHA * alpha);
    }
    return out;
}

fn paint_solid_banner(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let inset = u.metrics.y;
    let line = u.metrics.z;
    let scale = u.color.w;
    let tint = u.color.rgb;
    let d = sd_para(p, size, inset);
    var out = vec4f(0.0);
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
    return out;
}
