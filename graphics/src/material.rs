#[derive(Debug, Clone, Copy)]
pub enum Material<C = [f32; 4]> {
    Portrait {
        index: usize,
        zoom: f32,
        filter: f32,
    },
    Metric,
    Strip,
    Wedge {
        lit: f32,
        remaining: Option<f32>,
    },
    Selectable {
        selected: bool,
        activating: bool,
        slot: usize,
    },
    SkewPill {
        shadow_px: f32,
    },
    GlintRule,
    Rail,
    Marks,
    Stretch {
        scale_x: f32,
    },
    FramedStrip {
        highlighted: bool,
    },
    TimedCard {
        level: u8,
        accented: bool,
        alternate: bool,
        hover: f32,
        lit: bool,
        progress: Option<f32>,
    },
    StripedBanner,
    Veil {
        variant: u8,
    },
    ActionFill {
        level: f32,
    },
    Progress {
        elapsed: u8,
        steel: C,
    },
    Arrow {
        direction: f32,
        lit: f32,
        base: C,
        edge: C,
    },
    SolidBanner {
        bg: C,
    },
    /// rule: `sweep` < 0 disables the highlight sweep.
    SweepRule {
        sweep: f32,
    },
    /// masked glyphs. `pose` (border, slice, edge, brightness) = caret RGBA.
    Pips {
        count: f32,
        new_from: f32,
        raw_t: f32,
        eased_t: f32,
        caret: f32,
    },
    /// Passive edge hint tab (`pose.rgb` = idle steel border, `color.rgb` = cyan accent).
    EdgeHint {
        bottom: bool,
        frame_width: f32,
        visibility: f32,
        progress: f32,
        sep_x: Option<f32>,
    },
    /// System disk rail card (All-Out Cutout right shard, 4px left bar, focus marks).
    Disk {
        critical: bool,
        seed: f32,
    },
    /// Analytic SDF skewed segmented disk gauge (`pose.x` = opening reveal [0, 1]).
    DiskBar {
        filled: u8,
        total: u8,
    },
}

/// Données par surface pour les six vecteurs du shader.
pub struct Paint {
    pub kind: f32,
    pub intensity: f32,
    pub state: f32,
    pub extra: [f32; 4],
    pub pose: [f32; 4],
}
impl<C: Copy> Material<C> {
    pub fn paint(self, active: bool, pose: [f32; 4], rgba: impl Fn(C) -> [f32; 4]) -> Paint {
        let (kind, lit, active_flag, extra) = match self {
            Self::Portrait {
                index,
                zoom,
                filter,
            } => (
                0.0_f32,
                0.0_f32,
                f32::from(active),
                [(index % 5) as f32, zoom, filter, (index + 1) as f32],
            ),
            Self::Metric => (2.0, 0.0, f32::from(active), [0.0; 4]),
            Self::Strip => (3.0, 0.0, f32::from(active), [0.0; 4]),
            Self::Wedge { lit, remaining } => (
                4.0,
                lit,
                f32::from(active),
                [remaining.unwrap_or(-1.0), 0.0, 0.0, 0.0],
            ),
            Self::Selectable {
                selected,
                activating,
                slot,
            } => (
                5.0,
                f32::from(activating),
                f32::from(selected),
                [slot as f32, 0.0, 0.0, 0.0],
            ),
            Self::SkewPill { shadow_px } => (6.0, shadow_px, 0.0, [0.0; 4]),
            Self::GlintRule => (7.0, 0.0, 0.0, [0.0; 4]),
            Self::Rail => (8.0, 0.0, 0.0, [0.0; 4]),
            Self::Marks => (9.0, 0.0, 0.0, [0.0; 4]),
            Self::Stretch { scale_x } => (10.0, 0.0, f32::from(active), [scale_x, 0.0, 0.0, 0.0]),
            Self::FramedStrip { highlighted } => (11.0, 0.0, f32::from(highlighted), [0.0; 4]),
            Self::TimedCard {
                level,
                accented,
                alternate,
                hover,
                lit,
                progress,
            } => (
                12.0,
                hover,
                f32::from(lit),
                [
                    f32::from(level),
                    progress.unwrap_or(-1.0),
                    f32::from(accented),
                    f32::from(alternate),
                ],
            ),
            Self::StripedBanner => (13.0, 0.0, 0.0, [0.0; 4]),
            Self::Veil { variant } => (14.0, f32::from(variant), 0.0, [0.0; 4]),
            Self::ActionFill { level } => (15.0, level, 0.0, [0.0; 4]),
            Self::Progress { elapsed, steel } => (16.0, f32::from(elapsed), 0.0, rgba(steel)),
            Self::Arrow {
                direction,
                lit,
                base,
                edge,
            } => (
                17.0,
                lit,
                direction,
                [rgba(edge)[0], rgba(edge)[1], rgba(edge)[2], rgba(base)[3]],
            ),
            Self::SolidBanner { bg } => (18.0, 0.0, 0.0, rgba(bg)),
            Self::SweepRule { sweep } => (19.0, 0.0, 0.0, [sweep, 0.0, 0.0, 0.0]),
            Self::Pips {
                count,
                new_from,
                raw_t,
                eased_t,
                caret,
            } => (20.0, eased_t, 0.0, [count, new_from, raw_t, caret]),
            Self::EdgeHint {
                bottom,
                frame_width,
                visibility,
                progress,
                sep_x,
            } => (
                21.0,
                progress,
                f32::from(bottom),
                [frame_width, visibility, sep_x.unwrap_or(-10000.0), 0.0],
            ),
            Self::Disk { critical, seed } => (22.0, seed, f32::from(critical), [0.0; 4]),
            Self::DiskBar { filled, total } => {
                (23.0, f32::from(filled), f32::from(total.max(1)), [0.0; 4])
            }
        };
        let pose = match self {
            Self::Arrow { base, .. } => rgba(base),
            _ => pose,
        };

        Paint {
            kind,
            intensity: lit,
            state: active_flag,
            extra,
            pose,
        }
    }
}

/// Coordonnées logiques, dimensions du motif, retrait, trait et opacité.
pub struct Surface {
    pub bounds: [f32; 4],
    pub metrics: [f32; 4],
    pub tint: [f32; 3],
    pub paint: Paint,
}

impl Surface {
    pub fn uniforms(&self, scale: f32, srgb: bool) -> [u8; 96] {
        let [size, inset, line, alpha] = self.metrics;
        let [r, g, b] = self.tint;
        let p = &self.paint;
        let groups = [
            self.bounds.map(|v| v * scale),
            [size * scale, inset * scale, line * scale, alpha],
            [r, g, b, scale],
            p.pose,
            [p.kind, p.intensity, f32::from(srgb), p.state],
            p.extra,
        ];
        let mut bytes = [0; 96];
        for (chunk, value) in bytes
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(groups.into_iter().flatten())
        {
            *chunk = value.to_ne_bytes();
        }
        bytes
    }
}
