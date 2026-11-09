use iced::{
    Event, Point, Rectangle, Size, Theme,
    advanced::{
        Layout, Shell, layout,
        renderer::{Headless, Renderer},
        widget::{Tree, operation::focusable},
    },
    keyboard::{self, key},
    mouse, window,
};
use milotic_iced::{components::button::button, focus::Interaction, tokens::Design};
use std::time::{Duration, Instant};

struct Fixture {
    design: Design,
    button: iced::Element<'static, u8>,
    tree: Tree,
    layout: layout::Node,
    renderer: iced::Renderer,
    cursor: mouse::Cursor,
    messages: Vec<u8>,
    viewport: Rectangle,
}
impl Fixture {
    fn new() -> Self {
        let mut design = Design::brand().unwrap();
        design.reduced = false;
        let button = button("test-button", "Confirmer", true, 7, &design);
        let mut tree = Tree::new(button.as_widget());
        tree.state.downcast_mut::<Interaction>().epoch = Instant::now() + Duration::from_secs(60);
        let renderer = iced_test::futures::futures::executor::block_on(iced::Renderer::new(
            iced::Font::with_name("Instrument Sans"),
            16.into(),
            Some("tiny-skia"),
        ))
        .expect("Headless tiny-skia renderer");
        assert_eq!(renderer.name(), "tiny-skia");
        let mut f = Self {
            design,
            button,
            tree,
            layout: layout::Node::new(Size::ZERO),
            renderer,
            cursor: mouse::Cursor::Unavailable,
            messages: vec![],
            viewport: Rectangle::with_size(Size::new(640., 360.)),
        };
        f.layout = f.button.as_widget_mut().layout(
            &mut f.tree,
            &f.renderer,
            &layout::Limits::new(Size::ZERO, Size::new(640., 360.)),
        );
        f
    }
    fn event(&mut self, event: Event) -> window::RedrawRequest {
        let mut shell = Shell::new(&mut self.messages);
        self.button.as_widget_mut().update(
            &mut self.tree,
            &event,
            Layout::new(&self.layout),
            self.cursor,
            &self.renderer,
            &mut iced::advanced::clipboard::Null,
            &mut shell,
            &self.viewport,
        );
        shell.redraw_request()
    }
    fn time(&mut self, ms: u64) -> window::RedrawRequest {
        let epoch = self.tree.state.downcast_ref::<Interaction>().epoch;
        self.event(Event::Window(window::Event::RedrawRequested(
            epoch + Duration::from_millis(ms),
        )))
    }
    fn point(&self, fraction: f32) -> Point {
        let b = self.layout.bounds();
        Point::new(b.x + b.width * fraction, b.center_y())
    }
    fn hover(&mut self, fraction: f32) {
        let position = self.point(fraction);
        self.cursor = mouse::Cursor::Available(position);
        self.event(Event::Mouse(mouse::Event::CursorMoved { position }));
    }
    fn focus(&mut self) {
        self.button.as_widget_mut().operate(
            &mut self.tree,
            Layout::new(&self.layout),
            &self.renderer,
            &mut focusable::focus::<()>(iced::advanced::widget::Id::from(
                "test-button".to_string(),
            )),
        );
    }
    fn image(&mut self) -> Vec<u8> {
        self.renderer
            .reset(Rectangle::with_size(Size::new(640., 360.)));
        self.button.as_widget().draw(
            &self.tree,
            &mut self.renderer,
            &Theme::Dark,
            &Default::default(),
            Layout::new(&self.layout),
            self.cursor,
            &self.viewport,
        );
        self.renderer
            .screenshot(Size::new(640, 360), 1., self.design.canvas)
    }
    fn rebuild(&mut self, enabled: bool) {
        self.button = button("test-button", "Confirmer", enabled, 7, &self.design);
        self.button.as_widget().diff(&mut self.tree);
    }
}
fn key_event(named: key::Named, pressed: bool, repeat: bool) -> Event {
    let key = keyboard::Key::Named(named);
    let physical_key = key::Physical::Code(key::Code::Space);
    if pressed {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key,
            location: keyboard::Location::Standard,
            modifiers: Default::default(),
            text: None,
            repeat,
        })
    } else {
        Event::Keyboard(keyboard::Event::KeyReleased {
            key: key.clone(),
            modified_key: key,
            physical_key,
            location: keyboard::Location::Standard,
            modifiers: Default::default(),
        })
    }
}

#[test]
fn public_button_activates_once_and_draws_feedback() {
    let mut f = Fixture::new();
    f.focus();
    let rest = f.image();
    for named in [key::Named::Enter, key::Named::Space] {
        for _ in 0..10 {
            f.event(key_event(named, true, false));
            f.event(key_event(named, true, true));
            let n = f.messages.len();
            assert_eq!(
                f.event(key_event(named, false, false)),
                window::RedrawRequest::NextFrame
            );
            assert_eq!(f.messages.len(), n + 1);
            f.event(key_event(named, false, false));
            assert_eq!(f.messages.len(), n + 1);
        }
    }
    assert_eq!(f.messages, vec![7; 20]);
    f.time(60);
    let pulse = f.image();
    assert!(
        rest != pulse,
        "The public Button must render its default activation feedback"
    );
    assert_eq!(f.time(1000), window::RedrawRequest::Wait);
    assert!(rest == f.image());
    f.time(2000);
    assert!(rest == f.image());
    f.rebuild(false);
    f.event(key_event(key::Named::Enter, true, false));
    f.event(key_event(key::Named::Enter, false, false));
    assert_eq!(f.messages.len(), 20);
}

#[test]
fn hover_tracks_the_pointer_and_reduction_settles_without_a_tick() {
    let mut f = Fixture::new();
    let rest = f.image();
    f.hover(0.2);
    f.time(200);
    let left = f.image();
    f.hover(0.8);
    f.time(200);
    let right = f.image();
    assert!(rest != left);
    assert!(left != right);
    assert_eq!(f.time(2000), window::RedrawRequest::Wait);
    assert!(right == f.image());
    f.focus();
    f.event(key_event(key::Named::Space, true, false));
    f.event(key_event(key::Named::Space, false, false));
    f.design.reduced = true;
    f.rebuild(true);
    let reduced = f.image();
    assert!(f.tree.state.downcast_ref::<Interaction>().focused);
    assert_eq!(f.time(3000), window::RedrawRequest::Wait);
    assert!(reduced == f.image());
    f.design.reduced = false;
    f.rebuild(true);
    assert_eq!(f.time(4000), window::RedrawRequest::Wait);
    assert!(reduced == f.image());
}

#[test]
fn cancellation_and_reconstruction_keep_the_public_contract() {
    let mut f = Fixture::new();
    f.hover(0.5);
    f.event(Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    )));
    f.cursor = mouse::Cursor::Unavailable;
    f.event(Event::Mouse(mouse::Event::ButtonReleased(
        mouse::Button::Left,
    )));
    assert!(f.messages.is_empty());
    f.focus();
    f.event(key_event(key::Named::Space, true, false));
    f.event(Event::Window(window::Event::Unfocused));
    f.event(key_event(key::Named::Space, false, false));
    assert!(f.messages.is_empty());
    f.focus();
    f.rebuild(true);
    assert!(f.tree.state.downcast_ref::<Interaction>().focused);
    f.hover(0.5);
    for _ in 0..10 {
        f.event(Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        )));
        f.event(Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        )));
    }
    assert_eq!(f.messages, vec![7; 10]);
    f.design.generation += 1;
    f.rebuild(true);
    f.cursor = mouse::Cursor::Unavailable;
    assert_eq!(f.time(2000), window::RedrawRequest::Wait);
}

#[test]
fn feedback_uses_release_origin_and_centers_keyboard() {
    fn activated(
        origin: Point,
        keyboard: Option<key::Named>,
        move_before_release: bool,
    ) -> Vec<u8> {
        let mut f = Fixture::new();
        f.focus();
        let bounds = f.layout.bounds();
        f.hover(0.9);
        if let Some(key) = keyboard {
            f.event(key_event(key, true, false));
            f.event(key_event(key, false, false));
        } else {
            let position = Point::new(
                bounds.x + bounds.width * origin.x,
                bounds.y + bounds.height * origin.y,
            );
            if !move_before_release {
                f.cursor = mouse::Cursor::Available(position);
            }
            f.event(Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Left,
            )));
            // No CursorMoved event: the release must use the current cursor, not cached hover.
            f.cursor = mouse::Cursor::Available(position);
            f.event(Event::Mouse(mouse::Event::ButtonReleased(
                mouse::Button::Left,
            )));
        }
        f.hover(0.5);
        f.time(30);
        assert_eq!(f.messages, vec![7]);
        f.image()
    }
    let top_left = Point::new(0.1, 0.2);
    let center = Point::new(0.5, 0.5);
    let bottom_right = Point::new(0.9, 0.8);
    let left = activated(top_left, None, false);
    assert!(left != activated(center, None, false));
    assert!(left != activated(bottom_right, None, false));
    assert!(left == activated(top_left, None, true));
    let centered = activated(center, None, false);
    assert!(centered == activated(top_left, Some(key::Named::Enter), false));
    assert!(centered == activated(bottom_right, Some(key::Named::Space), false));
}

#[test]
fn accessible_activation_and_replay_use_the_keyboard_center_without_stale_pointer() {
    use iced_test::futures::futures::{StreamExt, executor::block_on};
    fn image(mode: u8) -> Vec<u8> {
        let mut f = Fixture::new();
        f.focus();
        f.hover(0.1);
        if mode == 0 {
            f.event(key_event(key::Named::Enter, true, false));
            f.event(key_event(key::Named::Enter, false, false));
        } else if mode == 1 {
            let task = milotic_iced::accessibility::request(
                iced::advanced::widget::Id::from("test-button".to_string()),
                milotic_iced::accessibility::Action::Activate,
            );
            let mut stream = iced_test::runtime::task::into_stream(task).unwrap();
            let iced_test::runtime::Action::Widget(mut operation) =
                block_on(stream.next()).unwrap()
            else {
                panic!("Expected semantic widget operation");
            };
            f.button.as_widget_mut().operate(
                &mut f.tree,
                Layout::new(&f.layout),
                &f.renderer,
                operation.as_mut(),
            );
            f.time(0);
        } else {
            f.design.replay += 1;
            f.rebuild(true);
            f.time(0);
        }
        assert_eq!(f.messages.len(), usize::from(mode != 2));
        f.hover(0.5);
        f.time(30);
        f.image()
    }
    let keyboard = image(0);
    assert!(keyboard == image(1));
    assert!(keyboard == image(2));
}

#[test]
fn ten_mouse_interruptions_keep_actions_and_reduction_settles_without_a_tick() {
    let mut f = Fixture::new();
    for i in 0..10 {
        f.time(i * 7);
        f.hover(if i % 2 == 0 { 0.1 } else { 0.9 });
        f.event(Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        )));
        f.event(Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        )));
        assert_eq!(f.messages.len(), i as usize + 1);
    }
    f.design.reduced = true;
    f.rebuild(true);
    let static_image = f.image();
    assert_eq!(f.time(1000), window::RedrawRequest::Wait);
    assert!(static_image == f.image());
    f.design.reduced = false;
    f.rebuild(true);
    assert_eq!(f.time(2000), window::RedrawRequest::Wait);
    assert!(static_image == f.image());
}

#[test]
fn ten_hover_inversions_preserve_the_visible_value() {
    let mut f = Fixture::new();
    for i in 0..10 {
        f.hover(0.4);
        f.time(10 + i * 20);
        let before = f.image();
        f.cursor = mouse::Cursor::Unavailable;
        f.event(Event::Mouse(mouse::Event::CursorLeft));
        assert!(
            before == f.image(),
            "Exit must start from the visible value"
        );
        f.time(20 + i * 20);
        let before = f.image();
        f.hover(0.4);
        assert!(
            before == f.image(),
            "Re-entry must preserve the visible value"
        );
    }
    assert_eq!(f.time(1000), window::RedrawRequest::Wait);
    let settled = f.image();
    assert_eq!(f.time(2000), window::RedrawRequest::Wait);
    assert!(settled == f.image());
}

#[test]
fn partial_viewport_clips_without_moving_the_light_or_center() {
    let mut f = Fixture::new();
    f.hover(0.5);
    f.time(200);
    let full = f.image();
    let width = f.layout.bounds().width;
    f.viewport.x = width / 2.;
    f.viewport.width = 640. - f.viewport.x;
    let clipped = f.image();
    for y in 0..f.layout.bounds().height as usize {
        for x in (width as usize / 2 + 1)..width as usize {
            let pixel = (y * 640 + x) * 4;
            // tiny-skia may round a clipped gradient by one RGBA8 unit.
            assert!(
                full[pixel..pixel + 4]
                    .iter()
                    .zip(&clipped[pixel..pixel + 4])
                    .all(|(a, b)| a.abs_diff(*b) <= 1)
            );
        }
    }
}

#[test]
fn reducing_during_hover_exit_does_not_restore_the_old_highlight() {
    let mut f = Fixture::new();
    let rest = f.image();
    f.hover(0.3);
    f.time(120);
    f.cursor = mouse::Cursor::Unavailable;
    f.event(Event::Mouse(mouse::Event::CursorLeft));
    f.time(150);
    f.design.reduced = true;
    f.rebuild(true);
    assert!(
        rest == f.image(),
        "Reduction must settle to the exit target, not the retained pointer position"
    );
    assert_eq!(f.time(1000), window::RedrawRequest::Wait);
}

#[test]
fn replacing_a_button_identity_drops_its_old_feedback_and_focus() {
    let mut f = Fixture::new();
    f.focus();
    f.event(key_event(key::Named::Enter, true, false));
    f.event(key_event(key::Named::Enter, false, false));
    assert_eq!(f.time(60), window::RedrawRequest::NextFrame);
    f.button = button("replacement", "Confirmer", true, 9, &f.design);
    f.button.as_widget().diff(&mut f.tree);
    assert!(!f.tree.state.downcast_ref::<Interaction>().focused);
    assert_eq!(f.time(61), window::RedrawRequest::Wait);
    assert_eq!(f.messages, vec![7]);
}

#[test]
fn resizing_during_feedback_uses_the_new_layout_without_extra_actions() {
    let mut f = Fixture::new();
    f.focus();
    f.event(key_event(key::Named::Enter, true, false));
    f.event(key_event(key::Named::Enter, false, false));
    f.time(40);
    let before = f.layout.bounds();
    f.layout = f.button.as_widget_mut().layout(
        &mut f.tree,
        &f.renderer,
        &layout::Limits::new(Size::ZERO, Size::new(40., 160.)),
    );
    f.viewport = Rectangle::with_size(Size::new(40., 160.));
    f.event(Event::Window(window::Event::Resized(Size::new(40., 160.))));
    assert!(f.layout.bounds().width < before.width);
    assert_eq!(f.time(60), window::RedrawRequest::NextFrame);
    let image = f.image();
    let canvas = &image[image.len() - 4..];
    for y in 0..160 {
        for x in 40..640 {
            let index = (y * 640 + x) * 4;
            assert_eq!(&image[index..index + 4], canvas);
        }
    }
    assert_eq!(f.messages, vec![7]);
    assert_eq!(f.time(1000), window::RedrawRequest::Wait);
}
