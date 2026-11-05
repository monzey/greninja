use milotic_iced::focus::next_index;
#[test]
fn traversal_wraps_without_trapping_a_subgroup() {
    assert_eq!(next_index(None, 3, true), Some(0));
    assert_eq!(next_index(Some(2), 3, true), Some(0));
    assert_eq!(next_index(Some(0), 3, false), Some(2));
    assert_eq!(next_index(None, 0, true), None);
}

#[test]
fn iced_operations_traverse_native_editor_and_skip_disabled_controls() {
    use iced::{
        Element, Rectangle, Size, Theme,
        advanced::{
            Layout, layout,
            widget::{
                Id, Operation, Tree,
                operation::{Focusable, Outcome, focusable},
            },
        },
    };
    use milotic_iced::{components::Control, tokens::Design};
    let design = Design::brand().unwrap();
    let first: Element<'_, u8, Theme, ()> = Control::new(
        iced::widget::Space::new().width(30).height(30).into(),
        "first".into(),
        true,
        Some(1),
        design.clone(),
    )
    .into();
    let editor: Element<'_, u8, Theme, ()> = Control::new(
        iced::widget::text_input("Nom", "é")
            .id("editor")
            .on_input(|_| 1)
            .into(),
        "editor".into(),
        true,
        None,
        design.clone(),
    )
    .editor()
    .into();
    let disabled: Element<'_, u8, Theme, ()> = Control::new(
        iced::widget::Space::new().width(30).height(30).into(),
        "disabled".into(),
        false,
        Some(1),
        design,
    )
    .into();
    let mut root: Element<'_, u8, Theme, ()> = iced::widget::row![first, editor, disabled].into();
    let mut tree = Tree::new(root.as_widget());
    let node = root.as_widget_mut().layout(
        &mut tree,
        &(),
        &layout::Limits::new(Size::ZERO, Size::new(300., 50.)),
    );
    fn run(
        root: &mut Element<'_, u8, Theme, ()>,
        tree: &mut Tree,
        node: &layout::Node,
        mut op: Box<dyn Operation>,
    ) {
        loop {
            root.as_widget_mut()
                .operate(tree, Layout::new(node), &(), op.as_mut());
            match op.finish() {
                Outcome::Chain(next) => op = next,
                _ => break,
            }
        }
    }
    struct Snapshot(Vec<(Id, bool)>);
    impl Operation for Snapshot {
        fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation)) {
            f(self);
        }
        fn focusable(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn Focusable) {
            self.0.push((id.unwrap().clone(), state.is_focused()));
        }
    }
    run(
        &mut root,
        &mut tree,
        &node,
        Box::new(focusable::focus::<()>("first".into())),
    );
    run(
        &mut root,
        &mut tree,
        &node,
        Box::new(focusable::focus_next::<()>()),
    );
    let mut snapshot = Snapshot(vec![]);
    root.as_widget_mut()
        .operate(&mut tree, Layout::new(&node), &(), &mut snapshot);
    assert_eq!(
        snapshot.0,
        vec![("first".into(), false), ("editor".into(), true)]
    );
    run(
        &mut root,
        &mut tree,
        &node,
        Box::new(focusable::focus_previous::<()>()),
    );
    let mut snapshot = Snapshot(vec![]);
    root.as_widget_mut()
        .operate(&mut tree, Layout::new(&node), &(), &mut snapshot);
    assert_eq!(
        snapshot.0,
        vec![("first".into(), true), ("editor".into(), false)]
    );
}
