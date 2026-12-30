@fragment fn fragment(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let alpha = u.metrics.w;
    if alpha <= 0.0 {
        return vec4f(0.0);
    }
    let p = pos.xy - u.bounds.xy;
    let kind = i32(u.mode.x + 0.5);
    if kind == 0 { return paint_portrait(p, alpha); }
    if kind == 2 { return paint_metric(p, alpha); }
    if kind == 3 { return paint_strip(p, alpha); }
    if kind == 4 { return paint_wedge(p, alpha); }
    if kind == 5 { return paint_selectable(p, alpha); }
    if kind == 6 { return paint_skew_pill(p, alpha); }
    if kind == 7 { return paint_glint_rule(p, alpha); }
    if kind == 19 { return paint_sweep_rule(p, alpha); }
    if kind == 20 { return paint_pips(p, alpha); }
    if kind == 8 { return paint_rail(p, alpha); }
    if kind == 9 { return paint_marks(p, alpha); }
    if kind == 10 { return paint_stretch(p, alpha); }
    if kind == 11 { return paint_framed_strip(p, alpha); }
    if kind == 12 { return paint_timed_card(p, alpha); }
    if kind == 13 { return paint_striped_banner(p, alpha); }
    if kind == 14 { return paint_veil(p, alpha); }
    if kind == 15 { return paint_action_fill(p, alpha); }
    if kind == 16 { return paint_progress(p, alpha); }
    if kind == 17 { return paint_arrow(p, alpha); }
    if kind == 18 { return paint_solid_banner(p, alpha); }
    if kind == 21 { return paint_edge_hint(p, alpha); }
    if kind == 22 { return paint_disk(p, alpha); }
    if kind == 23 { return paint_disk_bar(p, alpha); }
    return vec4f(0.0);
}
