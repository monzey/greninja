use super::*;
use greninja_ui::plate_shader::{Mode, PlateProgram};
use iced::widget::shader;

pub const NAMES: &[&str] = &[
    "Portrait",
    "Metric",
    "Strip",
    "Wedge",
    "Selectable",
    "SkewPill",
    "GlintRule",
    "Rail",
    "Marks",
    "Stretch",
    "FramedStrip",
    "TimedCard",
    "StripedBanner",
    "Veil",
    "ActionFill",
    "Progress",
    "Arrow",
    "SolidBanner",
    "SweepRule",
    "Pips",
    "EdgeHint",
    "Disk",
    "DiskBar",
];

impl Catalog {
    pub fn material(&self, t: f32) -> Mode {
        use greninja_ui::graphics::Material::*;
        let s = self.settings;
        let d = &self.design;
        let index = s.index as usize;
        let lit = s.intensity;
        let selected = s.active;
        match self.variant {
            0 => Portrait {
                index,
                zoom: s.scale,
                filter: lit,
            },
            1 => Metric,
            2 => Strip,
            3 => Wedge {
                lit,
                remaining: None,
            },
            4 => Selectable {
                selected,
                activating: lit == 1.,
                slot: index,
            },
            5 => SkewPill { shadow_px: s.inset },
            6 => GlintRule,
            7 => Rail,
            8 => Marks,
            9 => Stretch { scale_x: s.scale },
            10 => FramedStrip {
                highlighted: selected,
            },
            11 => TimedCard {
                level: index.min(2) as u8,
                accented: selected,
                alternate: index % 2 == 1,
                hover: lit,
                lit: selected,
                progress: selected.then_some(t),
            },
            12 => StripedBanner,
            13 => Veil {
                variant: index as u8,
            },
            14 => ActionFill { level: lit },
            15 => Progress {
                elapsed: (lit * 100.) as u8,
                steel: d.cool,
            },
            16 => Arrow {
                direction: if selected { 1. } else { -1. },
                lit,
                base: d.raised,
                edge: d.accent,
            },
            17 => SolidBanner { bg: d.surface },
            18 => SweepRule {
                sweep: if selected { t } else { -1. },
            },
            19 => Pips {
                count: 4. + s.index,
                new_from: s.index,
                raw_t: t,
                eased_t: self.eased(t),
                caret: lit,
            },
            20 => EdgeHint {
                bottom: selected,
                frame_width: 220.,
                visibility: 1.,
                progress: t,
                sep_x: Some(-36.),
            },
            21 => Disk {
                critical: selected,
                seed: 1. + s.index,
            },
            22 => DiskBar {
                filled: ((lit * 22.).round() as u8).min(22),
                total: 22,
            },
            _ => unreachable!(),
        }
    }

    pub fn plate(&self, t: f32) -> Element<'_, Message> {
        let d = &self.design;
        let s = self.settings;
        let mode = self.material(t);
        let mut program = PlateProgram {
            color: d.accent,
            s: s.scale,
            inset: s.inset,
            line: s.line,
            alpha: s.alpha,
            border: s.intensity,
            slice: t,
            edge: t,
            brightness: 1.,
            active: s.active,
            mode,
        };
        if let Mode::SkewPill { shadow_px } = mode {
            program = greninja_ui::chrome::SkewPill {
                fill: d.surface,
                border: d.accent,
                s: s.scale,
                inset: s.inset,
                line: s.line,
                alpha: s.alpha,
                shadow_px,
            }
            .program();
        }
        if matches!(mode, Mode::Pips { .. }) {
            [
                program.border,
                program.slice,
                program.edge,
                program.brightness,
            ] = [d.accent.r, d.accent.g, d.accent.b, d.accent.a];
        }
        if matches!(mode, Mode::EdgeHint { .. }) {
            [
                program.border,
                program.slice,
                program.edge,
                program.brightness,
            ] = [d.frame_idle.r, d.frame_idle.g, d.frame_idle.b, 1.];
        }
        let paint = mode.paint(
            program.active,
            [
                program.border,
                program.slice,
                program.edge,
                program.brightness,
            ],
            |color| [color.r, color.g, color.b, color.a],
        );
        let info = format!(
            "ID {id} · {mode:?}\npose = [{:.2}, {:.2}, {:.2}, {:.2}]",
            paint.pose[0],
            paint.pose[1],
            paint.pose[2],
            paint.pose[3],
            id = paint.kind
        );
        iced::widget::column![
            shader(program).width(Fill).height(174),
            text(info).font(d.mono_font).size(14)
        ]
        .spacing(12)
        .into()
    }
}
