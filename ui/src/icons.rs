//! Greninja glyphs, drawn on a 32 × 32 grid. The caller owns interaction and motion.
use crate::icon_raster::{Source, cached_image, rgb8};
use iced::{Color, widget::image::Image};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Cpu,
    Ram,
    Gpu,
    Disk,
    Ethernet,
    Wifi,
    WifiOff,
    Volume,
    VolumeMuted,
    Lock,
    Reboot,
    PowerOff,
    Previous,
    Play,
    Pause,
    Next,
}
/// Inventaire ordonné des glyphes publics.
pub const ALL: &[Icon] = &[
    Icon::Cpu,
    Icon::Ram,
    Icon::Gpu,
    Icon::Disk,
    Icon::Ethernet,
    Icon::Wifi,
    Icon::WifiOff,
    Icon::Volume,
    Icon::VolumeMuted,
    Icon::Lock,
    Icon::Reboot,
    Icon::PowerOff,
    Icon::Previous,
    Icon::Play,
    Icon::Pause,
    Icon::Next,
];

type Rgb = [u8; 3];
type Point = (f32, f32);

const WHITE: Rgb = [0xee, 0xfa, 0xff];
const CYAN: Rgb = [0x45, 0xfa, 0xff];
const MINT: Rgb = [0x73, 0xf9, 0xbc];
const STEEL: Rgb = [0xa5, 0xbf, 0xd4];
const AMBER: Rgb = [0xff, 0xbf, 0x65];
const CORAL: Rgb = [0xff, 0x88, 0x7f];

impl Icon {
    /// Original palette on the dark shell surface, in logical pixels.
    pub fn image(self, side: f32) -> Image {
        self.render(side, None)
    }

    /// Single ink for filled controls or unavailable actions.
    pub fn tinted(self, side: f32, color: Color) -> Image {
        self.render(side, Some(rgb8(color))).opacity(color.a)
    }

    fn render(self, side: f32, tint: Option<Rgb>) -> Image {
        cached_image(Source::Glyph(self, tint), side, |pixmap, px| {
            let mut drawing = Drawing {
                pixmap,
                transform: Transform::from_scale(px / 32., px / 32.),
                tint,
            };
            self.draw(&mut drawing);
        })
    }

    fn draw(self, g: &mut Drawing<'_>) {
        match self {
            Self::Cpu => {
                g.outline(
                    WHITE,
                    &[
                        (6., 10.),
                        (9., 5.),
                        (26., 5.),
                        (26., 22.),
                        (23., 27.),
                        (6., 27.),
                    ],
                );
                for pin in [12., 20.] {
                    g.stroke(WHITE, &[(pin, 1.), (pin, 5.)]);
                    g.stroke(WHITE, &[(pin, 27.), (pin, 31.)]);
                    g.stroke(WHITE, &[(1., pin), (6., pin)]);
                    g.stroke(WHITE, &[(26., pin), (31., pin)]);
                }
                g.fill(CYAN, &[(11., 21.), (17., 11.), (22., 11.), (16., 21.)]);
            }
            Self::Ram => {
                g.outline(
                    WHITE,
                    &[(2., 7.), (30., 7.), (30., 20.), (27., 24.), (2., 24.)],
                );
                for x in [8., 16., 24.] {
                    g.stroke(WHITE, &[(x, 24.), (x, 28.)]);
                }
                g.fill(CYAN, &[(5., 19.), (10., 11.), (14., 11.), (9., 19.)]);
                g.fill(CYAN, &[(12., 19.), (17., 11.), (21., 11.), (16., 19.)]);
                g.fill(MINT, &[(19., 19.), (24., 11.), (28., 11.), (23., 19.)]);
            }
            Self::Gpu => {
                g.stroke(
                    WHITE,
                    &[
                        (1., 5.),
                        (4., 5.),
                        (4., 23.),
                        (27., 23.),
                        (30., 18.),
                        (30., 7.),
                        (4., 7.),
                    ],
                );
                g.stroke(WHITE, &[(10., 28.), (23., 28.)]);
                g.outline(
                    CYAN,
                    &[
                        (10., 15.),
                        (13., 11.),
                        (17., 11.),
                        (20., 15.),
                        (17., 19.),
                        (13., 19.),
                    ],
                );
                g.stroke(CYAN, &[(23., 13.), (27., 13.)]);
                g.stroke(CYAN, &[(23., 17.), (27., 17.)]);
            }
            Self::Disk => {
                g.outline(
                    WHITE,
                    &[(4., 6.), (25., 6.), (28., 10.), (28., 26.), (4., 26.)],
                );
                g.stroke_width(WHITE, &[(4., 19.), (28., 19.)], 2.4);
                g.fill(CYAN, &[(8., 15.5), (11.5, 10.), (23.5, 10.), (20., 15.5)]);
                g.stroke_width(STEEL, &[(8., 22.8), (15., 22.8)], 2.4);
                g.fill(
                    MINT,
                    &[(20., 21.4), (24.5, 21.4), (23.5, 24.2), (19., 24.2)],
                );
            }
            Self::Ethernet => {
                g.outline(
                    WHITE,
                    &[
                        (3., 5.),
                        (29., 5.),
                        (29., 20.),
                        (23., 26.),
                        (9., 26.),
                        (3., 20.),
                    ],
                );
                for x in [10., 16., 22.] {
                    g.stroke(MINT, &[(x, 9.), (x, 14.)]);
                }
                g.fill(CYAN, &[(11., 26.), (11., 19.), (21., 19.), (21., 26.)]);
            }
            Self::Wifi => {
                g.stroke(WHITE, &[(2., 12.), (12., 6.), (20., 6.), (30., 12.)]);
                g.stroke(CYAN, &[(7., 18.), (14., 14.), (18., 14.), (25., 18.)]);
                g.fill(MINT, &[(11., 23.), (16., 20.), (21., 23.), (16., 28.)]);
            }
            Self::WifiOff => {
                g.stroke(STEEL, &[(2., 12.), (10., 7.)]);
                g.stroke(STEEL, &[(23., 8.), (30., 12.)]);
                g.stroke(STEEL, &[(7., 18.), (12., 15.)]);
                g.stroke(STEEL, &[(21., 16.), (25., 18.)]);
                g.fill(
                    STEEL,
                    &[(15., 21.), (18., 20.), (22., 23.), (17., 28.), (14., 25.)],
                );
                g.stroke_width(AMBER, &[(6., 30.), (23., 2.)], 3.3);
            }
            Self::Volume => {
                g.stroke(CYAN, &[(21., 11.), (24., 14.), (24., 18.), (21., 21.)]);
                g.stroke(MINT, &[(25., 5.), (30., 11.), (30., 21.), (25., 27.)]);
                g.fill(
                    WHITE,
                    &[
                        (2., 11.),
                        (8., 11.),
                        (17., 4.),
                        (17., 28.),
                        (8., 21.),
                        (2., 21.),
                    ],
                );
                g.fill(CYAN, &[(2., 11.), (8., 11.), (2., 21.)]);
            }
            Self::VolumeMuted => {
                g.stroke_width(CORAL, &[(21., 11.), (30., 21.)], 3.2);
                g.stroke_width(CORAL, &[(21., 21.), (30., 11.)], 3.2);
                g.fill(
                    STEEL,
                    &[
                        (2., 11.),
                        (8., 11.),
                        (17., 4.),
                        (17., 28.),
                        (8., 21.),
                        (2., 21.),
                    ],
                );
                g.fill(WHITE, &[(2., 11.), (8., 11.), (2., 21.)]);
            }
            Self::Lock => {
                g.stroke(
                    WHITE,
                    &[
                        (9., 14.),
                        (9., 9.),
                        (13., 4.),
                        (19., 4.),
                        (23., 9.),
                        (23., 14.),
                    ],
                );
                g.fill(
                    CYAN,
                    &[(4., 13.), (28., 13.), (28., 23.), (25., 28.), (4., 28.)],
                );
                g.cutout(&[
                    (13., 17.),
                    (19., 17.),
                    (19., 21.),
                    (17.5, 21.),
                    (17.5, 25.),
                    (14.5, 25.),
                    (14.5, 21.),
                    (13., 21.),
                ]);
            }
            Self::Reboot => {
                g.stroke(
                    WHITE,
                    &[
                        (10., 6.),
                        (22., 6.),
                        (29., 15.),
                        (23., 26.),
                        (10., 26.),
                        (5., 20.),
                    ],
                );
                g.fill(AMBER, &[(3., 4.), (3., 16.), (15., 16.)]);
                g.stroke(CYAN, &[(29., 15.), (23., 26.), (16., 26.)]);
            }
            Self::PowerOff => {
                g.stroke(
                    CORAL,
                    &[
                        (10., 6.),
                        (4., 13.),
                        (4., 22.),
                        (11., 29.),
                        (21., 29.),
                        (28., 22.),
                        (28., 13.),
                        (22., 6.),
                    ],
                );
                g.fill(
                    WHITE,
                    &[(14., 18.), (14., 2.), (18., 2.), (18., 14.), (16., 18.)],
                );
                g.fill(CORAL, &[(14., 18.), (18., 11.), (18., 16.), (16., 20.)]);
            }
            Self::Previous => {
                g.fill(CYAN, &[(2., 5.), (6., 5.), (6., 27.), (2., 27.)]);
                g.fill(WHITE, &[(8., 16.), (18., 5.), (18., 27.)]);
                g.fill(STEEL, &[(19., 16.), (30., 5.), (30., 27.)]);
            }
            Self::Play => {
                g.fill(CYAN, &[(6., 3.), (29., 16.), (6., 29.)]);
                if g.tint.is_none() {
                    g.fill(WHITE, &[(6., 3.), (15.2, 8.2), (6., 23.)]);
                }
            }
            Self::Pause => {
                g.fill(
                    WHITE,
                    &[(7., 4.), (15., 4.), (12., 9.), (12., 28.), (7., 28.)],
                );
                g.fill(
                    CYAN,
                    &[(20., 4.), (25., 4.), (25., 28.), (17., 28.), (20., 23.)],
                );
            }
            Self::Next => {
                g.fill(CYAN, &[(30., 5.), (26., 5.), (26., 27.), (30., 27.)]);
                g.fill(WHITE, &[(24., 16.), (14., 5.), (14., 27.)]);
                g.fill(STEEL, &[(13., 16.), (2., 5.), (2., 27.)]);
            }
        }
    }
}

struct Drawing<'a> {
    pixmap: &'a mut Pixmap,
    transform: Transform,
    tint: Option<Rgb>,
}

impl Drawing<'_> {
    fn paint(&self, rgb: Rgb) -> Paint<'static> {
        let [r, g, b] = self.tint.unwrap_or(rgb);
        let mut paint = Paint::default();
        paint.set_color_rgba8(r, g, b, 255);
        paint
    }

    fn fill(&mut self, rgb: Rgb, points: &[Point]) {
        self.polygon(self.paint(rgb), points);
    }

    /// Keep the background visible through the keyhole on any button surface.
    fn cutout(&mut self, points: &[Point]) {
        let paint = Paint {
            blend_mode: tiny_skia::BlendMode::Clear,
            ..Paint::default()
        };
        self.polygon(paint, points);
    }

    fn polygon(&mut self, paint: Paint<'_>, points: &[Point]) {
        let mut builder = PathBuilder::new();
        crate::icon_raster::push_polygon(&mut builder, points);
        let path = builder.finish().expect("icon polygon");
        self.pixmap
            .fill_path(&path, &paint, FillRule::Winding, self.transform, None);
    }

    fn outline(&mut self, rgb: Rgb, points: &[Point]) {
        self.trace(rgb, points, 2.8, true);
    }

    fn stroke(&mut self, rgb: Rgb, points: &[Point]) {
        self.trace(rgb, points, 2.8, false);
    }

    fn stroke_width(&mut self, rgb: Rgb, points: &[Point], width: f32) {
        self.trace(rgb, points, width, false);
    }

    fn trace(&mut self, rgb: Rgb, points: &[Point], width: f32, closed: bool) {
        let mut builder = PathBuilder::new();
        let &(x, y) = points.first().expect("icon stroke");
        builder.move_to(x, y);
        for &(x, y) in &points[1..] {
            builder.line_to(x, y);
        }
        if closed {
            builder.close();
        }
        let path = builder.finish().expect("icon path");
        let stroke = Stroke {
            width,
            ..Stroke::default()
        };
        self.pixmap
            .stroke_path(&path, &self.paint(rgb), &stroke, self.transform, None);
    }
}
