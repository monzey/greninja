//! Surfaces sans état. Le parent fournit les phases animées et superpose le contenu.
use crate::{
    chrome::{LEAN, TAN_MARKS as TAN31},
    ligne,
    tokens::{CARD_BLEED, CARD_HEIGHT, Design},
};
use greninja_tokens::veil as veil_tokens;
use iced::{
    Color, Element,
    Length::Fill,
    Point, Rectangle, Size, Vector,
    widget::{Canvas, canvas, mouse_area, stack},
};

/// Voile sombre unifié avec trame halftone 6 px (GPU `Material::Veil` ou repli logiciel).
pub fn panel_veil<'a, M: 'a>(d: &Design, alpha: f32) -> Element<'a, M> {
    if d.gpu_aa {
        iced::widget::shader::Shader::new(crate::plate_shader::PlateProgram {
            color: Color::TRANSPARENT,
            s: 1.0,
            inset: 0.0,
            line: 0.0,
            alpha,
            border: 0.0,
            slice: 0.0,
            edge: 0.0,
            brightness: 1.0,
            active: false,
            mode: crate::plate_shader::Mode::Veil,
        })
        .width(Fill)
        .height(Fill)
        .into()
    } else {
        Canvas::new(PanelVeil(alpha))
            .width(Fill)
            .height(Fill)
            .into()
    }
}

/// Fond unifié de tous les panneaux : ville en mode Cover, pluie GPU optionnelle
/// (désactivée en mouvement réduit) et voile sombre avec trame de pointillés.
pub fn panel_backdrop<'a, M: Clone + 'a>(
    d: &Design,
    alpha: f32,
    rain: Option<(f32, f32)>,
) -> iced::widget::Stack<'a, M> {
    let wall = iced::widget::image(ligne::city())
        .content_fit(iced::ContentFit::Cover)
        .opacity(alpha)
        .width(Fill)
        .height(Fill);
    let mut scene = stack![wall].width(Fill).height(Fill);
    if let Some((rain_time, pulse)) = rain
        && ligne::shown(d.reduced)
    {
        let rain = ligne::Rain::from_design(d, rain_time, pulse);
        scene = scene.push(
            iced::widget::shader::Shader::new(rain)
                .width(Fill)
                .height(Fill),
        );
    }
    scene.push(mouse_area(panel_veil(d, alpha)).interaction(iced::mouse::Interaction::None))
}

struct PanelVeil(f32);

#[derive(Default)]
struct PanelVeilCache {
    cache: canvas::Cache,
    vis: std::cell::Cell<u32>,
}

impl<M> canvas::Program<M> for PanelVeil {
    type State = PanelVeilCache;

    fn draw(
        &self,
        state: &PanelVeilCache,
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let vis = self.0.clamp(0.0, 1.0);
        if vis <= 0.0 {
            return Vec::new();
        }
        let bits = vis.to_bits();
        if state.vis.get() != bits {
            state.cache.clear();
            state.vis.set(bits);
        }
        let geom = state.cache.draw(renderer, bounds.size(), |frame| {
            let w = bounds.width;
            let h = bounds.height;
            let axis = Vector::new(veil_tokens::COS20, veil_tokens::SIN20);
            let half = axis * ((w * axis.x + h * axis.y) / 2.0);
            let center = Point::new(w / 2.0, h / 2.0);
            let rgba = |rgb: [u8; 3], a: f32| {
                Color::from_rgba8(rgb[0], rgb[1], rgb[2], (a * vis).clamp(0.0, 1.0))
            };
            let gradient = canvas::gradient::Linear::new(center - half, center + half)
                .add_stop(0.0, rgba(veil_tokens::DARK_RGB, veil_tokens::A0))
                .add_stop(
                    veil_tokens::MID_STOP,
                    rgba(veil_tokens::MID_RGB, veil_tokens::A1),
                )
                .add_stop(1.0, rgba(veil_tokens::MID_RGB, veil_tokens::A2));
            frame.fill_rectangle(Point::ORIGIN, bounds.size(), gradient);
            frame.draw_image(
                Rectangle::with_size(bounds.size()),
                iced::advanced::image::Image::new(crate::halftone::halftone_dots(bounds.size()))
                    .opacity(vis),
            );
        });
        vec![geom]
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SelectableCard {
    pub selected: bool,
    pub activating: bool,
    pub slot: usize,
    pub alpha: f32,
    pub glint: Option<f32>,
    pub edge_glint: Option<f32>,
    pub slash: Option<f32>,
}

impl SelectableCard {
    pub fn background<'a, M: 'a>(self, d: &Design, s: f32, width: f32) -> Element<'a, M> {
        let Self {
            selected,
            activating,
            slot: idx,
            alpha: card_alpha,
            glint,
            edge_glint,
            slash,
        } = self;
        let bleed = CARD_BLEED * s;
        let outer_w = width + 2. * bleed;
        let outer_h = CARD_HEIGHT * s + 2. * bleed;
        let border_color = if activating {
            d.cool
        } else if selected {
            d.accent
        } else {
            d.frame_idle
        };
        let fill = if activating {
            iced::color!(0x0c2b35, 0.98)
        } else if selected {
            iced::color!(0x0d2538, 0.98)
        } else {
            iced::color!(0x081623, 0.95)
        };
        let echo = if activating {
            Some(d.cool)
        } else if selected {
            Some(d.accent)
        } else {
            None
        };
        let border_w = if selected || activating {
            3.0 * s
        } else {
            2.0 * s
        };

        let slice_t = if activating { slash } else { glint }.unwrap_or(0.);
        let edge_t = edge_glint.unwrap_or(0.);
        if d.gpu_aa {
            iced::widget::shader::Shader::new(crate::plate_shader::PlateProgram {
                color: border_color,
                s,
                inset: bleed,
                line: border_w,
                alpha: card_alpha,
                border: if selected || activating { 1.0 } else { 0.0 },
                slice: slice_t,
                edge: edge_t,
                brightness: 1.0,
                active: selected,
                mode: crate::plate_shader::Mode::Selectable {
                    selected,
                    activating,
                    slot: idx,
                },
            })
            .width(outer_w)
            .height(outer_h)
            .into()
        } else {
            Canvas::new(SkewBox {
                inset: bleed,
                fill,
                border: border_color,
                border_width: border_w,
                top_accent: None,
                shadow_offset: if selected || activating {
                    Vector::new(-7.0 * s, 7.0 * s)
                } else {
                    Vector::new(-5.0 * s, 5.0 * s)
                },
                shadow_color: iced::color!(0x030b17),
                echo_color: echo,
                ink_outline: true,
                speed_marks: selected || activating,
                speed_color: if activating { d.cool } else { d.accent },
                glint,
                edge_glint,
                activating: slash,
                alpha: card_alpha,
            })
            .width(outer_w)
            .height(outer_h)
            .into()
        }
    }
}

pub struct SkewBox {
    pub inset: f32,
    pub fill: Color,
    pub border: Color,
    pub border_width: f32,
    pub top_accent: Option<Color>,
    pub shadow_offset: Vector,
    pub shadow_color: Color,
    pub echo_color: Option<Color>,
    pub ink_outline: bool,
    pub speed_marks: bool,
    pub speed_color: Color,
    pub glint: Option<f32>,
    pub edge_glint: Option<f32>,
    pub activating: Option<f32>,
    pub alpha: f32,
}

fn para_path(x: f32, y: f32, w: f32, h: f32) -> canvas::Path {
    let lean = h * LEAN;
    canvas::Path::new(|b| {
        b.move_to(Point::new(x + lean, y));
        b.line_to(Point::new(x + w, y));
        b.line_to(Point::new(x + w - lean, y + h));
        b.line_to(Point::new(x, y + h));
        b.close();
    })
}

pub fn draw_speed_marks(
    frame: &mut canvas::Frame,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: Color,
    s: f32,
) {
    let ink = iced::color!(0x030b17);
    let lean = h * TAN31;
    let band = |x0: f32, x1: f32, dx: f32, dy: f32| {
        canvas::Path::new(|b| {
            b.move_to(Point::new(x + x0 * w + lean + dx, y + dy));
            b.line_to(Point::new(x + x1 * w + lean + dx, y + dy));
            b.line_to(Point::new(x + x1 * w + dx, y + h + dy));
            b.line_to(Point::new(x + x0 * w + dx, y + h + dy));
            b.close();
        })
    };
    // Ink shadow + gaps
    frame.fill(&band(0.07, 1.0, 2.0 * s, 2.0 * s), ink);
    frame.fill(&band(0.11, 0.15, 0.0, 0.0), ink);
    frame.fill(&band(0.23, 0.27, 0.0, 0.0), ink);
    for (a, b) in crate::motif::BANDS {
        frame.fill(&band(a, b, 0.0, 0.0), color);
    }
}

impl<M> canvas::Program<M> for SkewBox {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let inset = self.inset;
        let w = (bounds.width - 2.0 * inset).max(1.0);
        let h = (bounds.height - 2.0 * inset).max(1.0);
        let a = self.alpha.clamp(0.0, 1.0);
        if a <= 0.01 {
            return vec![];
        }
        let ink = iced::color!(0x030b17).scale_alpha(a);

        // Hard offset shadow
        if self.shadow_color.a > 0.0 && (self.shadow_offset.x != 0.0 || self.shadow_offset.y != 0.0)
        {
            frame.fill(
                &para_path(
                    inset + self.shadow_offset.x,
                    inset + self.shadow_offset.y,
                    w,
                    h,
                ),
                self.shadow_color.scale_alpha(a),
            );
        }

        // Cyan / green offset echo for selected / activating card
        if let Some(echo) = self.echo_color {
            let ex = self.shadow_offset.x * 0.57;
            let ey = self.shadow_offset.y * 0.57;
            frame.fill(
                &para_path(inset + ex, inset + ey, w, h),
                echo.scale_alpha(a),
            );
        }

        // 2px outer ink outline
        if self.ink_outline {
            frame.stroke(
                &para_path(inset, inset, w, h),
                canvas::Stroke::default()
                    .with_width(self.border_width + 4.0)
                    .with_color(ink),
            );
        }

        let main = para_path(inset, inset, w, h);
        if self.fill.a > 0.0 {
            frame.fill(&main, self.fill.scale_alpha(a));
        }

        // cardSlice (110deg cyan/white) & activateSlash (108deg green/white)
        if let Some(t) = self.activating {
            let sweep_x = inset - w * 0.35 + t * (w * 1.55);
            let sweep_w = w * 0.42;
            let lean = h * 0.325;
            let sheen = canvas::Path::new(|b| {
                b.move_to(Point::new(sweep_x + lean, inset));
                b.line_to(Point::new(sweep_x + sweep_w + lean, inset));
                b.line_to(Point::new(sweep_x + sweep_w, inset + h));
                b.line_to(Point::new(sweep_x, inset + h));
                b.close();
            });
            let fade = (1.0 - t) * a;
            let grad = canvas::gradient::Linear::new(
                Point::new(sweep_x, inset),
                Point::new(sweep_x + sweep_w, inset),
            )
            .add_stop(0.0, Color::TRANSPARENT)
            .add_stop(0.45, iced::color!(0x73f9bc, 0.44 * fade))
            .add_stop(0.56, iced::color!(0xeefaff, 0.56 * fade))
            .add_stop(1.0, Color::TRANSPARENT);
            frame.fill(&sheen, grad);
        } else if let Some(t) = self.glint {
            let sweep_x = inset - w * 0.35 + t * (w * 1.55);
            let sweep_w = w * 0.36;
            let lean = h * 0.364;
            let sheen = canvas::Path::new(|b| {
                b.move_to(Point::new(sweep_x + lean, inset));
                b.line_to(Point::new(sweep_x + sweep_w + lean, inset));
                b.line_to(Point::new(sweep_x + sweep_w, inset + h));
                b.line_to(Point::new(sweep_x, inset + h));
                b.close();
            });
            let fade = (1.0 - 0.8 * t) * a;
            let grad = canvas::gradient::Linear::new(
                Point::new(sweep_x, inset),
                Point::new(sweep_x + sweep_w, inset),
            )
            .add_stop(0.0, Color::TRANSPARENT)
            .add_stop(0.46, iced::color!(0x45faff, 0.24 * fade))
            .add_stop(0.55, iced::color!(0xeefaff, 0.32 * fade))
            .add_stop(1.0, Color::TRANSPARENT);
            frame.fill(&sheen, grad);
        }

        if self.border_width > 0.0 && self.border.a > 0.0 {
            frame.stroke(
                &main,
                canvas::Stroke::default()
                    .with_width(self.border_width)
                    .with_color(self.border.scale_alpha(a)),
            );
        }

        // drawEdge: 40% white top-edge glint sweeping 0 -> 185% (340ms)
        if let Some(t) = self.edge_glint {
            let lean = h * LEAN;
            let gw = w * 0.40;
            let gx = inset + lean + t * (w * 0.85);
            let peak = if t < 0.55 {
                t / 0.55
            } else {
                1.0 - (t - 0.55) / 0.45
            };
            let grad =
                canvas::gradient::Linear::new(Point::new(gx, inset), Point::new(gx + gw, inset))
                    .add_stop(0.0, Color::TRANSPARENT)
                    .add_stop(
                        0.5,
                        Color {
                            a: peak * a,
                            ..Color::WHITE
                        },
                    )
                    .add_stop(1.0, Color::TRANSPARENT);
            frame.fill_rectangle(Point::new(gx, inset), Size::new(gw, 3.0), grad);
        }

        if let Some(top_color) = self.top_accent {
            let lean = h * LEAN;
            let top_line = canvas::Path::line(
                Point::new(inset + lean, inset + 1.0),
                Point::new(inset + w, inset + 1.0),
            );
            frame.stroke(
                &top_line,
                canvas::Stroke::default()
                    .with_width(2.5)
                    .with_color(top_color.scale_alpha(a)),
            );
        }

        if self.speed_marks {
            let s = (h / CARD_HEIGHT).max(0.5);
            draw_speed_marks(
                &mut frame,
                inset + w - 86.0 * s,
                inset - 5.0 * s,
                66.0 * s,
                8.0 * s,
                self.speed_color.scale_alpha(a),
                s,
            );
        }

        vec![frame.into_geometry()]
    }
}
