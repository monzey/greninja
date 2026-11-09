use milotic_iced::tokens::Tokens;

#[test]
fn real_tokens_resolve_composites_and_alpha() {
    let tokens = Tokens::brand().unwrap();
    assert_eq!(tokens.kind("color.accent.quiet").unwrap(), "color");
    assert!(
        tokens
            .alias_chain("font.body")
            .unwrap()
            .contains(&"font.family.sans".into())
    );
    assert!(
        tokens
            .alias_chain("font.body")
            .unwrap()
            .contains(&"font.scale.3".into())
    );
    assert_eq!(tokens.kind("space.standard").unwrap(), "dimension");
    assert_eq!(tokens.dimension("space.standard", 1.0).unwrap(), 16.0);
    assert_eq!(tokens.dimension("border.width.hairline", 2.0).unwrap(), 0.5);
    assert_eq!(
        tokens.resolve("font.body").unwrap()["fontFamily"],
        "Instrument Sans"
    );
    let accent = tokens.color("color.accent.quiet").unwrap();
    assert!((accent.a - 0.16).abs() < 0.001);
    let canvas = tokens.color("color.canvas.default").unwrap();
    assert!((canvas.r * 255.0 - 36.0).abs() < 1.5);
    assert!(tokens.resolve("missing").is_err());
}

#[test]
fn invalid_aliases_and_units_are_rejected() {
    let t = Tokens::parse(
        r#"{"a":{"$value":"{b}"},"b":{"$value":"{a}"},"bad":{"$value":{"value":2,"unit":"em"}}}"#,
    )
    .unwrap();
    assert!(t.resolve("a").is_err());
    assert!(t.dimension("bad", 1.0).is_err());
    assert!(t.color("bad").is_err());
}
