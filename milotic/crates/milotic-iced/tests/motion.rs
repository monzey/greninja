use milotic_iced::motion::{Transition, cubic};
#[test]
fn cubic_uses_x_and_interruption_preserves_visible_position() {
    let curve = [0.3, 0., 0.2, 1.];
    assert_eq!(cubic(curve, 0.), 0.);
    assert_eq!(cubic(curve, 1.), 1.);
    assert!(cubic(curve, 0.5) > 0.5);
    let mut t = Transition::new(0.);
    t.retarget(1., 0., 120., curve, false);
    let before = t.value(40.);
    t.retarget(0., 40., 120., curve, false);
    assert!((t.value(40.) - before).abs() < 0.0001);
    for n in 0..10 {
        t.retarget(
            if n % 2 == 0 { 1. } else { 0. },
            50. + n as f64,
            120.,
            curve,
            false,
        );
    }
    assert_eq!(t.value(300.), 0.);
    assert!(!t.active(300.));
    t.retarget(1., 301., 120., curve, true);
    assert_eq!(t.value(301.), 1.);
    assert!(!t.active(301.));
}

#[test]
fn both_brand_curves_are_consumed_exactly() {
    let tokens = milotic_iced::tokens::Tokens::brand().unwrap();
    for role in ["motion.easing.standard", "motion.easing.direct"] {
        let value = tokens.resolve(role).unwrap();
        let curve = std::array::from_fn(|i| value[i].as_f64().unwrap() as f32);
        assert_eq!(cubic(curve, 0.), 0.);
        assert_eq!(cubic(curve, 1.), 1.);
        if role.ends_with("direct") {
            assert!((1..100).any(|n| cubic(curve, n as f32 / 100.) > 1.));
        }
    }
}
