mod support;
use component_gallery::{gallery::Message, settings::SystemMotion};
use iced::Size;
use support::Recipe;

#[test]
fn animated_buttons_keep_gallery_actions_and_instances_independent() {
    if support::isolated("animated_buttons_keep_gallery_actions_and_instances_independent") {
        return;
    }
    let mut app = Recipe::new(Size::new(1200., 1800.));
    app.configure(Message::System((
        SystemMotion::NoPreference,
        "injected".into(),
    )));
    for i in 0..10 {
        app.click_at("example-0-0", if i % 2 == 0 { 0.1 } else { 0.9 });
    }
    app.step("expect \"Activations : 10\"");
    app.configure(Message::Compare);
    app.click_at("example-0-1", 0.8);
    let state = app.finish();
    assert_eq!(state.session().examples[0][0].count, 10);
    assert_eq!(state.session().examples[0][1].count, 1);
}

#[test]
fn reduction_profiles_replay_and_reset_keep_real_activations() {
    if support::isolated("reduction_profiles_replay_and_reset_keep_real_activations") {
        return;
    }
    let mut app = Recipe::new(Size::new(1200., 1800.));
    for system in [
        SystemMotion::Reduce,
        SystemMotion::Unknown,
        SystemMotion::NoPreference,
    ] {
        app.configure(Message::System((system, "injected".into())));
        for _ in 0..3 {
            app.configure(Message::Duration);
            for _ in 0..2 {
                app.configure(Message::Easing);
                app.configure(Message::Replay);
            }
        }
        app.click_at("example-0-0", 0.3);
    }
    app.step("expect \"Activations : 3\"");
    app.configure(Message::Reduce);
    app.configure(Message::Replay);
    app.step("expect \"Activations : 3\"");
    app.configure(Message::Reset);
    app.step("expect \"Activations : 0\"");
    let state = app.finish();
    assert_eq!(state.session().examples[0][0].count, 0);
}

fn render_candidates(backend: &str) {
    use iced::{
        Event, Point, Rectangle, Theme,
        advanced::{
            Layout, Shell, layout,
            renderer::{Headless, Renderer},
            widget::Tree,
        },
        mouse, window,
    };
    use milotic_iced::{components::button::button, focus::Interaction, tokens::Design};
    use std::{
        path::Path,
        time::{Duration, Instant},
    };
    let settings = support::settings();
    let started = Instant::now();
    let (mut r, metadata) = iced_test::futures::futures::executor::block_on(async {
        if backend == "wgpu" {
            use iced_test::renderer::{
                graphics,
                wgpu::{self, wgpu as gpu},
            };
            // Match Iced 0.14 headless settings while retaining the actual adapter info.
            let instance = gpu::Instance::new(&gpu::InstanceDescriptor {
                backends: gpu::Backends::VULKAN,
                flags: gpu::InstanceFlags::empty(),
                ..Default::default()
            });
            let adapter = instance
                .request_adapter(&gpu::RequestAdapterOptions {
                    power_preference: gpu::PowerPreference::HighPerformance,
                    force_fallback_adapter: false,
                    compatible_surface: None,
                })
                .await
                .expect("Vulkan adapter required");
            let info = adapter.get_info();
            let (device, queue) = adapter
                .request_device(&gpu::DeviceDescriptor {
                    required_limits: gpu::Limits {
                        max_bind_groups: 2,
                        ..Default::default()
                    },
                    memory_hints: gpu::MemoryHints::MemoryUsage,
                    ..Default::default()
                })
                .await
                .unwrap();
            let format = if graphics::color::GAMMA_CORRECTION {
                gpu::TextureFormat::Rgba8UnormSrgb
            } else {
                gpu::TextureFormat::Rgba8Unorm
            };
            let engine = wgpu::Engine::new(
                &adapter,
                device,
                queue,
                format,
                Some(graphics::Antialiasing::MSAAx4),
                graphics::Shell::headless(),
            );
            (
                iced::Renderer::Primary(wgpu::Renderer::new(
                    engine,
                    settings.default_font,
                    16.into(),
                )),
                format!("{info:#?}\nformat: {format:?}\nMSAA: 4\n"),
            )
        } else {
            (
                iced::Renderer::new(settings.default_font, 16.into(), Some(backend))
                    .await
                    .expect("Requested headless backend is required; no fallback allowed"),
                "tiny-skia software renderer\n".to_string(),
            )
        }
    });
    assert_eq!(r.name(), backend);
    {
        let mut fonts = iced_test::renderer::graphics::text::font_system()
            .write()
            .unwrap();
        for font in settings.fonts {
            fonts.load_font(font);
        }
    }
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/button-motion-r2-candidates");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join(format!("metadata-{backend}.txt")), &metadata).unwrap();
    for scale in [1., 2.] {
        let mut animation = Vec::new();
        for state in [
            "rest",
            "hover-left",
            "hover-right",
            "hover-center",
            "wide",
            "click-tl-12",
            "click-tl-36",
            "click-tl-72",
            "click-center-12",
            "click-center-36",
            "click-center-72",
            "click-br-12",
            "click-br-36",
            "click-br-72",
            "focus",
            "pressed",
            "activation-0",
            "activation-20",
            "activation-40",
            "activation",
            "activation-80",
            "activation-100",
            "activation-end",
            "reduced",
            "disabled",
            "two-buttons",
            "narrow",
        ] {
            let mut d = Design::brand().unwrap();
            d.reduced = state == "reduced";
            let mut element = if state == "two-buttons" {
                iced::widget::row![
                    button("candidate", "Confirmer l’action", true, 1_u8, &d),
                    button("second", "Autre action", true, 2_u8, &d)
                ]
                .spacing(d.compact)
                .into()
            } else {
                button(
                    "candidate",
                    if state == "wide" {
                        "Confirmer une action avec un libellé volontairement beaucoup plus large"
                    } else {
                        "Confirmer l’action"
                    },
                    state != "disabled",
                    1_u8,
                    &d,
                )
            };
            let mut tree = Tree::new(element.as_widget());
            let epoch = Instant::now() + Duration::from_secs(60);
            fn clock(tree: &mut Tree, epoch: Instant) {
                if tree.tag == iced::advanced::widget::tree::Tag::of::<Interaction>() {
                    tree.state.downcast_mut::<Interaction>().epoch = epoch;
                }
                for child in &mut tree.children {
                    clock(child, epoch);
                }
            }
            clock(&mut tree, epoch);
            let node = element
                .as_widget_mut()
                .layout(
                    &mut tree,
                    &r,
                    &layout::Limits::new(
                        Size::ZERO,
                        Size::new(if state == "narrow" { 80. } else { 640. }, 360.),
                    ),
                )
                .move_to(Point::new(220., 160.));
            let bounds = if state == "two-buttons" {
                Layout::new(&node).children().next().unwrap().bounds()
            } else {
                node.bounds()
            };
            let viewport = Rectangle::with_size(Size::new(640., 360.));
            let mut messages = vec![];
            let hovered = matches!(
                state,
                "hover-left"
                    | "hover-center"
                    | "wide"
                    | "hover-right"
                    | "pressed"
                    | "reduced"
                    | "two-buttons"
                    | "narrow"
            );
            let cursor = if state.starts_with("click-") {
                let (x, y) = if state.contains("-tl-") {
                    (0.1, 0.2)
                } else if state.contains("-br-") {
                    (0.9, 0.8)
                } else {
                    (0.5, 0.5)
                };
                mouse::Cursor::Available(Point::new(
                    bounds.x + bounds.width * x,
                    bounds.y + bounds.height * y,
                ))
            } else if hovered {
                mouse::Cursor::Available(Point::new(
                    bounds.x
                        + bounds.width
                            * if state == "hover-right" {
                                0.8
                            } else if state == "hover-center" || state == "wide" {
                                0.5
                            } else {
                                0.2
                            },
                    bounds.center_y(),
                ))
            } else {
                mouse::Cursor::Unavailable
            };
            let mut events = vec![];
            if let Some(position) = cursor.position() {
                events.push(Event::Mouse(mouse::Event::CursorMoved { position }));
            }
            if state == "focus" || state.starts_with("activation") {
                tree.state.downcast_mut::<Interaction>().focused = true;
            }
            if state == "two-buttons" || state.starts_with("click-") {
                events.push(Event::Mouse(mouse::Event::ButtonPressed(
                    mouse::Button::Left,
                )));
                events.push(Event::Mouse(mouse::Event::ButtonReleased(
                    mouse::Button::Left,
                )));
            }
            if state == "pressed" {
                events.push(Event::Mouse(mouse::Event::ButtonPressed(
                    mouse::Button::Left,
                )));
            }
            if state.starts_with("activation") {
                events.extend(iced_test::simulator::tap_key(
                    iced::keyboard::key::Named::Enter,
                    None,
                ));
            }
            events.push(Event::Window(window::Event::RedrawRequested(
                epoch
                    + Duration::from_millis(if state == "activation" || state == "two-buttons" {
                        60
                    } else {
                        state
                            .strip_prefix("activation-")
                            .or_else(|| {
                                state
                                    .starts_with("click-")
                                    .then(|| state.rsplit('-').next().unwrap())
                            })
                            .and_then(|s| s.parse().ok())
                            .unwrap_or(1000)
                    }),
            )));
            for event in &events {
                element.as_widget_mut().update(
                    &mut tree,
                    event,
                    Layout::new(&node),
                    cursor,
                    &r,
                    &mut iced::advanced::clipboard::Null,
                    &mut Shell::new(&mut messages),
                    &viewport,
                );
            }
            if state == "two-buttons" {
                assert_eq!(messages, vec![1], "Only the first candidate must activate");
                assert!(tree.children[0].state.downcast_ref::<Interaction>().focused);
                assert!(!tree.children[1].state.downcast_ref::<Interaction>().focused);
            }
            let physical = Size::new((640. * scale) as u32, (360. * scale) as u32);
            let mut previous: Option<Vec<u8>> = None;
            for _ in 0..2 {
                r.reset(viewport);
                element.as_widget().draw(
                    &tree,
                    &mut r,
                    &Theme::Dark,
                    &Default::default(),
                    Layout::new(&node),
                    cursor,
                    &viewport,
                );
                let pixels = r.screenshot(physical, scale, d.canvas);
                if let Some(first) = previous {
                    assert!(
                        first == pixels,
                        "Non-deterministic {backend}/{state}/{scale}"
                    );
                }
                previous = Some(pixels);
            }
            let file = directory.join(format!("{state}-{}-{backend}.png", (scale * 100.) as u32));
            let mut encoder = png::Encoder::new(
                std::fs::File::create(file).unwrap(),
                physical.width,
                physical.height,
            );
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let pixels = previous.unwrap();
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&pixels)
                .unwrap();
            if state.starts_with("activation") {
                animation.push(pixels);
            }
        }
        let physical = Size::new((640. * scale) as u32, (360. * scale) as u32);
        let path = directory.join(format!(
            "activation-preview-{}-{backend}.png",
            (scale * 100.) as u32
        ));
        let mut encoder = png::Encoder::new(
            std::fs::File::create(path).unwrap(),
            physical.width,
            physical.height,
        );
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_animated(animation.len() as u32, 0).unwrap();
        let mut writer = encoder.write_header().unwrap();
        for (i, frame) in animation.iter().enumerate() {
            writer
                .set_frame_delay(if i + 1 == animation.len() { 44 } else { 1 }, 50)
                .unwrap();
            writer.write_image_data(frame).unwrap();
        }
    }
    std::fs::write(
        directory.join(format!("timing-{backend}.txt")),
        format!(
            "Whole capture matrix including encoding: {:?}\n",
            started.elapsed()
        ),
    )
    .unwrap();
}

#[test]
fn software_button_candidates_are_deterministic() {
    if support::isolated_backend("software_button_candidates_are_deterministic", "tiny-skia") {
        return;
    }
    render_candidates("tiny-skia");
}

#[test]
fn gpu_button_candidates_are_deterministic() {
    if support::isolated_backend("gpu_button_candidates_are_deterministic", "wgpu") {
        return;
    }
    render_candidates("wgpu");
}
