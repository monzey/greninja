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

    let color_k = select(1.0, 0.68, vignette_mode > 1.5);
    let shard2 = mix(base_ink, accent, 0.085 * color_k);
    let shard1 = mix(base_ink, accent, 0.165 * color_k);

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

    let low_card = iso_h < 105.0;
    var amp = 1.0;
    var max_cut = min(iso_w * 0.48, 250.0);
    if vignette_mode > 1.5 {

        max_cut = min(iso_w * 0.30, 130.0);
        amp = 0.78;
    } else if vignette_mode > 0.5 && iso_w < 540.0 {

        max_cut = min(iso_w * 0.22, 100.0);
        amp = 0.62;
    } else if iso_w > 560.0 {

        max_cut = min(iso_w * 0.42, 315.0);
    } else if low_card && iso_w < 460.0 {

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
