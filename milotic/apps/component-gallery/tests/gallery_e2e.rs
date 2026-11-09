mod support;
use component_gallery::catalogue::Kind;
use iced::Size;
use support::Recipe;

#[test]
fn clicks_comparison_and_reset_use_the_real_gallery() {
    if support::isolated("clicks_comparison_and_reset_use_the_real_gallery") {
        return;
    }
    let mut app = Recipe::new(Size::new(1200., 1800.));
    app.step("click \"Action de démonstration\"");
    app.step("expect \"Activations : 1\"");
    app.step("click \"Comparer deux exemples\"");
    app.step("expect \"Exemple 2 · Expérimental\"");
    app.step("click \"Surface : color.surface.default →\"");
    app.step("expect \"Surface : color.surface.raised →\"");
    app.step("expect \"Surface : color.surface.default →\"");
    app.step("click \"Réinitialiser\"");
    app.step("expect \"Activations : 0\"");
    let state = app.finish();
    assert!(!state.session().compare);
    assert_eq!(state.session().examples[0][0].surface, 0);
    assert_eq!(state.session().examples[0][1].count, 0);
}

#[test]
fn native_editor_unicode_and_disabled_state_are_preserved() {
    if support::isolated("native_editor_unicode_and_disabled_state_are_preserved") {
        return;
    }
    let mut app = Recipe::new(Size::new(1200., 1800.));
    app.step("click \"Text Input\"");
    app.click_at("example-1-0", 0.5);
    app.type_text("Milotic é");
    app.step("expect \"Milotic é\"");
    app.step("click \"Désactiver le contrôle\"");
    app.click_at("example-1-0", 0.5);
    app.type_text("x");
    let state = app.finish();
    assert_eq!(state.session().selected, Kind::TextInput);
    assert_eq!(state.session().examples[1][0].text, "Milotic é");
    assert!(!state.session().examples[1][0].enabled);
}

#[test]
fn tab_navigation_executes_real_focus_tasks_and_reveals_the_target() {
    if support::isolated("tab_navigation_executes_real_focus_tasks_and_reveals_the_target") {
        return;
    }
    let mut app = Recipe::new(Size::new(520., 300.));
    for _ in 0..10 {
        app.step("type tab");
    }
    app.step("type enter");
    app.step("expect \"Activations : 1\"");
    app.step("click \"Action de démonstration\"");
    app.step("expect \"Activations : 2\"");
    let state = app.finish();
    assert_eq!(state.session().examples[0][0].count, 2);
}

#[test]
fn switch_slider_and_panel_have_observable_results() {
    if support::isolated("switch_slider_and_panel_have_observable_results") {
        return;
    }
    let mut app = Recipe::new(Size::new(1200., 1800.));
    app.step("click \"Switch\"");
    app.click_at("example-2-0", 0.5);
    app.step("expect \"Option de démonstration : Activé\"");
    app.step("click \"Slider\"");
    app.click_at("example-3-0", 0.95);
    app.step("click \"Panel\"");
    app.click_at("example-4-0", 0.5);
    app.step("expect \"Activations : 1\"");
    let state = app.finish();
    assert!(state.session().examples[2][0].checked);
    assert_eq!(state.session().examples[3][0].value, 95.);
    assert_eq!(state.session().examples[4][0].count, 1);
}
