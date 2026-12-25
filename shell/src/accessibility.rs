//! Semantic Button operations for native accessibility adapters.
use iced::{
    Rectangle, Task,
    advanced::widget::{
        Id, Operation,
        operation::{Focusable, Outcome},
    },
};

#[derive(Debug, Clone)]
pub struct ButtonNode {
    pub id: Id,
    pub label: String,
    pub bounds: Rectangle,
    pub enabled: bool,
    pub focused: bool,
    pub pressed: bool,
}

pub(crate) struct ButtonAccess {
    pub node: ButtonNode,
    pub activate: bool,
}

#[derive(Default)]
struct Collect {
    nodes: Vec<ButtonNode>,
    translation: iced::Vector,
    pending_scroll: Option<iced::Vector>,
}
impl Operation<Vec<ButtonNode>> for Collect {
    fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation<Vec<ButtonNode>>)) {
        let previous = self.translation;
        self.translation += self.pending_scroll.take().unwrap_or(iced::Vector::ZERO);
        f(self);
        self.translation = previous;
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        _: Rectangle,
        _: Rectangle,
        translation: iced::Vector,
        _: &mut dyn iced::advanced::widget::operation::scrollable::Scrollable,
    ) {
        self.pending_scroll = Some(translation);
    }
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(button) = state.downcast_ref::<ButtonAccess>() {
            let mut node = button.node.clone();
            node.bounds.x -= self.translation.x;
            node.bounds.y -= self.translation.y;
            self.nodes.push(node);
        }
    }
    fn finish(&self) -> Outcome<Vec<ButtonNode>> {
        Outcome::Some(self.nodes.clone())
    }
}

/// Collect current Button semantics from the live widget tree.
pub fn buttons() -> Task<Vec<ButtonNode>> {
    iced::advanced::widget::operate(Collect::default())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Focus,
    Activate,
}
struct Request {
    id: Id,
    action: Action,
}
impl Operation for Request {
    fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation)) {
        f(self);
    }
    fn focusable(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn Focusable) {
        if self.action == Action::Focus {
            if id == Some(&self.id) {
                state.focus();
            } else {
                state.unfocus();
            }
        }
    }
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(button) = state.downcast_mut::<ButtonAccess>()
            && button.node.id == self.id
            && button.node.enabled
            && self.action == Action::Activate
        {
            button.activate = true;
        }
    }
    fn finish(&self) -> Outcome<()> {
        Outcome::Some(())
    }
}

/// Request a semantic action. Activation is dispatched once by the widget update.
pub fn request(id: Id, action: Action) -> Task<()> {
    iced::advanced::widget::operate(Request { id, action })
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::{
        Event, Size,
        advanced::{Layout, Shell, layout, renderer::Headless, widget::Tree},
        window,
    };
    #[test]
    fn semantic_operations_collect_disabled_nodes_and_dispatch_each_action_once() {
        let mut d = crate::tokens::Design::brand().unwrap();
        d.reduced = false;
        let mut button = crate::focus::action("a11y", "Confirmer", true, 9_u8, &d);
        let renderer = iced_test::futures::futures::executor::block_on(iced::Renderer::new(
            iced::Font::DEFAULT,
            16.into(),
            Some("tiny-skia"),
        ))
        .unwrap();
        let mut tree = Tree::new(button.as_widget());
        let node = button.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, Size::new(200., 100.)),
        );
        let mut collect = Collect::default();
        button.as_widget_mut().operate(
            &mut tree,
            Layout::new(&node),
            &renderer,
            &mut iced::advanced::widget::operation::black_box(&mut collect),
        );
        assert_eq!(collect.nodes.len(), 1);
        assert_eq!(collect.nodes[0].label, "Confirmer");
        assert!(collect.nodes[0].enabled);
        let id = collect.nodes[0].id.clone();
        for _ in 0..2 {
            button.as_widget_mut().operate(
                &mut tree,
                Layout::new(&node),
                &renderer,
                &mut Request {
                    id: id.clone(),
                    action: Action::Activate,
                },
            );
        }
        let mut messages = vec![];
        for _ in 0..2 {
            button.as_widget_mut().update(
                &mut tree,
                &Event::Window(window::Event::RedrawRequested(std::time::Instant::now())),
                Layout::new(&node),
                iced::mouse::Cursor::Unavailable,
                &renderer,
                &mut iced::advanced::clipboard::Null,
                &mut Shell::new(&mut messages),
                &Rectangle::with_size(Size::new(200., 100.)),
            );
        }
        assert_eq!(messages, vec![9, 9]);
        button = crate::focus::action("a11y", "Confirmer", false, 9_u8, &d);
        button.as_widget().diff(&mut tree);
        let mut collect = Collect::default();
        button.as_widget_mut().operate(
            &mut tree,
            Layout::new(&node),
            &renderer,
            &mut iced::advanced::widget::operation::black_box(&mut collect),
        );
        assert!(!collect.nodes[0].enabled);
        button.as_widget_mut().operate(
            &mut tree,
            Layout::new(&node),
            &renderer,
            &mut Request {
                id,
                action: Action::Activate,
            },
        );
        button.as_widget_mut().update(
            &mut tree,
            &Event::Window(window::Event::RedrawRequested(std::time::Instant::now())),
            Layout::new(&node),
            iced::mouse::Cursor::Unavailable,
            &renderer,
            &mut iced::advanced::clipboard::Null,
            &mut Shell::new(&mut messages),
            &Rectangle::with_size(Size::new(200., 100.)),
        );
        assert_eq!(messages, vec![9, 9]);
    }
}

#[cfg(target_os = "linux")]
pub mod linux;
