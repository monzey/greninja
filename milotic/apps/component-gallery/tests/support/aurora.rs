use super::*;
fn animated_app() -> Aurora {
    let mut app = Aurora::default();
    let now = app.now;
    app.update_at(
        Message::System((SystemMotion::NoPreference, String::new())),
        now,
    );
    app
}
#[test]
fn render_shader_offscreen() {
    use shader::{Pipeline as _, Primitive as _};
    iced_test::futures::futures::executor::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..Default::default()
        });
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .expect("A Vulkan adapter is required for the offscreen shader test");
        eprintln!("Offscreen adapter: {:?}", adapter.get_info());
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .unwrap();
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut pipeline = Pipeline::new(&device, &queue, wgpu::TextureFormat::Rgba8Unorm);
        let size = iced::Size::new(640, 360);
        let viewport = shader::Viewport::with_physical_size(size, 1.0);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Offscreen aurora"),
            size: wgpu::Extent3d {
                width: 640,
                height: 360,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        for time in [0.0, 1.0, 30.0] {
            let scene = Scene {
                time,
                pulse: 0.25,
                cursor: [320.0, 292.0],
                accent: [0.6, 0.7, 0.8],
            };
            scene.prepare(
                &mut pipeline,
                &device,
                &queue,
                &iced::Rectangle::with_size(iced::Size::new(640.0, 360.0)),
                &viewport,
            );
            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                assert!(scene.draw(&pipeline, &mut pass));
            }
            queue.submit([encoder.finish()]);
        }
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 640 * 360 * 4,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(640 * 4),
                    rows_per_image: Some(360),
                },
            },
            texture.size(),
        );
        queue.submit([encoder.finish()]);
        let (send, receive) = std::sync::mpsc::channel();
        readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                send.send(result).unwrap();
            });
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        receive.recv().unwrap().unwrap();
        let pixels = readback.slice(..).get_mapped_range();
        assert!(pixels.chunks_exact(4).all(|pixel| pixel[3] == 255));
        assert!(
            pixels.chunks_exact(4).any(|pixel| pixel[1] > 30),
            "The scene must contain visible light"
        );
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../target/aurora-candidates");
        std::fs::create_dir_all(&path).unwrap();
        let mut encoder = png::Encoder::new(
            std::fs::File::create(path.join("aurora-30s.png")).unwrap(),
            640,
            360,
        );
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&pixels)
            .unwrap();

        assert!(
            device.pop_error_scope().await.is_none(),
            "GPU validation failed"
        );
    });
}
#[test]
fn pause_resume_and_restart_preserve_time() {
    let mut app = animated_app();
    let start = app.started;
    app.update_at(Message::Pause, start + Duration::from_secs(2));
    app.update_at(Message::Frame(start + Duration::from_secs(8)), start);
    assert_eq!(app.elapsed, Duration::from_secs(2));
    app.update_at(Message::Pause, start + Duration::from_secs(10));
    app.update_at(Message::Frame(start + Duration::from_secs(11)), start);
    assert_eq!(app.elapsed, Duration::from_secs(3));
    app.update_at(Message::Restart, start + Duration::from_secs(12));
    assert_eq!(app.elapsed, Duration::ZERO);
    assert!(!app.paused);
}

#[test]
fn click_activates_the_panel_button_without_desktop_input() {
    let mut app = animated_app();
    app.elapsed = Duration::from_secs(30);
    app.pulse_age = 0.03;
    app.cursor = [380.0, 392.0];
    app.design.reduced = true;
    app.panel = Transition::new(1.0);
    app.input_focus = Transition::new(1.0);
    let mut fonts = Vec::new();
    component_gallery::fonts::collect_fonts(
        std::path::Path::new(&std::env::var("MILOTIC_SANS_DIR").expect("Run from devenv shell")),
        &mut fonts,
    )
    .unwrap();
    let settings = iced::Settings {
        default_font: iced::Font::with_name("Instrument Sans"),
        fonts: fonts.into_iter().map(std::borrow::Cow::Owned).collect(),
        ..Default::default()
    };
    let mut simulator =
        iced_test::Simulator::with_size(settings, iced::Size::new(1000.0, 740.0), app.view());
    simulator
        .click(iced_test::selector::id("aurora-input"))
        .unwrap();
    simulator.typewrite("é");
    simulator
        .click(iced_test::selector::id("aurora-action"))
        .unwrap();
    simulator.tap_key(iced::keyboard::key::Named::Enter);
    let snapshot = simulator.snapshot(&Theme::Dark).unwrap();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../target/aurora-candidates")
        .join(format!(
            "panel-{}.png",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    assert!(snapshot.matches_image(&path).unwrap());
    eprintln!("Panel candidate: {}", path.display());
    let messages: Vec<_> = simulator.into_messages().collect();
    assert_eq!(
        messages
            .iter()
            .filter(|message| matches!(message, Message::Activate))
            .count(),
        2
    );
    assert!(
        messages
            .iter()
            .any(|message| matches!(message, Message::Pointer(_)))
    );
    let value = messages
        .iter()
        .find_map(|message| {
            if let Message::Input(value) = message {
                Some(value.clone())
            } else {
                None
            }
        })
        .expect("The native input emits its edited value");
    app.update_at(Message::Input(value), Instant::now());
    assert_eq!(app.input, "é");
}

#[test]
fn pulse_restarts_and_pause_suppresses_motion() {
    let mut app = animated_app();
    let start = app.started;
    app.update_at(Message::Activate, start);
    app.update_at(
        Message::Frame(start + Duration::from_millis(30)),
        start + Duration::from_millis(30),
    );
    assert!((app.pulse_age - 0.03).abs() < 0.001);
    assert!(app.pulse_start.is_some());
    assert!(app.pulse_progress() > 0.0 && app.pulse_progress() < 1.0);
    app.update_at(
        Message::Frame(start + Duration::from_millis(120)),
        start + Duration::from_millis(120),
    );
    assert!(app.pulse_start.is_none());
    assert_eq!(app.pulse_progress(), 1.0);
    assert_eq!(app.design.motion_duration, 120.0);
    app.update_at(Message::Activate, start + Duration::from_millis(400));
    assert_eq!(app.pulse_age, 0.0);
    app.update_at(Message::Pause, start + Duration::from_millis(500));
    app.update_at(Message::Activate, start + Duration::from_millis(600));
    assert!(app.pulse_start.is_none());
    assert_eq!(app.pulse_age, 10.0);
}

#[test]
fn focus_and_panel_follow_tokens_and_reverse_continuously() {
    let mut app = animated_app();
    let start = app.now;
    app.update_at(Message::FocusIndex(Some(0)), start);
    app.update_at(Message::TogglePanel, start);
    app.update_at(
        Message::Frame(start + Duration::from_millis(60)),
        start + Duration::from_millis(60),
    );
    let focus = app.input_focus.value(app.clock());
    let panel = app.panel.value(app.clock());
    assert!(focus > 0.0 && focus < 1.0);
    assert!(panel > 0.0 && panel < 1.0);
    assert_eq!(app.panel_duration, 240.0);
    app.update_at(Message::TogglePanel, app.now);
    assert!((app.panel.value(app.clock()) - panel).abs() < 0.0001);
    app.update_at(
        Message::Frame(start + Duration::from_millis(300)),
        start + Duration::from_millis(300),
    );
    assert_eq!(app.input_focus.value(app.clock()), 1.0);
    assert_eq!(app.panel.value(app.clock()), 0.0);
    app.update_at(Message::TogglePanel, app.now);
    app.update_at(
        Message::System((SystemMotion::Reduce, String::new())),
        app.now,
    );
    assert_eq!(app.panel.value(app.clock()), 1.0);
    app.update_at(Message::ClosePanel, app.now);
    app.update_at(Message::FocusIndex(None), app.now);
    assert_eq!(app.panel.value(app.clock()), 0.0);
    assert_eq!(app.input_focus.value(app.clock()), 0.0);
    app.update_at(Message::Pause, app.now);
    app.update_at(Message::Pause, app.now);
    assert!(
        app.design.reduced,
        "Local resume cannot override the system preference"
    );
}

#[test]
fn panel_toggle_works_in_the_simulator() {
    let app = animated_app();
    let mut simulator = iced_test::Simulator::with_size(
        iced::Settings::default(),
        iced::Size::new(1000.0, 900.0),
        app.view(),
    );
    simulator
        .click(iced_test::selector::id("panel-toggle"))
        .unwrap();
    assert!(
        simulator
            .into_messages()
            .any(|message| matches!(message, Message::TogglePanel))
    );
}
