// Géométrie en px logiques. Une instance par couche, du fond vers le texte.
struct Layer {
    bounds: vec4f,
    color: vec4f,
    end_color: vec4f,
    // nombre de points (0 = libellé), rayon du trait, réservés
    shape: vec4f,
    vertices: array<vec4f, 4>,
};

struct Scene {
    viewport: vec4f, // origine et taille physiques de la primitive
    card: vec4f,     // taille logique du cartouche, échelle, front de sortie
    label: vec4f,    // dimensions du champ, densité, position du défilement
    overflow: f32,
    layers: array<Layer, 16>,
};

@group(0) @binding(0) var<uniform> scene: Scene;
@group(0) @binding(1) var<storage, read> glyphs: array<f32>;

struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) index: u32,
};

@vertex fn vertex(@builtin(vertex_index) vertex_id: u32, @builtin(instance_index) index: u32) -> Vertex {
    let box = scene.layers[index].bounds;
    let corner = vec2f(f32(vertex_id & 1u), f32(vertex_id >> 1u));
    let point = box.xy + box.zw * corner + vec2f(12., 2.);
    let uv = point * scene.card.z / scene.viewport.zw;
    return Vertex(vec4f(uv * vec2f(2., -2.) + vec2f(-1., 1.), 0., 1.), index);
}

fn vertex_at(index: u32, i: u32) -> vec2f {
    let pair = scene.layers[index].vertices[i / 2u];
    return select(pair.xy, pair.zw, (i & 1u) != 0u);
}

// Une polyligne ouverte est l'union des capsules de ses segments.
// Le test de parité donne le signe des polygones, y compris les facettes concaves.
fn distance_to_path(p: vec2f, index: u32, n: u32, radius: f32) -> f32 {
    var best = 1e10;
    var inside = false;
    var a = vertex_at(index, n - 1u);
    for (var i = 0u; i < n; i++) {
        let b = vertex_at(index, i);
        if radius == 0. || i != 0u {
            let v = b - a;
            let t = clamp(dot(p - a, v) / max(dot(v, v), 1e-6), 0., 1.);
            let d = p - a - t * v;
            best = min(best, dot(d, d));
            if (a.y > p.y) != (b.y > p.y) {
                if p.x < a.x + v.x * (p.y - a.y) / v.y {
                    inside = !inside;
                }
            }
        }
        a = b;
    }
    let distance = sqrt(best);
    return select(select(distance, -distance, inside), distance - radius, radius > 0.);
}

fn distance_at(p: vec2i) -> f32 {
    if any(p < vec2i(0)) || any(p >= vec2i(scene.label.xy)) { return 2.; }
    return glyphs[u32(p.y) * u32(scene.label.x) + u32(p.x)];
}

fn label_distance(p: vec2f) -> f32 {
    let xy = p * scene.label.z - 0.5;
    let base = vec2i(floor(xy));
    let f = fract(xy);
    return mix(
        mix(distance_at(base), distance_at(base + vec2i(1,0)), f.x),
        mix(distance_at(base + vec2i(0,1)), distance_at(base + vec2i(1,1)), f.x),
        f.y);
}

@fragment fn fragment(in: Vertex) -> @location(0) vec4f {
    let p = (in.position.xy - scene.viewport.xy) / scene.card.z - vec2f(12., 2.);
    let layer = scene.layers[in.index];
    let count = u32(layer.shape.x);
    let extent = scene.card.xy;
    let t = clamp(dot(p, extent) / dot(extent, extent), 0., 1.);
    var color = mix(layer.color, layer.end_color, t);
    var distance: f32;
    if count == 0u {
        let q = p - layer.bounds.xy;
        let hidden = vec2f(scene.label.w, scene.overflow - scene.label.w);
        let edges = vec2f(q.x, layer.bounds.z - q.x);
        let fade = clamp((edges + 8. - clamp(hidden, vec2f(0.), vec2f(8.))) / 8., vec2f(0.), vec2f(1.));
        color.a *= fade.x * fade.y;
        distance = label_distance(q + vec2f(scene.label.w, 0.));
    } else {
        distance = distance_to_path(p, in.index, count, layer.shape.y);
    }
    let sd = max(distance, p.x - scene.card.w);
    let aa = max(fwidth(sd), 1. / scene.card.z);
    let alpha = color.a * (1. - smoothstep(-0.65 * aa, 0.65 * aa, sd));
    return vec4f(color.rgb * alpha, alpha);
}
