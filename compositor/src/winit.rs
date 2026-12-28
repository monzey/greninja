use greninja_graphics::motion::Transition;
use greninja_tokens::Tokens;
use smithay::desktop::Window;
use std::time::Duration;

use smithay::{
    backend::{
        renderer::{
            damage::OutputDamageTracker,
            element::{
                AsRenderElements, surface::WaylandSurfaceRenderElement, utils::RescaleRenderElement,
            },
            gles::GlesRenderer,
        },
        winit::{self, WinitEvent},
    },
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::calloop::EventLoop,
    utils::Transform,
};

use crate::{CalloopData, Compositor};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub struct Scene {
    backend: winit::WinitGraphicsBackend<GlesRenderer>,
    output: Output,
    damage: OutputDamageTracker,
    background: [f32; 4],
    pub host_reveal: Duration,
    duration: f64,
    openings: Vec<(Window, Transition)>,
}

impl Scene {
    pub fn new(event_loop: &mut EventLoop<CalloopData>, data: &mut CalloopData) -> Result<Self> {
        let tokens = Tokens::brand()?;
        let ink = tokens.color("color.ramp.encre")?;
        let host_reveal =
            Duration::from_secs_f64(tokens.duration_ms("motion.duration.reveal")? / 1000.);
        let duration = opening_duration(&tokens)?;
        let display_handle = &mut data.display_handle;
        let state = &mut data.state;

        let attributes = ::winit::window::Window::default_attributes()
            .with_title("Greninja")
            .with_inner_size(::winit::dpi::LogicalSize::new(1280., 800.));
        let (backend, winit) = winit::init_from_attributes(attributes)?;

        let mode = Mode {
            size: backend.window_size(),
            refresh: 60_000,
        };

        let output = Output::new(
            "winit".to_string(),
            PhysicalProperties {
                size: (0, 0).into(),
                subpixel: Subpixel::Unknown,
                make: "Greninja".into(),
                model: "Winit".into(),
            },
        );
        let _global = output.create_global::<Compositor>(display_handle);
        output.change_current_state(
            Some(mode),
            Some(Transform::Flipped180),
            None,
            Some((0, 0).into()),
        );
        output.set_preferred(mode);

        state.space.map_output(&output, (0, 0));

        let damage = OutputDamageTracker::from_output(&output);

        let host_output = output.clone();

        event_loop
            .handle()
            .insert_source(winit, move |event, _, data| {
                let output = &host_output;
                let state = &mut data.state;

                match event {
                    WinitEvent::Resized { size, .. } => {
                        state.dirty = true;
                        output.change_current_state(
                            Some(Mode {
                                size,
                                refresh: 60_000,
                            }),
                            None,
                            None,
                            None,
                        );
                    }
                    WinitEvent::Input(event) => state.process_input_event(event),
                    WinitEvent::Redraw => state.dirty = true,
                    WinitEvent::CloseRequested => state.quit = true,
                    _ => (),
                }
            })?;
        Ok(Self {
            backend,
            output,
            damage,
            background: [ink.r, ink.g, ink.b, 1.],
            host_reveal,
            duration,
            openings: Vec::new(),
        })
    }

    pub fn draw(&mut self, state: &mut Compositor) -> Result<bool> {
        let size = self.backend.window_size();
        if size.w <= 0 || size.h <= 0 {
            return Ok(false);
        }
        state.space.refresh();
        state.popups.cleanup();
        let now = state.start_time.elapsed();
        let ms = now.as_secs_f64() * 1000.;
        self.openings
            .retain(|(w, _)| state.space.element_location(w).is_some() && !w.bbox().is_empty());
        let age = self.backend.buffer_age().unwrap_or_default();
        let (renderer, mut framebuffer) = self.backend.bind()?;
        let mut elements = Vec::new();
        let mut animate = false;
        for window in state.space.elements().rev() {
            let geometry = window.geometry();
            if geometry.is_empty() {
                continue;
            }
            let progress = match self.openings.iter().find(|(w, _)| w == window) {
                Some((_, transition)) => {
                    animate |= transition.active(ms);
                    transition.value(ms)
                }
                None => {
                    animate = true;
                    self.openings
                        .push((window.clone(), opening(ms, self.duration)));
                    0.
                }
            };

            let pos = state.space.element_location(window).unwrap();
            let origin = (pos - geometry.loc).to_physical_precise_round(1.);
            let center =
                (pos + geometry.size.to_point().downscale(2)).to_physical_precise_round(1.);
            let surfaces: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
                window.render_elements(renderer, origin, 1.0.into(), progress);
            elements.extend(surfaces.into_iter().map(|surface| {
                RescaleRenderElement::from_element(
                    surface,
                    center,
                    0.82 + 0.18 * f64::from(progress),
                )
            }));
        }
        let result = self.damage.render_output(
            renderer,
            &mut framebuffer,
            age,
            &elements,
            self.background,
        )?;
        drop(framebuffer);
        if let Some(damage) = result.damage {
            self.backend.submit(Some(damage))?;
        }
        for window in state.space.elements() {
            window.send_frame(&self.output, now, Some(Duration::ZERO), |_, _| {
                Some(self.output.clone())
            });
        }
        if animate {
            state.dirty = true;
        }
        Ok(result.damage.is_some())
    }
}

fn opening_duration(tokens: &Tokens) -> Result<f64> {
    Ok(2. * tokens.duration_ms("motion.duration.travel")?)
}

fn opening(start: f64, duration: f64) -> Transition {
    let mut transition = Transition::new(0.);
    // Keep the full movement legible even while the parent window is appearing.
    let x = greninja_tokens::STANDARD[2];
    transition.retarget(1., start, duration, [x, 0., 1. - x, 1.], false);
    transition
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_settles_and_stops_scheduling_frames() {
        let duration = opening_duration(&Tokens::brand().unwrap()).unwrap();
        let animation = opening(125., duration);
        assert_eq!(animation.value(125.), 0.);
        let mid = 125. + duration / 2.;
        assert!(animation.active(mid));
        assert!((animation.value(mid) - 0.5).abs() < 0.001);
        assert_eq!(animation.value(125. + duration), 1.);
        assert!(!animation.active(125. + duration));
    }
}
