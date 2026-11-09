use component_gallery::session::Session;
#[test]
fn examples_are_independent_and_reset_is_ephemeral() {
    let mut s = Session::default();
    assert_eq!(s.examples[0][0].count, s.examples[0][1].count);
    s.examples[0][0].count = 3;
    s.examples[0][0].surface = 1;
    assert_eq!(s.examples[0][1].count, 0);
    assert_eq!(s.examples[0][1].surface, 0);
    s.reset();
    assert_eq!(s.examples[0][0].count, 0);
    assert_eq!(s.examples[0][0].surface, 0);
    assert_eq!(Session::default().examples[0][0].count, 0);
}
