fn srgb_channel(c: f32) -> f32 {
    if c <= 0.04045 {
        return c / 12.92;
    }
    return pow((c + 0.055) / 1.055, 2.4);
}

fn to_target(rgb: vec3f) -> vec3f {
    if u.mode.z > 0.5 {
        return vec3f(srgb_channel(rgb.x), srgb_channel(rgb.y), srgb_channel(rgb.z));
    }
    return rgb;
}

fn over(dst: vec4f, rgb: vec3f, a: f32) -> vec4f {
    let c = clamp(a, 0.0, 1.0);
    let lin = to_target(rgb);
    return vec4f(lin * c + dst.rgb * (1.0 - c), c + dst.a * (1.0 - c));
}

// Distance from point p to segment a..b (used for razor-sharp All-Out Cutout zigzag edges)
fn sd_seg(p: vec2f, a: vec2f, b: vec2f) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0.0, 1.0);
    return length(pa - ba * h);
}
