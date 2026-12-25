use iced::advanced::widget::operation::Focusable;

#[derive(Debug, Default)]
pub struct Interaction {
    pub focused: bool,
    pub pressed: bool,
}
impl Interaction {
    pub fn cancel(&mut self) {
        self.pressed = false;
    }
    pub fn arm(&mut self, enabled: bool, repeat: bool) {
        if enabled && !repeat && self.focused {
            self.pressed = true;
        }
    }
    pub fn release(&mut self, enabled: bool) -> bool {
        let activated = enabled && self.focused && self.pressed;
        self.cancel();
        activated
    }
}
impl Focusable for Interaction {
    fn is_focused(&self) -> bool {
        self.focused
    }
    fn focus(&mut self) {
        self.focused = true;
    }
    fn unfocus(&mut self) {
        self.focused = false;
        self.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn press_cancel_and_repeat() {
        let mut s = Interaction::default();
        s.arm(true, false);
        assert!(!s.release(true));
        s.focus();
        s.arm(true, false);
        s.arm(true, true);
        assert!(s.release(true));
        assert!(!s.release(true));
        s.arm(true, false);
        s.unfocus();
        assert!(!s.release(true));
        s.focus();
        s.arm(true, false);
        assert!(!s.release(false));
        s.arm(true, true);
        assert!(!s.release(true));
    }
}

use iced::{
    Rectangle, Task, Vector,
    advanced::widget::{
        Id, Operation,
        operation::{
            Outcome,
            scrollable::{AbsoluteOffset, Scrollable},
        },
    },
};

pub fn next_index(current: Option<usize>, len: usize, forward: bool) -> Option<usize> {
    if len == 0 {
        None
    } else {
        Some(match (current, forward) {
            (None, true) => 0,
            (None, false) => len - 1,
            (Some(i), true) => (i + 1) % len,
            (Some(i), false) => (i + len - 1) % len,
        })
    }
}
#[derive(Default)]
struct Targets {
    items: Vec<(Id, Rectangle, bool)>,
}
impl Operation<Vec<(Id, Rectangle, bool)>> for Targets {
    fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation<Vec<(Id, Rectangle, bool)>>)) {
        f(self);
    }
    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, s: &mut dyn Focusable) {
        if let Some(id) = id {
            self.items.push((id.clone(), bounds, s.is_focused()));
        }
    }
    fn finish(&self) -> Outcome<Vec<(Id, Rectangle, bool)>> {
        Outcome::Some(self.items.clone())
    }
}
struct Reveal(Rectangle, Option<Id>);
impl Operation for Reveal {
    fn finish(&self) -> Outcome<()> {
        Outcome::Some(())
    }
    fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation)) {
        f(self);
    }
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        t: Vector,
        s: &mut dyn Scrollable,
    ) {
        if self.1.as_ref().is_some_and(|target| Some(target) != id) {
            return;
        }
        let top = self.0.y - t.y;
        let bottom = top + self.0.height;
        let dy = if top < bounds.y {
            top - bounds.y
        } else if bottom > bounds.y + bounds.height {
            bottom - bounds.y - bounds.height
        } else {
            0.
        };
        let left = self.0.x - t.x;
        let right = left + self.0.width;
        let dx = if left < bounds.x {
            left - bounds.x
        } else if right > bounds.x + bounds.width {
            right - bounds.x - bounds.width
        } else {
            0.
        };
        s.scroll_to(AbsoluteOffset {
            x: Some((t.x + dx).clamp(0., (content.width - bounds.width).max(0.))),
            y: Some((t.y + dy).clamp(0., (content.height - bounds.height).max(0.))),
        });
    }
}
/// Reveal a focused control inside its own scroll container, including horizontally.
pub fn reveal_in(target: Id, scroll: Id) -> Task<()> {
    iced::advanced::widget::operate(Targets::default()).then(move |items| {
        if let Some((_, bounds, _)) = items.into_iter().find(|(id, _, _)| id == &target) {
            iced::advanced::widget::operate(Reveal(bounds, Some(scroll.clone())))
        } else {
            Task::none()
        }
    })
}
#[cfg(test)]
mod reveal_tests {
    use super::*;
    use iced::advanced::widget::operation::scrollable::{RelativeOffset, Scrollable};
    #[derive(Default)]
    struct Scroll(Option<AbsoluteOffset<Option<f32>>>);
    impl Scrollable for Scroll {
        fn snap_to(&mut self, _: RelativeOffset<Option<f32>>) {}
        fn scroll_by(&mut self, _: AbsoluteOffset, _: Rectangle, _: Rectangle) {}
        fn scroll_to(&mut self, offset: AbsoluteOffset<Option<f32>>) {
            self.0 = Some(offset);
        }
    }
    #[test]
    fn focused_target_is_revealed_horizontally_without_scrolling_other_containers() {
        let id = Id::from("target-scroll");
        let mut reveal = Reveal(
            Rectangle {
                x: 350.,
                y: 0.,
                width: 80.,
                height: 40.,
            },
            Some(id.clone()),
        );
        let mut scroll = Scroll::default();
        let bounds = Rectangle {
            x: 0.,
            y: 0.,
            width: 200.,
            height: 50.,
        };
        let content = Rectangle {
            x: 0.,
            y: 0.,
            width: 600.,
            height: 40.,
        };
        reveal.scrollable(
            Some(&Id::from("other-scroll")),
            bounds,
            content,
            iced::Vector::ZERO,
            &mut scroll,
        );
        assert!(scroll.0.is_none());
        reveal.scrollable(Some(&id), bounds, content, iced::Vector::ZERO, &mut scroll);
        assert_eq!(scroll.0.unwrap().x, Some(230.));
        let mut left = Reveal(
            Rectangle {
                x: 0.,
                y: 0.,
                width: 80.,
                height: 40.,
            },
            Some(id.clone()),
        );
        left.scrollable(
            Some(&id),
            bounds,
            content,
            iced::Vector::new(230., 0.),
            &mut scroll,
        );
        assert_eq!(scroll.0.unwrap().x, Some(0.));
    }
}

use crate::{
    accessibility::{ButtonAccess, ButtonNode},
    tokens::Design,
};
use iced::{
    Element,
    Length::Fill,
    Size,
    advanced::{
        Layout, Widget, layout,
        widget::{Tree, tree},
    },
    widget::{container, stack, text},
};

pub(crate) fn action<'a, M: Clone + 'a>(
    id: &str,
    label: &str,
    enabled: bool,
    message: M,
    design: &Design,
) -> Element<'a, M> {
    let content = container(
        text(label.to_owned())
            .font(design.control_font)
            .size(design.label)
            .color(design.text),
    )
    .padding(design.compact);
    target(content, id.to_owned(), label.to_owned(), enabled, message)
}

// The visual is supplied by the shell. Only rectangular actions use this
// pointer target. Workspace cards keep their separate skewed Rail.
pub(crate) fn target<'a, M: Clone + 'a>(
    body: impl Into<Element<'a, M>>,
    id: String,
    label: String,
    enabled: bool,
    message: M,
) -> Element<'a, M> {
    stack![
        body.into(),
        Element::new(ActionTarget {
            id: id.into(),
            label,
            enabled,
            message
        })
    ]
    .into()
}
struct ActionTarget<M> {
    id: Id,
    label: String,
    enabled: bool,
    message: M,
}

#[derive(Default)]
struct ActionState {
    interaction: Interaction,
    pending: usize,
    pointer: bool,
    id: Option<Id>,
}

impl<M: Clone> Widget<M, iced::Theme, iced::Renderer> for ActionTarget<M> {
    fn size(&self) -> Size<iced::Length> {
        Size::new(Fill, Fill)
    }
    fn layout(
        &mut self,
        _: &mut Tree,
        _: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Fill, Fill)
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ActionState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(ActionState {
            id: Some(self.id.clone()),
            ..Default::default()
        })
    }
    fn diff(&self, tree: &mut Tree) {
        if tree.state.downcast_ref::<ActionState>().id.as_ref() != Some(&self.id) || !self.enabled {
            tree.state = self.state();
        }
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _: &iced::Renderer,
        op: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<ActionState>();
        let bounds = layout.bounds();
        op.container(Some(&self.id), bounds);
        let mut access = ButtonAccess {
            node: ButtonNode {
                id: self.id.clone(),
                label: self.label.clone(),
                bounds,
                enabled: self.enabled,
                focused: state.interaction.focused,
                pressed: state.interaction.pressed,
            },
            activate: false,
        };
        op.custom(Some(&self.id), bounds, &mut access);
        if self.enabled {
            op.focusable(Some(&self.id), bounds, &mut state.interaction);
            if access.activate {
                state.pending += 1;
            }
        }
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &iced::Event,
        layout: Layout<'_>,
        cursor: iced::mouse::Cursor,
        _: &iced::Renderer,
        _: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, M>,
        _: &Rectangle,
    ) {
        use iced::{
            Event,
            keyboard::{self, Key, key::Named},
            mouse,
        };
        if !self.enabled {
            return;
        }
        let state = tree.state.downcast_mut::<ActionState>();
        for _ in 0..std::mem::take(&mut state.pending) {
            shell.publish(self.message.clone());
        }
        let over = cursor.is_over(layout.bounds());
        let keys = &mut state.interaction;
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                keys.focused = over;
                keys.pressed = over;
                state.pointer = over;
                if !over {
                    return;
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.pointer => {
                state.pointer = false;
                if keys.release(over) {
                    shell.publish(self.message.clone());
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::Enter | Named::Space),
                repeat,
                ..
            }) if keys.focused => keys.arm(true, *repeat),
            Event::Keyboard(keyboard::Event::KeyReleased {
                key: Key::Named(Named::Enter | Named::Space),
                ..
            }) if keys.focused && !state.pointer => {
                if keys.release(true) {
                    shell.publish(self.message.clone());
                }
            }
            Event::Window(iced::window::Event::Unfocused) => {
                state.pointer = false;
                keys.cancel();
                return;
            }
            _ => return,
        }
        shell.capture_event();
    }
    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: iced::mouse::Cursor,
        _: &Rectangle,
        _: &iced::Renderer,
    ) -> iced::mouse::Interaction {
        if self.enabled && cursor.is_over(layout.bounds()) {
            iced::mouse::Interaction::Pointer
        } else {
            iced::mouse::Interaction::None
        }
    }
    fn draw(
        &self,
        _: &Tree,
        _: &mut iced::Renderer,
        _: &iced::Theme,
        _: &iced::advanced::renderer::Style,
        _: Layout<'_>,
        _: iced::mouse::Cursor,
        _: &Rectangle,
    ) {
    }
}
