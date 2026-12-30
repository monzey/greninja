fn paint_metric(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let inset = u.metrics.y;
    let line = u.metrics.z;
    let scale = u.color.w;
    let tint = u.color.rgb;
    let border = u.pose.x;
    let edge_t = u.pose.z;
    let brightness = u.pose.w;
    let d = sd_para(p, size, inset);
    let fill_cov = cov_fill(d);
    var out = paint_cutout_shell_bg(p, size, inset, line, s, scale, alpha, border, cyan);

    // Subtle top-right radial wash + horizontal All-Out Cutout lower fold (no diagonal reflection)
    if fill_cov > 0.001 {
        let unit = max(s, 0.5);
        let inner_h = max(size.y - 2.0 * inset, 1.0);
        let inner_w = max(size.x - 2.0 * inset, 1.0);
        let iso_h = inner_h / unit;
        let iso_w = inner_w / unit;
        let q = vec2f((p.x - inset) / unit, (p.y - inset) / unit);

        // Top-right soft radial wash (calibrated for linear-space sRGB target)
        let wash_d = length((q - vec2f(iso_w * 0.80, iso_h * 0.18)) / max(iso_w * 0.72, 1.0));
        let wash_a = max(0.0, 1.0 - wash_d) * 0.025;
        out = over(out, tint, wash_a * fill_cov * alpha);

        let seed = tint.r * 11.0 + tint.g * 23.0 + tint.b * 37.0;
        let h_seed = fract(sin(seed * 12.9898 + 1.234) * 43758.5453);
        let dy = (h_seed - 0.5) * 10.0;
        let yL = iso_h * 0.730 + dy;
        let yR = iso_h * 0.648 + dy;
        let span_w = max(iso_w, 1.0);
        let u_x = clamp(q.x / span_w, 0.0, 1.0);

        let entering = alpha < 0.999;
        let t_in = select(1.0, pow(smoothstep(0.50, 0.999, alpha), 1.3), entering);

        // 1. Paper-lift double-ink shadow behind zigzag tear
        let ink_dx = mix(-4.0, -10.0, border);
        let ink_dy = mix(-11.0, -16.0, border);
        let d_ink = (fold_zigzag_y_norm(clamp((q.x - ink_dx) / span_w, 0.0, 1.0), yL, yR) + ink_dy) - q.y;
        out = over(out, ink, cov_fill(d_ink * unit) * 0.94 * fill_cov * alpha);

        // 2. Main lower dark surface
        let zy = fold_zigzag_y_norm(u_x, yL, yR);
        let d_main = zy - q.y;
        let lower_cov = cov_fill(d_main * unit);
        out = over(out, surface_bg, lower_cov * 0.98 * fill_cov * alpha);

        // 3. Right-half angular shards (#0E2338 & #163652)
        let v_low = clamp((q.y - yR) / max(iso_h - yR, 1.0), 0.0, 1.0);
        let s2_x = span_w * mix(0.60, 0.55, v_low) - abs(v_low - 0.55) * 16.0;
        out = over(out, shard_dark, cov_fill(max(d_main, s2_x - q.x) * unit) * 0.96 * fill_cov * alpha);
        let s1_x = span_w * mix(0.73, 0.69, v_low) - abs(v_low - 0.45) * 18.0;
        out = over(out, shard_light, cov_fill(max(d_main, s1_x - q.x) * unit) * 0.96 * fill_cov * alpha);

        // 4. Bottom-right dark ink wedge + subtle tint wedge with -7px focus pulse
        let wedge_pulse = select(0.0, -7.0 * clamp(edge_t * (1.0 - edge_t) * 4.0, 0.0, 1.0), edge_t > 0.001 && edge_t < 0.999);
        let right_iso = (size.x - inset - (p.y - inset) * LEAN - inset) / unit;
        let qr_x = q.x - right_iso;
        let qr_y = iso_h - q.y;
        let d_w_ink = max(d_main, -(qr_x + (116.0 + wedge_pulse) - qr_y * 1.45));
        out = over(out, ink, cov_fill(d_w_ink * unit) * 0.90 * fill_cov * alpha);
        let d_w_acc = max(d_main, -(qr_x + (76.0 + wedge_pulse) - qr_y * 1.45));
        out = over(out, tint, cov_fill(d_w_acc * unit) * (0.06 + 0.08 * border) * fill_cov * alpha);

        // 5. Isotropic hollow rotated diamond (+26deg->0deg on enter, +15deg & 1.123x on focus)
        let d_center = vec2f(right_iso - 48.0, iso_h - 46.0);
        let rel = q - d_center;
        let ang = mix(0.0, 0.2618, border) + select(0.0, (1.0 - t_in) * 0.45, entering);
        let ca = cos(ang);
        let sa = sin(ang);
        let rr = vec2f(rel.x * ca - rel.y * sa, rel.x * sa + rel.y * ca);
        let dia_r = mix(12.5, 14.1, border);
        let d_dia = (abs(rr.x) / 1.12 + abs(rr.y)) - dia_r;
        let dia_col = mix(tint, cyan, border);
        out = over(out, ink, cov_fill(d_dia * unit) * 0.88 * lower_cov * fill_cov * alpha);
        out = over(out, dia_col, cov_stroke(d_dia * unit, 2.1 * scale) * (0.68 + 0.28 * border) * lower_cov * fill_cov * alpha);

        // 6. Zigzag seam polyline + entrance blade trace + focus dual-layer lightning
        // Early-out outside the narrow zigzag band (skips 7x sd_seg on ~80% of card pixels)
        if q.y >= yR - 30.0 && q.y <= yL + 30.0 {
            let d_zig = sd_fold_zigzag_norm(q, span_w, yL, yR) * unit;
            let zig_w = mix(2.2, 3.2, border) * scale;
            let seam_col = mix(steel_rim, cyan, border);
            let trace_mask = select(1.0, smoothstep(u_x - 0.14, u_x + 0.02, t_in * 1.16), entering);
            let enter_flash = select(0.0, 1.0 - smoothstep(0.65, 0.995, t_in), entering);
            let zig_rgb = mix(seam_col, vec3f(1.0), enter_flash * 0.85);
            out = over(
                out,
                zig_rgb,
                cov_fill(d_zig - zig_w * 0.5) * (0.62 + 0.34 * border + 0.30 * enter_flash) * trace_mask * fill_cov * alpha,
            );
            if entering && t_in > 0.01 && t_in < 0.995 {
                let tip = t_in * 1.14 - 0.07;
                let tip_band = max(0.0, 1.0 - abs(u_x - tip) / 0.24);
                out = over(out, cyan, cov_fill(d_zig - zig_w * 2.6) * tip_band * 0.55 * fill_cov * alpha);
                out = over(out, vec3f(1.0), cov_fill(d_zig - zig_w * 1.15) * tip_band * 0.98 * fill_cov * alpha);
            }
            if edge_t > 0.001 && edge_t < 0.999 {
                let g_t = pow(edge_t, 1.15);
                let head = g_t * 1.24 - 0.12;
                let band = max(0.0, 1.0 - abs(u_x - head) / 0.24);
                let fade = 1.0 - g_t * 0.72;
                out = over(out, cyan, cov_fill(d_zig - zig_w * 2.8) * band * fade * 0.65 * fill_cov * alpha);
                out = over(out, vec3f(1.0), cov_fill(d_zig - zig_w * 1.15) * band * fade * 0.98 * fill_cov * alpha);
            }
        }
    }

    let rim_rgb = mix(steel_rim, cyan, border);
    return paint_cutout_shell_fg(
        out, p, size, inset, line, s, alpha, border, edge_t, brightness,
        rim_rgb, cyan, 74.0 * s, 11.0 * s, 20.0 * s,
    );
}

fn paint_disk(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let inset = u.metrics.y;
    let line = u.metrics.z;
    let scale = u.color.w;
    let tint = u.color.rgb;
    let border = u.pose.x;
    let edge_t = u.pose.z;
    let brightness = u.pose.w;
    let critical = u.mode.w;
    let d = sd_para(p, size, inset);
    let fill_cov = cov_fill(d);
    var out = paint_cutout_shell_bg(p, size, inset, line, s, scale, alpha, border, tint);

    if fill_cov > 0.001 {
        let unit = max(s, 0.5);
        let inner_h = max(size.y - 2.0 * inset, 1.0);
        let left_at_y = inset + (size.y - inset - p.y) * LEAN;
        let right_at_y = size.x - inset - (p.y - inset) * LEAN;
        let u_local = clamp((p.x - left_at_y) / max(right_at_y - left_at_y, 1.0), 0.0, 1.0);

        // Critical disk subtle coral left gradient wash (calibrated for linear sRGB)
        if critical > 0.5 {
            let cw = max(0.0, 1.0 - u_local / 0.54) * 0.032;
            out = over(out, tint, cw * fill_cov * alpha);
        }

        // Right-side compact All-Out Cutout corner shard (early-out outside bottom-right corner)
        let iso_h = inner_h / unit;
        let qx = (p.x - right_at_y) / unit;
        let qy = (p.y - inset) / unit;
        if qx >= -96.0 && qy >= iso_h - 68.0 {
            let entering = alpha < 0.999;
            let t_in = select(1.0, pow(smoothstep(0.50, 0.999, alpha), 1.3), entering);
            let wedge_pulse = select(0.0, -7.0 * clamp(edge_t * (1.0 - edge_t) * 4.0, 0.0, 1.0), edge_t > 0.001 && edge_t < 0.999);

            // Paper-lift dark ink shift on focus (-5, -4) kept below the 22-segment gauge
            let ink_dx = mix(0.0, -5.0, border);
            let ink_dy = mix(0.0, -4.0, border);
            let seam_x = mix(-80.0, -46.0, clamp((iso_h - qy) / 52.0, 0.0, 1.0));
            let d_ink = max((iso_h - 56.0) - (qy - ink_dy), (seam_x - 6.0) - (qx - ink_dx));
            out = over(out, ink, cov_fill(d_ink * unit) * 0.78 * fill_cov * alpha);

            let d_s2 = max((iso_h - 54.0) - qy, seam_x - qx);
            out = over(out, shard_dark, cov_fill(d_s2 * unit) * 0.96 * fill_cov * alpha);

            let s1_x = mix(-54.0, -30.0, clamp((iso_h - qy) / 44.0, 0.0, 1.0));
            let d_s1 = max((iso_h - 44.0) - qy, s1_x - qx);
            out = over(out, shard_light, cov_fill(d_s1 * unit) * 0.96 * fill_cov * alpha);

            // Disk-only accents (omitted when seed < 0, e.g. player card, so 1:36 / 4:04 stays clean)
            if u.mode.y >= 0.0 {
                let d_acc = max((iso_h - 32.0) - qy, (-36.0 + wedge_pulse - (iso_h - qy) * 1.05) - qx);
                out = over(out, tint, cov_fill(d_acc * unit) * (0.06 + 0.08 * border) * fill_cov * alpha);

                // Hollow diamond (+26deg->0deg enter, +15deg & 1.123x focus)
                let rel = vec2f(qx, qy) - vec2f(-38.0, iso_h - 26.0);
                let ang = mix(0.0, 0.2618, border) + select(0.0, (1.0 - t_in) * 0.45, entering);
                let ca = cos(ang);
                let sa = sin(ang);
                let rr = vec2f(rel.x * ca - rel.y * sa, rel.x * sa + rel.y * ca);
                let dia_r = mix(9.0, 10.1, border);
                let d_dia = (abs(rr.x) / 1.12 + abs(rr.y)) - dia_r;
                out = over(out, ink, cov_fill(d_dia * unit) * 0.88 * fill_cov * alpha);
                out = over(out, tint, cov_stroke(d_dia * unit, 1.9 * scale) * 0.90 * fill_cov * alpha);

                // Seam polyline + focus lightning (stayed below the 22-segment bar)
                let p0 = vec2f(-80.0, iso_h);
                let p1 = vec2f(-60.0, iso_h - 24.0);
                let p2 = vec2f(-66.0, iso_h - 32.0);
                let p3 = vec2f(-46.0, iso_h - 46.0);
                let p4 = vec2f(0.0, iso_h - 52.0);
                var d_zig = sd_seg(vec2f(qx, qy), p0, p1);
                d_zig = min(d_zig, sd_seg(vec2f(qx, qy), p1, p2));
                d_zig = min(d_zig, sd_seg(vec2f(qx, qy), p2, p3));
                d_zig = min(d_zig, sd_seg(vec2f(qx, qy), p3, p4));
                d_zig = d_zig * unit;
                let zig_w = mix(1.8, 2.6, border) * scale;
                let u_zig = clamp((qx + 80.0) / 80.0, 0.0, 1.0);
                out = over(out, tint, cov_fill(d_zig - zig_w * 0.5) * (0.48 + 0.36 * border) * fill_cov * alpha);
                if edge_t > 0.001 && edge_t < 0.999 {
                    let g_t = pow(edge_t, 1.15);
                    let head = g_t * 1.24 - 0.12;
                    let band = max(0.0, 1.0 - abs(u_zig - head) / 0.28);
                    let fade = 1.0 - g_t * 0.72;
                    out = over(out, tint, cov_fill(d_zig - zig_w * 2.8) * band * fade * 0.65 * fill_cov * alpha);
                    out = over(out, vec3f(1.0), cov_fill(d_zig - zig_w * 1.15) * band * fade * 0.98 * fill_cov * alpha);
                }
            }
        }

        // 4px left skewed tone accent bar (outside corner bounding box)
        if u.mode.y >= 0.0 {
            let dx_left = p.x - left_at_y;
            let d_lbar = max(-dx_left * COS7, (dx_left - 4.0 * scale) * COS7);
            out = over(out, tint, cov_fill(d_lbar) * fill_cov * alpha);
        }
    }

    let idle_rim = select(steel_rim, mix(steel_rim, tint, 0.65), critical > 0.5);
    let rim_rgb = mix(idle_rim, tint, border);
    return paint_cutout_shell_fg(
        out, p, size, inset, line, s, alpha, border, edge_t, brightness,
        rim_rgb, tint, 64.0 * s, 9.5 * s, 16.0 * s,
    );
}

fn paint_disk_bar(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let s = u.metrics.x;
    let scale = u.color.w;
    let tint = u.color.rgb;
    let filled = u.mode.y;
    let total = max(u.mode.w, 1.0);
    let reveal = clamp(u.pose.x, 0.0, 1.0);
    var out = vec4f(0.0);

    // Analytic SDF -7deg skewed track box (#030B17 94% + crisp 1px #7192AB 45% border)
    let inset = max(1.0 * scale, 1.0);
    let d_box = sd_para(p, size, inset);
    let box_cov = 1.0 - smoothstep(-0.5, 0.5, d_box);
    out = over(out, ink, box_cov * 0.94 * alpha);

    // Inner analytic SDF -16deg segments (continuous cell-centered distance, zero fwidth jump)
    let pad_y = 2.5 * s;
    let pad_x = 3.0 * s;
    let y0 = inset + pad_y;
    let y1 = size.y - inset - pad_y;
    let ih = max(y1 - y0, 1.0);
    let y_mid = size.y * 0.5;
    let extra_lean = max((TAN16 - LEAN) * ih * 0.5, 0.0);
    let x_start = inset + (size.y - inset - y_mid) * LEAN + pad_x + extra_lean;
    let x_end = size.x - inset - (y_mid - inset) * LEAN - pad_x - extra_lean;
    let iw = max(x_end - x_start, 1.0);
    let gap = 3.0 * s;
    let step = (iw + gap) / total;
    let seg_w = max(step - gap, 1.0);

    let x_skew = (p.x - x_start) - (y_mid - p.y) * TAN16;
    let idx = clamp(floor((x_skew + gap * 0.5) / max(step, 1e-4)), 0.0, total - 1.0);
    let cx = idx * step + seg_w * 0.5;
    let dx = (abs(x_skew - cx) - seg_w * 0.5) * COS16;
    let dy = max(y0 - p.y, p.y - y1);
    let d_seg = max(dx, dy);
    let seg_cov = (1.0 - smoothstep(-0.5, 0.5, d_seg)) * box_cov;

    if seg_cov > 0.001 {
        out = over(out, steel_rim, seg_cov * 0.16 * alpha);
        if idx < filled - 0.5 {
            let seg_t = clamp((reveal * total - idx) * 1.4, 0.0, 1.0);
            if seg_t > 0.001 {
                let fill_w = seg_w * seg_t;
                let cx_fill = idx * step + fill_w * 0.5;
                let dx_fill = (abs(x_skew - cx_fill) - fill_w * 0.5) * COS16;
                let d_fill = max(dx_fill, dy);
                let fill_cov = (1.0 - smoothstep(-0.5, 0.5, d_fill)) * box_cov;
                out = over(out, tint, fill_cov * alpha);
            }
        }
    }

    let stroke_d = abs(d_box) - 0.5 * scale;
    let stroke_cov = 1.0 - smoothstep(-0.5, 0.5, stroke_d);
    out = over(out, steel_rim, stroke_cov * 0.45 * alpha);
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
    let edge_t = u.pose.z;
    let brightness = u.pose.w;
    let is_active = u.mode.w;
    let d = sd_para(p, size, inset);
    let fill_cov = cov_fill(d);
    var out = paint_cutout_shell_bg(p, size, inset, line, s, scale, alpha, border, tint);

    if fill_cov > 0.001 && is_active > 0.5 {
        let left_at_y = inset + (size.y - inset - p.y) * LEAN;
        let dx = p.x - left_at_y;
        let d_lbar = max(-dx * COS7, (dx - 4.0 * scale) * COS7);
        out = over(out, tint, cov_fill(d_lbar) * fill_cov * alpha);
    }

    let rim_rgb = mix(steel_rim, tint, border);
    let band_w = min(52.0 * s, size.x * 0.42);
    return paint_cutout_shell_fg(
        out, p, size, inset, line, s, alpha, border, edge_t, brightness,
        rim_rgb, tint, band_w, 8.0 * s, 14.0 * s,
    );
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

fn sd_edge_rect(lx: f32, ly: f32, x0: f32, x1: f32, y0: f32, y1: f32) -> f32 {
    let dx = max(x0 - lx, lx - x1) * COS7;
    let dy = max(y0 - ly, ly - y1);
    return max(dx, dy);
}

fn paint_edge_hint(p: vec2f, alpha: f32) -> vec4f {
    let size = u.bounds.zw;
    let sc = max(u.color.w, 1e-4);
    let tint = u.color.rgb;
    let steel = u.pose.rgb;
    let surface_rgb = vec3f(8.0 / 255.0, 22.0 / 255.0, 35.0 / 255.0);
    let progress = clamp(u.mode.y, 0.0, 1.0);
    let is_bottom = u.mode.w > 0.5;
    let dir = select(1.0, -1.0, is_bottom);
    let edge_y = select(0.0, size.y, is_bottom);
    let mid_y = select(16.0 * sc, size.y - 16.0 * sc, is_bottom);
    let cx = size.x * 0.5;
    let fw = u.extra.x * sc;
    let half = fw * 0.5;
    let vis = clamp(u.extra.y, 0.0, 1.0);
    if vis <= 0.0 {
        return vec4f(0.0);
    }

    let depth = (p.y - edge_y) * dir;
    let ly = depth + (1.0 - vis) * 32.0 * sc;
    let lx = (p.x - cx) + (p.y - mid_y) * LEAN;

    var out = vec4f(0.0);

    // 1. Outer ink halo (#030B17, W + 4 x 32)
    let d_ink = sd_edge_rect(lx, ly, -(half + 2.0 * sc), half + 2.0 * sc, 0.0, 32.0 * sc);
    out = over(out, ink, cov_fill(d_ink) * alpha);

    // 2. Idle steel frame (#7192AB, W x 30)
    let d_frame = sd_edge_rect(lx, ly, -half, half, 0.0, 30.0 * sc);
    out = over(out, steel, cov_fill(d_frame) * alpha);

    // 3. Inner surface (#081623, W - 4 x 28)
    let d_surf = sd_edge_rect(lx, ly, -(half - 2.0 * sc), half - 2.0 * sc, 0.0, 28.0 * sc);
    out = over(out, surface_rgb, cov_fill(d_surf) * alpha);

    // 4. Three -31 deg speed marks anchored ~10 px from the right inner border on both edges.
    let band_w = 44.0 * sc;
    let band_h = 5.0 * sc;
    var mp: vec2f;
    if is_bottom {
        let y_top = edge_y - (30.0 - (1.0 - vis) * 32.0) * sc;
        let y_bot = y_top + band_h;
        let x_origin = cx + (half - 57.0 * sc) - (y_bot - mid_y) * LEAN + band_h * TAN31;
        mp = vec2f(p.x - x_origin, p.y - y_top);
    } else {
        let y_top = (25.0 - (1.0 - vis) * 32.0) * sc;
        let x_origin = cx + (half - 54.0 * sc) - (y_top - mid_y) * LEAN;
        mp = vec2f(p.x - x_origin, p.y - y_top);
    }
    let d_mk = sd_speed_marks(mp, band_w, band_h);
    out = over(out, tint, cov_fill(d_mk) * alpha);

    // 5. Symmetric 3 px cyan contact progress bar flush against the screen edge.
    if progress > 0.0 {
        let g_half = (half - 2.0 * sc) * progress;
        let d_gauge = sd_edge_rect(lx, ly, -g_half, g_half, 0.0, 3.0 * sc);
        out = over(out, tint, cov_fill(d_gauge) * alpha);
    }

    // 6. Optional -31 deg oblique separator centered between prefix and workspace name.
    let sep_x_log = u.extra.z;
    if sep_x_log > -1000.0 {
        let y_text = select(15.5, 14.0, is_bottom);
        let y_prefix = y_text + dir * 0.75;
        let cy_sep = edge_y + dir * (y_prefix - (1.0 - vis) * 32.0) * sc;
        let cx_sep = cx + sep_x_log * sc - (cy_sep - mid_y) * LEAN;
        let sp = p - vec2f(cx_sep, cy_sep);
        let sep_dx = (abs(sp.x + sp.y * TAN31) - 0.75 * sc) * COS31;
        let sep_dy = abs(sp.y) - 5.5 * sc;
        let d_sep = max(sep_dx, sep_dy);
        out = over(out, steel, cov_fill(d_sep) * 0.85 * alpha);
    }

    return out;
}
