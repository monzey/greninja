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
    let lit = u.mode.y;
    var out = vec4f(0.0);
    // Fullscreen backdrop veil + procedural 6px halftone dots (replaces CPU Canvas + dots_texture).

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
