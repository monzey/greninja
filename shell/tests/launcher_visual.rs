mod support;
use greninja::{
    card_panel::{self, CardItem, CardPanelSpec, CardPanelState, PanelIcon},
    tokens::Design,
};

fn apps_fixture() -> CardPanelSpec {
    CardPanelSpec {
        id: "apps".into(),
        host_label: "GARDEVOIR".into(),
        eyebrow: "LANCEUR D'APPLICATIONS".into(),
        title_main: "Applications".into(),
        title_accent: "& Lanceur".into(),
        placeholder: "Rechercher une application…".into(),
        unit_singular: "application".into(),
        unit_plural: "applications".into(),
        cta_label: "Lancer".into(),
        cta_busy: "Lancement…".into(),
        empty_title: "Aucun résultat".into(),
        empty_message: None,
        allow_custom_input: false,
        tabs: Vec::new(),
        items: vec![
            CardItem {
                id: "app-firefox".into(),
                title: "Firefox".into(),
                subtitle: "Navigateur web rapide et respectueux de la vie privée".into(),
                meta: "firefox --new-window".into(),
                badge: "WEB".into(),
                group: "apps".into(),
                icon: PanelIcon::Globe,
                is_active: false,
                live: false,
            },
            CardItem {
                id: "app-neovide".into(),
                title: "Neovide".into(),
                subtitle: "Éditeur Neovim accéléré GPU · Développement Rust & Iced".into(),
                meta: "neovide --frame none".into(),
                badge: "DÉV".into(),
                group: "apps".into(),
                icon: PanelIcon::CodeXml,
                is_active: false,
                live: false,
            },
            CardItem {
                id: "app-milotic".into(),
                title: "Milotic Paramètres".into(),
                subtitle: "Configuration du shell, sorties Wayland et raccourcis".into(),
                meta: "greninja --settings".into(),
                badge: "SYSTÈME".into(),
                group: "apps".into(),
                icon: PanelIcon::SlidersHorizontal,
                is_active: false,
                live: false,
            },
            CardItem {
                id: "app-kitty".into(),
                title: "Kitty".into(),
                subtitle: "Émulateur de terminal GPU rapide · Zsh / nnn".into(),
                meta: "kitty --single-instance".into(),
                badge: "OUTILS".into(),
                group: "apps".into(),
                icon: PanelIcon::Terminal,
                is_active: false,
                live: false,
            },
            CardItem {
                id: "app-files".into(),
                title: "Fichiers (nnn)".into(),
                subtitle: "Explorateur de fichiers léger dans Kitty".into(),
                meta: "kitty -e nnn -de".into(),
                badge: "OUTILS".into(),
                group: "apps".into(),
                icon: PanelIcon::Folder,
                is_active: false,
                live: false,
            },
            CardItem {
                id: "app-music".into(),
                title: "Musique".into(),
                subtitle: "Lecteur audio local et flux PipeWire".into(),
                meta: "amberol".into(),
                badge: "MÉDIA".into(),
                group: "apps".into(),
                icon: PanelIcon::Music,
                is_active: false,
                live: false,
            },
            CardItem {
                id: "app-chromium".into(),
                title: "Chromium".into(),
                subtitle: "Tests WebGPU, shaders WGSL et DevTools".into(),
                meta: "chromium --enable-unsafe-webgpu".into(),
                badge: "WEB".into(),
                group: "apps".into(),
                icon: PanelIcon::FlaskConical,
                is_active: false,
                live: false,
            },
            CardItem {
                id: "app-obsidian".into(),
                title: "Obsidian".into(),
                subtitle: "Notes techniques, spécifications et architecture".into(),
                meta: "obsidian".into(),
                badge: "NOTES".into(),
                group: "apps".into(),
                icon: PanelIcon::BookOpen,
                is_active: false,
                live: false,
            },
            CardItem {
                id: "app-loupe".into(),
                title: "Loupe".into(),
                subtitle: "Visionneuse d'images rapide native Wayland".into(),
                meta: "loupe".into(),
                badge: "MÉDIA".into(),
                group: "apps".into(),
                icon: PanelIcon::Image,
                is_active: false,
                live: false,
            },
            CardItem {
                id: "app-btop".into(),
                title: "Moniteur (btop)".into(),
                subtitle: "Relevés temps réel CPU, RAM et GPU".into(),
                meta: "kitty -e btop".into(),
                badge: "SYSTÈME".into(),
                group: "apps".into(),
                icon: PanelIcon::Cpu,
                is_active: false,
                live: false,
            },
            CardItem {
                id: "app-chat".into(),
                title: "Messages".into(),
                subtitle: "Discussions et échanges techniques".into(),
                meta: "brave --app=chat".into(),
                badge: "COMM".into(),
                group: "apps".into(),
                icon: PanelIcon::MessagesSquare,
                is_active: false,
                live: false,
            },
            CardItem {
                id: "app-codex".into(),
                title: "Codex Terminal".into(),
                subtitle: "Session CLI assistée dans Kitty".into(),
                meta: "kitty -e codex".into(),
                badge: "DÉV".into(),
                group: "apps".into(),
                icon: PanelIcon::SquareTerminal,
                is_active: false,
                live: false,
            },
        ],
    }
}

fn generic_panel_fixture() -> CardPanelSpec {
    CardPanelSpec {
        id: "generic-example".into(),
        host_label: "GARDEVOIR".into(),
        eyebrow: "PANEL GÉNÉRIQUE · OPENVIDE".into(),
        title_main: "Openvide".into(),
        title_accent: "Sets".into(),
        placeholder: "Rechercher un set, un dépôt ou un worktree…".into(),
        unit_singular: "set".into(),
        unit_plural: "sets".into(),
        cta_label: "Ouvrir".into(),
        cta_busy: "Ouverture…".into(),
        empty_title: "Aucun résultat".into(),
        empty_message: None,
        allow_custom_input: false,
        tabs: Vec::new(),
        items: vec![
            CardItem {
                id: "ov-milotic-main".into(),
                title: "milotic · main".into(),
                subtitle: "Shell Wayland Rust / Iced · 2 fenêtres actives".into(),
                meta: "~/monzey/milotic".into(),
                badge: "ACTIF".into(),
                group: "sets".into(),
                icon: PanelIcon::FolderGit2,
                is_active: true,
                live: true,
            },
            CardItem {
                id: "ov-milotic-lot3".into(),
                title: "milotic · feat/launcher".into(),
                subtitle: "Worktree isolé · Lot 3 lanceur & panel générique".into(),
                meta: "~/monzey/worktrees/milotic-launcher".into(),
                badge: "WORKTREE".into(),
                group: "sets".into(),
                icon: PanelIcon::GitBranch,
                is_active: false,
                live: false,
            },
            CardItem {
                id: "ov-bonsly".into(),
                title: "bonsly · gardevoir".into(),
                subtitle: "Configuration NixOS, Home Manager et écrans Hyprland".into(),
                meta: "~/monzey/bonsly".into(),
                badge: "SET".into(),
                group: "sets".into(),
                icon: PanelIcon::Layers,
                is_active: false,
                live: false,
            },
            CardItem {
                id: "ov-openvide".into(),
                title: "openvide · ipc-daemon".into(),
                subtitle: "Orchestration des sets bureau et handoff agents".into(),
                meta: "~/monzey/openvide".into(),
                badge: "SET".into(),
                group: "sets".into(),
                icon: PanelIcon::Box,
                is_active: false,
                live: false,
            },
            CardItem {
                id: "ov-smeargle".into(),
                title: "smeargle · wgsl-capture".into(),
                subtitle: "CLI de maquettage visuel et capture Chromium WebGPU".into(),
                meta: "~/monzey/smeargle".into(),
                badge: "WORKTREE".into(),
                group: "sets".into(),
                icon: PanelIcon::FlaskConical,
                is_active: false,
                live: false,
            },
            CardItem {
                id: "ov-milotic-focus".into(),
                title: "milotic · fix/hyprland-focus".into(),
                subtitle: "Restitution clavier et synchronisation espace actif".into(),
                meta: "~/monzey/worktrees/milotic-focus".into(),
                badge: "WORKTREE".into(),
                group: "sets".into(),
                icon: PanelIcon::GitBranch,
                is_active: false,
                live: false,
            },
            CardItem {
                id: "ov-bonsly-muk".into(),
                title: "bonsly · muk-dev".into(),
                subtitle: "Profil poste développement Intel · devenv & outils".into(),
                meta: "~/monzey/worktrees/bonsly-muk".into(),
                badge: "SET".into(),
                group: "sets".into(),
                icon: PanelIcon::Cpu,
                is_active: false,
                live: false,
            },
            CardItem {
                id: "ov-notes".into(),
                title: "notes · architecture".into(),
                subtitle: "Cahier de design système et tokens Ondée".into(),
                meta: "~/monzey/notes".into(),
                badge: "SET".into(),
                group: "sets".into(),
                icon: PanelIcon::BookOpen,
                is_active: false,
                live: false,
            },
        ],
    }
}

fn save_png(dir: &std::path::Path, filename: &str, shot: &iced::window::Screenshot) {
    let mut png = png::Encoder::new(
        std::fs::File::create(dir.join(filename)).unwrap(),
        shot.size.width,
        shot.size.height,
    );
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()
        .unwrap()
        .write_image_data(&shot.rgba)
        .unwrap();
}

#[test]
fn launcher_candidates_1920() {
    if support::isolated("launcher_candidates_1920") {
        return;
    }
    let design = Design::brand().unwrap();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/visual-candidates");
    std::fs::create_dir_all(&dir).unwrap();

    // 1. Lanceur initial
    let mut initial = CardPanelState::new(apps_fixture());
    initial.motion.set_settled_for_snapshot();

    // 2. Scroll vertical anticipé (sélection sur Chromium 7/12)
    let mut scrolled = CardPanelState::new(apps_fixture());
    scrolled.motion.set_settled_for_snapshot();
    scrolled.selected = 6;
    scrolled.ensure_look_ahead_scroll(860.0);

    // 3. Recherche active (« kit »)
    let mut search = CardPanelState::new(apps_fixture());
    search.motion.set_settled_for_snapshot();
    search.set_query("kit".into(), true);

    // 4. État vide (« zzzz »)
    let mut empty = CardPanelState::new(apps_fixture());
    empty.motion.set_settled_for_snapshot();
    empty.set_query("zzzz".into(), true);

    // 5. Exemple de panneau générique (données fictives type Openvide)
    let mut generic = CardPanelState::new(generic_panel_fixture());
    generic.motion.set_settled_for_snapshot();
    generic.selected = 1;
    generic.toast =
        Some("Ouvrir : milotic · feat/launcher · ~/monzey/worktrees/milotic-launcher".into());

    for (name, state) in [
        ("launcher-initial-1920.png", &initial),
        ("launcher-scroll-anticipe-1920.png", &scrolled),
        ("launcher-recherche-active-1920.png", &search),
        ("launcher-aucun-resultat-1920.png", &empty),
        ("launcher-panel-generique-1920.png", &generic),
    ] {
        let shot = support::render(card_panel::view(state, &design), 1920.0, 1080.0, 1.0, None);
        assert_eq!(shot.size, iced::Size::new(1920, 1080));
        save_png(&dir, name, &shot);
    }
}

fn save_crop_zoom(
    dir: &std::path::Path,
    filename: &str,
    shot: &iced::window::Screenshot,
    rect: (u32, u32, u32, u32),
    zoom: u32,
) {
    let (x0, y0, w, h) = rect;
    let out_w = w * zoom;
    let out_h = h * zoom;
    let mut rgba = vec![0u8; (out_w * out_h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let src = (((y0 + y) * shot.size.width + (x0 + x)) * 4) as usize;
            let px = &shot.rgba[src..src + 4];
            for zy in 0..zoom {
                for zx in 0..zoom {
                    let dst = (((y * zoom + zy) * out_w + (x * zoom + zx)) * 4) as usize;
                    rgba[dst..dst + 4].copy_from_slice(px);
                }
            }
        }
    }
    let mut png = png::Encoder::new(
        std::fs::File::create(dir.join(filename)).unwrap(),
        out_w,
        out_h,
    );
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header().unwrap().write_image_data(&rgba).unwrap();
}

#[test]
#[ignore = "requires a Vulkan adapter (software is sufficient)"]
fn wgpu_sdf_candidates_1920() {
    use greninja::{
        Edge, Event, Output, ShellState, Snapshot, Window, Workspace, clock::Clock, panel,
        system::SystemMetrics,
    };
    if support::isolated_backend("wgpu_sdf_candidates_1920", "wgpu") {
        return;
    }
    let mut design = Design::brand().unwrap();
    design.gpu_aa = true;
    design.reduced = true;

    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/visual-candidates");
    std::fs::create_dir_all(&dir).unwrap();

    // 1. Espaces (wgpu SDF + GPU cast.png)
    let mut state = ShellState::default();
    state.apply(
        Event::Outputs(vec![Output {
            key: 1,
            name: "DP-1".into(),
            scale: 1,
        }]),
        40,
    );
    let mut snapshot = Snapshot {
        generation: 1,
        active: [("DP-1".into(), 2.into())].into(),
        ..Default::default()
    };
    for (index, (name, titles)) in [
        ("Web", vec!["Firefox", "Documentation Rust"]),
        ("Greninja", vec!["Neovide · plate.wgsl", "Kitty / nnn"]),
        ("Test", vec!["Chromium · DevTools"]),
        ("Conf", vec!["ChatGPT", "Notes"]),
        ("Agent", vec!["Codex · Kitty"]),
    ]
    .into_iter()
    .enumerate()
    {
        let id = (index as i64 + 1).into();
        snapshot.workspaces.push(Workspace {
            id,
            name: name.into(),
            output: "DP-1".into(),
        });
        for title in titles {
            snapshot.windows.push(Window {
                workspace: (index as i64 + 1).into(),
                title: title.into(),
                class: String::new(),
            });
        }
    }
    state.apply(Event::Snapshot(snapshot), 40);
    state.focused_workspace = Some((1, 4.into()));
    state.panel = Some((1, Edge::Left));
    let spaces_shot = support::render(
        panel::animated_spaces(&state, 1, &design, &panel::Motion::default()),
        1920.0,
        1080.0,
        1.0,
        None,
    );
    save_png(&dir, "wgpu-spaces-1920.png", &spaces_shot);
    save_crop_zoom(
        &dir,
        "wgpu-spaces-diag-zoom.png",
        &spaces_shot,
        (1020, 290, 220, 140),
        4,
    );

    // 2. Système (wgpu SDF)
    let clock = Clock {
        label: "23:24".into(),
        date: "Jeudi 24 décembre 2026".into(),
    };
    let metrics = SystemMetrics::realistic_fixture();
    let sys_shot = support::render(
        panel::animated_system(
            "GARDEVOIR",
            &clock,
            &design,
            &metrics,
            None,
            None,
            &panel::Motion::default(),
        ),
        1920.0,
        1080.0,
        1.0,
        None,
    );
    save_png(&dir, "wgpu-system-1920.png", &sys_shot);

    // 3. Launcher (wgpu SDF)
    let mut initial = CardPanelState::new(apps_fixture());
    initial.motion.set_settled_for_snapshot();
    let launcher_shot = support::render(
        card_panel::view(&initial, &design),
        1920.0,
        1080.0,
        1.0,
        None,
    );
    save_png(&dir, "wgpu-launcher-1920.png", &launcher_shot);
    save_crop_zoom(
        &dir,
        "wgpu-launcher-diag-zoom.png",
        &launcher_shot,
        (980, 210, 220, 110),
        4,
    );
}
