fn paint_portrait(p: vec2f, alpha: f32) -> vec4f {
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
    let is_active = u.mode.w;
    let d = sd_para(p, size, inset);
    var out = vec4f(0.0);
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
        let d_ink = (fold_zigzag_y(q.x - ink_dx, yL, yR) + ink_dy) - q.y;
        out = over(out, ink, cov_fill(d_ink * unit) * 0.94 * fill_cov * alpha);

        // 2. Main dark surface below the zigzag
        let zy = fold_zigzag_y(q.x, yL, yR);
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
        let d_zig = sd_fold_zigzag(q, yL, yR) * unit;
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
    return out;
}

fn paint_selectable(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let inset = u.metrics.y;
    let line = u.metrics.z;
    let scale = u.color.w;
    let tint = u.color.rgb;
    let slice_t = u.pose.y;
    let edge_t = u.pose.z;
    let lit = u.mode.y;
    let is_active = u.mode.w;
    let d = sd_para(p, size, inset);
    var out = vec4f(0.0);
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
    let pattern_seed = u.extra.x * 1.618034 + 0.37;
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
        pattern_seed,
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
    return out;
}

fn paint_stretch(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let inset = u.metrics.y;
    let line = u.metrics.z;
    let scale = u.color.w;
    let tint = u.color.rgb;
    let border = u.pose.x;
    let slice_t = u.pose.y;
    let edge_t = u.pose.z;
    var out = vec4f(0.0);
    // 0.96 #081623 fill, diagonal slice sheen, top glint, optional scaleX, and 31deg speed marks.
    let sx = max(u.extra.x, 0.5);
    let p_stretch = vec2f((p.x - size.x * 0.5) / sx + size.x * 0.5, p.y);
    let d_stretch = sd_para(p_stretch, size, inset);
    let half_line = line * 0.5;
    let far = 6.0 * s;
    let d_far = sd_para(p_stretch - vec2f(-far, far), size, inset) - half_line;
    out = over(out, ink, cov_fill(d_far) * alpha);

    let echo = 4.0 * s;
    let d_echo = sd_para(p_stretch - vec2f(-echo, echo), size, inset) - half_line;
    out = over(out, tint, cov_fill(d_echo) * alpha);

    let d_halo = d_stretch - (half_line + 2.0 * scale);
    out = over(out, ink, cov_fill(d_halo) * alpha);

    let fill_cov = cov_fill(d_stretch);
    let fill_rgb = vec3f(8.0 / 255.0, 22.0 / 255.0, 35.0 / 255.0);
    out = over(out, fill_rgb, fill_cov * 0.96 * alpha);
    out = apply_all_out_cutout(out, p_stretch, size, inset, s, scale, fill_cov, alpha, fill_rgb, tint, 0.35, max(edge_t, slice_t), 0.0, 0.0, 1.0, 3.4);

    if slice_t > 0.0 && slice_t < 1.0 && fill_cov > 0.0 {
        let skew = size.y * TAN20;
        let center_x = size.x * (2.3 * slice_t - 0.65) - skew * 0.5;
        let extent = (size.x + skew) * 0.14;
        let nx = 0.9396926;
        let ny = 0.3420201;
        let dist = abs((p_stretch.x - center_x) * nx + p_stretch.y * ny);
        let band = max(0.0, 1.0 - dist / max(extent, 1.0));
        let sheen_rgb = mix(tint, vec3f(238.0 / 255.0, 250.0 / 255.0, 1.0), band);
        out = over(out, sheen_rgb, band * 0.30 * (1.0 - slice_t) * fill_cov * alpha);
    }

    // Crisp analytic 3px border
    out = over(out, tint, cov_stroke(d_stretch, line) * alpha);

    if edge_t > 0.0 && edge_t < 1.0 {
        let lean = (size.y - 2.0 * inset) * LEAN;
        let span = size.x - lean - 2.0 * inset;
        let ew = span * 0.48;
        let ex0 = lean + inset + span * (edge_t * 1.15 - 0.15);
        if p_stretch.x >= ex0 && p_stretch.x <= min(size.x - inset, ex0 + ew) {
            let ey = abs(p_stretch.y - inset) - half_line;
            let y_cov = cov_fill(ey);
            let t = (p_stretch.x - ex0) / max(ew, 1.0);
            let tri = 1.0 - abs(2.0 * t - 1.0);
            out = over(out, vec3f(1.0), tri * y_cov * (1.0 - edge_t) * 0.95 * alpha);
        }
    }

    let band_w = 66.0 * s;
    let band_h = 8.0 * s;
    let top_y = inset - half_line - 3.5 * s;
    let origin = vec2f(size.x - inset - 20.0 * s - band_w, top_y);
    let mp = p_stretch - origin;
    let d_sh = sd_speed_marks(mp - vec2f(2.0 * s, 2.0 * s), band_w, band_h);
    out = over(out, ink, cov_fill(d_sh) * alpha);
    let d_mk = sd_speed_marks(mp, band_w, band_h);
    out = over(out, tint, cov_fill(d_mk) * alpha);
    return out;
}

fn paint_timed_card(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let inset = u.metrics.y;
    let line = u.metrics.z;
    let scale = u.color.w;
    let border = u.pose.x;
    let slice_t = u.pose.y;
    let lit = u.mode.y;
    let is_active = u.mode.w;
    let d = sd_para(p, size, inset);
    var out = vec4f(0.0);
    let severity = i32(u.extra.x + 0.5);
    let decay_prog = u.extra.y;
    let accented = u.extra.z > 0.5;
    let alternate = u.extra.w > 0.5;
    let striped = severity >= 2;
    let half_line = line * 0.5;

    let steel = vec3f(113.0 / 255.0, 146.0 / 255.0, 171.0 / 255.0);
    let err = vec3f(1.0, 136.0 / 255.0, 127.0 / 255.0);
    let green = vec3f(115.0 / 255.0, 249.0 / 255.0, 188.0 / 255.0);
    let highlight_edge = is_active > 0.5 && !striped;
    let hover_t = clamp(lit, 0.0, 1.0);

    let hover_border_target = select(vec3f(165.0 / 255.0, 191.0 / 255.0, 212.0 / 255.0), cyan, accented);
    let normal_border = mix(steel, hover_border_target, hover_t);
    let border_rgb = select(
        select(
            select(normal_border, err, striped),
            err,
            highlight_edge,
        ),
        green,
        alternate,
    );
    let left_rgb = select(
        select(
            select(select(steel, cyan, accented), err, striped),
            err,
            highlight_edge,
        ),
        green,
        alternate,
    );

    if striped || highlight_edge {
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
        striped,
    );
    out = over(out, fill_rgb, fill_cov * 0.96 * alpha);
    let timed_seed = f32(severity) * 2.7 + select(0.0, 1.3, accented) + 0.9;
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
        select(slice_t, 0.0, alternate),
        select(0.0, slice_t, alternate),
        select(0.0, 1.0, striped),
        2.0,
        timed_seed,
    );

    if slice_t > 0.0 && slice_t < 1.0 && fill_cov > 0.0 {
        let skew = size.y * TAN20;
        let center_x = size.x * (2.3 * slice_t - 0.65) - skew * 0.5;
        let extent = (size.x + skew) * 0.16;
        let nx = 0.9396926;
        let ny = 0.3420201;
        let dist = abs((p.x - center_x) * nx + p.y * ny);
        let band = max(0.0, 1.0 - dist / max(extent, 1.0));
        let sheen_base = select(select(cyan, err, striped), green, alternate);
        let sheen_rgb = mix(sheen_base, vec3f(238.0 / 255.0, 250.0 / 255.0, 1.0), band);
        out = over(out, sheen_rgb, band * 0.28 * (1.0 - slice_t) * fill_cov * alpha);
    }

    if !striped && decay_prog >= 0.0 && fill_cov > 0.0 {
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
            if u_x <= decay_prog {
                let bar_rgb = mix(cyan, vec3f(1.0), hover_t);
                out = over(out, bar_rgb, rail_cov * alpha);
            }
        }
    }

    // Outer border
    out = over(out, border_rgb, cov_stroke(d, line) * alpha);

    // Thicker left accent bar (4px normal/actions, 5px urgent)
    let left_w = select(4.0, 5.0, striped) * scale;
    let left_at_y = inset + (size.y - inset - p.y) * LEAN;
    let d_left_x = max((left_at_y - half_line - p.x) * COS7, (p.x - (left_at_y - half_line + left_w)) * COS7);
    let d_left_y = max(inset - half_line - p.y, p.y - (size.y - inset + half_line));
    let d_left = max(d_left_x, d_left_y);
    out = over(out, left_rgb, cov_fill(d_left) * alpha);

    if striped {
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
    return out;
}
