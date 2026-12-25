//! Rain shader. The uniform block stays 64 bytes, matching `Ligne.wgsl`.
//! Reduced motion does not mount it. The mask is specific to this illustration.
use iced::{
    Rectangle, wgpu,
    widget::shader::{self, Pipeline},
};

pub const UNIFORM_BYTES: usize = 64;

const CITY: &[u8] = include_bytes!("../../docs/design/ligne-de-nuit/assets/city.png");

/// Decode the bundled RGB artwork just once, including for software rendering.
pub fn city() -> iced::advanced::image::Handle {
    static CITY_IMAGE: std::sync::OnceLock<iced::advanced::image::Handle> =
        std::sync::OnceLock::new();
    CITY_IMAGE
        .get_or_init(|| {
            let mut reader = png::Decoder::new(std::io::Cursor::new(CITY))
                .read_info()
                .expect("embedded city.png header");
            let mut buffer = vec![0; reader.output_buffer_size().expect("city.png size")];
            let info = reader
                .next_frame(&mut buffer)
                .expect("embedded city.png pixels");
            assert_eq!(
                (info.color_type, info.bit_depth),
                (png::ColorType::Rgb, png::BitDepth::Eight)
            );
            let mut rgba = Vec::with_capacity(info.buffer_size() / 3 * 4);
            for rgb in buffer[..info.buffer_size()].as_chunks::<3>().0 {
                rgba.extend_from_slice(rgb);
                rgba.push(255);
            }
            iced::advanced::image::Handle::from_rgba(info.width, info.height, rgba)
        })
        .clone()
}

const MASK: &[u8] = include_bytes!("../../docs/design/ligne-de-nuit/mask.png");
const SHADER: &str = include_str!("../../docs/design/ligne-de-nuit/Ligne.wgsl");

pub fn shown(reduced: bool) -> bool {
    !reduced
}

pub fn pack(
    size: [f32; 2],
    time: f32,
    pulse: f32,
    base: [f32; 4],
    hot: [f32; 4],
    cool: [f32; 4],
) -> [u8; UNIFORM_BYTES] {
    let mut bytes = [0; UNIFORM_BYTES];
    let values = [
        size[0], size[1], time, pulse, base[0], base[1], base[2], base[3], hot[0], hot[1], hot[2],
        hot[3], cool[0], cool[1], cool[2], cool[3],
    ];
    for (index, value) in values.into_iter().enumerate() {
        bytes[index * 4..index * 4 + 4].copy_from_slice(&value.to_ne_bytes());
    }
    bytes
}

pub fn decode_mask() -> Result<(u32, u32, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(MASK));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let mut buffer = vec![
        0;
        reader
            .output_buffer_size()
            .ok_or("taille de masque inconnue")?
    ];
    let info = reader
        .next_frame(&mut buffer)
        .map_err(|error| error.to_string())?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return Err("mask.png doit rester RGBA 8 bits, sans prémultiplication".into());
    }
    buffer.truncate(info.buffer_size());
    Ok((info.width, info.height, buffer))
}

#[derive(Debug, Clone, Copy)]
pub struct Rain {
    pub time: f32,
    pub pulse: f32,
    pub base: [f32; 4],
    pub hot: [f32; 4],
    pub cool: [f32; 4],
}

impl Rain {
    pub fn from_design(design: &crate::tokens::Design, time: f32, pulse: f32) -> Self {
        let color = |color: iced::Color| [color.r, color.g, color.b, 1.];
        Self {
            time,
            pulse,
            base: color(design.canvas),
            hot: color(design.accent),
            cool: color(design.cool),
        }
    }
}

impl<Message> shader::Program<Message> for Rain {
    type State = ();
    type Primitive = Self;

    fn draw(&self, _state: &(), _cursor: iced::mouse::Cursor, _bounds: Rectangle) -> Self {
        *self
    }
}

pub struct Gpu {
    render: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

impl Pipeline for Gpu {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Ligne"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Ligne uniform"),
            size: UNIFORM_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (width, height, pixels) = decode_mask().expect("mask.png");
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Ligne mask"),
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
            upload[to..to + unpadded as usize]
                .copy_from_slice(&pixels[from..from + unpadded as usize]);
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
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Ligne mask"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Ligne"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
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
            label: Some("Ligne"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Ligne"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        // WGSL emits premultiplied RGBA. Iced composites custom primitives
        // in a single-sample pass after resolving its MSAA geometry.
        let render = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Ligne"),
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
        }
    }
}

impl shader::Primitive for Rain {
    type Pipeline = Gpu;

    fn prepare(
        &self,
        pipeline: &mut Gpu,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        _bounds: &Rectangle,
        viewport: &shader::Viewport,
    ) {
        let physical = viewport.physical_size();
        let bytes = pack(
            [physical.width.max(1) as f32, physical.height.max(1) as f32],
            self.time,
            self.pulse,
            self.base,
            self.hot,
            self.cool,
        );
        queue.write_buffer(&pipeline.uniform, 0, &bytes);
    }

    fn draw(&self, pipeline: &Gpu, pass: &mut wgpu::RenderPass<'_>) -> bool {
        pass.set_pipeline(&pipeline.render);
        pass.set_bind_group(0, &pipeline.bind, &[]);
        pass.draw(0..3, 0..1);
        true
    }
}
