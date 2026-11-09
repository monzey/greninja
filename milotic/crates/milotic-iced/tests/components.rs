use iced::{
    Event, Point, Rectangle, Size, Theme,
    advanced::{
        Layout, Shell, Widget, layout,
        widget::{Tree, operation::focusable},
    },
    keyboard::{self, key},
    mouse,
};
use milotic_iced::{components::Control, tokens::Design};

#[test]
fn real_widget_events_activate_once_and_disabled_does_not_focus() {
    let design = Design::brand().unwrap();
    let id = iced::advanced::widget::Id::new("test");
    let content: iced::Element<'_, u8, Theme, ()> =
        iced::widget::Space::new().width(100).height(40).into();
    let mut control = Control::new(content, id.clone(), true, Some(1), design);
    let mut tree = Tree::new(&control as &dyn Widget<u8, Theme, ()>);
    let node = control.layout(
        &mut tree,
        &(),
        &layout::Limits::new(Size::ZERO, Size::new(100., 40.)),
    );
    control.operate(
        &mut tree,
        Layout::new(&node),
        &(),
        &mut focusable::focus::<()>(id),
    );
    let key = keyboard::Key::Named(key::Named::Space);
    let events = [
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key.clone(),
            physical_key: key::Physical::Code(key::Code::Space),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::default(),
            text: None,
            repeat: false,
        }),
        Event::Keyboard(keyboard::Event::KeyReleased {
            key: key.clone(),
            modified_key: key,
            physical_key: key::Physical::Code(key::Code::Space),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::default(),
        }),
    ];
    let mut messages = vec![];
    for event in &events {
        control.update(
            &mut tree,
            event,
            Layout::new(&node),
            mouse::Cursor::Available(Point::new(2., 2.)),
            &(),
            &mut iced::advanced::clipboard::Null,
            &mut Shell::new(&mut messages),
            &Rectangle::with_size(Size::new(100., 40.)),
        );
    }
    assert_eq!(messages, vec![1]);
    control.set_enabled(false);
    for event in &events {
        control.update(
            &mut tree,
            event,
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &(),
            &mut iced::advanced::clipboard::Null,
            &mut Shell::new(&mut messages),
            &Rectangle::with_size(Size::new(100., 40.)),
        );
    }
    assert_eq!(messages, vec![1]);
}

#[test]
fn slider_keyboard_is_focused_bounded_and_independent_of_hover() {
    use iced::advanced::widget::operation::Focusable;
    let d = Design::brand().unwrap();
    let content: iced::Element<'_, u8, Theme, ()> =
        iced::widget::Space::new().width(100).height(40).into();
    let mut control =
        Control::new(content, "slider".into(), true, None, d)
            .slider(99., 0., 100., 1., |v| v as u8);
    let mut tree = Tree::new(&control as &dyn Widget<u8, Theme, ()>);
    let node = control.layout(
        &mut tree,
        &(),
        &layout::Limits::new(Size::ZERO, Size::new(100., 40.)),
    );
    tree.state
        .downcast_mut::<milotic_iced::focus::Interaction>()
        .focus();
    let event = Event::Keyboard(keyboard::Event::KeyPressed {
        key: keyboard::Key::Named(key::Named::ArrowRight),
        modified_key: keyboard::Key::Named(key::Named::ArrowRight),
        physical_key: key::Physical::Code(key::Code::ArrowRight),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::default(),
        text: None,
        repeat: false,
    });
    let mut messages = vec![];
    control.update(
        &mut tree,
        &event,
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &(),
        &mut iced::advanced::clipboard::Null,
        &mut Shell::new(&mut messages),
        &Rectangle::with_size(Size::new(100., 40.)),
    );
    assert_eq!(messages, vec![100]);
    control.set_enabled(false);
    control.update(
        &mut tree,
        &event,
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &(),
        &mut iced::advanced::clipboard::Null,
        &mut Shell::new(&mut messages),
        &Rectangle::with_size(Size::new(100., 40.)),
    );
    assert_eq!(messages, vec![100]);
    assert!(milotic_iced::components::validate_range(0., 1., 0.).is_err());
    assert!(milotic_iced::components::validate_range(0., 1., 0.3).is_err());
    assert_eq!(milotic_iced::components::quantize(-2., 0., 100., 1.), 0.);
}

#[test]
fn editor_keeps_native_focus_but_disabled_editor_is_excluded() {
    use iced::advanced::widget::{
        Operation,
        operation::{Focusable, Outcome},
    };
    struct Count(usize);
    impl Operation<usize> for Count {
        fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation<usize>)) {
            f(self);
        }
        fn focusable(
            &mut self,
            _: Option<&iced::advanced::widget::Id>,
            _: Rectangle,
            _: &mut dyn Focusable,
        ) {
            self.0 += 1;
        }
        fn finish(&self) -> Outcome<usize> {
            Outcome::Some(self.0)
        }
    }
    // A normal operation can also collect the controls without an output type.
    struct Counter(usize);
    impl Operation for Counter {
        fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation)) {
            f(self);
        }
        fn focusable(
            &mut self,
            _: Option<&iced::advanced::widget::Id>,
            _: Rectangle,
            _: &mut dyn Focusable,
        ) {
            self.0 += 1;
        }
    }
    let content: iced::Element<'_, u8, Theme, ()> = iced::widget::text_input("Nom", "é")
        .on_input(|_| 1)
        .id("editor")
        .into();
    let mut editor = Control::new(
        content,
        "editor".into(),
        true,
        None,
        Design::brand().unwrap(),
    )
    .editor();
    let mut tree = Tree::new(&editor as &dyn Widget<u8, Theme, ()>);
    let node = editor.layout(
        &mut tree,
        &(),
        &layout::Limits::new(Size::ZERO, Size::new(100., 40.)),
    );
    let mut count = Counter(0);
    editor.operate(&mut tree, Layout::new(&node), &(), &mut count);
    assert_eq!(count.0, 1);
    editor.operate(
        &mut tree,
        Layout::new(&node),
        &(),
        &mut focusable::focus::<()>("editor".into()),
    );
    editor.set_enabled(false);
    let mut count = Counter(0);
    editor.operate(&mut tree, Layout::new(&node), &(), &mut count);
    assert_eq!(count.0, 0);
    editor.set_enabled(true);
    struct Focused(bool);
    impl Operation for Focused {
        fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation)) {
            f(self);
        }
        fn focusable(
            &mut self,
            _: Option<&iced::advanced::widget::Id>,
            _: Rectangle,
            state: &mut dyn Focusable,
        ) {
            self.0 |= state.is_focused();
        }
    }
    let mut focused = Focused(false);
    editor.operate(&mut tree, Layout::new(&node), &(), &mut focused);
    assert!(!focused.0, "Reenabling must not restore stale native focus");
    let _ = Count(0);
}

#[test]
fn losing_window_focus_cancels_pending_pointer_activation() {
    let content: iced::Element<'_, u8, Theme, ()> =
        iced::widget::Space::new().width(100).height(40).into();
    let mut c = Control::new(
        content,
        "cancel".into(),
        true,
        Some(1),
        Design::brand().unwrap(),
    );
    let mut tree = Tree::new(&c as &dyn Widget<u8, Theme, ()>);
    let node = c.layout(
        &mut tree,
        &(),
        &layout::Limits::new(Size::ZERO, Size::new(100., 40.)),
    );
    let mut messages = vec![];
    let events = [
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Window(iced::window::Event::Unfocused),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ];
    for event in events {
        c.update(
            &mut tree,
            &event,
            Layout::new(&node),
            mouse::Cursor::Available(Point::new(10., 10.)),
            &(),
            &mut iced::advanced::clipboard::Null,
            &mut Shell::new(&mut messages),
            &Rectangle::with_size(Size::new(100., 40.)),
        );
    }
    assert!(messages.is_empty());
}

#[test]
fn transition_stops_requesting_frames_when_settled() {
    use iced::advanced::widget::operation::Focusable;
    let mut d = Design::brand().unwrap();
    d.reduced = false;
    let content: iced::Element<'_, u8, Theme, ()> =
        iced::widget::Space::new().width(100).height(40).into();
    let mut c = Control::new(content, "frames".into(), true, Some(1), d);
    let mut tree = Tree::new(&c as &dyn Widget<u8, Theme, ()>);
    let node = c.layout(
        &mut tree,
        &(),
        &layout::Limits::new(Size::ZERO, Size::new(100., 40.)),
    );
    tree.state
        .downcast_mut::<milotic_iced::focus::Interaction>()
        .focus();
    let cursor = mouse::Cursor::Available(Point::new(10., 10.));
    let viewport = Rectangle::with_size(Size::new(100., 40.));
    let mut messages = vec![];
    let mut shell = Shell::new(&mut messages);
    c.update(
        &mut tree,
        &Event::Mouse(mouse::Event::CursorMoved {
            position: Point::new(10., 10.),
        }),
        Layout::new(&node),
        cursor,
        &(),
        &mut iced::advanced::clipboard::Null,
        &mut shell,
        &viewport,
    );
    assert_eq!(
        shell.redraw_request(),
        iced::window::RedrawRequest::NextFrame
    );
    tree.state
        .downcast_mut::<milotic_iced::focus::Interaction>()
        .epoch = std::time::Instant::now() - std::time::Duration::from_secs(1);
    let mut shell = Shell::new(&mut messages);
    c.update(
        &mut tree,
        &Event::Window(iced::window::Event::RedrawRequested(
            std::time::Instant::now(),
        )),
        Layout::new(&node),
        cursor,
        &(),
        &mut iced::advanced::clipboard::Null,
        &mut shell,
        &viewport,
    );
    assert_eq!(shell.redraw_request(), iced::window::RedrawRequest::Wait);
}

#[test]
fn native_editor_copies_and_pastes_unicode_with_an_isolated_clipboard() {
    use iced::advanced::{Clipboard, clipboard::Kind};
    struct MemoryClipboard(Option<String>);
    impl Clipboard for MemoryClipboard {
        fn read(&self, _: Kind) -> Option<String> {
            self.0.clone()
        }
        fn write(&mut self, kind: Kind, value: String) {
            if kind == Kind::Standard {
                self.0 = Some(value);
            }
        }
    }
    let content: iced::Element<'_, String, Theme, ()> = iced::widget::text_input("Nom", "abcé")
        .id("copy")
        .on_input(|s| s)
        .into();
    let mut control =
        Control::new(content, "copy".into(), true, None, Design::brand().unwrap()).editor();
    let mut tree = Tree::new(&control as &dyn Widget<String, Theme, ()>);
    let node = control.layout(
        &mut tree,
        &(),
        &layout::Limits::new(Size::ZERO, Size::new(200., 40.)),
    );
    control.operate(
        &mut tree,
        Layout::new(&node),
        &(),
        &mut focusable::focus::<()>("copy".into()),
    );
    control.operate(
        &mut tree,
        Layout::new(&node),
        &(),
        &mut iced::advanced::widget::operation::text_input::select_all::<()>("copy".into()),
    );
    let mut clipboard = MemoryClipboard(None);
    let mut messages = vec![];
    control.update(
        &mut tree,
        &Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::CTRL)),
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &(),
        &mut clipboard,
        &mut Shell::new(&mut messages),
        &Rectangle::with_size(Size::new(200., 40.)),
    );
    for (name, code) in [("c", key::Code::KeyC), ("v", key::Code::KeyV)] {
        if name == "v" {
            clipboard.0 = Some("collé".into());
        }
        let key = keyboard::Key::Character(name.into());
        let event = Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: iced::keyboard::key::Physical::Code(code),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::CTRL,
            text: None,
            repeat: false,
        });
        control.update(
            &mut tree,
            &event,
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &(),
            &mut clipboard,
            &mut Shell::new(&mut messages),
            &Rectangle::with_size(Size::new(200., 40.)),
        );
        if name == "c" {
            assert_eq!(clipboard.0.as_deref(), Some("abcé"));
        }
    }
    assert_eq!(messages, vec!["collé"]);
}

#[test]
fn pointer_drag_is_bounded_and_window_loss_cancels_it() {
    let content: iced::Element<'_, u8, Theme, ()> =
        iced::widget::Space::new().width(100).height(40).into();
    let mut control = Control::new(content, "drag".into(), true, None, Design::brand().unwrap())
        .slider(50., 0., 100., 1., |v| v as u8);
    let mut tree = Tree::new(&control as &dyn Widget<u8, Theme, ()>);
    let node = control.layout(
        &mut tree,
        &(),
        &layout::Limits::new(Size::ZERO, Size::new(100., 40.)),
    );
    let mut messages = vec![];
    for event in [
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::CursorMoved {
            position: Point::new(150., 10.),
        }),
        Event::Window(iced::window::Event::Unfocused),
        Event::Mouse(mouse::Event::CursorMoved {
            position: Point::new(20., 10.),
        }),
    ] {
        control.update(
            &mut tree,
            &event,
            Layout::new(&node),
            mouse::Cursor::Available(Point::new(10., 10.)),
            &(),
            &mut iced::advanced::clipboard::Null,
            &mut Shell::new(&mut messages),
            &Rectangle::with_size(Size::new(100., 40.)),
        );
    }
    assert_eq!(messages, vec![10, 100]);
    assert!(
        !tree
            .state
            .downcast_ref::<milotic_iced::focus::Interaction>()
            .dragging
    );
}

#[test]
fn reset_cancels_pending_activation_before_the_next_input_event() {
    fn content() -> iced::Element<'static, u8, Theme, ()> {
        iced::widget::Space::new().width(100).height(40).into()
    }
    let mut d = Design::brand().unwrap();
    let mut c = Control::new(content(), "reset".into(), true, Some(1), d.clone());
    let mut tree = Tree::new(&c as &dyn Widget<u8, Theme, ()>);
    let node = c.layout(
        &mut tree,
        &(),
        &layout::Limits::new(Size::ZERO, Size::new(100., 40.)),
    );
    let mut messages = vec![];
    c.update(
        &mut tree,
        &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Layout::new(&node),
        mouse::Cursor::Available(Point::new(10., 10.)),
        &(),
        &mut iced::advanced::clipboard::Null,
        &mut Shell::new(&mut messages),
        &Rectangle::with_size(Size::new(100., 40.)),
    );
    d.generation += 1;
    let mut replacement = Control::new(content(), "reset".into(), true, Some(1), d);
    replacement.diff(&mut tree);
    replacement.update(
        &mut tree,
        &Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        Layout::new(&node),
        mouse::Cursor::Available(Point::new(10., 10.)),
        &(),
        &mut iced::advanced::clipboard::Null,
        &mut Shell::new(&mut messages),
        &Rectangle::with_size(Size::new(100., 40.)),
    );
    assert!(
        messages.is_empty(),
        "reset must cancel a pending activation before redraw"
    );
}

#[test]
fn every_motion_profile_settles_immediately_when_reduced_mid_transition() {
    for duration in [
        "motion.duration.feedback",
        "motion.duration.transition",
        "motion.duration.travel",
    ] {
        for easing in ["motion.easing.standard", "motion.easing.direct"] {
            let mut d = Design::brand().unwrap();
            d.reduced = false;
            d.motion_duration = d.tokens.resolve(duration).unwrap()["value"]
                .as_f64()
                .unwrap();
            let curve = d.tokens.resolve(easing).unwrap();
            d.motion_curve = std::array::from_fn(|i| curve[i].as_f64().unwrap() as f32);
            let make = |design| {
                let content: iced::Element<'_, u8, Theme, ()> =
                    iced::widget::Space::new().width(100).height(40).into();
                Control::new(content, "reduced".into(), true, Some(1), design)
            };
            let mut control = make(d.clone());
            let mut tree = Tree::new(&control as &dyn Widget<u8, Theme, ()>);
            let node = control.layout(
                &mut tree,
                &(),
                &layout::Limits::new(Size::ZERO, Size::new(100., 40.)),
            );
            let cursor = mouse::Cursor::Available(Point::new(10., 10.));
            let viewport = Rectangle::with_size(Size::new(100., 40.));
            let event = Event::Window(iced::window::Event::RedrawRequested(
                std::time::Instant::now(),
            ));
            let mut messages = vec![];
            let mut shell = Shell::new(&mut messages);
            control.update(
                &mut tree,
                &event,
                Layout::new(&node),
                cursor,
                &(),
                &mut iced::advanced::clipboard::Null,
                &mut shell,
                &viewport,
            );
            assert_eq!(
                shell.redraw_request(),
                iced::window::RedrawRequest::NextFrame
            );
            assert!(
                tree.state
                    .downcast_ref::<milotic_iced::focus::Interaction>()
                    .transition
                    .active(1.)
            );
            d.reduced = true;
            control = make(d);
            control.diff(&mut tree);
            let mut shell = Shell::new(&mut messages);
            control.update(
                &mut tree,
                &event,
                Layout::new(&node),
                cursor,
                &(),
                &mut iced::advanced::clipboard::Null,
                &mut shell,
                &viewport,
            );
            let state = tree
                .state
                .downcast_ref::<milotic_iced::focus::Interaction>();
            assert_eq!(state.transition.value(1.), state.transition.target());
            assert!(!state.transition.active(1.));
            assert_eq!(shell.redraw_request(), iced::window::RedrawRequest::Wait);
        }
    }
}
