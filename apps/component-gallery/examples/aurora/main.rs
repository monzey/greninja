use component_gallery::settings::{self, SystemMotion};
use iced::{
    Element, Fill, Subscription, Task, Theme, mouse, wgpu,
    widget::{column, container, mouse_area, row, shader, stack, text},
    window,
};
use milotic_iced::{
    components::Control,
    motion::Transition,
    tokens::{Design, Tokens},
};
use std::time::{Duration, Instant};

fn main() -> iced::Result {
    // The example deliberately requires the GPU backend.
    iced::application(
        || {
            (
                Aurora::default(),
                window::latest().then(|id| {
                    id.map_or_else(Task::none, |id| {
                        window::set_mode(id, window::Mode::Fullscreen)
                    })
                }),
            )
        },
        Aurora::update,
        Aurora::view,
    )
    .title("Aurora")
    .theme(Theme::Dark)
    .subscription(Aurora::subscription)
    .run()
}

struct Aurora {
    design: Design,
    started: Instant,
    elapsed: Duration,
    paused: bool,
    pulse_start: Option<Instant>,
    pulse_age: f32,
    cursor: [f32; 2],
    input: String,
    window_cursor: iced::Point,
    now: Instant,
    epoch: Instant,
    input_focus: Transition,
    panel: Transition,
    panel_duration: f64,
    system_motion: SystemMotion,
}
impl Default for Aurora {
    fn default() -> Self {
        Self {
            design: Design::brand().expect("Brand tokens"),
            started: Instant::now(),
            elapsed: Duration::ZERO,
            paused: false,
            pulse_start: None,
            pulse_age: 10.0,
            cursor: [-1000.0; 2],
            input: String::new(),
            window_cursor: iced::Point::ORIGIN,
            now: Instant::now(),
            epoch: Instant::now(),
            input_focus: Transition::new(0.0),
            panel: Transition::new(0.0),
            panel_duration: Tokens::brand()
                .expect("Brand tokens")
                .resolve("motion.duration.travel")
                .expect("Panel duration")["value"]
                .as_f64()
                .expect("Duration in milliseconds"),
            system_motion: SystemMotion::Unknown,
        }
    }
}
#[derive(Debug, Clone)]
enum Message {
    Frame(Instant),
    Pause,
    Restart,
    Activate,
    Navigate(bool),
    FocusDone,
    Pointer(iced::Point),
    PointerLeft,
    Input(String),
    WindowPointer(iced::Point),
    FocusClick,
    FocusIndex(Option<usize>),
    TogglePanel,
    ClosePanel,
    System((SystemMotion, String)),
}

impl Aurora {
    fn update(&mut self, message: Message) -> Task<Message> {
        if let Message::Navigate(forward) = message {
            return milotic_iced::focus::navigate(forward).map(|_| Message::FocusDone);
        }
        if let Message::FocusClick = message {
            return milotic_iced::focus::at(self.window_cursor).map(|_| Message::FocusDone);
        }
        if let Message::FocusDone = message {
            return milotic_iced::focus::focused_index().map(Message::FocusIndex);
        }
        let now = if let Message::Frame(now) = message {
            now
        } else {
            Instant::now()
        };
        self.update_at(message, now);
        Task::none()
    }
    fn update_at(&mut self, message: Message, now: Instant) {
        self.now = now;
        let clock = self.clock();
        if let Some(start) = self.pulse_start {
            self.pulse_age = now.saturating_duration_since(start).as_secs_f32();
            if self.pulse_age >= (self.design.motion_duration / 1000.0) as f32 {
                self.pulse_start = None;
            }
        }
        match message {
            Message::System((preference, _)) => {
                self.system_motion = preference;
                self.sync_motion();
            }
            Message::FocusIndex(index) => self.input_focus.retarget(
                if index == Some(0) { 1.0 } else { 0.0 },
                clock,
                self.design.motion_duration,
                self.design.motion_curve,
                self.design.reduced,
            ),
            Message::TogglePanel | Message::ClosePanel => {
                let target = if matches!(message, Message::ClosePanel) || self.panel.target() > 0.0
                {
                    0.0
                } else {
                    1.0
                };
                self.panel.retarget(
                    target,
                    clock,
                    self.panel_duration,
                    self.design.motion_curve,
                    self.design.reduced,
                );
            }
            Message::WindowPointer(position) => self.window_cursor = position,
            Message::Input(value) => self.input = value,
            Message::Pointer(position) => self.cursor = [position.x, position.y],
            Message::PointerLeft => self.cursor = [-1000.0; 2],
            Message::Activate => {
                if !self.design.reduced {
                    self.pulse_start = Some(now);
                    self.pulse_age = 0.0;
                }
            }
            Message::Frame(now) if !self.design.reduced => {
                self.elapsed = now.saturating_duration_since(self.started)
            }
            Message::Pause => {
                if self.paused {
                    self.started = now - self.elapsed;
                } else {
                    self.elapsed = now.saturating_duration_since(self.started);
                }
                self.paused = !self.paused;
                self.sync_motion();
                self.pulse_start = None;
                self.pulse_age = 10.0;
            }
            Message::Restart => {
                self.elapsed = Duration::ZERO;
                self.started = now;
                self.pulse_start = None;
                self.pulse_age = 10.0;
            }
            _ => {}
        }
    }
    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            settings::subscription(0).map(Message::System),
            if self.design.reduced {
                Subscription::none()
            } else {
                window::frames().map(Message::Frame)
            },
            iced::event::listen_with(|event, _, _| match event {
                iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                    key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab),
                    modifiers,
                    ..
                }) => Some(Message::Navigate(!modifiers.shift())),
                iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    Some(Message::WindowPointer(position))
                }
                iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                    Some(Message::FocusClick)
                }
                iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                    key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                    ..
                }) => Some(Message::ClosePanel),
                iced::Event::Window(window::Event::Unfocused) => Some(Message::FocusIndex(None)),
                _ => None,
            }),
        ])
    }
    fn clock(&self) -> f64 {
        self.now.saturating_duration_since(self.epoch).as_secs_f64() * 1000.0
    }
    fn sync_motion(&mut self) {
        let reduced = settings::reduced(self.system_motion, self.paused);
        if self.design.reduced && !reduced {
            self.started = self.now - self.elapsed;
        }
        self.design.reduced = reduced;
        if reduced {
            self.pulse_start = None;
            self.pulse_age = 10.0;
            let clock = self.clock();
            for transition in [&mut self.input_focus, &mut self.panel] {
                transition.retarget(
                    transition.target(),
                    clock,
                    0.0,
                    self.design.motion_curve,
                    true,
                );
            }
        }
    }
    fn pulse_progress(&self) -> f32 {
        let progress = self.pulse_age / (self.design.motion_duration / 1000.0) as f32;
        milotic_iced::motion::cubic(self.design.motion_curve, progress)
    }
    fn view(&self) -> Element<'_, Message> {
        let mut input_design = self.design.clone();
        let focus = self.input_focus.value(self.clock());
        let blend = |a: f32, b: f32| a + (b - a) * focus;
        let border = iced::Color::from_rgba(
            blend(self.design.contour.r, self.design.accent.r),
            blend(self.design.contour.g, self.design.accent.g),
            blend(self.design.contour.b, self.design.accent.b),
            1.0,
        );
        input_design.accent = border;
        input_design.contour = border;
        let opening = self.panel.value(self.clock());
        // shortcut: fixed button geometry is mirrored in WGSL; pass layout bounds before making this reusable.
        let panel = stack![
            shader(Scene {
                time: self.elapsed.as_secs_f32(),
                pulse: self.pulse_progress(),
                cursor: self.cursor,
                accent: [
                    self.design.accent.r,
                    self.design.accent.g,
                    self.design.accent.b
                ],
            })
            .width(Fill)
            .height(Fill),
            container(
                column![
                    text("EXPÉRIENCE · 01")
                        .size(12)
                        .color(iced::Color::from_rgb8(153, 170, 185)),
                    text("Une lumière qui répond.").size(32),
                    text("Un retour bref au clic. Un champ pour essayer le focus.")
                        .size(16)
                        .color(iced::Color::from_rgb8(180, 194, 207)),
                    container(
                        column![
                            text("Nom de l’expérience")
                                .size(self.design.label)
                                .font(self.design.control_font)
                                .color(self.design.text),
                            milotic_iced::components::text_input::text_input(
                                "aurora-input",
                                &self.input,
                                true,
                                Message::Input,
                                &input_design
                            ),
                        ]
                        .spacing(self.design.compact)
                    )
                    .width(400)
                    .padding([16, 0]),
                ]
                .spacing(14)
            )
            .padding(40),
            container(Control::new(
                container(text("Éveiller la lumière").size(16).color(self.design.text))
                    .center_x(240)
                    .center_y(56)
                    .style(|_| container::Style {
                        border: iced::Border {
                            color: iced::Color::from_rgba(0.55, 0.8, 0.8, 0.3),
                            width: 1.0,
                            radius: 12.0.into(),
                        },
                        ..Default::default()
                    })
                    .into(),
                "aurora-action".into(),
                true,
                Some(Message::Activate),
                self.design.clone(),
            ))
            .padding(40)
            .align_bottom(Fill)
            .center_x(Fill),
        ]
        .width(Fill)
        .height(460);
        container(
            column![
                container(
                    mouse_area(panel)
                        .on_move(Message::Pointer)
                        .on_exit(Message::PointerLeft)
                )
                .max_width(760),
                row![
                    milotic_iced::components::button::button(
                        "pause",
                        if self.paused { "Reprendre" } else { "Pause" },
                        true,
                        Message::Pause,
                        &self.design
                    ),
                    milotic_iced::components::button::button(
                        "restart",
                        "Recommencer",
                        true,
                        Message::Restart,
                        &self.design
                    ),
                    text(if self.system_motion == SystemMotion::Unknown {
                        "Préférence système indisponible · mouvement réduit"
                    } else if self.design.reduced {
                        "Mouvement réduit"
                    } else {
                        "Rendu en temps réel · GPU"
                    })
                    .size(13),
                ]
                .spacing(16)
                .align_y(iced::Alignment::Center),
                container(
                    column![
                        milotic_iced::components::button::button(
                            "panel-toggle",
                            if self.panel.target() > 0.0 {
                                "Masquer les détails"
                            } else {
                                "Afficher les détails"
                            },
                            true,
                            Message::TogglePanel,
                            &self.design
                        ),
                        container(
                            container(
                                column![
                                    text("Détails de l’expérience")
                                        .size(self.design.body)
                                        .color(self.design.text),
                                    text(if self.input.is_empty() {
                                        "Saisis un nom dans le champ au-dessus."
                                    } else {
                                        &self.input
                                    })
                                    .size(self.design.label)
                                    .color(self.design.muted),
                                ]
                                .spacing(self.design.compact)
                            )
                            .padding(self.design.space)
                            .width(Fill)
                            .height(104)
                            .style(|_| container::Style {
                                background: Some(self.design.surface.into()),
                                border: iced::Border {
                                    radius: self.design.radius.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            })
                        )
                        .height(104.0 * opening)
                        .clip(true),
                    ]
                    .spacing(self.design.compact)
                )
                .width(Fill)
                .max_width(760),
            ]
            .spacing(24)
            .align_x(iced::Alignment::Center),
        )
        .padding(24)
        .center_x(Fill)
        .center_y(Fill)
        .style(|_| container::Style {
            background: Some(iced::Color::from_rgb8(10, 14, 22).into()),
            text_color: Some(iced::Color::from_rgb8(225, 233, 240)),
            ..Default::default()
        })
        .into()
    }
}
#[derive(Debug, Clone, Copy)]
struct Scene {
    time: f32,
    pulse: f32,
    cursor: [f32; 2],
    accent: [f32; 3],
}
impl shader::Program<Message> for Scene {
    type State = ();
    type Primitive = Self;
    fn draw(&self, _: &(), _: mouse::Cursor, _: iced::Rectangle) -> Self {
        // Stack hides the cursor from layers underneath interactive controls.
        // The surrounding mouse area supplies panel-relative coordinates instead.
        *self
    }
}

struct Pipeline {
    render: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
}
impl shader::Pipeline for Pipeline {
    fn new(device: &wgpu::Device, _: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Aurora"),
            source: wgpu::ShaderSource::Wgsl(include_str!("aurora.wgsl").into()),
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 48,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let render = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Aurora"),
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
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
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
impl shader::Primitive for Scene {
    type Pipeline = Pipeline;
    fn prepare(
        &self,
        pipeline: &mut Pipeline,
        _: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &iced::Rectangle,
        _: &shader::Viewport,
    ) {
        let bytes: Vec<u8> = [
            self.time,
            bounds.width / bounds.height.max(1.0),
            bounds.width,
            bounds.height,
            self.cursor[0],
            self.cursor[1],
            self.pulse,
            0.0,
            self.accent[0],
            self.accent[1],
            self.accent[2],
            0.0,
        ]
        .into_iter()
        .flat_map(f32::to_ne_bytes)
        .collect();
        queue.write_buffer(&pipeline.uniform, 0, &bytes);
    }
    fn draw(&self, pipeline: &Pipeline, pass: &mut wgpu::RenderPass<'_>) -> bool {
        pass.set_pipeline(&pipeline.render);
        pass.set_bind_group(0, &pipeline.bind, &[]);
        pass.draw(0..3, 0..1);
        true
    }
}
#[cfg(test)]
#[path = "../../tests/support/aurora.rs"]
mod tests;
