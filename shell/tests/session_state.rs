use greninja::{Effect, Event, Output, ShellState};
fn output(key: u32) -> Output {
    Output {
        key,
        name: format!("DP-{key}"),
        scale: 1,
    }
}
#[test]
fn initial_outputs_are_unique_and_quit_releases_every_surface() {
    let mut state = ShellState::default();
    assert!(state.apply(Event::Outputs(vec![]), 40).is_empty());
    let effects = state.apply(Event::Outputs(vec![output(1), output(2)]), 40);
    assert_eq!(
        effects,
        vec![Effect::Create(output(1)), Effect::Create(output(2))]
    );
    assert!(
        state
            .apply(Event::Outputs(vec![output(1), output(2)]), 40)
            .is_empty()
    );
    assert_eq!(state.surfaces[&1].height, 40);
    assert!(state.engaged.is_none());
    assert_eq!(
        state.apply(Event::Quit, 40),
        vec![Effect::Remove(1), Effect::Remove(2)]
    );
    assert!(state.surfaces.is_empty());
}
#[test]
fn removing_an_engaged_output_cleans_it_and_reconnection_is_idempotent() {
    use greninja::{ConnectionState, Snapshot, Workspace};
    let mut state = ShellState::default();
    state.apply(Event::Outputs(vec![output(1), output(2)]), 40);
    state.apply(
        Event::Snapshot(Snapshot {
            generation: 1,
            windows: vec![],
            active: [("DP-1".into(), 1.into()), ("DP-2".into(), 2.into())].into(),
            workspaces: vec![
                Workspace {
                    id: 1.into(),
                    name: "Un".into(),
                    output: "DP-1".into(),
                },
                Workspace {
                    id: 2.into(),
                    name: "Deux".into(),
                    output: "DP-2".into(),
                },
            ],
            ..Default::default()
        }),
        40,
    );
    state.apply(Event::Engage(2), 40);
    state.apply(
        Event::Activate {
            output: 2,
            workspace: 2.into(),
        },
        40,
    );
    let effects = state.apply(Event::Outputs(vec![output(1)]), 40);
    assert!(effects.contains(&Effect::Remove(2)));
    assert!(effects.contains(&Effect::Keyboard {
        output: 2,
        engaged: false
    }));
    assert!(state.engaged.is_none());
    assert!(state.pending.is_none());
    assert!(state.available(1));
    assert_eq!(
        state.apply(Event::Outputs(vec![output(1), output(2)]), 40),
        vec![Effect::Create(output(2))]
    );
    state.apply(Event::IpcLost("EOF".into()), 40);
    assert_eq!(state.connection, ConnectionState::Disconnected);
    assert_eq!(state.surfaces.len(), 2);
    state.apply(Event::Outputs(vec![]), 40);
    assert!(state.surfaces.is_empty());
}
#[test]
fn deleting_the_focused_workspace_repairs_focus_or_releases_the_keyboard() {
    use greninja::{Snapshot, Workspace};
    let mut state = ShellState::default();
    state.apply(Event::Outputs(vec![output(1)]), 40);
    let mut snapshot = Snapshot {
        generation: 1,
        windows: vec![],
        active: [("DP-1".into(), 2.into())].into(),
        workspaces: (1..=3)
            .map(|id| Workspace {
                id: id.into(),
                name: id.to_string(),
                output: "DP-1".into(),
            })
            .collect(),
        ..Default::default()
    };
    state.apply(Event::Snapshot(snapshot.clone()), 40);
    state.apply(Event::Engage(1), 40);
    state.focused_workspace = Some((1, 2.into()));
    snapshot.workspaces.retain(|w| w.id != 2);
    snapshot.active.insert("DP-1".into(), 3.into());
    state.apply(Event::Snapshot(snapshot.clone()), 40);
    assert_eq!(state.focused_workspace, Some((1, 3.into())));
    snapshot.workspaces.clear();
    snapshot.active.insert("DP-1".into(), 0.into());
    assert!(
        state
            .apply(Event::Snapshot(snapshot), 40)
            .contains(&Effect::Keyboard {
                output: 1,
                engaged: false
            })
    );
    assert!(state.engaged.is_none());
    assert!(!state.available(1));
}
#[test]
fn scale_changes_resize_and_late_ready_events_do_not_resurrect_outputs() {
    let mut state = ShellState::default();
    state.apply(Event::Outputs(vec![output(1)]), 40);
    let mut changed = output(1);
    changed.scale = 2;
    assert_eq!(
        state.apply(Event::Outputs(vec![changed.clone()]), 40),
        vec![Effect::Resize {
            output: 1,
            height: 40
        }]
    );
    assert_eq!(state.surfaces[&1].output, changed);
    state.apply(Event::Outputs(vec![]), 40);
    assert!(state.apply(Event::SurfaceReady(1), 40).is_empty());
    assert!(state.surfaces.is_empty());
}
