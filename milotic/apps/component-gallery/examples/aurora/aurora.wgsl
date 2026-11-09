struct Uniforms { time: f32, aspect: f32, width: f32, height: f32, cursor: vec2f, pulse: f32, padding: f32, accent: vec4f }
@group(0) @binding(0) var<uniform> scene: Uniforms;

struct Vertex { @builtin(position) position: vec4f, @location(0) uv: vec2f }
@vertex fn vertex(@builtin(vertex_index) i: u32) -> Vertex {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Vertex(vec4f(p * 2.0 - 1.0, 0.0, 1.0), vec2f(p.x, 1.0 - p.y));
}
fn hash(p: vec2f) -> f32 {
    return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.5453);
}
fn noise(p: vec2f) -> f32 {
    let cell = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(cell), hash(cell + vec2f(1, 0)), u.x),
        mix(hash(cell + vec2f(0, 1)), hash(cell + vec2f(1, 1)), u.x), u.y);
}
fn rounded_box(p: vec2f, half_size: vec2f, radius: f32) -> f32 {
    let q = abs(p) - half_size + radius;
    return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}
@fragment fn fragment(in: Vertex) -> @location(0) vec4f {
    let uv = in.uv;
    let t = scene.time * 0.065;
    var color = mix(vec3f(0.003, 0.006, 0.022), vec3f(0.012, 0.025, 0.065), uv.y);
    let p = vec2f(uv.x * scene.aspect, uv.y);
    // Layered curtains: a narrow bright hem dissolves into tall translucent folds.
    for (var layer = 0; layer < 4; layer++) {
        let l = f32(layer);
        let x = p.x * (1.6 + l * 0.23) + l * 3.7;
        let warp = noise(vec2f(x * 1.3 + t * 0.4, l + t * 0.23));
        let ridge = 0.47 + l * 0.065 + 0.11 * sin(x * 2.1 + t + l)
            + 0.065 * sin(x * 4.7 - t * 0.7) + (warp - 0.5) * 0.14;
        let d = ridge - uv.y;
        let folds = 0.45 + 0.55 * noise(vec2f(x * 36.0 + warp * 5.0, t * 0.45 + l));
        let veil = exp(-max(d, 0.0) * 8.0) * smoothstep(-0.025, 0.025, d);
        let hem = exp(-abs(d) * 85.0) * 0.4;
        let hue = 0.5 + 0.5 * sin(x * 1.2 + l * 1.7 + t * 0.3);
        let tint = mix(vec3f(0.035, 0.75, 0.51), vec3f(0.38, 0.10, 0.70), hue);
        color += tint * (veil * folds * 0.22 + hem * 0.32);
    }
    // A tiled field keeps the particle cost constant at any screen size.
    for (var layer = 0; layer < 3; layer++) {
        let l = f32(layer);
        let density = 24.0 - l * 6.0;
        let q = (p + vec2f(t * (0.012 + l * 0.014), -t * (0.018 + l * 0.01))) * density;
        let cell = floor(q);
        let seed = hash(cell + l * 51.0);
        let center = vec2f(0.18) + vec2f(seed, hash(cell + 19.0)) * 0.64;
        let distance = length(fract(q) - center);
        let radius = 0.012 + l * 0.007;
        let core = exp(-distance * distance / (radius * radius));
        let halo = exp(-distance * distance / (radius * radius * 14.0));
        let shimmer = 0.65 + 0.35 * sin(t * 1.5 + seed * 40.0);
        color += vec3f(0.48, 0.77, 0.85) * (core + halo * 0.08) * shimmer * step(0.68, seed) * (0.3 + l * 0.22);
    }
    let vignette = 1.0 - 0.42 * smoothstep(0.2, 0.8, length((uv - 0.5) * vec2f(1.0, 0.8)));
    color = vec3f(1.0) - exp(-color * vignette);
    color *= 0.45;
    let pixel = uv * vec2f(scene.width, scene.height);
    // Same 240 × 56 button and 40 px bottom inset as the native Iced layout.
    let center = vec2f(scene.width * 0.5, scene.height - 68.0);
    let local = pixel - center;
    let shape = rounded_box(local, vec2f(120.0, 28.0), 12.0);
    let hovered = 1.0 - smoothstep(-1.0, 1.0,
        rounded_box(scene.cursor - center, vec2f(120.0, 28.0), 12.0));
    let light = exp(-length(pixel - scene.cursor) / 75.0) * hovered;
    let inside = 1.0 - smoothstep(-0.8, 0.8, shape);
    let tint = pow((scene.accent.rgb + 0.055) / 1.055, vec3f(2.4));
    color += tint * (exp(-abs(shape) / 16.0) * light * 0.3);
    color = mix(color, vec3f(0.025, 0.065, 0.075) + tint * light * 0.35, inside);
    let progress = clamp(scene.pulse, 0.0, 1.0);
    // Brief, contained feedback: duration and easing are resolved from brand tokens in Rust.
    let feedback = exp(-abs(shape + progress * 12.0) / 5.0);
    color += tint * feedback * (1.0 - progress) * inside * 0.3;
    let panel = rounded_box(pixel - vec2f(scene.width, scene.height) * 0.5,
        vec2f(scene.width, scene.height) * 0.5, 20.0);
    color = mix(vec3f(0.00303527, 0.00439144, 0.00802319), color,
        1.0 - smoothstep(-1.0, 0.0, panel));
    return vec4f(color, 1.0);
}
