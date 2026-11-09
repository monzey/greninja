pub mod button;
pub(crate) mod button_effects;
pub mod panel;
pub mod slider;
pub mod switch;
pub mod text_input;

use crate::{focus::Interaction, tokens::Design};
use iced::{
    Border, Element, Event, Length, Rectangle, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer,
        widget::{self, Operation, Tree, tree},
    },
    keyboard::{self, key::Named},
    window,
};

pub struct Control<'a, M, R = iced::Renderer> {
    content: Element<'a, M, Theme, R>,
    id: widget::Id,
    enabled: bool,
    action: Option<M>,
    design: Design,
    editor: bool,
    button: bool,
    button_label: Option<String>,
    slider: Option<SliderAction<'a, M>>,
}
struct SliderAction<'a, M> {
    value: f32,
    min: f32,
    max: f32,
    step: f32,
    change: Box<dyn Fn(f32) -> M + 'a>,
}
impl<'a, M, R> Control<'a, M, R> {
    pub fn new(
        content: Element<'a, M, Theme, R>,
        id: widget::Id,
        enabled: bool,
        action: Option<M>,
        design: Design,
    ) -> Self {
        Self {
            content,
            id,
            enabled,
            action,
            design,
            editor: false,
            button: false,
            button_label: None,
            slider: None,
        }
    }
    fn button_effects(mut self, label: String) -> Self {
        self.button = true;
        self.button_label = Some(label);
        self
    }
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
    pub fn editor(mut self) -> Self {
        self.editor = true;
        self
    }
    pub fn slider(
        mut self,
        value: f32,
        min: f32,
        max: f32,
        step: f32,
        change: impl Fn(f32) -> M + 'a,
    ) -> Self {
        self.slider = Some(SliderAction {
            value,
            min,
            max,
            step,
            change: Box::new(change),
        });
        self
    }
}
impl<M: Clone, R: renderer::Renderer> Widget<M, Theme, R> for Control<'_, M, R> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Interaction>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Interaction {
            button: self.button.then(button_effects::Effects::default),
            control_id: Some(self.id.clone()),
            ..Interaction::default()
        })
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(self.content.as_widget())]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[self.content.as_widget()]);
        let state = tree.state.downcast_mut::<Interaction>();
        let identity_changed = state.control_id.as_ref() != Some(&self.id);
        if !self.enabled || identity_changed || state.generation != self.design.generation {
            state.cancel();
            state.accessible_activations = 0;
            state.transition = crate::motion::Transition::new(0.);
            if let Some(effects) = &mut state.button {
                *effects = button_effects::Effects::default();
            }
            state.generation = self.design.generation;
            state.replay = self.design.replay;
            state.replay_until = 0.;
        }
        if identity_changed {
            state.focused = false;
        }
        state.control_id = Some(self.id.clone());
        if !self.button {
            state.button = None;
        }
        if self.button {
            let effects = state
                .button
                .get_or_insert_with(button_effects::Effects::default);
            effects.settle(self.enabled, self.design.reduced);
        }
        if !self.enabled {
            state.focused = false;
        }
    }
    fn layout(&mut self, tree: &mut Tree, r: &R, limits: &layout::Limits) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], r, limits)
    }
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, r: &R, op: &mut dyn Operation) {
        op.container(Some(&self.id), layout.bounds());
        if let Some(label) = &self.button_label {
            let state = tree.state.downcast_mut::<Interaction>();
            let mut access = crate::accessibility::ButtonAccess {
                node: crate::accessibility::ButtonNode {
                    id: self.id.clone(),
                    label: label.clone(),
                    bounds: layout.bounds(),
                    enabled: self.enabled,
                    focused: state.focused,
                    pressed: state.pressed,
                },
                activate: false,
            };
            op.custom(Some(&self.id), layout.bounds(), &mut access);
            if access.activate {
                state.accessible_activations = state.accessible_activations.saturating_add(1);
            }
        }
        if !self.enabled {
            if self.editor {
                self.content.as_widget_mut().operate(
                    &mut tree.children[0],
                    layout,
                    r,
                    &mut widget::operation::focusable::unfocus::<()>(),
                );
            }
            return;
        }
        if self.editor {
            self.content
                .as_widget_mut()
                .operate(&mut tree.children[0], layout, r, op);
        } else {
            op.focusable(
                Some(&self.id),
                layout.bounds(),
                tree.state.downcast_mut::<Interaction>(),
            );
            op.traverse(&mut |op| {
                self.content
                    .as_widget_mut()
                    .operate(&mut tree.children[0], layout, r, op);
            });
        }
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        r: &R,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if !self.enabled {
            let state = tree.state.downcast_mut::<Interaction>();
            state.cancel();
            state.accessible_activations = 0;
            if let Some(effects) = &mut state.button {
                effects.settle(false, self.design.reduced);
            }
            if self.editor {
                self.content.as_widget_mut().operate(
                    &mut tree.children[0],
                    layout,
                    r,
                    &mut widget::operation::focusable::unfocus::<()>(),
                );
            }
            return;
        }
        if self.editor {
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                layout,
                cursor,
                r,
                clipboard,
                shell,
                viewport,
            );
        }
        let state = tree.state.downcast_mut::<Interaction>();
        let now = match event {
            Event::Window(window::Event::RedrawRequested(instant)) => {
                instant.saturating_duration_since(state.epoch).as_secs_f64() * 1000.
            }
            _ => state.epoch.elapsed().as_secs_f64() * 1000.,
        };
        let now = state
            .button
            .as_ref()
            .map_or(now, |effects| now.max(effects.now));
        for _ in 0..std::mem::take(&mut state.accessible_activations) {
            if let Some(action) = &self.action {
                shell.publish(action.clone());
                if let Some(effects) = &mut state.button {
                    effects.activate(
                        now,
                        iced::Point::new(0.5, 0.5),
                        layout.bounds().size(),
                        &self.design,
                    );
                }
                shell.request_redraw();
            }
        }
        let over = cursor.is_over(layout.bounds())
            && cursor.position().is_some_and(|p| viewport.contains(p));
        let activation_key =
            |key: &keyboard::Key| matches!(key, keyboard::Key::Named(Named::Space | Named::Enter));
        let publish_slider = |x: f32, shell: &mut Shell<'_, M>| {
            if let Some(s) = &self.slider {
                let raw = s.min
                    + (s.max - s.min)
                        * ((x - layout.bounds().x) / layout.bounds().width).clamp(0., 1.);
                let value = quantize(raw, s.min, s.max, s.step);
                shell.publish((s.change)(value));
            }
        };
        if !self.editor {
            match event {
                Event::Window(window::Event::Unfocused) => {
                    state.focused = false;
                    state.cancel();
                    shell.request_redraw();
                }
                Event::Keyboard(keyboard::Event::KeyPressed { key, repeat, .. })
                    if state.focused =>
                {
                    if matches!(key, keyboard::Key::Named(Named::Escape)) {
                        state.cancel();
                        shell.capture_event();
                        shell.request_redraw();
                    } else if let Some(s) = &self.slider {
                        let next = match key {
                            keyboard::Key::Named(Named::ArrowUp | Named::ArrowRight) => {
                                Some(s.value + s.step)
                            }
                            keyboard::Key::Named(Named::ArrowDown | Named::ArrowLeft) => {
                                Some(s.value - s.step)
                            }
                            keyboard::Key::Named(Named::Home) => Some(s.min),
                            keyboard::Key::Named(Named::End) => Some(s.max),
                            _ => None,
                        };
                        if let Some(v) = next {
                            shell.publish((s.change)(quantize(v, s.min, s.max, s.step)));
                            shell.capture_event();
                        }
                    } else if activation_key(key) {
                        state.arm(true, *repeat);
                        shell.capture_event();
                        shell.request_redraw();
                    }
                }
                Event::Keyboard(keyboard::Event::KeyReleased { key, .. })
                    if state.focused && activation_key(key) =>
                {
                    if state.release(true)
                        && let Some(action) = &self.action
                    {
                        shell.publish(action.clone());
                        if let Some(effects) = &mut state.button {
                            effects.activate(
                                now,
                                iced::Point::new(0.5, 0.5),
                                layout.bounds().size(),
                                &self.design,
                            );
                        }
                    }
                    shell.capture_event();
                    shell.request_redraw();
                }
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                    state.focused = true;
                    state.pressed = true;
                    state.dragging = self.slider.is_some();
                    if let Some(p) = cursor.position() {
                        publish_slider(p.x, shell);
                    }
                    shell.capture_event();
                    shell.request_redraw();
                }
                Event::Mouse(mouse::Event::CursorMoved { position }) if state.dragging => {
                    publish_slider(position.x, shell);
                    shell.capture_event();
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                    if state.pressed =>
                {
                    if over
                        && !state.dragging
                        && let Some(action) = &self.action
                    {
                        shell.publish(action.clone());
                        if let Some(effects) = &mut state.button {
                            let bounds = layout.bounds();
                            let p = cursor
                                .position()
                                .expect("Valid mouse release has a position");
                            let origin = iced::Point::new(
                                (p.x - bounds.x) / bounds.width,
                                (p.y - bounds.y) / bounds.height,
                            );
                            effects.activate(now, origin, bounds.size(), &self.design);
                        }
                    }
                    state.cancel();
                    shell.capture_event();
                    shell.request_redraw();
                }
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(Named::Escape),
                    ..
                }) => {
                    state.cancel();
                    shell.request_redraw();
                }
                Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                    shell.request_redraw();
                }
                _ => {}
            }
        }
        if state.generation != self.design.generation {
            state.cancel();
            state.accessible_activations = 0;
            state.transition = crate::motion::Transition::new(0.);
            if let Some(effects) = &mut state.button {
                *effects = button_effects::Effects::default();
            }
            state.generation = self.design.generation;
            state.replay = self.design.replay;
            state.replay_until = 0.;
        }
        if state.replay != self.design.replay {
            state.replay = self.design.replay;
            state.replay_until = now + self.design.motion_duration;
            if let Some(effects) = &mut state.button {
                effects.activate(
                    now,
                    iced::Point::new(0.5, 0.5),
                    layout.bounds().size(),
                    &self.design,
                );
            }
        }
        let target = if now < state.replay_until || state.pressed {
            1.
        } else if over {
            0.5
        } else {
            0.
        };
        if target != state.transition.target() || self.design.reduced {
            state.transition.retarget(
                target,
                now,
                self.design.motion_duration,
                self.design.motion_curve,
                self.design.reduced,
            );
        }
        if let Some(effects) = &mut state.button {
            let bounds = layout.bounds();
            let pointer = cursor
                .position()
                .filter(|_| over && bounds.width > 0. && bounds.height > 0.)
                .map(|p| {
                    iced::Point::new(
                        (p.x - bounds.x) / bounds.width,
                        (p.y - bounds.y) / bounds.height,
                    )
                });
            if effects.update(now, pointer, &self.design) {
                shell.request_redraw();
            }
        } else if state.transition.active(now) {
            shell.request_redraw();
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut R,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<Interaction>();
        if self.button {
            let Some(_) = layout.bounds().intersection(viewport) else {
                return;
            };
            r.with_layer(*viewport, |r| {
                if let Some(effects) = &state.button {
                    effects.draw(
                        r,
                        layout.bounds(),
                        viewport,
                        &self.design,
                        self.enabled,
                        state.pressed,
                    );
                }
                self.content.as_widget().draw(
                    &tree.children[0],
                    r,
                    theme,
                    style,
                    layout,
                    cursor,
                    viewport,
                );
                if self.enabled && state.focused {
                    r.fill_quad(
                        renderer::Quad {
                            bounds: layout.bounds(),
                            border: Border {
                                color: self.design.accent,
                                width: self.design.hairline,
                                radius: self.design.radius.into(),
                            },
                            ..Default::default()
                        },
                        iced::Color::TRANSPARENT,
                    );
                }
            });
            return;
        }
        self.content
            .as_widget()
            .draw(&tree.children[0], r, theme, style, layout, cursor, viewport);
        if self.enabled
            && (state.focused
                || state.pressed
                || cursor.is_over(layout.bounds())
                || state
                    .transition
                    .active(state.epoch.elapsed().as_secs_f64() * 1000.))
        {
            let mut tint = self.design.quiet;
            tint.a = self.design.quiet.a
                * state
                    .transition
                    .value(state.epoch.elapsed().as_secs_f64() * 1000.)
                    .clamp(0., 1.);
            r.fill_quad(
                renderer::Quad {
                    bounds: layout.bounds(),
                    border: Border {
                        color: if state.focused {
                            self.design.accent
                        } else {
                            self.design.contour
                        },
                        width: self.design.hairline,
                        radius: self.design.radius.into(),
                    },
                    ..Default::default()
                },
                tint,
            );
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        r: &R,
    ) -> mouse::Interaction {
        if self.editor {
            return self.content.as_widget().mouse_interaction(
                &tree.children[0],
                layout,
                cursor,
                viewport,
                r,
            );
        }
        if self.enabled && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &R,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, R>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            r,
            viewport,
            translation,
        )
    }
}
impl<'a, M: Clone + 'a, R: renderer::Renderer + 'a> From<Control<'a, M, R>>
    for Element<'a, M, Theme, R>
{
    fn from(c: Control<'a, M, R>) -> Self {
        Element::new(c)
    }
}

pub fn quantize(value: f32, min: f32, max: f32, step: f32) -> f32 {
    (min + ((value.clamp(min, max) - min) / step).round() * step).clamp(min, max)
}
pub fn validate_range(min: f32, max: f32, step: f32) -> Result<(), String> {
    if !min.is_finite() || !max.is_finite() || !step.is_finite() || min >= max || step <= 0. {
        return Err("Bornes ou pas invalides".into());
    }
    let count = (max - min) / step;
    if (count - count.round()).abs() > 0.001 {
        return Err("Bornes non alignées sur le pas".into());
    }
    Ok(())
}
