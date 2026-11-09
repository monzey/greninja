use iced::advanced::widget::operation::Focusable;

#[derive(Debug)]
pub struct Interaction {
    pub focused: bool,
    pub pressed: bool,
    pub dragging: bool,
    pub transition: crate::motion::Transition,
    pub epoch: std::time::Instant,
    pub replay: u64,
    pub generation: u64,
    pub replay_until: f64,
    pub(crate) button: Option<crate::components::button_effects::Effects>,
    pub(crate) accessible_activations: usize,
    pub(crate) control_id: Option<iced::advanced::widget::Id>,
}
impl Default for Interaction {
    fn default() -> Self {
        Self {
            focused: false,
            pressed: false,
            dragging: false,
            transition: crate::motion::Transition::new(0.),
            epoch: std::time::Instant::now(),
            replay: 0,
            generation: 0,
            replay_until: 0.,
            button: None,
            accessible_activations: 0,
            control_id: None,
        }
    }
}
impl Interaction {
    pub fn cancel(&mut self) {
        self.pressed = false;
        self.dragging = false;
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
    Point, Rectangle, Task, Vector,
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
    translation: Vector,
}
impl Operation<Vec<(Id, Rectangle, bool)>> for Targets {
    fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation<Vec<(Id, Rectangle, bool)>>)) {
        f(self);
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        _: Rectangle,
        _: Rectangle,
        t: Vector,
        _: &mut dyn Scrollable,
    ) {
        self.translation = t;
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
struct Reveal(Rectangle);
impl Operation for Reveal {
    fn finish(&self) -> Outcome<()> {
        Outcome::Some(())
    }
    fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation)) {
        f(self);
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        t: Vector,
        s: &mut dyn Scrollable,
    ) {
        let top = self.0.y - t.y;
        let bottom = top + self.0.height;
        let dy = if top < bounds.y {
            top - bounds.y
        } else if bottom > bounds.y + bounds.height {
            bottom - bounds.y - bounds.height
        } else {
            0.
        };
        s.scroll_to(AbsoluteOffset {
            x: None,
            y: Some((t.y + dy).clamp(0., (content.height - bounds.height).max(0.))),
        });
    }
}
pub fn navigate(forward: bool) -> Task<()> {
    iced::advanced::widget::operate(Targets::default()).then(move |items| {
        let index = next_index(items.iter().position(|i| i.2), items.len(), forward);
        match index {
            Some(i) => iced::widget::operation::focus(items[i].0.clone())
                .chain(iced::advanced::widget::operate(Reveal(items[i].1))),
            None => Task::done(()),
        }
    })
}
struct FocusAt {
    point: Point,
    translation: Vector,
}
impl Operation for FocusAt {
    fn finish(&self) -> Outcome<()> {
        Outcome::Some(())
    }
    fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation)) {
        f(self);
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        _: Rectangle,
        _: Rectangle,
        t: Vector,
        _: &mut dyn Scrollable,
    ) {
        self.translation = t;
    }
    fn focusable(&mut self, _: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        if bounds.contains(self.point + self.translation) {
            state.focus();
        } else {
            state.unfocus();
        }
    }
}
pub fn at(point: Point) -> Task<()> {
    iced::advanced::widget::operate(FocusAt {
        point,
        translation: Vector::ZERO,
    })
}

pub fn focused_index() -> Task<Option<usize>> {
    iced::advanced::widget::operate(Targets::default())
        .map(|items| items.iter().position(|item| item.2))
}
pub fn repair(previous: usize) -> Task<()> {
    iced::advanced::widget::operate(Targets::default()).then(move |items| {
        if items.is_empty() || items.iter().any(|item| item.2) {
            return Task::done(());
        }
        let index = previous.min(items.len() - 1);
        iced::widget::operation::focus(items[index].0.clone())
            .chain(iced::advanced::widget::operate(Reveal(items[index].1)))
    })
}

#[cfg(test)]
mod completion_tests {
    use super::*;

    #[test]
    fn focus_operations_report_completion_to_the_gallery() {
        let reveal = Reveal(Rectangle::with_size(iced::Size::new(10., 10.)));
        let at = FocusAt {
            point: Point::ORIGIN,
            translation: Vector::ZERO,
        };
        assert!(matches!(reveal.finish(), Outcome::Some(())));
        assert!(matches!(at.finish(), Outcome::Some(())));
    }
}
