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

fn ease_out3(x: f32) -> f32 {
    let c = clamp(x, 0.0, 1.0);
    return 1.0 - (1.0 - c) * (1.0 - c) * (1.0 - c);
}

fn cov_stroke(d: f32, width: f32) -> f32 {
    let sd = abs(d) - width * 0.5;
    let aa = max(fwidth(sd) * 0.5, 0.5);
    return 1.0 - smoothstep(-aa, aa, sd);
}
