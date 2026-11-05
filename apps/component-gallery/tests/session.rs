use component_gallery::{
    session::Session,
    settings::{SystemMotion, reduced},
};
#[test]
fn switching_examples_and_reset_does_not_change_system_preference() {
    let system = SystemMotion::Reduce;
    let mut s = Session {
        compare: true,
        ..Session::default()
    };
    s.examples[1][0].text = "Texte accentué très long".repeat(20);
    s.examples[1][0].error = true;
    s.examples[1][0].enabled = false;
    assert!(s.examples[1][1].enabled);
    s.reset();
    assert!(s.examples[1][0].text.is_empty());
    assert!(s.examples[1][0].enabled);
    assert!(reduced(system, false));
}
