// Piecewise-linear horizontal torn-paper zigzag Y coordinate (un-skewed isotropic units)

fn fold_zigzag_y(qx: f32, yL: f32, yR: f32) -> f32 {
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

fn sd_fold_zigzag(q: vec2f, yL: f32, yR: f32) -> f32 {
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

// Normalized horizontal torn-paper zigzag (works at any card width, e.g. 556px metric cards)
fn fold_zigzag_y_norm(u_x: f32, yL: f32, yR: f32) -> f32 {
    if u_x < 0.197 {
        return mix(yL, yL - 10.0, clamp(u_x / 0.197, 0.0, 1.0));
    } else if u_x < 0.233 {
        return mix(yL - 10.0, yL + 8.0, (u_x - 0.197) / 0.036);
    } else if u_x < 0.457 {
        return mix(yL + 8.0, yL - 16.0, (u_x - 0.233) / 0.224);
    } else if u_x < 0.500 {
        return mix(yL - 16.0, yL + 2.0, (u_x - 0.457) / 0.043);
    } else if u_x < 0.720 {
        return mix(yL + 2.0, yR + 6.0, (u_x - 0.500) / 0.220);
    } else if u_x < 0.763 {
        return mix(yR + 6.0, yR - 10.0, (u_x - 0.720) / 0.043);
    }
    return mix(yR - 10.0, yR - 14.0, clamp((u_x - 0.763) / 0.237, 0.0, 1.0));
}

fn sd_fold_zigzag_norm(q: vec2f, span_w: f32, yL: f32, yR: f32) -> f32 {
    let p0 = vec2f(0.0, yL);
    let p1 = vec2f(span_w * 0.197, yL - 10.0);
    let p2 = vec2f(span_w * 0.233, yL + 8.0);
    let p3 = vec2f(span_w * 0.457, yL - 16.0);
    let p4 = vec2f(span_w * 0.500, yL + 2.0);
    let p5 = vec2f(span_w * 0.720, yR + 6.0);
    let p6 = vec2f(span_w * 0.763, yR - 10.0);
    let p7 = vec2f(span_w, yR - 14.0);
    var d = sd_seg(q, p0, p1);
    d = min(d, sd_seg(q, p1, p2));
    d = min(d, sd_seg(q, p2, p3));
    d = min(d, sd_seg(q, p3, p4));
    d = min(d, sd_seg(q, p4, p5));
    d = min(d, sd_seg(q, p5, p6));
    d = min(d, sd_seg(q, p6, p7));
    return d;
}

// Shared All-Out Cutout card background: idle/focus shadows, accent echo, 2px ink halo, #081623 fill.
fn paint_cutout_shell_bg(
    p: vec2f,
    size: vec2f,
    inset: f32,
    line: f32,
    s: f32,
    scale: f32,
    alpha: f32,
    border: f32,
    echo_rgb: vec3f,
) -> vec4f {
    let d = sd_para(p, size, inset);
    let half_line = line * 0.5;
    var out = vec4f(0.0);
    if border > 0.01 {
        let far = 8.5 * s;
        let d_far = sd_para(p - vec2f(-far, far), size, inset) - half_line;
        out = over(out, ink, cov_fill(d_far) * alpha * border);

        let echo = 6.0 * s;
        let d_echo = sd_para(p - vec2f(-echo, echo), size, inset) - half_line;
        out = over(out, echo_rgb, cov_fill(d_echo) * alpha * border);
    }
    if border < 0.99 {
        let idle_d = 5.5 * s;
        let d_idle = sd_para(p - vec2f(-idle_d, idle_d), size, inset) - half_line;
        out = over(out, ink, cov_fill(d_idle) * alpha * (1.0 - border));
    }
    let d_halo = d - (half_line + 2.0 * scale);
    out = over(out, ink, cov_fill(d_halo) * alpha);
    out = over(out, surface_bg, cov_fill(d) * alpha);
    return out;
}

// Shared All-Out Cutout card foreground: crisp 2px/4px border, sharp top-edge glint,
// and 3 oblique 31deg speed marks visible strictly on focus (border > 0.01).
fn paint_cutout_shell_fg(
    dst: vec4f,
    p: vec2f,
    size: vec2f,
    inset: f32,
    line: f32,
    s: f32,
    alpha: f32,
    border: f32,
    edge_t: f32,
    brightness: f32,
    rim_rgb: vec3f,
    mark_rgb: vec3f,
    mark_w: f32,
    mark_h: f32,
    right_pad: f32,
) -> vec4f {
    let d = sd_para(p, size, inset);
    let half_line = line * 0.5;
    var out = over(dst, rim_rgb, cov_stroke(d, line) * alpha);

    // Sharp top-edge white glint (38% width, zero blur, mirrors panels.wgsl)
    if edge_t > 0.0 && edge_t < 1.0 && brightness > 0.001 {
        let lean = size.y * LEAN;
        let span = max(size.x - lean - 2.0 * inset, 1.0);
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

    // 3 oblique 31deg speed marks straddling the top border on focused card only
    if border > 0.01 {
        let top_y = inset - half_line - 5.0 * s;
        let origin = vec2f(size.x - inset - right_pad - mark_w, top_y);
        let mp = p - origin;
        // Backing ink strip behind the 3 marks + 2px drop shadow so gaps stay razor-sharp
        let d_bg = sd_band(mp, 0.05 * mark_w, 1.02 * mark_w, mark_h);
        let d_sh = sd_band(mp - vec2f(2.0 * s, 2.0 * s), 0.05 * mark_w, 1.02 * mark_w, mark_h);
        out = over(out, ink, max(cov_fill(d_bg), cov_fill(d_sh)) * alpha * border);
        let d_mk = sd_speed_marks(mp, mark_w, mark_h);
        out = over(out, mark_rgb, cov_fill(d_mk) * alpha * border);
    }
    return out;
}
