//! Analytic SDF WGSL renderer for skewed (-7 deg) cards and system tiles.
//! Produces 256-level subpixel antialiasing on diagonal edges without MSAA4
//! staircase artifacts or per-frame CPU tessellation.
use iced::{
    Color, Rectangle, wgpu,
    widget::shader::{self, Pipeline},
};
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

const MAX_SLOTS: u32 = 64;
const STRIDE: u64 = 256;
const UNIFORM_BYTES: usize = 80; // 5 * vec4f

const WGSL: &str = r#"
struct Uniforms {
    bounds: vec4f,   // (x, y, width, height) in physical pixels
    metrics: vec4f,  // (s_phys, inset_phys, line_phys, alpha)
    color: vec4f,    // (r, g, b, scale)
    pose: vec4f,     // (border, slice, edge, brightness)
    mode: vec4f,     // (kind: 0=CardBack, 1=CardRim, 2=Metric, 3=Strip, 4=Power, lit, 0, 0)
};

@group(0) @binding(0) var<uniform> u: Uniforms;

const LEAN: f32 = 0.12278456;
const COS7: f32 = 0.99254615;
const TAN31: f32 = 0.60086062;
const COS31: f32 = 0.85716730;
const TAN20: f32 = 0.36397023;

@vertex fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let v = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(v * 2.0 - 1.0, 0.0, 1.0);
}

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
    return clamp(0.5 - d, 0.0, 1.0);
}

fn cov_stroke(d: f32, width: f32) -> f32 {
    return clamp(0.5 - (abs(d) - width * 0.5), 0.0, 1.0);
}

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

@fragment fn fragment(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let alpha = u.metrics.w;
    if alpha <= 0.0 {
        return vec4f(0.0);
    }
    let p = pos.xy - u.bounds.xy;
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
    let kind = i32(u.mode.x + 0.5);
    let lit = u.mode.y;
    let is_active = u.mode.w;

    let d = sd_para(p, size, inset);
    var out = vec4f(0.0);

    let ink = vec3f(3.0 / 255.0, 11.0 / 255.0, 23.0 / 255.0);
    let shadow_sys = vec3f(2.0 / 255.0, 9.0 / 255.0, 20.0 / 255.0);
    let cyan = vec3f(69.0 / 255.0, 250.0 / 255.0, 1.0);

    if kind == 0 {
        // CardBack: far ink shadow, cyan echo, idle ink shadow, 2px ink halo, dark fill.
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
        let fill_rgb = vec3f(8.0 / 255.0, 19.0 / 255.0, 35.0 / 255.0);
        out = over(out, fill_rgb, cov_fill(d) * alpha);
    } else if kind == 1 {
        // CardRim: active badge (flush right at top: 1.25vw), crisp antialiased border, slice sheen, top edge glow, 31deg speed marks.
        if is_active > 0.5 {
            let b_top = inset + 24.0 * s;
            let b_h = 30.0 * s;
            let b_w = 82.0 * s;
            let right_at_y = size.x - inset - (p.y - inset) * LEAN;
            let dl = ((right_at_y - b_w) - p.x) * COS7;
            let dr = (p.x - right_at_y) * COS7;
            let dt = b_top - p.y;
            let db = p.y - (b_top + b_h);
            let d_badge = max(max(dl, dr), max(dt, db));
            out = over(out, cyan, cov_fill(d_badge) * cov_fill(d) * alpha);
        }

        out = over(out, tint, cov_stroke(d, line) * alpha);

        if slice_t > 0.0 && slice_t < 1.0 {
            let fill_cov = cov_fill(d);
            if fill_cov > 0.0 {
                let skew = size.y * TAN20;
                let center_x = size.x * (2.6 * slice_t - 0.8) - skew * 0.5;
                let extent = (size.x + skew) * 0.1;
                let nx = cos(0.34906585);
                let ny = sin(0.34906585);
                let dist = abs((p.x - center_x) * nx + p.y * ny);
                let sheen_a = max(0.0, 1.0 - dist / max(extent, 1.0)) * (122.0 / 255.0);
                let sheen_rgb = vec3f(209.0 / 255.0, 1.0, 1.0);
                out = over(out, sheen_rgb, sheen_a * fill_cov * alpha);
            }
        }

        if edge_t > 0.0 && edge_t < 1.0 {
            let lean = size.y * LEAN;
            let span = size.x - lean - 2.0 * inset;
            let ex0 = lean + inset + span * edge_t * 0.38 * 1.42;
            let ew = span * 0.38;
            if p.x >= ex0 && p.x <= min(size.x - inset, ex0 + ew) {
                let ey = abs(p.y - inset) - line * 0.5;
                let y_cov = clamp(0.5 - ey, 0.0, 1.0);
                let t = (p.x - ex0) / max(ew, 1.0);
                let tri = 1.0 - abs(2.0 * t - 1.0);
                out = over(out, vec3f(1.0), tri * y_cov * brightness * alpha);
            }
        }

        if border > 0.01 {
            let band_w = 64.0 * s;
            let band_h = 9.6 * s;
            let top_y = inset - line * 0.5 - 2.0 * s;
            let origin = vec2f(size.x - inset - 20.0 * s - band_w, top_y);
            let mp = p - origin;
            let d_sh = sd_speed_marks(mp - vec2f(2.0 * s, 2.0 * s), band_w, band_h);
            out = over(out, ink, cov_fill(d_sh) * alpha * border);
            let d_mk = sd_speed_marks(mp, band_w, band_h);
            out = over(out, tint, cov_fill(d_mk) * alpha * border);
        }
    } else if kind == 2 {
        // Metric tile: drop shadow, solid #071523fa fill, subtle grid lines, 135deg gradient border, speed marks.
        let sh = 0.0024 * 1920.0 * s;
        let d_sh = sd_para(p - vec2f(-sh, sh), size, inset);
        out = over(out, shadow_sys, cov_fill(d_sh) * alpha);

        let base = vec3f(7.0 / 255.0, 21.0 / 255.0, 35.0 / 255.0);
        let fill_cov = cov_fill(d);
        out = over(out, base, fill_cov * (250.0 / 255.0) * alpha);

        if fill_cov > 0.0 && p.x >= 44.0 * s && p.x <= size.x - 44.0 * s {
            for (var n = 0; n <= 4; n = n + 1) {
                let gy = size.y * (0.36 + f32(n) * 0.10);
                let g_cov = clamp(0.5 - abs(p.y - gy), 0.0, 1.0);
                if g_cov > 0.0 {
                    out = over(out, tint, g_cov * 0.16 * fill_cov * alpha);
                }
            }
        }

        let end_pt = vec2f(size.x * 0.65, size.y * 0.65);
        let gt = clamp(dot(p, end_pt) / max(dot(end_pt, end_pt), 1.0), 0.0, 1.0);
        let rim_rgb = mix(tint, vec3f(66.0 / 255.0, 89.0 / 255.0, 118.0 / 255.0), gt);
        out = over(out, rim_rgb, cov_stroke(d, 2.0 * scale) * alpha);

        let band_w = 49.0 * s;
        let band_h = 7.0 * s;
        let top_y = inset - scale - 2.0 * s;
        let origin = vec2f(size.x - inset - 20.0 * s - band_w, top_y);
        let d_mk = sd_speed_marks(p - origin, band_w, band_h);
        out = over(out, tint, cov_fill(d_mk) * alpha);
    } else if kind == 3 {
        // Strip tile: drop shadow, solid #091b2cf7 fill, 1.5px #47738a border, 2px top accent rule.
        let sh = 0.0022 * 1920.0 * s;
        let d_sh = sd_para(p - vec2f(-sh, sh), size, inset);
        out = over(out, shadow_sys, cov_fill(d_sh) * alpha);

        let fill_rgb = vec3f(9.0 / 255.0, 27.0 / 255.0, 44.0 / 255.0);
        out = over(out, fill_rgb, cov_fill(d) * (247.0 / 255.0) * alpha);

        let rim = vec3f(71.0 / 255.0, 115.0 / 255.0, 138.0 / 255.0);
        out = over(out, rim, cov_stroke(d, 1.5 * scale) * alpha);

        let left = inset + (size.y - 2.0 * inset) * LEAN;
        let right = size.x - inset;
        let top_x = clamp(0.5 - max(left - p.x, p.x - right), 0.0, 1.0);
        let top_y = clamp(0.5 - (abs(p.y - inset) - 1.0 * scale), 0.0, 1.0);
        out = over(out, tint, top_x * top_y * alpha);
    } else if kind == 4 {
        // Power button: drop shadow, warm dark/lit fill, 1.5px #944b4c border, 2px #ff887f top rule.
        let sh = 0.0022 * 1920.0 * s;
        let d_sh = sd_para(p - vec2f(-sh, sh), size, inset);
        out = over(out, shadow_sys, cov_fill(d_sh) * alpha);

        let rest_rgb = vec3f(41.0 / 255.0, 25.0 / 255.0, 36.0 / 255.0);
        let hot_rgb = vec3f(1.0, 136.0 / 255.0, 127.0 / 255.0);
        let fill_rgb = mix(rest_rgb, hot_rgb, lit);
        let fill_a = mix(250.0 / 255.0, 1.0, lit);
        out = over(out, fill_rgb, cov_fill(d) * fill_a * alpha);

        let rim = vec3f(148.0 / 255.0, 75.0 / 255.0, 76.0 / 255.0);
        out = over(out, rim, cov_stroke(d, 1.5 * scale) * alpha);

        let left = inset + (size.y - 2.0 * inset) * LEAN;
        let right = size.x - inset;
        let top_x = clamp(0.5 - max(left - p.x, p.x - right), 0.0, 1.0);
        let top_y = clamp(0.5 - (abs(p.y - inset) - 1.0 * scale), 0.0, 1.0);
        out = over(out, hot_rgb, top_x * top_y * alpha);
    }

    return out;
}
"#;

#[derive(Debug, Clone, Copy)]
pub enum Mode {
    CardBack,
    CardRim,
    Metric,
    Strip,
    Power { lit: f32 },
}

#[derive(Debug, Clone)]
pub struct PlateProgram {
    pub color: Color,
    pub s: f32,
    pub inset: f32,
    pub line: f32,
    pub alpha: f32,
    pub border: f32,
    pub slice: f32,
    pub edge: f32,
    pub brightness: f32,
    pub active: bool,
    pub mode: Mode,
}

#[derive(Debug, Clone)]
pub struct PlatePrimitive {
    program: PlateProgram,
    slot: Arc<AtomicU32>,
}

impl<Message> shader::Program<Message> for PlateProgram {
    type State = ();
    type Primitive = PlatePrimitive;

    fn draw(
        &self,
        _state: &(),
        _cursor: iced::mouse::Cursor,
        _bounds: Rectangle,
    ) -> PlatePrimitive {
        PlatePrimitive {
            program: self.clone(),
            slot: Arc::new(AtomicU32::new(0)),
        }
    }
}

pub struct PlatePipeline {
    render: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    is_srgb: bool,
    next: u32,
}

impl Pipeline for PlatePipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("PlateSDF"),
            source: wgpu::ShaderSource::Wgsl(WGSL.into()),
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("PlateSDF uniform ring"),
            size: STRIDE * MAX_SLOTS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("PlateSDF"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: std::num::NonZeroU64::new(UNIFORM_BYTES as u64),
                },
                count: None,
            }],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("PlateSDF"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniform,
                    offset: 0,
                    size: std::num::NonZeroU64::new(UNIFORM_BYTES as u64),
                }),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("PlateSDF"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let render = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("PlateSDF"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vertex"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                ..Default::default()
            },
            multiview: None,
            cache: None,
        });
        Self {
            render,
            uniform,
            bind,
            is_srgb: format.is_srgb(),
            next: 0,
        }
    }
}

impl shader::Primitive for PlatePrimitive {
    type Pipeline = PlatePipeline;

    fn prepare(
        &self,
        pipeline: &mut PlatePipeline,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &shader::Viewport,
    ) {
        let slot = pipeline.next % MAX_SLOTS;
        pipeline.next = pipeline.next.wrapping_add(1);
        self.slot.store(slot, Ordering::Relaxed);

        let scale = viewport.scale_factor();
        let p = &self.program;
        let (kind, lit) = match p.mode {
            Mode::CardBack => (0.0_f32, 0.0_f32),
            Mode::CardRim => (1.0, 0.0),
            Mode::Metric => (2.0, 0.0),
            Mode::Strip => (3.0, 0.0),
            Mode::Power { lit } => (4.0, lit),
        };
        let values: [f32; 20] = [
            bounds.x * scale,
            bounds.y * scale,
            bounds.width * scale,
            bounds.height * scale,
            p.s * scale,
            p.inset * scale,
            p.line * scale,
            p.alpha,
            p.color.r,
            p.color.g,
            p.color.b,
            scale,
            p.border,
            p.slice,
            p.edge,
            p.brightness,
            kind,
            lit,
            f32::from(pipeline.is_srgb),
            f32::from(p.active),
        ];
        let mut bytes = [0u8; UNIFORM_BYTES];
        for (i, v) in values.into_iter().enumerate() {
            bytes[i * 4..i * 4 + 4].copy_from_slice(&v.to_ne_bytes());
        }
        queue.write_buffer(&pipeline.uniform, slot as u64 * STRIDE, &bytes);
    }

    fn draw(&self, pipeline: &PlatePipeline, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let slot = self.slot.load(Ordering::Relaxed);
        pass.set_pipeline(&pipeline.render);
        pass.set_bind_group(0, &pipeline.bind, &[slot * STRIDE as u32]);
        pass.draw(0..3, 0..1);
        true
    }
}
