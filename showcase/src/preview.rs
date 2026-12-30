use super::*;
use greninja_ui::{
    edge_hint,
    graphics::geometry,
    icons::Icon,
    ligne, motif, motion, notifications as toast,
    plate_shader::{Mode, PlateProgram},
    surfaces::{SelectableCard, SkewBox},
};
use iced::widget::{canvas, image, shader, stack, text_input};

impl Catalog {
    pub fn eased(&self, t: f32) -> f32 {
        let path = if self.story == Curve && self.variant == 1 {
            "motion.easing.direct"
        } else {
            "motion.easing.standard"
        };
        motion::cubic(
            self.design
                .tokens
                .cubic_bezier(path)
                .unwrap()
                .map(|n| n as f32),
            t,
        )
    }
    fn tokens(&self) -> Element<'_, Message> {
        let d = &self.design;
        let mut entries = iced::widget::column![].spacing(3);
        let query = self.query.to_lowercase();
        let keys = self
            .paths
            .iter()
            .zip(&self.glyphs)
            .filter(|(path, (search, _))| {
                if self.story == Curve {
                    path.starts_with("motion.duration.")
                } else {
                    search.contains(&query)
                }
            });
        for (path, (_, swatch)) in keys {
            let mut item = row![].spacing(10);
            if let Some(color) = *swatch {
                item = item.push(
                    container(Space::new())
                        .width(30)
                        .height(20)
                        .style(move |_| container::Style::default().background(color)),
                );
            }
            entries = entries.push(
                button(item.push(text(path).font(d.mono_font).size(14)))
                    .on_press(Message::Inspect(path.clone()))
                    .style(if self.path == *path {
                        button::primary
                    } else {
                        button::text
                    })
                    .width(Fill),
            );
        }
        let mut view = iced::widget::column![].spacing(12);
        if self.story == Tokens {
            view =
                view.push(text_input("Filtrer par chemin", &self.query).on_input(Message::Search));
        }
        let path = &self.path;
        let value = d.tokens.resolve(path).unwrap();
        let kind = d.tokens.kind(path).unwrap_or_default();
        let mut detail = iced::widget::column![
            text(path).font(d.mono_font),
            text(kind).color(d.accent),
            text(value.to_string()).size(14)
        ]
        .spacing(12);
        if let Some((_, raw)) = d.tokens.entries().iter().find(|(k, _)| k == path)
            && raw.is_string()
        {
            detail = detail.push(text(raw.to_string()).color(d.muted));
        }
        if let Ok(c) = d.tokens.color(path) {
            detail = detail
                .push(
                    container(Space::new())
                        .width(Fill)
                        .height(80)
                        .style(move |_| container::Style::default().background(c)),
                )
                .push(text(format!(
                    "Contraste sur fond {:.2} ∶ 1",
                    greninja_ui::tokens::contrast(c, d.canvas)
                )));
        }
        if let Ok(size) = d.tokens.dimension(path, 1.) {
            detail = detail.push(
                container(Space::new())
                    .width(size)
                    .height(16)
                    .style(|_| container::Style::default().background(d.accent)),
            );
        }
        view.push(
            row![
                scrollable(entries).height(360).width(iced::FillPortion(3)),
                container(detail).width(iced::FillPortion(2))
            ]
            .spacing(20),
        )
        .into()
    }

    pub fn preview(&self) -> Element<'_, Message> {
        let d = &self.design;
        let v = self.variant;
        let s = self.settings;
        let start = self.origin();
        let seconds = if d.reduced {
            self.duration()
        } else {
            self.player.position
        };
        let now = start + Duration::from_secs_f64(seconds);
        let end = self.duration();
        let t = if end > 0. { (seconds / end) as f32 } else { 0. };
        let reduced = d.reduced;
        let stage: Element<Message> = match self.story {
            Tokens => return self.tokens(),
            Type => {
                let font = [d.display_font, d.control_font, d.mono_font][v];
                let mut samples = iced::widget::column![].spacing(16);
                for size in [d.label, 24., 36., 52.] {
                    samples =
                        samples.push(text("Ligne de nuit  01:24").size(size * s.scale).font(font));
                }
                samples.into()
            }
            Icons => {
                let mut icons = row![].spacing(22);
                let side = 36. * s.scale;
                for &icon in greninja_ui::icons::ALL {
                    let image = if v == 0 {
                        icon.image(side)
                    } else {
                        icon.tinted(side, if s.active { d.accent } else { d.muted })
                    };
                    icons = icons.push(
                        iced::widget::column![image, text(format!("{icon:?}")).size(13)].spacing(6),
                    );
                }
                for &icon in motif::ALL {
                    icons = icons.push(iced::widget::column![
                        motif::raster_icon(icon, d.accent, side),
                        text(format!("{icon:?}")).size(13)
                    ]);
                }
                iced::widget::column![
                    icons.wrap(),
                    greninja_ui::icon_raster::metric_graph_widget(
                        &[0.1, 0.5, 0.3, 1., 0.4].into(),
                        d.accent,
                        1.,
                        240.,
                        52.,
                        1.,
                        5
                    )
                ]
                .spacing(24)
                .into()
            }
            Dots => image(greninja_ui::halftone::halftone_dots(iced::Size::new(
                520., 240.,
            )))
            .into(),
            Opening => {
                let transition = motion::opening(0., end);
                let mut value = transition.value(seconds);
                if reduced {
                    value = 1.;
                }
                let scale = motion::opening_scale(value) as f32;
                container(
                    image(ligne::city())
                        .width(420. * scale)
                        .height(210. * scale)
                        .opacity(value),
                )
                .center(Fill)
                .into()
            }
            Gallery => {
                let mut grid = row![].spacing(12);
                for icon in greninja_ui::card_panel::PanelIcon::ALL {
                    grid = grid.push(
                        iced::widget::column![
                            greninja_ui::card_panel::icon_widget(*icon, d.accent, 36., v == 0),
                            text(icon.as_str()).size(12)
                        ]
                        .spacing(4),
                    );
                }
                grid.wrap().into()
            }
            Geometry => {
                let mut rgba = Vec::new();
                for y in 0..140 {
                    for x in 0..360 {
                        let p = [x as f32, y as f32];
                        let a = [20., 120.];
                        let b = [160., 20.];
                        let dist = if v == 0 {
                            geometry::segment_squared(p, a, b).sqrt()
                        } else {
                            geometry::distance(&[a, b, [340., 120.]], 0., p)
                        };
                        rgba.extend_from_slice(
                            &d.accent
                                .scale_alpha((0.5 - dist / 32.).clamp(0., 1.))
                                .into_rgba8(),
                        );
                    }
                }
                image(iced::advanced::image::Handle::from_rgba(360, 140, rgba)).into()
            }
            Source => {
                let source = shader_source(v);
                scrollable(text(source).font(d.mono_font).size(13))
                    .height(420)
                    .into()
            }
            Curve => {
                let value = self.eased(t);
                return iced::widget::column![
                    text(format!(
                        "Bézier {:?}   →   {value:.4}",
                        d.tokens
                            .cubic_bezier(if v == 0 {
                                "motion.easing.standard"
                            } else {
                                "motion.easing.direct"
                            })
                            .unwrap()
                    )),
                    iced::widget::progress_bar(0.0..=1., value),
                    self.tokens()
                ]
                .spacing(16)
                .into();
            }
            Surface if v == 3 => canvas(SkewBox {
                inset: 14.,
                fill: d.surface,
                border: d.accent,
                border_width: 2.,
                top_accent: Some(d.cool),
                shadow_offset: iced::Vector::new(-5., 5.),
                shadow_color: d.canvas,
                echo_color: Some(d.cool),
                ink_outline: s.active,
                speed_marks: s.active,
                speed_color: d.accent,
                glint: None,
                edge_glint: None,
                activating: None,
                alpha: s.alpha,
            })
            .width(420)
            .height(108)
            .into(),
            Surface if v == 4 => container(greninja_ui::surfaces::panel_backdrop(d, s.alpha, None))
                .width(520)
                .height(240)
                .clip(true)
                .into(),
            Surface => self.surface(start, now),
            Card => greninja_ui::card_panel::view(&self.panel, d).map(Message::PanelEvent),
            Plate => self.plate(t),
            Rain => {
                let mut layers = stack![
                    image(ligne::city())
                        .content_fit(iced::ContentFit::Cover)
                        .width(Fill)
                        .height(Fill)
                ];
                if v != 2 && !reduced {
                    layers = layers.push(
                        shader(ligne::Rain::from_design(
                            d,
                            seconds as f32,
                            if v == 1 {
                                s.intensity
                            } else {
                                panel_motion::opening_pulse(seconds)
                            },
                        ))
                        .width(Fill)
                        .height(Fill),
                    );
                }
                layers.into()
            }
            Loader => container(self.loader.view_at(d, 32., Some(now)))
                .width(LOADER_WIDTH)
                .height(190)
                .into(),
            Hint => {
                let mut hint = edge_hint::Hint::at(self.epoch);
                let action = match v {
                    1 => edge_hint::Action::system_close(1),
                    3 => edge_hint::Action::workspace_open(
                        1,
                        edge_hint::Label::for_workspace(Some(2), Some("greninja")),
                    ),
                    4 => edge_hint::Action::workspace_open(
                        1,
                        edge_hint::Label::for_workspace(Some(5), Some("infrastructure-prod")),
                    ),
                    5 => edge_hint::Action::workspace_open(
                        1,
                        edge_hint::Label::for_workspace(
                            Some(6),
                            Some("architecture-distribuée-production"),
                        ),
                    ),
                    6 => edge_hint::Action::workspace_open(
                        1,
                        edge_hint::Label::for_workspace(None, Some("name:milotic")),
                    ),
                    7 => edge_hint::Action::workspace_open(
                        1,
                        edge_hint::Label::for_workspace(Some(3), Some("3")),
                    ),
                    8 => edge_hint::Action::workspace_open(
                        1,
                        edge_hint::Label::for_workspace(None, None),
                    ),
                    9 => edge_hint::Action::workspace_close(1),
                    _ => edge_hint::Action::system_open(1, "22:40"),
                };
                hint.update(Some(action), true, self.epoch, reduced);
                if v == 2 {
                    hint.update(None, false, start, reduced);
                }
                container(hint.view(
                    d,
                    now,
                    Duration::from_millis(edge_hint::DEFAULT_TRIGGER_DELAY_MS),
                ))
                .width(edge_hint::SIZE.0 as f32)
                .height(edge_hint::SIZE.1 as f32)
                .into()
            }
            Osd => {
                let mut state = osd::OsdState::default();
                let event = osd::OsdEvent {
                    kind: if v == 1 {
                        osd::OsdKind::Brightness
                    } else {
                        osd::OsdKind::Volume
                    },
                    value: (s.intensity * 100.).round() as u8,
                    muted: v == 2,
                    subtitle: None,
                };
                if v == 3 {
                    state.trigger(
                        osd::OsdEvent {
                            value: 12,
                            ..event.clone()
                        },
                        start,
                        true,
                    );
                }
                let start = if v == 4 { self.epoch } else { start };
                let serial = state.trigger(event, start, reduced);
                if v == 5 {
                    state.expire(serial, start, true);
                }
                let deadline = start + Duration::from_millis(osd::OSD_TIMEOUT_MS);
                if now >= deadline {
                    state.tick(deadline, reduced);
                    state.expire(serial, deadline, reduced);
                }
                state.tick(now, reduced);
                if state.is_visible() {
                    osd::card_view(&state, d)
                } else {
                    text("Masqué").into()
                }
            }
            Toast => self.toasts(start, now),
            Panel => self.panels(seconds),
            Lock => self.lock(start, now),
        };
        // Les images en mode Cover sont rognées par la surface native du Shell.
        // Dans le catalogue la même frontière est le cadre de la scène.
        let stage: Element<Message> = if matches!(self.story, Lock | Rain | Card) {
            container(stage).width(832).height(468).clip(true).into()
        } else {
            stage
        };
        container(stage)
            .center_x(Fill)
            .center_y(
                if matches!(self.story, Toast | Card | Lock | Panel | Rain) {
                    480
                } else {
                    260
                },
            )
            .clip(true)
            .style(|_| container::Style::default().background(d.canvas))
            .into()
    }
    fn toasts(&self, start: Epoch, now: Epoch) -> Element<'_, Message> {
        use toast::*;
        let d = &self.design;
        let mut store = NotificationStore {
            now: start,
            last_tick: start,
            ..Default::default()
        };
        let event=IncomingNotification{summary:"Synchronisation terminée".into(),body:"Les changements sont disponibles sur cet appareil. Ouvrir la liste pour consulter le détail des fichiers synchronisés.".into(),time_label:Some("12:05".into()),urgency:if self.variant==9{Urgency::Critical}else{Urgency::Normal},actions:vec![NotifAction{key:"open".into(),label:"Ouvrir".into(),primary:true}],..Default::default()};
        let (id, _) = store.notify(event.clone(), start);
        if !matches!(self.variant, 0 | 9) || d.reduced {
            store.set_settled_for_snapshot();
        }
        match self.variant {
            1 => store.set_hovered_at(id, true, start, d.reduced),
            2 | 3 => {
                store.dismiss_animated(
                    id,
                    CloseReason::Dismissed,
                    self.variant == 3,
                    start,
                    d.reduced,
                );
            }
            4 | 5 => {
                let grip = start - Duration::from_millis(100);
                store.swipe_start(id, 0., grip);
                store.swipe_move(if self.variant == 4 { 20. } else { 160. }, start);
                store.swipe_end(start, d.reduced);
            }
            6 => {
                store.notify(
                    IncomingNotification {
                        summary: "Mise à jour".into(),
                        ..event.clone()
                    },
                    start,
                );
            }
            7 => store.toggle_expanded(id, start, d.reduced),

            10 => {
                store.set_dnd(true);
                store.notify(event, start);
            }
            11 => {
                store.set_hovered_at(id, true, start, true);
                store.set_hovered_at(id, false, start, d.reduced);
            }
            _ => {}
        }
        // Rejouer les changements de phase à leurs échéances, même après un saut.
        if self.variant == 8 {
            let at = start + Duration::from_millis(DEFAULT_TIMEOUT_MS);
            let elapsed = now.min(at).duration_since(start).as_millis() as u64;
            store.tick_timeouts(elapsed.min(DEFAULT_TIMEOUT_MS - 1), now.min(at));

            if now >= at {
                store.last_tick = at - Duration::from_millis(1);
                store.tick_frame(at, d.reduced);
            }
        } else if self.variant == 3 {
            store.tick_frame(
                now.min(start + Duration::from_secs_f64(TOAST_CONFIRM_DURATION)),
                d.reduced,
            );
        }
        store.last_tick = now;
        store.tick_frame(now, d.reduced);
        stack_view(&store, d).map(|_| super::Message::Ignore)
    }

    pub fn sample_cards(&mut self, start: Epoch, now: Epoch) {
        let d = &self.design;
        let r = d.reduced;
        let mut m = cards::CardMotion::default();
        m.open(self.epoch, r);
        let v = self.variant;
        let state = &mut self.panel;
        if state.spec.items.is_empty() {
            state.spec = self.example.clone();
        }
        state.selected = 0;
        state.query.clear();
        state.scroll_offset = 0.;
        if v != 0 {
            // Laisser finir l’ouverture avant de déclencher un nouvel événement.
            m.tick(start, r);
            match v {
                1 => {
                    state.selected = 1;
                    m.trigger_glint(r);
                }
                2 => m.trigger_filter(r),
                3 => {
                    state.query = "Gren".into();
                    m.trigger_typing(4, r);
                }
                4 => m.trigger_activate("card".into(), r),
                5 => {
                    state.selected = 5;
                    state.scroll_offset = 80.;
                    m.retarget_scroll(state.scroll_offset, r);
                }
                _ => {}
            }
        }
        m.tick(now, r);
        state.motion = m;
    }
    fn surface(&self, start: Epoch, now: Epoch) -> Element<'_, Message> {
        let d = &self.design;
        let r = d.reduced;
        let mut m = cards::CardMotion::default();
        m.open(self.epoch, r);
        let v = [0, 1, 4][self.variant];
        m.tick(start, r);
        match v {
            1 => m.trigger_glint(r),
            4 => m.trigger_activate("card".into(), r),
            _ => {}
        }
        m.tick(now, r);
        let selected = v != 0 && self.settings.active;
        let activating = selected && m.is_activating("card");
        let surface = SelectableCard {
            selected,
            activating,
            slot: self.settings.index as usize,
            alpha: self.settings.alpha,
            glint: m.card_slice_progress(r).filter(|_| selected),
            edge_glint: m.draw_edge_progress(r).filter(|_| selected),
            slash: m.activate_slash_progress("card", r).filter(|_| activating),
        };
        let offset = if selected {
            m.confirm_x_offset("card", r)
        } else {
            0.
        };
        let list = container(surface.background(d, 1., 380.))
            .padding(iced::Padding::default().left(20. + offset));
        list.into()
    }
    fn program(&self, mode: Mode, alpha: f32) -> Element<'_, Message> {
        shader(PlateProgram {
            color: self.design.accent,
            s: 1.,
            inset: 4.,
            line: 2.,
            alpha,
            border: 1.,
            slice: 0.,
            edge: 0.,
            brightness: 1.,
            active: true,
            mode,
        })
        .width(360)
        .height(72)
        .into()
    }
    fn panels(&self, time: f64) -> Element<'_, Message> {
        use greninja_ui::chrome;
        use panel_motion::*;
        let d = &self.design;
        let v = self.variant;
        let reduced = d.reduced;
        if v >= 4 {
            let duration = self.duration();
            let mut transition = motion::Transition::new(if v == 14 { 1. } else { 0. });
            let target = match v {
                11 => 4.,
                13 => 80.,
                14 => 0.,
                _ => 1.,
            };
            transition.retarget(target, 0., duration, chrome::STANDARD, reduced);
            let progress = transition.value(time);
            let mut scene = iced::widget::column![].spacing(15);
            match v {
                4..=7 => {
                    use greninja_ui::panel_widgets::{ActionIcon, action_icon};
                    let action = [
                        ActionIcon::PowerOff,
                        ActionIcon::Lock,
                        ActionIcon::Reboot,
                        ActionIcon::PowerOff,
                    ][v - 4];
                    let mut glyph = motion::Transition::new(0.);
                    if v != 4 {
                        action.retarget(&mut glyph, true, 0., reduced);
                    }
                    let mut fill = motion::Transition::new(0.);
                    fill.retarget(1., 0., HIGHLIGHT, chrome::STANDARD, reduced);
                    let level = fill.value(time);
                    scene = scene
                        .push(action_icon(action, 1., level, glyph.value(time), 1., d))
                        .push(self.program(Mode::ActionFill { level }, 1.));
                }
                8 => {
                    let tick = if reduced { 1. } else { tick_at(time) };
                    scene = scene
                        .push(Icon::Play.image(48. * pulse_scale(tick)))
                        .push(text(format!("tick {tick:.3}")));
                }
                9 => {
                    let offset = if reduced { 0. } else { track_at(time) };
                    scene = scene.push(
                        container(greninja_ui::panel_widgets::shifted(
                            text("Ligne de nuit")
                                .font(d.display_font)
                                .size(28)
                                .color(d.text.scale_alpha(1. - offset)),
                            track_shift(offset, 1., !self.settings.active),
                            0.,
                        ))
                        .padding(iced::Padding::default().left(20.)),
                    );
                }
                10 => {
                    use greninja_ui::panel_widgets::{TypedLetters, inserted_graphemes};
                    let value = "Greninja";
                    let letters = TypedLetters {
                        text: value.into(),
                        range: inserted_graphemes("Gren", value),
                        t: glyph_time((time / TYPING) as f32).unwrap_or(1.),
                        design: d.clone(),
                        s: 1.,
                    };
                    let typing = typing_at(time);
                    let mut layers = stack![text(value).font(d.display_font).size(34)];
                    if (0.0..1.0).contains(&letters.t) && !d.reduced {
                        layers = layers.push(canvas(letters).width(Fill).height(58));
                    }
                    scene = scene
                        .push(layers)
                        .push(greninja_ui::card_panel::search_rule_widget(
                            d.accent, typing, 1., d.gpu_aa, 58.,
                        ));
                }
                11..=14 => {
                    scene = scene.push(
                        container(self.program(
                            Mode::Selectable {
                                selected: true,
                                activating: false,
                                slot: 0,
                            },
                            if v == 12 || v == 14 { progress } else { 1. },
                        ))
                        .padding(iced::Padding::default().left(
                            if v == 13 {
                                progress
                            } else if v == 11 {
                                progress * 30.
                            } else {
                                0.
                            },
                        )),
                    )
                }
                15 | 17 => {
                    let mut sample: std::collections::VecDeque<f32> = [
                        32., 25., 26., 56., 27., 36., 38., 39., 29., 38., 33., 38., 19., 35., 17.,
                        27., 35., 24., 9., 12., 7., 21., 17., 12., 14., 15., 20., 29., 29., 53.,
                        26., 43., 46., 42., 41., 42., 26., 31., 21., 32., 25., 23., 28., 26.,
                    ]
                    .into_iter()
                    .collect();
                    let is_update = v == 17;
                    let dropped = if is_update {
                        let old = sample.pop_front();
                        sample.push_back(72.);
                        old
                    } else {
                        None
                    };
                    let focus = f32::from(self.settings.active);
                    for (idx, (label_name, color)) in
                        [("CPU", d.accent), ("RAM", d.text), ("GPU", d.cool)]
                            .into_iter()
                            .enumerate()
                    {
                        let rev = if is_update || d.reduced {
                            1.
                        } else {
                            curve_reveal(time, idx)
                        };
                        let upd = if !is_update || d.reduced {
                            1.
                        } else {
                            curve_update(time)
                        };
                        scene = scene.push(
                            row![
                                text(label_name)
                                    .font(d.display_font)
                                    .size(24)
                                    .color(color)
                                    .width(54),
                                greninja_ui::icon_raster::metric_graph_animated(
                                    &sample,
                                    color,
                                    1.,
                                    380.,
                                    76.,
                                    1.,
                                    44,
                                    greninja_ui::icon_raster::CurveState {
                                        reveal: rev,
                                        zoom: focus,
                                        filter: focus,
                                        update: upd,
                                        dropped: is_update.then_some(dropped).flatten(),
                                        focus,
                                    },
                                ),
                                text(format!(
                                    "{:.0}%",
                                    (if is_update { upd } else { rev }) * 100.
                                ))
                                .font(d.mono_font),
                            ]
                            .spacing(12)
                            .align_y(iced::Center),
                        );
                    }
                }
                16 => {
                    for (idx, (mount, pct, tone, critical)) in [
                        ("/", 68_u8, d.accent, false),
                        ("/home", 78, d.warn, false),
                        ("/mnt/games", 92, d.error, true),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let alpha = if d.reduced {
                            1.
                        } else {
                            entrance(true, time, 3 + idx)
                        };
                        let seg = if d.reduced {
                            1.
                        } else {
                            disk_segment_reveal(time, idx, 10)
                        };
                        let filled = ((f32::from(pct) / 100.) * 22.).round() as u8;
                        let bar = PlateProgram {
                            color: tone,
                            s: 1.,
                            inset: 0.,
                            line: 0.,
                            alpha,
                            border: seg,
                            slice: 0.,
                            edge: 0.,
                            brightness: 1.,
                            active: false,
                            mode: Mode::DiskBar { filled, total: 22 },
                        };
                        let card = PlateProgram {
                            color: tone,
                            s: 1.,
                            inset: 10.,
                            line: if self.settings.active && idx == 0 {
                                4.
                            } else {
                                2.
                            },
                            alpha,
                            border: f32::from(self.settings.active && idx == 0),
                            slice: 0.,
                            edge: 0.,
                            brightness: 1.,
                            active: critical,
                            mode: Mode::Disk {
                                critical,
                                seed: idx as f32 + 1.,
                            },
                        };
                        scene = scene.push(
                            row![
                                greninja_ui::icons::Icon::Disk.image(22.).opacity(alpha),
                                text(mount).font(d.mono_font).width(108),
                                shader(card).width(150).height(52),
                                shader(bar).width(220).height(16),
                                text(format!("{pct}% · {filled}/22")).font(d.mono_font),
                            ]
                            .spacing(10)
                            .align_y(iced::Center),
                        );
                    }
                    let scroll = look_ahead_scroll(0., 2, 538., 534., 1680., 990., 0.78, 0.65);
                    scene = scene.push(
                        text(format!("Look-ahead disque #2 → {scroll:.0} px")).font(d.mono_font),
                    );
                }
                _ => unreachable!(),
            }
            return scene.into();
        }
        let mut tracks =
            std::array::from_fn(|_| motion::Transition::new(f32::from(!self.settings.active)));
        retarget(&mut tracks, f32::from(!self.settings.active), 0.);
        let pose = if v == 2 {
            pose(Some(&tracks), Some(0.), time, self.settings.active)
        } else {
            Pose::default()
        };
        let mut panels = iced::widget::column![].spacing(6);
        for i in 0..if self.variant == 1 {
            SYSTEM_LAST + 1
        } else {
            5
        } {
            let alpha = match self.variant {
                0 => entrance(false, time, i),
                1 => entrance(true, time, i) * fade_at(time),
                3 => close_visibility(time),
                _ => 1.,
            };
            let mode = if self.variant == 1 {
                Mode::Metric
            } else {
                Mode::Portrait {
                    index: i,
                    zoom: pose.zoom,
                    filter: pose.filter,
                }
            };
            let program = PlateProgram {
                color: d.accent,
                s: 1.,
                inset: 5.,
                line: 2.,
                alpha,
                border: pose.border,
                slice: pose.slice,
                edge: pose.edge,
                brightness: pose.brightness,
                active: self.settings.active,
                mode,
            };
            panels = panels.push(
                row![
                    shader(program)
                        .width(300)
                        .height(if self.variant == 1 { 36 } else { 78 }),
                    text(format!("{:.2}", alpha)).font(d.mono_font)
                ]
                .align_y(iced::Center),
            );
        }
        panels.push(text(format!("Levée {:.2} · Cadre {:.2} · Zoom {:.2} · Filtre {:.2} · Coupe {:.2} · Bord {:.2} · Éclat {:.2}",pose.lift,pose.border,pose.zoom,pose.filter,pose.slice,pose.edge,pose.brightness))).into()
    }
    fn lock(&self, start: Epoch, now: Epoch) -> Element<'_, Message> {
        use greninja_ui::lock_screen::*;
        let mut m = LockMotion::default();
        let d = &self.design;
        let r = d.reduced;
        m.now = Some(now);
        let mut phase = LockPhase::Typing;
        match self.variant {
            0 => {
                phase = LockPhase::Idle;
                m.enter_at = Some(start);
            }
            1 => {
                m.exit_at = Some(start);
                m.slash_at = Some(start);
                m.banner_at = Some(start);
                phase = LockPhase::Unlocked;
            }
            2 | 7 | 9 => {
                m.typing_at = Some(start);
                m.typed_from = Some(3);
            }
            3 | 5 | 8 | 11 => {
                phase = LockPhase::Error {
                    attempt: if self.variant == 11 { 3 } else { 1 },
                    locked_out: self.variant == 11,
                    lockout_remaining_secs: 30,
                    detail: None,
                };
                m.shake_at = Some(start);
                m.slash_at = Some(start);
                m.banner_at = Some(start);
            }
            4 => {
                phase = LockPhase::Verifying;
                m.verify_started_at = Some(start);
                m.banner_at = Some(start);
            }
            6 | 10 => m.set_hover(
                if self.variant == 6 {
                    LockButton::Reveal
                } else {
                    LockButton::Submit
                },
                true,
                start,
                r,
            ),
            _ => {}
        }
        if matches!(phase, LockPhase::Error { .. } | LockPhase::Unlocked) {
            m.tone_from = Some((
                phase_tone(&LockPhase::Typing),
                phase_field_bg(&LockPhase::Typing),
                phase_glyph(&LockPhase::Typing),
            ));
            m.tone_at = Some(start);
        }
        let screen = LockScreen {
            user: "Camille".into(),
            host: "Greninja".into(),
            clock_hours: "23".into(),
            clock_minutes: "48".into(),
            date: "lundi 28 décembre".into(),
            // Le Shell présente le champ vide à l’ouverture.
            password: if self.variant == 0 {
                String::new()
            } else {
                "abcd".into()
            },
            revealed: (self.variant == 9) != self.settings.reveal,
            caps_lock: self.variant == 12,
            layout: "FR".into(),
            attempts: 0,
            show_caret: matches!(self.variant, 2 | 7 | 9),
            phase,
            reduced: r,
            motion: m,
        };
        if self.variant == 13 {
            view_secondary(screen, d)
        } else {
            view(screen, d)
        }
        .map(|event| match event {
            LockMessage::ToggleReveal => super::Message::Reveal,
            LockMessage::Hover(_, true) => super::Message::Replay,
            _ => super::Message::Ignore,
        })
    }
}

pub fn examples() -> greninja_ui::card_panel::CardPanelSpec {
    greninja_ui::card_panel::CardPanelSpec::from_json(br#"{
         "items":[
         {"id":"card","title":"Greninja","subtitle":"Catalogue","badge":"UI","icon":"globe","live":true},
         {"id":"2","title":"Terminal","subtitle":"Console","icon":"terminal"},
         {"id":"3","title":"Code","subtitle":"Application","icon":"code-xml"},
         {"id":"4","title":"Messages","subtitle":"Application","icon":"messages-square"},
         {"id":"5","title":"Fichiers","subtitle":"Application","icon":"folder"},
         {"id":"6","title":"Images","subtitle":"Application","icon":"image"},
         {"id":"7","title":"Musique","subtitle":"Application","icon":"music"},
         {"id":"8","title":"Parametres","subtitle":"Application","icon":"sliders-horizontal"}
        ]}"#).unwrap()
}

pub const SOURCES: &[&str] = &[
    "PLATE",
    "RAIN",
    "SDF",
    "Loader · scène",
    "Loader · GPU",
    "Loader · texte",
    "bindings",
    "plate",
    "geometry",
    "compositing",
    "cutout",
    "fold",
    "panels",
    "strips",
    "shapes",
    "overlays",
    "surfaces",
];
pub fn shader_source(i: usize) -> &'static str {
    use greninja_ui::graphics;
    [
        graphics::PLATE,
        graphics::RAIN,
        graphics::SDF,
        include_str!("../../ui/src/loader/sdf.rs"),
        include_str!("../../ui/src/loader/gpu.rs"),
        include_str!("../../ui/src/loader/label.rs"),
        include_str!("../../graphics/src/wgsl/bindings.wgsl"),
        include_str!("../../graphics/src/../../tokens/plate.wgsl"),
        include_str!("../../graphics/src/wgsl/geometry.wgsl"),
        include_str!("../../graphics/src/wgsl/compositing.wgsl"),
        include_str!("../../graphics/src/wgsl/cutout.wgsl"),
        include_str!("../../graphics/src/wgsl/fold.wgsl"),
        include_str!("../../graphics/src/wgsl/panels.wgsl"),
        include_str!("../../graphics/src/wgsl/strips.wgsl"),
        include_str!("../../graphics/src/wgsl/shapes.wgsl"),
        include_str!("../../graphics/src/wgsl/overlays.wgsl"),
        include_str!("../../graphics/src/wgsl/surfaces.wgsl"),
    ][i]
}
