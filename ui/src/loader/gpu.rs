//! Un appel de dessin instancié. L’atlas SDF reste sur le GPU entre deux libellés.
use super::{
    label::{DENSITY, Field},
    sdf::Scene,
};
use iced::{
    Rectangle,
    wgpu::{self, util::DeviceExt},
    widget::shader,
};
use std::sync::{
    Arc, Weak,
    atomic::{AtomicUsize, Ordering},
};

const MAX_LAYERS: usize = 16;
const UNIFORM_BYTES: u64 = (4 + 8 * MAX_LAYERS as u64) * 16;

#[derive(Debug)]
pub struct Primitive {
    scene: Scene,
    slot: AtomicUsize,
}

impl Primitive {
    pub fn new(scene: Scene) -> Self {
        Self {
            scene,
            slot: AtomicUsize::new(0),
        }
    }
}

struct Slot {
    field: Weak<Field>,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
}

pub struct Pipeline {
    render: wgpu::RenderPipeline,
    slots: Vec<Slot>,
    next: usize,
    srgb: bool,
}

impl shader::Pipeline for Pipeline {
    fn new(device: &wgpu::Device, _: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Loader SDF"),
            source: wgpu::ShaderSource::Wgsl(greninja_graphics::SDF.into()),
        });
        let render = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Loader SDF"),
            layout: None,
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
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        Self {
            render,
            slots: Vec::new(),
            next: 0,
            srgb: format.is_srgb(),
        }
    }

    fn trim(&mut self) {
        self.slots.truncate(self.next);
        self.next = 0;
    }
}

impl Pipeline {
    fn allocate(&self, device: &wgpu::Device, field: &Arc<Field>) -> Slot {
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Loader SDF — animation"),
            size: UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let distances: Vec<u8> = field.values.iter().flat_map(|x| x.to_ne_bytes()).collect();
        let atlas = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Loader SDF — libellé"),
            contents: &distances,
            usage: wgpu::BufferUsages::STORAGE,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Loader SDF"),
            layout: &self.render.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: atlas.as_entire_binding(),
                },
            ],
        });
        Slot {
            field: Arc::downgrade(field),
            uniform,
            group,
        }
    }
}

impl shader::Primitive for Primitive {
    type Pipeline = Pipeline;
    fn prepare(
        &self,
        pipe: &mut Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &shader::Viewport,
    ) {
        let scene = &self.scene;
        let slot = pipe.next;
        pipe.next += 1;
        self.slot.store(slot, Ordering::Relaxed);
        if slot == pipe.slots.len() {
            pipe.slots.push(pipe.allocate(device, &scene.label));
        } else if !pipe.slots[slot].field.ptr_eq(&Arc::downgrade(&scene.label)) {
            pipe.slots[slot] = pipe.allocate(device, &scene.label);
        }

        // Les quatre premiers vec4 et les huit vec4 par couche correspondent à sdf.wgsl.
        let s = viewport.scale_factor();
        let mut data = [0f32; UNIFORM_BYTES as usize / 4];
        data[..13].copy_from_slice(&[
            bounds.x * s,
            bounds.y * s,
            bounds.width * s,
            bounds.height * s,
            scene.size.width,
            scene.size.height,
            s,
            scene.cutoff(),
            scene.label.width as f32,
            scene.label.height as f32,
            DENSITY,
            scene.offset,
            scene.overflow,
        ]);
        assert!(scene.layers.len() <= MAX_LAYERS);
        for (layer, dst) in scene.layers.iter().zip(data[16..].as_chunks_mut::<32>().0) {
            let b = layer.bounds;
            dst[..4].copy_from_slice(&[b.x, b.y, b.width, b.height]);
            let rgba = |c: iced::Color| {
                if pipe.srgb {
                    c.into_linear()
                } else {
                    [c.r, c.g, c.b, c.a]
                }
            };
            dst[4..8].copy_from_slice(&rgba(layer.color));
            dst[8..12].copy_from_slice(&rgba(layer.end_color));
            dst[12] = layer.count as f32;
            dst[13] = layer.radius;
            for (p, xy) in layer.points.iter().zip(dst[16..].as_chunks_mut::<2>().0) {
                xy.copy_from_slice(p);
            }
        }
        let bytes: Vec<u8> = data.into_iter().flat_map(f32::to_ne_bytes).collect();
        queue.write_buffer(&pipe.slots[slot].uniform, 0, &bytes);
    }

    fn draw(&self, pipe: &Pipeline, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let slot = self.slot.load(Ordering::Relaxed);
        pass.set_pipeline(&pipe.render);
        pass.set_bind_group(0, &pipe.slots[slot].group, &[]);
        pass.draw(0..4, 0..self.scene.layers.len() as u32);
        true
    }
}
