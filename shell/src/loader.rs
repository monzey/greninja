//! Indicateur d'attente indéterminée à superposer au contenu avec `stack!`.
use crate::{motion::cubic, osd::OSD_BOTTOM_OFFSET, tokens::Design};
use iced::{
    Color, Element, Event, Length, Point, Rectangle, Size, Vector,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget,
        graphics::geometry::Renderer as _,
        layout, mouse, renderer,
        text::{self, Renderer as _},
        widget::Tree,
        widget::tree,
    },
    widget::canvas::{self, Frame, Path, Stroke},
};
use std::{collections::BTreeMap, time::Instant};

const HEIGHT: f32 = 56.;
const LABEL_X: f32 = 74.;
const RIGHT: f32 = 76.;
const SIDE_MARGIN: f32 = 15.;
const MAX_LABEL: f32 = 310.;

fn label_width(width: f32) -> f32 {
    (width - 2. * SIDE_MARGIN - LABEL_X - RIGHT).clamp(0., MAX_LABEL)
}
const CYCLE: f32 = 1.44;
const EXIT: f32 = 0.24;
const EASE: [f32; 4] = [0.15, 0.82, 0.22, 1.];

/// Une instance par opération indépendante. Conserver la vue pendant la sortie.
#[derive(Debug, Clone, Default)]
pub struct Loader {
    started: Option<Instant>,
    leaving: Option<Instant>,
    changed: Option<Instant>,
    label: String,
}

impl Loader {
    /// Démarre une attente ou modifie son texte sans interrompre la boucle.
    /// Une chaîne vide rétablit « Chargement ».
    pub fn show(&mut self, label: &str, now: Instant) {
        if self.started.is_none() || self.leaving.take().is_some() {
            self.started = Some(now);
            self.changed = Some(now);
        }
        let mut next = label.trim().replace(['\r', '\n'], " ");
        if next.is_empty() {
            next.push_str("Chargement");
        }
        if next != self.label {
            self.label = next;
            self.changed = Some(now);
        }
    }

    /// Déclenche la sortie une seule fois, même en cas de fins répétées.
    pub fn finish(&mut self, now: Instant) {
        if self.started.is_some() {
            self.leaving.get_or_insert(now);
        }
    }

    /// Inclut les 240 ms de sortie, sauf en mouvement réduit.
    pub fn visible(&self, now: Instant, reduced: bool) -> bool {
        self.started.is_some()
            && self.leaving.is_none_or(|end| {
                !reduced && now.saturating_duration_since(end).as_secs_f32() < EXIT
            })
    }

    /// Superposition transparente centrée en bas, à la même distance que l’OSD.
    pub fn view<'a, M: 'a>(&'a self, design: &'a Design) -> Element<'a, M> {
        self.overlay(design, OSD_BOTTOM_OFFSET)
    }

    /// Marge entre le bord inférieur du cartouche et le bas du parent, en pixels logiques.
    pub fn overlay<'a, M: 'a>(&'a self, design: &'a Design, bottom: f32) -> Element<'a, M> {
        self.view_at(design, bottom, None)
    }

    /// Variante avec horloge explicite pour les compositions à temps déterministe.
    pub fn view_at<'a, M: 'a>(
        &'a self,
        design: &'a Design,
        bottom: f32,
        now: Option<Instant>,
    ) -> Element<'a, M> {
        Element::new(Overlay {
            loader: self,
            design,
            bottom: bottom.max(0.),
            now,
        })
    }
}

struct Overlay<'a> {
    loader: &'a Loader,
    design: &'a Design,
    bottom: f32,
    now: Option<Instant>,
}

type Label = text::paragraph::Plain<<iced::Renderer as text::Renderer>::Paragraph>;

impl<M> Widget<M, iced::Theme, iced::Renderer> for Overlay<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Label>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Label::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        _: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let available = label_width(limits.max().width).max(1.);
        let reduced = self.design.reduced;
        tree.state.downcast_mut::<Label>().update(text::Text {
            content: self.loader.label.as_str(),
            bounds: Size::new(
                if reduced { available } else { f32::INFINITY },
                f32::INFINITY,
            ),
            size: 18.into(),
            line_height: text::LineHeight::Absolute(24.into()),
            font: self.design.control_font,
            align_x: text::Alignment::Left,
            align_y: iced::alignment::Vertical::Top,
            shaping: text::Shaping::Advanced,
            wrapping: if reduced {
                text::Wrapping::WordOrGlyph
            } else {
                text::Wrapping::None
            },
        });
        layout::Node::new(limits.resolve(Length::Fill, Length::Fill, Size::ZERO))
    }

    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &iced::Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        if let Event::Window(iced::window::Event::RedrawRequested(now)) = event
            && self.now.is_none()
            && !self.design.reduced
            && self.loader.visible(*now, false)
        {
            shell.request_redraw();
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        _: &iced::Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let now = self.now.unwrap_or_else(Instant::now);
        let bounds = layout.bounds();
        if !self.loader.visible(now, self.design.reduced) || label_width(bounds.width) == 0. {
            return;
        }
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        let reduced = self.design.reduced;
        let paragraph = tree.state.downcast_ref::<Label>();
        let available = label_width(bounds.width);
        let width = paragraph.min_width().ceil().min(available);
        let size = Size::new(
            width + LABEL_X + RIGHT,
            HEIGHT.max(paragraph.min_height() + 32.),
        );
        let elapsed = |at: Option<Instant>| {
            now.saturating_duration_since(at.unwrap_or(now))
                .as_secs_f32()
        };
        let age = elapsed(self.loader.started);
        let entry = if reduced { 1. } else { cubic(EASE, age / 0.28) };
        let exit = cubic([0.4, 0., 1., 1.], elapsed(self.loader.leaving) / EXIT);
        let alpha = entry * (1. - exit);
        let x = bounds.center_x() - size.width / 2. + 22. * (1. - entry) - 12. * exit;
        let y = bounds.y + (bounds.height - size.height - self.bottom).max(0.) - 28. * (1. - entry)
            + 6. * exit;
        let reveal = Rectangle {
            x: x - 12.,
            y: bounds.y,
            width: (size.width + 24.) * (1. - exit),
            height: bounds.height,
        };
        let Some(region) = clip.intersection(&reveal) else {
            return;
        };
        renderer.with_layer(region, |renderer| {
            renderer.with_translation(Vector::new(x, y), |renderer| {
                let mut frame = Frame::new(renderer, Size::new(size.width + 24., size.height + 6.));
                frame.translate(Vector::new(12., 0.));
                draw_plate(&mut frame, size, self.design, age, alpha);
                renderer.with_translation(Vector::new(-12., 0.), |renderer| {
                    renderer.draw_geometry(frame.into_geometry())
                });
                let overflow = (paragraph.min_width() - width).max(0.);
                let offset = if reduced {
                    0.
                } else {
                    marquee(overflow, elapsed(self.loader.changed))
                };
                let label = Rectangle {
                    x: LABEL_X,
                    y: 16.,
                    width,
                    height: size.height - 32.,
                };
                let opacity = entry * (1. - cubic(EASE, elapsed(self.loader.leaving) / 0.12));
                renderer.fill_paragraph(
                    paragraph.raw(),
                    Point::new(LABEL_X - offset, 16.),
                    self.design.text.scale_alpha(opacity),
                    label,
                );
                if overflow > 0. && !reduced {
                    let mut mask = Frame::new(renderer, size);
                    for (edge, direction, hidden) in [
                        (LABEL_X, 1., offset),
                        (LABEL_X + width, -1., overflow - offset),
                    ] {
                        if hidden > 0. {
                            let fade = canvas::gradient::Linear::new(
                                Point::new(edge, 0.),
                                Point::new(edge + direction * 8., 0.),
                            )
                            .add_stop(
                                0.,
                                self.design
                                    .canvas
                                    .scale_alpha(alpha * (hidden / 8.).min(1.)),
                            )
                            .add_stop(1., Color::TRANSPARENT);
                            mask.fill_rectangle(
                                Point::new(edge + direction.min(0.) * 8., 16.),
                                Size::new(8., label.height),
                                fade,
                            );
                        }
                    }
                    renderer.draw_geometry(mask.into_geometry());
                }
            });
        });
    }
}

fn marquee(distance: f32, seconds: f32) -> f32 {
    let half = 0.88 + distance / 30.;
    let phase = seconds % (2. * half);
    let travel = phase.min(2. * half - phase);
    if travel <= 0.88 {
        0.
    } else if travel >= half - 0.88 {
        distance
    } else {
        (travel - 0.88) * 30.
    }
}

fn polygon(points: &[Point]) -> Path {
    Path::new(|p| {
        p.move_to(points[0]);
        for &point in &points[1..] {
            p.line_to(point);
        }
        p.close();
    })
}

fn draw_plate(frame: &mut Frame, size: Size, d: &Design, seconds: f32, alpha: f32) {
    let w = size.width;
    let h = size.height;
    let skew = |y: f32| (h / 2. - y) * 0.12278456;
    let card = polygon(&[
        Point::new(skew(0.), 0.),
        Point::new(w + skew(0.), 0.),
        Point::new(w + skew(h), h),
        Point::new(skew(h), h),
    ]);
    let ink = iced::color!(0x030b17).scale_alpha(alpha);
    frame.with_save(|f| {
        f.translate(Vector::new(-4., 4.));
        f.fill(&card, ink);
    });
    frame.fill(
        &card,
        canvas::gradient::Linear::new(Point::ORIGIN, Point::new(w, h))
            .add_stop(0., d.raised.scale_alpha(alpha))
            .add_stop(1., d.canvas.scale_alpha(alpha)),
    );
    let phase = seconds / CYCLE;
    let accent = d.accent.scale_alpha(alpha);
    for i in 0..3 {
        let t = (phase - i as f32 / 3.).rem_euclid(1.);
        let wave = if d.reduced {
            1.
        } else {
            cubic(
                [0.42, 0., 0.58, 1.],
                if t < 0.34 {
                    t / 0.34
                } else {
                    (0.72 - t) / 0.38
                },
            )
        };
        let half = if d.reduced {
            11.
        } else {
            11. * (0.65 + 0.55 * wave)
        };
        let x = 34. + i as f32 * 10.;
        let dx = half * 0.60086;
        frame.fill(
            &polygon(&[
                Point::new(x + dx, h / 2. - half),
                Point::new(x + dx + 6., h / 2. - half),
                Point::new(x - dx + 6., h / 2. + half),
                Point::new(x - dx, h / 2. + half),
            ]),
            accent.scale_alpha(0.42 + 0.58 * wave),
        );
    }
    // Coordonnées du SVG All-Out, ancrées à droite indépendamment du libellé.
    let point = |x: f32, y: f32| {
        let py = y * h / 180.;
        Point::new(w + (x - 420.) * 0.31 + skew(py), py)
    };
    let zig = [
        (272., 0.),
        (256., 46.),
        (284., 56.),
        (238., 112.),
        (266., 126.),
        (232., 180.),
    ];
    let edge = zig.map(|(x, y)| point(x, y));
    let snap = if d.reduced {
        1.
    } else {
        cubic(EASE, (seconds - 0.04) / 0.24)
    };
    let shard = |offset: f32| {
        let mut points = zig.map(|(x, y)| point(x - offset, y));
        for p in &mut points {
            p.x += (38. * (1. - snap)).min(w + skew(p.y) - p.x);
        }
        polygon(&[&points[..], &[point(420., 180.), point(420., 0.)]].concat())
    };
    frame.fill(&shard(10.), ink.scale_alpha(snap));
    frame.fill(&shard(0.), iced::color!(0x0c263b).scale_alpha(alpha * snap));
    let mut facet = |coords: &[(f32, f32)], color: Color| {
        let points = coords.iter().map(|&(x, y)| point(x, y)).collect::<Vec<_>>();
        frame.fill(&polygon(&points), color.scale_alpha(alpha * snap));
    };
    facet(
        &[
            (324., 0.),
            (420., 0.),
            (420., 118.),
            (306., 154.),
            (338., 88.),
            (298., 74.),
        ],
        iced::color!(0x123852),
    );
    facet(
        &[(316., 180.), (420., 96.), (420., 180.)],
        iced::color!(0x030b17),
    );
    facet(
        &[(348., 180.), (420., 122.), (420., 180.)],
        d.accent.scale_alpha(0.24),
    );
    frame.stroke(
        &card,
        Stroke::default().with_color(d.frame_idle.scale_alpha(alpha)),
    );
    let trace = if d.reduced {
        1.
    } else {
        cubic(EASE, (seconds - 0.055) / 0.26)
    };
    stroke_range(frame, &edge, 0., trace, accent, 1.25);
    if !d.reduced {
        let head = (phase.fract() - 0.24) / 0.64 * 1.2;
        stroke_range(
            frame,
            &edge,
            head - 0.2,
            head,
            Color::WHITE.scale_alpha(alpha),
            2.2,
        );
    }
}

// Paramétrage par longueur cumulée pour traverser les cinq segments sans arrêt aux angles.
fn stroke_range(
    frame: &mut Frame,
    points: &[Point],
    start: f32,
    end: f32,
    color: Color,
    width: f32,
) {
    if end <= 0. || start >= 1. {
        return;
    }
    let length: f32 = points.windows(2).map(|p| p[0].distance(p[1])).sum();
    let mut cursor = 0.;
    let path = Path::new(|path| {
        let mut first = true;
        for pair in points.windows(2) {
            let a = pair[0];
            let b = pair[1];
            let segment = a.distance(b);
            let from = ((start * length - cursor) / segment).clamp(0., 1.);
            let to = ((end * length - cursor) / segment).clamp(0., 1.);
            if to > from {
                if first {
                    path.move_to(a + (b - a) * from);
                    first = false;
                }
                path.line_to(a + (b - a) * to);
            }
            cursor += segment;
        }
    });
    frame.stroke(&path, Stroke::default().with_color(color).with_width(width));
}

/// Chargements d’une sortie, ordonnés par numéro de connexion au socket de contrôle.
#[derive(Default)]
pub struct Sessions {
    active: BTreeMap<u64, String>,
    loader: Loader,
}

impl Sessions {
    pub fn loader(&self) -> &Loader {
        &self.loader
    }

    pub fn start(&mut self, serial: u64, label: String, now: Instant) {
        self.active.insert(serial, label);
        if let Some((&latest, text)) = self.active.last_key_value()
            && latest == serial
        {
            self.loader.show(text, now);
        }
    }

    pub fn end(&mut self, serial: u64, now: Instant) {
        let current = self
            .active
            .last_key_value()
            .is_some_and(|(&id, _)| id == serial);
        self.active.remove(&serial);
        if current {
            if let Some((_, label)) = self.active.last_key_value() {
                self.loader.show(label, now);
            } else {
                self.loader.finish(now);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn sessions_can_close_in_either_order() {
        let now = Instant::now();
        let mut sessions = Sessions::default();
        for first in [1, 2] {
            sessions.start(1, "A".into(), now);
            sessions.start(2, "B".into(), now);
            assert_eq!(sessions.loader.label, "B");
            sessions.end(first, now);
            assert_eq!(sessions.loader.label, if first == 1 { "B" } else { "A" });
            assert!(sessions.loader.visible(now, true));
            sessions.end(3 - first, now);
            assert!(sessions.loader.visible(now, false));
            assert!(!sessions.loader.visible(now + Duration::from_secs(1), false));
        }
    }
}
