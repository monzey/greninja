//! OSD volume / luminosité (« Ligne de nuit », Lot 4).
//! Surface Layer::Overlay non interactive (events_transparent: true, keyboard_interactivity: None),
//! rendue par le shader SDF analytique (-7° + 3 traits obliques à 31°).
use crate::{
    motion::cubic,
    plate_shader::{Mode, PlateProgram},
    tokens::Design,
};
use iced::{
    Alignment, Color, Element, Length, Padding, Point, Rectangle, Size,
    widget::{Canvas, Space, canvas, column, container, pin, row, shader, stack, text},
};
use std::time::{Duration, Instant};

/// Durée avant repli automatique de l'OSD (1,5 s).
pub const OSD_TIMEOUT_MS: u64 = 1500;

const EASE_OUT: [f32; 4] = [0.15, 0.82, 0.22, 1.0];
const EASE_IN: [f32; 4] = [0.40, 0.0, 1.0, 1.0];

const ENTER_DURATION: f64 = 0.190;
const LEAVE_DURATION: f64 = 0.155;
const BAR_DURATION: f64 = 0.140;
const SLICE_DURATION: f64 = 0.240;
const GLINT_DURATION: f64 = 0.280;

const LEAN: f32 = 0.122_784_56; // tan(7 deg)
const TAN31: f32 = 0.600_860_6; // tan(31 deg)

pub const OSD_CARD_WIDTH: f32 = 466.0;
pub const OSD_CARD_HEIGHT: f32 = 82.0;
pub const OSD_BLEED: f32 = 16.0;
pub const OSD_BOTTOM_OFFSET: f32 = 44.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsdKind {
    Volume,
    Brightness,
}

impl OsdKind {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "volume" | "vol" | "audio" => Some(Self::Volume),
            "brightness" | "bright" | "backlight" | "lum" => Some(Self::Brightness),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Volume => "volume",
            Self::Brightness => "brightness",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsdEvent {
    pub kind: OsdKind,
    pub value: u8,
    pub muted: bool,
    pub subtitle: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OsdPhase {
    #[default]
    Hidden,
    Entering,
    Visible,
    Leaving,
}

#[derive(Debug, Clone)]
pub struct OsdState {
    pub phase: OsdPhase,
    pub kind: OsdKind,
    pub value: u8,
    pub remembered_volume: u8,
    pub muted: bool,
    pub subtitle: Option<String>,
    pub serial: u64,
    pub hide_deadline: Option<Instant>,
    pub phase_start: Instant,
    pub bar_from: f32,
    pub bar_to: f32,
    pub bar_start: Instant,
    pub slice_start: Option<Instant>,
    pub glint_start: Option<Instant>,
    pub now: Instant,
}

impl Default for OsdState {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            phase: OsdPhase::Hidden,
            kind: OsdKind::Volume,
            value: 64,
            remembered_volume: 64,
            muted: false,
            subtitle: None,
            serial: 0,
            hide_deadline: None,
            phase_start: now,
            bar_from: 0.64,
            bar_to: 0.64,
            bar_start: now,
            slice_start: None,
            glint_start: None,
            now,
        }
    }
}

impl OsdState {
    pub fn is_visible(&self) -> bool {
        self.phase != OsdPhase::Hidden
    }

    pub fn is_muted(&self) -> bool {
        self.kind == OsdKind::Volume && self.muted
    }

    /// Déclenche ou met à jour l'OSD et réinitialise le timer (~1,5 s).
    /// Retourne le nouveau numéro de série à associer au timer d'expiration.
    pub fn trigger(&mut self, event: OsdEvent, now: Instant, reduced: bool) -> u64 {
        self.now = now;
        let clamped = event.value.min(100);
        let was_hidden_or_leaving = matches!(self.phase, OsdPhase::Hidden | OsdPhase::Leaving);
        let prev_key = (self.kind, self.is_muted());

        let current_fill = self.current_bar_fill();
        self.kind = event.kind;
        self.muted = event.kind == OsdKind::Volume && event.muted;
        self.value = clamped;
        if event.kind == OsdKind::Volume && (!self.muted || clamped > 0) {
            self.remembered_volume = clamped;
        }
        self.subtitle = event.subtitle;

        let new_key = (self.kind, self.is_muted());
        let mode_changed = prev_key != new_key;

        let target_fill = if self.is_muted() {
            0.0
        } else {
            f32::from(self.value) / 100.0
        };

        self.bar_from = if reduced || was_hidden_or_leaving {
            target_fill
        } else {
            current_fill
        };
        self.bar_to = target_fill;
        self.bar_start = now;

        self.serial = self.serial.wrapping_add(1);
        self.hide_deadline = Some(now + Duration::from_millis(OSD_TIMEOUT_MS));

        if reduced {
            self.phase = OsdPhase::Visible;
            self.phase_start = now;
            self.slice_start = None;
            self.glint_start = None;
        } else if was_hidden_or_leaving {
            self.phase = OsdPhase::Entering;
            self.phase_start = now;
            self.slice_start = None;
            self.glint_start = None;
        } else {
            self.phase = OsdPhase::Visible;
            self.slice_start = None;
            self.glint_start = None;
            let _ = mode_changed;
        }

        self.serial
    }

    /// Expire l'OSD si le numéro de série correspond toujours au dernier événement reçu.
    pub fn expire(&mut self, serial: u64, now: Instant, reduced: bool) -> bool {
        if serial != self.serial || matches!(self.phase, OsdPhase::Hidden | OsdPhase::Leaving) {
            return false;
        }
        self.now = now;
        self.hide_deadline = None;
        if reduced {
            self.phase = OsdPhase::Hidden;
            self.slice_start = None;
            self.glint_start = None;
        } else {
            self.phase = OsdPhase::Leaving;
            self.phase_start = now;
            self.slice_start = None;
            self.glint_start = None;
        }
        true
    }

    /// Force l'état stable pour les captures hors écran déterministes.
    pub fn set_settled_for_snapshot(&mut self) {
        let settled = self.now + Duration::from_secs(1);
        self.now = settled;
        self.phase = OsdPhase::Visible;
        let fill = if self.is_muted() {
            0.0
        } else {
            f32::from(self.value) / 100.0
        };
        self.bar_from = fill;
        self.bar_to = fill;
        self.slice_start = None;
        self.glint_start = None;
    }

    /// Avance les horloges d'animation. Retourne `true` si l'OSD vient de passer à `Hidden`.
    pub fn tick(&mut self, now: Instant, reduced: bool) -> bool {
        self.now = now;
        if reduced {
            if self.phase == OsdPhase::Entering {
                self.phase = OsdPhase::Visible;
            } else if self.phase == OsdPhase::Leaving {
                self.phase = OsdPhase::Hidden;
                return true;
            }
            self.slice_start = None;
            self.glint_start = None;
            return false;
        }

        if let Some(start) = self.slice_start
            && now.saturating_duration_since(start).as_secs_f64() >= SLICE_DURATION
        {
            self.slice_start = None;
        }
        if let Some(start) = self.glint_start
            && now.saturating_duration_since(start).as_secs_f64() >= GLINT_DURATION
        {
            self.glint_start = None;
        }

        match self.phase {
            OsdPhase::Entering => {
                if now
                    .saturating_duration_since(self.phase_start)
                    .as_secs_f64()
                    >= ENTER_DURATION
                {
                    self.phase = OsdPhase::Visible;
                }
            }
            OsdPhase::Leaving => {
                if now
                    .saturating_duration_since(self.phase_start)
                    .as_secs_f64()
                    >= LEAVE_DURATION
                {
                    self.phase = OsdPhase::Hidden;
                    return true;
                }
            }
            OsdPhase::Hidden | OsdPhase::Visible => {}
        }
        false
    }

    /// Indique si des trames d'animation doivent être demandées au compositeur (0 % CPU/GPU au repos).
    pub fn needs_frames(&self, reduced: bool) -> bool {
        if reduced || self.phase == OsdPhase::Hidden {
            return false;
        }
        if matches!(self.phase, OsdPhase::Entering | OsdPhase::Leaving) {
            return true;
        }
        if self.slice_start.is_some() || self.glint_start.is_some() {
            return true;
        }
        (self.bar_from - self.bar_to).abs() > 0.0005
            && self
                .now
                .saturating_duration_since(self.bar_start)
                .as_secs_f64()
                < BAR_DURATION
    }

    pub fn current_bar_fill(&self) -> f32 {
        let elapsed = self
            .now
            .saturating_duration_since(self.bar_start)
            .as_secs_f64();
        if elapsed >= BAR_DURATION {
            return self.bar_to;
        }
        let t = (elapsed / BAR_DURATION).clamp(0.0, 1.0) as f32;
        self.bar_from + (self.bar_to - self.bar_from) * cubic(EASE_OUT, t)
    }

    fn current_alpha_offset_scale(&self) -> (f32, f32, f32) {
        match self.phase {
            OsdPhase::Hidden => (0.0, 24.0, 0.95),
            OsdPhase::Visible => (1.0, 0.0, 1.0),
            OsdPhase::Entering => {
                let t = (self
                    .now
                    .saturating_duration_since(self.phase_start)
                    .as_secs_f64()
                    / ENTER_DURATION)
                    .clamp(0.0, 1.0) as f32;
                let e = cubic(EASE_OUT, t);
                (e, 24.0 * (1.0 - e), 0.95 + 0.05 * e)
            }
            OsdPhase::Leaving => {
                let t = (self
                    .now
                    .saturating_duration_since(self.phase_start)
                    .as_secs_f64()
                    / LEAVE_DURATION)
                    .clamp(0.0, 1.0) as f32;
                let e = cubic(EASE_IN, t);
                (1.0 - e, 18.0 * e, 1.0 - 0.04 * e)
            }
        }
    }

    fn slice_progress(&self) -> f32 {
        self.slice_start
            .map(|start| {
                let t = (self.now.saturating_duration_since(start).as_secs_f64() / SLICE_DURATION)
                    .clamp(0.0, 1.0) as f32;
                cubic(EASE_OUT, t)
            })
            .unwrap_or(0.0)
    }

    fn glint_progress(&self) -> f32 {
        self.glint_start
            .map(|start| {
                let t = (self.now.saturating_duration_since(start).as_secs_f64() / GLINT_DURATION)
                    .clamp(0.0, 1.0) as f32;
                cubic(EASE_OUT, t)
            })
            .unwrap_or(0.0)
    }

    pub fn title_label(&self) -> &'static str {
        match (self.kind, self.is_muted()) {
            (OsdKind::Volume, true) => "SOURDINE",
            (OsdKind::Volume, false) => "VOLUME",
            (OsdKind::Brightness, _) => "LUMINOSITÉ",
        }
    }

    pub fn subtitle_label(&self) -> String {
        if let Some(sub) = &self.subtitle
            && !sub.is_empty()
        {
            return sub.clone();
        }
        match (self.kind, self.is_muted()) {
            (OsdKind::Volume, true) => format!("COUPÉ · MÉM. {}%", self.remembered_volume),
            (OsdKind::Volume, false) => "SORTIE · CASQUE".into(),
            (OsdKind::Brightness, _) => "ÉCRAN · DP-1".into(),
        }
    }
}

fn with_alpha(mut c: Color, a: f32) -> Color {
    c.a *= a.clamp(0.0, 1.0);
    c
}

/// Vue complète de la carte OSD (utilisée à la fois sur la surface Wayland dédiée
/// et dans les compositions de tests visuels 1920×1080).
pub fn card_view<'a, M: 'a>(state: &OsdState, design: &Design) -> Element<'a, M> {
    if !state.is_visible() {
        return Space::new().width(0).height(0).into();
    }

    let (alpha, dy, scale_x) = state.current_alpha_offset_scale();
    if alpha <= 0.005 {
        return Space::new().width(0).height(0).into();
    }

    let is_muted = state.is_muted();
    let tone = if is_muted {
        design.error
    } else {
        design.accent
    };
    let tone_soft = Color {
        r: tone.r,
        g: tone.g,
        b: tone.b,
        a: 0.16,
    };

    let total_w = OSD_CARD_WIDTH + 2.0 * OSD_BLEED;
    let total_h = OSD_CARD_HEIGHT + 2.0 * OSD_BLEED;

    let bg: Element<'a, M> = if design.gpu_aa {
        shader(PlateProgram {
            color: tone,
            s: 1.0,
            inset: OSD_BLEED,
            line: 3.0,
            alpha,
            border: 1.0,
            slice: state.slice_progress(),
            edge: state.glint_progress(),
            brightness: 1.0,
            active: !is_muted,
            mode: Mode::OsdCard { scale_x },
        })
        .width(Length::Fixed(total_w))
        .height(Length::Fixed(total_h))
        .into()
    } else {
        Canvas::new(OsdCardCanvas { tone, alpha })
            .width(Length::Fixed(total_w))
            .height(Length::Fixed(total_h))
            .into()
    };

    // Tuile icône 48×48 inclinée à -7°
    let tile_w = 54.0;
    let tile_h = 48.0;
    let tile_bg: Element<'a, M> = if design.gpu_aa {
        shader(PlateProgram {
            color: tone,
            s: 1.0,
            inset: 1.0,
            line: 2.0,
            alpha,
            border: tone_soft.r,
            slice: tone_soft.g,
            edge: tone_soft.b,
            brightness: tone_soft.a,
            active: false,
            mode: Mode::SkewPill { shadow_px: 0.0 },
        })
        .width(Length::Fixed(tile_w))
        .height(Length::Fixed(tile_h))
        .into()
    } else {
        Canvas::new(SkewTileCanvas {
            fill: with_alpha(tone_soft, alpha),
            border: with_alpha(tone, alpha),
            stroke_width: 2.0,
        })
        .width(Length::Fixed(tile_w))
        .height(Length::Fixed(tile_h))
        .into()
    };

    let icon_kind = match (state.kind, is_muted, state.value) {
        (OsdKind::Brightness, _, _) => OsdIconKind::Sun,
        (OsdKind::Volume, true, _) | (OsdKind::Volume, false, 0) => OsdIconKind::VolumeMute,
        (OsdKind::Volume, false, v) if v < 40 => OsdIconKind::VolumeLow,
        (OsdKind::Volume, false, _) => OsdIconKind::VolumeHigh,
    };

    let tile_icon = container(osd_icon_widget(
        icon_kind,
        with_alpha(tone, alpha),
        24.0,
        design.gpu_aa,
    ))
    .width(Length::Fixed(tile_w))
    .height(Length::Fixed(tile_h))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center);

    let tile = stack![tile_bg, tile_icon]
        .width(Length::Fixed(tile_w))
        .height(Length::Fixed(tile_h));

    // Centre : titre + sous-titre + jauge graduée
    let title_color = if is_muted {
        with_alpha(design.error, alpha)
    } else {
        with_alpha(design.text, alpha)
    };
    let meta = row![
        text(state.title_label())
            .font(design.control_font)
            .size(13)
            .color(title_color),
        Space::new().width(Length::Fill),
        text(state.subtitle_label())
            .font(design.mono_font)
            .size(11.5)
            .color(with_alpha(design.muted, alpha)),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let gauge = Canvas::new(OsdGaugeCanvas {
        fill: state.current_bar_fill(),
        ghost: f32::from(state.remembered_volume) / 100.0,
        muted: is_muted,
        tone,
        alpha,
    })
    .width(Length::Fill)
    .height(Length::Fixed(11.0));

    let center = column![meta, gauge]
        .spacing(8)
        .width(Length::Fill)
        .align_x(Alignment::Start);

    // Droite : valeur numérique en Barlow Condensed Black Italic
    let value_widget: Element<'a, M> = if is_muted {
        container(
            text("MUET")
                .font(design.display_font)
                .size(28)
                .color(with_alpha(design.error, alpha)),
        )
        .width(Length::Fixed(74.0))
        .align_x(Alignment::End)
        .into()
    } else {
        container(
            row![
                text(format!("{}", state.value))
                    .font(design.display_font)
                    .size(34)
                    .color(with_alpha(design.text, alpha)),
                text("%")
                    .font(design.display_font)
                    .size(20)
                    .color(with_alpha(design.muted, alpha)),
            ]
            .spacing(2)
            .align_y(Alignment::End),
        )
        .width(Length::Fixed(74.0))
        .align_x(Alignment::End)
        .into()
    };

    let content = container(
        row![tile, center, value_widget]
            .spacing(16)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .width(Length::Fixed(total_w))
    .height(Length::Fixed(total_h))
    .padding(Padding {
        top: OSD_BLEED + 14.0,
        right: OSD_BLEED + 22.0,
        bottom: OSD_BLEED + 14.0,
        left: OSD_BLEED + 20.0,
    })
    .align_y(Alignment::Center);

    let card = stack![bg, content]
        .width(Length::Fixed(total_w))
        .height(Length::Fixed(total_h));

    container(pin(card).position(Point::new(0.0, dy.max(0.0))))
        .width(Length::Fixed(total_w))
        .height(Length::Fixed(total_h + 24.0))
        .clip(true)
        .into()
}

/// Vue pour la surface Wayland dédiée OSD (centrée dans sa fenêtre `Layer::Overlay`).
pub fn overlay_view<'a, M: 'a>(state: &OsdState, design: &Design) -> Element<'a, M> {
    container(card_view(state, design))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Start)
        .padding(Padding {
            top: 4.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        })
        .into()
}

// ============================================================================
// Canvas helpers (jauge OSD, icônes Lucide vectorielles, repli logiciel tiny-skia)
// ============================================================================

struct OsdGaugeCanvas {
    fill: f32,
    ghost: f32,
    muted: bool,
    tone: Color,
    alpha: f32,
}

impl<M> canvas::Program<M> for OsdGaugeCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;

        // Track background #07121F
        frame.fill_rectangle(
            Point::ORIGIN,
            Size::new(w, h),
            Color::from_rgba8(7, 18, 31, self.alpha),
        );

        let inner_x = 1.0;
        let inner_y = 1.0;
        let inner_w = (w - 2.0).max(1.0);
        let inner_h = (h - 2.0).max(1.0);

        if self.muted {
            // Niveau fantôme mémorisé en rouge translucide + repère droit 2px
            let gw = (inner_w * self.ghost.clamp(0.0, 1.0)).round();
            if gw > 0.5 {
                frame.fill_rectangle(
                    Point::new(inner_x, inner_y),
                    Size::new(gw, inner_h),
                    Color::from_rgba8(255, 136, 127, 0.22 * self.alpha),
                );
                let edge_w = 2.0_f32.min(gw);
                frame.fill_rectangle(
                    Point::new(inner_x + gw - edge_w, inner_y),
                    Size::new(edge_w, inner_h),
                    Color::from_rgba8(255, 136, 127, 0.55 * self.alpha),
                );
            }
        } else {
            // Remplissage actif + filet blanc 3px sur le bord droit
            let fw = (inner_w * self.fill.clamp(0.0, 1.0)).round();
            if fw > 0.5 {
                frame.fill_rectangle(
                    Point::new(inner_x, inner_y),
                    Size::new(fw, inner_h),
                    with_alpha(self.tone, self.alpha),
                );
                let cap_w = 3.0_f32.min(fw);
                frame.fill_rectangle(
                    Point::new(inner_x + fw - cap_w, inner_y),
                    Size::new(cap_w, inner_h),
                    Color::from_rgba8(255, 255, 255, 0.85 * self.alpha),
                );
            }
        }

        // Repères 25 / 50 / 75 %
        let tick_color = Color::from_rgba8(7, 18, 31, 0.55 * self.alpha);
        for pct in [0.25_f32, 0.50, 0.75] {
            let x = inner_x + (inner_w * pct).round() - 1.0;
            frame.fill_rectangle(Point::new(x, inner_y), Size::new(1.0, inner_h), tick_color);
        }

        // Bordure 1px #35546C
        let border = canvas::Path::rectangle(Point::new(0.5, 0.5), Size::new(w - 1.0, h - 1.0));
        frame.stroke(
            &border,
            canvas::Stroke::default()
                .with_color(Color::from_rgba8(53, 84, 108, self.alpha))
                .with_width(1.0),
        );

        vec![frame.into_geometry()]
    }
}

#[derive(Clone, Copy)]
enum OsdIconKind {
    VolumeHigh,
    VolumeLow,
    VolumeMute,
    Sun,
}

fn osd_icon_widget<'a, M: 'a>(
    kind: OsdIconKind,
    color: Color,
    side: f32,
    gpu_aa: bool,
) -> Element<'a, M> {
    if gpu_aa {
        let key = 0x4F53_4449_0000_0000_u64 | (kind as u64);
        return crate::icon_raster::icon_widget(key, side, color, |pm, px| {
            use tiny_skia::{LineCap, LineJoin, PathBuilder, Transform};
            let s = px / 24.0;
            let mut pb = PathBuilder::new();
            match kind {
                OsdIconKind::VolumeHigh | OsdIconKind::VolumeLow | OsdIconKind::VolumeMute => {
                    crate::icon_raster::push_polygon(
                        &mut pb,
                        &[
                            (11.0 * s, 5.0 * s),
                            (6.0 * s, 9.0 * s),
                            (2.5 * s, 9.0 * s),
                            (2.5 * s, 15.0 * s),
                            (6.0 * s, 15.0 * s),
                            (11.0 * s, 19.0 * s),
                        ],
                    );
                    match kind {
                        OsdIconKind::VolumeHigh => {
                            pb.move_to(15.5 * s, 8.8 * s);
                            pb.quad_to(18.0 * s, 12.0 * s, 15.5 * s, 15.2 * s);
                            pb.move_to(19.0 * s, 5.8 * s);
                            pb.quad_to(22.8 * s, 12.0 * s, 19.0 * s, 18.2 * s);
                        }
                        OsdIconKind::VolumeLow => {
                            pb.move_to(15.5 * s, 8.8 * s);
                            pb.quad_to(18.0 * s, 12.0 * s, 15.5 * s, 15.2 * s);
                        }
                        OsdIconKind::VolumeMute => {
                            crate::icon_raster::push_line(
                                &mut pb,
                                16.0 * s,
                                9.0 * s,
                                21.5 * s,
                                14.5 * s,
                            );
                            crate::icon_raster::push_line(
                                &mut pb,
                                21.5 * s,
                                9.0 * s,
                                16.0 * s,
                                14.5 * s,
                            );
                        }
                        OsdIconKind::Sun => {}
                    }
                }
                OsdIconKind::Sun => {
                    pb.push_circle(12.0 * s, 12.0 * s, 4.0 * s);
                    for (x1, y1, x2, y2) in [
                        (12.0, 2.5, 12.0, 4.8),
                        (12.0, 19.2, 12.0, 21.5),
                        (2.5, 12.0, 4.8, 12.0),
                        (19.2, 12.0, 21.5, 12.0),
                        (5.2, 5.2, 6.8, 6.8),
                        (17.2, 17.2, 18.8, 18.8),
                        (5.2, 18.8, 6.8, 17.2),
                        (17.2, 6.8, 18.8, 5.2),
                    ] {
                        crate::icon_raster::push_line(&mut pb, x1 * s, y1 * s, x2 * s, y2 * s);
                    }
                }
            }
            if let Some(path) = pb.finish() {
                crate::icon_raster::stroke_path(
                    pm,
                    &path,
                    2.0 * s,
                    LineCap::Square,
                    LineJoin::Miter,
                    Transform::identity(),
                );
            }
        });
    }
    Canvas::new(OsdIconCanvas { kind, color })
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .into()
}

struct OsdIconCanvas {
    kind: OsdIconKind,
    color: Color,
}

impl<M> canvas::Program<M> for OsdIconCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let s = bounds.width.min(bounds.height) / 24.0;
        let p = |x: f32, y: f32| Point::new(x * s, y * s);
        let stroke = canvas::Stroke::default()
            .with_color(self.color)
            .with_width(2.0 * s)
            .with_line_cap(canvas::LineCap::Square)
            .with_line_join(canvas::LineJoin::Miter);

        match self.kind {
            OsdIconKind::VolumeHigh | OsdIconKind::VolumeLow | OsdIconKind::VolumeMute => {
                // Haut-parleur Lucide
                let speaker = canvas::Path::new(|b| {
                    b.move_to(p(11.0, 5.0));
                    b.line_to(p(6.0, 9.0));
                    b.line_to(p(2.5, 9.0));
                    b.line_to(p(2.5, 15.0));
                    b.line_to(p(6.0, 15.0));
                    b.line_to(p(11.0, 19.0));
                    b.close();
                });
                frame.stroke(&speaker, stroke);

                match self.kind {
                    OsdIconKind::VolumeHigh => {
                        let w1 = canvas::Path::new(|b| {
                            b.move_to(p(15.5, 8.8));
                            b.quadratic_curve_to(p(18.0, 12.0), p(15.5, 15.2));
                        });
                        let w2 = canvas::Path::new(|b| {
                            b.move_to(p(19.0, 5.8));
                            b.quadratic_curve_to(p(22.8, 12.0), p(19.0, 18.2));
                        });
                        frame.stroke(&w1, stroke);
                        frame.stroke(&w2, stroke);
                    }
                    OsdIconKind::VolumeLow => {
                        let w1 = canvas::Path::new(|b| {
                            b.move_to(p(15.5, 8.8));
                            b.quadratic_curve_to(p(18.0, 12.0), p(15.5, 15.2));
                        });
                        frame.stroke(&w1, stroke);
                    }
                    OsdIconKind::VolumeMute => {
                        let cross = canvas::Path::new(|b| {
                            b.move_to(p(16.0, 9.0));
                            b.line_to(p(21.5, 14.5));
                            b.move_to(p(21.5, 9.0));
                            b.line_to(p(16.0, 14.5));
                        });
                        frame.stroke(&cross, stroke);
                    }
                    OsdIconKind::Sun => {}
                }
            }
            OsdIconKind::Sun => {
                let circle = canvas::Path::circle(p(12.0, 12.0), 4.0 * s);
                frame.stroke(&circle, stroke);
                let rays = canvas::Path::new(|b| {
                    for (x1, y1, x2, y2) in [
                        (12.0, 2.5, 12.0, 4.8),
                        (12.0, 19.2, 12.0, 21.5),
                        (2.5, 12.0, 4.8, 12.0),
                        (19.2, 12.0, 21.5, 12.0),
                        (5.2, 5.2, 6.8, 6.8),
                        (17.2, 17.2, 18.8, 18.8),
                        (5.2, 18.8, 6.8, 17.2),
                        (17.2, 6.8, 18.8, 5.2),
                    ] {
                        b.move_to(p(x1, y1));
                        b.line_to(p(x2, y2));
                    }
                });
                frame.stroke(&rays, stroke);
            }
        }

        vec![frame.into_geometry()]
    }
}

fn para_path(size: Size, inset: f32, dx: f32, dy: f32) -> canvas::Path {
    let h = size.height - 2.0 * inset;
    let lean = h * LEAN;
    canvas::Path::new(|b| {
        b.move_to(Point::new(inset + lean + dx, inset + dy));
        b.line_to(Point::new(size.width - inset + dx, inset + dy));
        b.line_to(Point::new(
            size.width - inset - lean + dx,
            size.height - inset + dy,
        ));
        b.line_to(Point::new(inset + dx, size.height - inset + dy));
        b.close();
    })
}

struct OsdCardCanvas {
    tone: Color,
    alpha: f32,
}

impl<M> canvas::Program<M> for OsdCardCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let ink = Color::from_rgba8(3, 11, 23, self.alpha);
        let fill = Color::from_rgba8(8, 22, 35, 0.96 * self.alpha);
        let tone = with_alpha(self.tone, self.alpha);

        frame.fill(&para_path(bounds.size(), OSD_BLEED, -6.0, 6.0), ink);
        frame.fill(&para_path(bounds.size(), OSD_BLEED, -4.0, 4.0), tone);
        let main = para_path(bounds.size(), OSD_BLEED, 0.0, 0.0);
        frame.stroke(
            &main,
            canvas::Stroke::default().with_color(ink).with_width(7.0),
        );
        frame.fill(&main, fill);
        frame.stroke(
            &main,
            canvas::Stroke::default().with_color(tone).with_width(3.0),
        );

        // 3 traits obliques 31° sans fond noir (identique au lanceur)
        let band_w = 66.0;
        let band_h = 8.0;
        let ox = bounds.width - OSD_BLEED - 20.0 - band_w;
        let oy = OSD_BLEED - 5.0;
        let skew = band_h * TAN31;
        let band = |x0: f32, x1: f32, dx: f32, dy: f32| {
            canvas::Path::new(|b| {
                b.move_to(Point::new(ox + x0 + dx, oy + dy));
                b.line_to(Point::new(ox + x1 + dx, oy + dy));
                b.line_to(Point::new(ox + x1 - skew + dx, oy + band_h + dy));
                b.line_to(Point::new(ox + x0 - skew + dx, oy + band_h + dy));
                b.close();
            })
        };
        for (a, b) in [(0.07, 0.11), (0.15, 0.23), (0.27, 1.00)] {
            frame.fill(&band(a * band_w, b * band_w, 2.0, 2.0), ink);
        }
        for (a, b) in [(0.07, 0.11), (0.15, 0.23), (0.27, 1.00)] {
            frame.fill(&band(a * band_w, b * band_w, 0.0, 0.0), tone);
        }

        vec![frame.into_geometry()]
    }
}

struct SkewTileCanvas {
    fill: Color,
    border: Color,
    stroke_width: f32,
}

impl<M> canvas::Program<M> for SkewTileCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let path = para_path(bounds.size(), 1.0, 0.0, 0.0);
        frame.fill(&path, self.fill);
        if self.stroke_width > 0.0 {
            frame.stroke(
                &path,
                canvas::Stroke::default()
                    .with_color(self.border)
                    .with_width(self.stroke_width),
            );
        }
        vec![frame.into_geometry()]
    }
}
