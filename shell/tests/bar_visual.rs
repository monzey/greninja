mod support;
use greninja::tokens::{Design, contrast};
use greninja::{Event, Output, ShellState, Snapshot, Workspace, bar};
#[test]
fn bar_candidates_cover_states_scales_and_widths() {
    if support::isolated("bar_candidates_cover_states_scales_and_widths") {
        return;
    }
    let mut state = ShellState::default();
    state.apply(
        Event::Outputs(vec![Output {
            key: 1,
            name: "DP-1".into(),
            scale: 1,
        }]),
        40,
    );
    let snapshot = Snapshot {
        generation: 1,
        windows: vec![],
        active: [("DP-1".into(), 2.into())].into(),
        workspaces: vec![
            Workspace {
                id: 1.into(),
                name: "Un".into(),
                output: "DP-1".into(),
            },
            Workspace {
                id: 2.into(),
                name: "Deux".into(),
                output: "DP-1".into(),
            },
        ],
        ..Default::default()
    };
    for width in [640., 1920.] {
        for scale in [1., 2.] {
            for kind in ["normal", "active", "focus", "unavailable", "overflow"] {
                let mut design = Design::brand().unwrap();
                design.hairline = design
                    .tokens
                    .dimension("border.width.hairline", scale)
                    .unwrap();
                assert!(contrast(design.text, design.surface) >= 4.5);
                assert!(contrast(design.muted, design.surface) >= 4.5);
                assert!(contrast(design.accent, design.surface) >= 3.0);
                state.apply(Event::Snapshot(snapshot.clone()), 40);
                state.focused_workspace = None;
                if kind == "normal" {
                    state.snapshot.active.insert("DP-1".into(), 0.into());
                }
                if kind == "unavailable" {
                    state.connection = greninja::ConnectionState::Disconnected;
                }
                if kind == "overflow" {
                    state.snapshot.workspaces = (1..=20)
                        .map(|id| Workspace {
                            id: id.into(),
                            name: format!("Espace {id} — un nom particulièrement long et complet"),
                            output: "DP-1".into(),
                        })
                        .collect();
                }
                let focus = if kind == "focus" {
                    state.focused_workspace = Some((1, 1.into()));
                    Some(bar::control_id(1, &1.into()))
                } else {
                    None
                };
                let image = support::render(
                    bar::view_for(&state, 1, &design, "12:59"),
                    width,
                    bar::height(&design) as f32,
                    scale,
                    focus,
                );
                let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
                    "../target/visual-candidates/shell-bar/run-{}",
                    std::process::id()
                ));
                std::fs::create_dir_all(&directory).unwrap();
                let path = directory.join(format!("{kind}-{width}-{scale}.png"));
                let mut encoder = png::Encoder::new(
                    std::fs::File::create(path).unwrap(),
                    image.size.width,
                    image.size.height,
                );
                encoder.set_color(png::ColorType::Rgba);
                encoder.set_depth(png::BitDepth::Eight);
                encoder
                    .write_header()
                    .unwrap()
                    .write_image_data(&image.rgba)
                    .unwrap();
            }
        }
    }
}
