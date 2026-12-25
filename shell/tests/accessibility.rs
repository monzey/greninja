use iced::{Rectangle, Size, advanced::widget::Id};
use milotic_shell::accessibility::{ButtonNode, linux::SemanticTree};
#[test]
fn surface_names_states_and_removed_control_ids_are_preserved() {
    let mut tree = SemanticTree::default();
    tree.describe(
        "Barre Milotic — DP-1".into(),
        vec!["12:59".into(), "Espaces indisponibles".into()],
    );
    let mut button = ButtonNode {
        id: Id::from("workspace-1-1".to_string()),
        label: "Un · actif".into(),
        bounds: Rectangle::with_size(Size::new(100., 40.)),
        enabled: true,
        focused: true,
        pressed: false,
    };
    tree.select(vec![button.id.clone()]);
    let first = tree.update(vec![button.clone()]);
    let id = first.focus;
    let node = first.nodes.iter().find(|(n, _)| *n == id).unwrap();
    assert_eq!(node.1.label(), Some("Un · actif"));
    assert!(!node.1.is_disabled());
    assert_eq!(node.1.is_selected(), Some(true));
    button.enabled = false;
    button.focused = false;
    let disabled = tree.update(vec![button.clone()]);
    assert!(
        disabled
            .nodes
            .iter()
            .find(|(n, _)| *n == id)
            .unwrap()
            .1
            .is_disabled()
    );
    let empty = tree.update(vec![]);
    assert!(!empty.nodes.iter().any(|(n, _)| *n == id));
    button.enabled = true;
    button.focused = true;
    assert_ne!(tree.update(vec![button]).focus, id);
}
