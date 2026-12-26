//! Analytic SDF WGSL renderer for skewed (-7 deg) cards, 31 deg speed marks,
//! and GPU-sampled cast.png portraits. Produces 256-level subpixel antialiasing
//! (`fwidth` + `smoothstep`) without MSAA4 staircase artifacts.
use iced::{
    Color, Rectangle, wgpu,
    widget::shader::{self, Pipeline},
};
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

const MAX_SLOTS: u32 = 128;
const STRIDE: u64 = 256;
const UNIFORM_BYTES: usize = 96; // 6 * vec4f

const WGSL: &str = include_str!("plate.wgsl");
const CAST: &[u8] = include_bytes!("../../docs/design/ligne-de-nuit/assets/cast.png");

fn decode_rgb_png(bytes: &[u8], label: &str) -> (u32, u32, Vec<u8>) {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder
        .read_info()
        .unwrap_or_else(|e| panic!("embedded {label} header: {e}"));
    let mut buffer = vec![0; reader.output_buffer_size().expect("embedded png size")];
    let info = reader
        .next_frame(&mut buffer)
        .unwrap_or_else(|e| panic!("embedded {label} pixels: {e}"));
    let rgba = match info.color_type {
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(info.buffer_size() / 3 * 4);
            for rgb in buffer[..info.buffer_size()].as_chunks::<3>().0 {
                out.extend_from_slice(rgb);
                out.push(255);
            }
            out
        }
        png::ColorType::Rgba => buffer[..info.buffer_size()].to_vec(),
        other => panic!("unsupported {label} color type: {other:?}"),
    };
    (info.width, info.height, rgba)
}

fn upload_rgba_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    width: u32,
    height: u32,
    pixels: &[u8],
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let unpadded = width * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded = unpadded.div_ceil(align) * align;
    let mut upload = vec![0; (padded * height) as usize];
    for row in 0..height {
        let from = (row * unpadded) as usize;
        let to = (row * padded) as usize;
        upload[to..to + unpadded as usize].copy_from_slice(&pixels[from..from + unpadded as usize]);
    }
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &upload,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(padded),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

#[derive(Debug, Clone, Copy)]
pub enum Mode {
    WorkspaceCard {
        index: usize,
        zoom: f32,
        filter: f32,
    },
    Metric,
    Strip,
    Power {
        lit: f32,
    },
    LauncherCard {
        selected: bool,
        activating: bool,
        slot: usize,
    },
    SkewPill {
        shadow_px: f32,
    },
    SearchRule,
    EmptyRail,
    EmptyMarks,
    OsdCard {
        scale_x: f32,
    },
    NotifToolbar {
        dnd: bool,
    },
    NotifToast {
        urgency: u8,
        has_actions: bool,
        confirming: bool,
        hover: f32,
        swipe_ready: bool,
        timeout_progress: Option<f32>,
    },
    DndBanner,
    Veil {
        variant: u8,
    },
    ActionFill {
        level: f32,
    },
    Playhead {
        elapsed: u8,
        steel: Color,
    },
    TransportPlate {
        direction: f32,
        lit: f32,
        base: Color,
        edge: Color,
    },
    LockBanner {
        bg: Color,
    },
    /// Lock screen rule: `sweep` < 0 disables the PAM sweep.
    LockRule {
        sweep: f32,
    },
    /// Lock screen masked glyphs. `pose` (border, slice, edge, brightness) = caret RGBA.
    LockPips {
        count: f32,
        new_from: f32,
        raw_t: f32,
        eased_t: f32,
        caret: f32,
    },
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
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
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
        let (cast_w, cast_h, cast_pixels) = decode_rgb_png(CAST, "cast.png");
        let tex_view = upload_rgba_texture(
            device,
            queue,
            "PlateSDF cast.png",
            cast_w,
            cast_h,
            &cast_pixels,
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("PlateSDF cast sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("PlateSDF"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: std::num::NonZeroU64::new(UNIFORM_BYTES as u64),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("PlateSDF"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &uniform,
                        offset: 0,
                        size: std::num::NonZeroU64::new(UNIFORM_BYTES as u64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&tex_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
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
        let (kind, lit, active_flag, extra) = match p.mode {
            Mode::WorkspaceCard {
                index,
                zoom,
                filter,
            } => (
                0.0_f32,
                0.0_f32,
                f32::from(p.active),
                [(index % 5) as f32, zoom, filter, (index + 1) as f32],
            ),
            Mode::Metric => (2.0, 0.0, f32::from(p.active), [0.0; 4]),
            Mode::Strip => (3.0, 0.0, f32::from(p.active), [0.0; 4]),
            Mode::Power { lit } => (4.0, lit, f32::from(p.active), [0.0; 4]),
            Mode::LauncherCard {
                selected,
                activating,
                slot,
            } => (
                5.0,
                f32::from(activating),
                f32::from(selected),
                [slot as f32, 0.0, 0.0, 0.0],
            ),
            Mode::SkewPill { shadow_px } => (6.0, shadow_px, 0.0, [0.0; 4]),
            Mode::SearchRule => (7.0, 0.0, 0.0, [0.0; 4]),
            Mode::EmptyRail => (8.0, 0.0, 0.0, [0.0; 4]),
            Mode::EmptyMarks => (9.0, 0.0, 0.0, [0.0; 4]),
            Mode::OsdCard { scale_x } => (10.0, 0.0, f32::from(p.active), [scale_x, 0.0, 0.0, 0.0]),
            Mode::NotifToolbar { dnd } => (11.0, 0.0, f32::from(dnd), [0.0; 4]),
            Mode::NotifToast {
                urgency,
                has_actions,
                confirming,
                hover,
                swipe_ready,
                timeout_progress,
            } => (
                12.0,
                hover,
                f32::from(swipe_ready),
                [
                    f32::from(urgency),
                    timeout_progress.unwrap_or(-1.0),
                    f32::from(has_actions),
                    f32::from(confirming),
                ],
            ),
            Mode::DndBanner => (13.0, 0.0, 0.0, [0.0; 4]),
            Mode::Veil { variant } => (14.0, f32::from(variant), 0.0, [0.0; 4]),
            Mode::ActionFill { level } => (15.0, level, 0.0, [0.0; 4]),
            Mode::Playhead { elapsed, steel } => (
                16.0,
                f32::from(elapsed),
                0.0,
                [steel.r, steel.g, steel.b, steel.a],
            ),
            Mode::TransportPlate {
                direction,
                lit,
                base,
                edge,
            } => (17.0, lit, direction, [edge.r, edge.g, edge.b, base.a]),
            Mode::LockBanner { bg } => (18.0, 0.0, 0.0, [bg.r, bg.g, bg.b, bg.a]),
            Mode::LockRule { sweep } => (19.0, 0.0, 0.0, [sweep, 0.0, 0.0, 0.0]),
            Mode::LockPips {
                count,
                new_from,
                raw_t,
                eased_t,
                caret,
            } => (20.0, eased_t, 0.0, [count, new_from, raw_t, caret]),
        };
        let (pose_x, pose_y, pose_z, pose_w) = match p.mode {
            Mode::TransportPlate { base, .. } => (base.r, base.g, base.b, base.a),
            _ => (p.border, p.slice, p.edge, p.brightness),
        };
        let values: [f32; 24] = [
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
            pose_x,
            pose_y,
            pose_z,
            pose_w,
            kind,
            lit,
            f32::from(pipeline.is_srgb),
            active_flag,
            extra[0],
            extra[1],
            extra[2],
            extra[3],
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
