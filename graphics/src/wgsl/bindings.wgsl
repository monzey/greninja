// Analytic SDF WGSL renderer for Milotic ("Ligne de nuit").
// Renders -7 deg parallelograms, 31 deg speed marks, and GPU-sampled cast.png portraits
// with smoothstep + fwidth subpixel antialiasing (256 alpha levels, zero MSAA4 staircase).

struct Uniforms {
    bounds: vec4f,   // (x, y, width, height) in physical pixels
    metrics: vec4f,  // (s_phys, inset_phys, line_phys, alpha)
    color: vec4f,    // (r, g, b, scale)
    pose: vec4f,     // (border, slice, edge, brightness) OR (fill.r, fill.g, fill.b, fill.a)
    mode: vec4f,     // (kind, lit, is_srgb, is_active)
    extra: vec4f,    // (portrait_slot, zoom, filter, reserved)
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var cast_tex: texture_2d<f32>;
@group(0) @binding(2) var linear_clamp: sampler;

@vertex fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let v = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(v * 2.0 - 1.0, 0.0, 1.0);
}
