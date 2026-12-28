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
