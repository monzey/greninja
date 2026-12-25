//! Indexation des applications `.desktop`, combinaison avec les espaces/fenêtres Hyprland,
//! exécution détachée injectable et configuration générique `~/.config/greninja/panels.json`.
use crate::{
    Snapshot, WorkspaceId,
    card_panel::{CardItem, CardPanelSpec, PanelIcon, TabSpec},
};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// Application indexée depuis un fichier `.desktop`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopApp {
    pub desktop_id: String,
    pub name: String,
    pub comment: String,
    pub exec_display: String,
    pub exec_argv: Vec<String>,
    pub category_badge: String,
    pub icon: PanelIcon,
    pub terminal: bool,
}

/// Action résolue lors de la validation (`Entrée` ou clic) dans le lanceur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LauncherAction {
    LaunchApp {
        desktop_id: String,
        argv: Vec<String>,
        terminal: bool,
    },
    FocusWorkspace {
        workspace: WorkspaceId,
        output: String,
    },
}

/// Exécuteur injectable pour le lancement détaché d'applications (mockable en test).
pub trait AppRunner: Send + Sync {
    fn launch(&self, argv: &[String], terminal: bool) -> Result<(), String>;
}

/// Exécuteur réel : lance l'application en processus détaché sans hériter des descripteurs.
pub struct LiveAppRunner;

impl AppRunner for LiveAppRunner {
    fn launch(&self, argv: &[String], terminal: bool) -> Result<(), String> {
        let Some((program, args)) = argv.split_first() else {
            return Err("Commande d'application vide".into());
        };
        let mut cmd = if terminal {
            let term = std::env::var("TERMINAL").unwrap_or_else(|_| "kitty".into());
            let mut c = Command::new(term);
            c.arg("-e").arg(program).args(args);
            c
        } else {
            let mut c = Command::new(program);
            c.args(args);
            c
        };
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            // SAFETY: setsid() is async-signal-safe and detaches the child session.
            unsafe {
                cmd.pre_exec(|| {
                    let _ = libc_setsid();
                    Ok(())
                });
            }
        }
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("Échec du lancement de {program} : {e}"))
    }
}

#[cfg(unix)]
unsafe fn libc_setsid() -> i32 {
    unsafe extern "C" {
        fn setsid() -> i32;
    }
    unsafe { setsid() }
}

/// Parse le contenu d'un fichier `.desktop` selon la spécification Freedesktop.
pub fn parse_desktop_entry(desktop_id: &str, content: &str) -> Option<DesktopApp> {
    let mut in_entry = false;
    let mut entry_type = None;
    let mut name = None;
    let mut comment = None;
    let mut generic_name = None;
    let mut exec = None;
    let mut icon = None;
    let mut categories = None;
    let mut no_display = false;
    let mut hidden = false;
    let mut terminal = false;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();
        match key {
            "Type" => entry_type = Some(val.to_owned()),
            "Name" => name = Some(val.to_owned()),
            "Comment" => comment = Some(val.to_owned()),
            "GenericName" => generic_name = Some(val.to_owned()),
            "Exec" => exec = Some(val.to_owned()),
            "Icon" => icon = Some(val.to_owned()),
            "Categories" => categories = Some(val.to_owned()),
            "NoDisplay" => no_display = val.eq_ignore_ascii_case("true"),
            "Hidden" => hidden = val.eq_ignore_ascii_case("true"),
            "Terminal" => terminal = val.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }

    if no_display || hidden || entry_type.as_deref() != Some("Application") {
        return None;
    }
    let name = name.filter(|s| !s.is_empty())?;
    let raw_exec = exec.filter(|s| !s.is_empty())?;
    let exec_argv = parse_exec_argv(&raw_exec);
    if exec_argv.is_empty() {
        return None;
    }
    let exec_display = exec_argv.join(" ");
    let subtitle = comment
        .or(generic_name)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| exec_display.clone());
    let (badge, mapped_icon) = classify_app(
        &name,
        categories.as_deref().unwrap_or(""),
        icon.as_deref().unwrap_or(""),
    );

    Some(DesktopApp {
        desktop_id: desktop_id.to_owned(),
        name,
        comment: subtitle,
        exec_display,
        exec_argv,
        category_badge: badge.into(),
        icon: mapped_icon,
        terminal,
    })
}

/// Découpe une ligne `Exec=` en arguments en retirant les field codes Freedesktop (`%f`, `%U`, etc.).
pub fn parse_exec_argv(exec: &str) -> Vec<String> {
    let mut raw_tokens = Vec::new();
    let mut current = String::new();
    let mut in_double = false;
    let mut in_single = false;
    let mut chars = exec.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '\\' if in_double => {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            '"' if !in_single => in_double = !in_double,
            '\'' if !in_double => in_single = !in_single,
            c if c.is_whitespace() && !in_double && !in_single => {
                if !current.is_empty() {
                    raw_tokens.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        raw_tokens.push(current);
    }

    let mut result = Vec::new();
    for token in raw_tokens {
        if is_field_code(&token) {
            continue;
        }
        let cleaned = strip_inline_field_codes(&token);
        if !cleaned.is_empty() {
            result.push(cleaned);
        }
    }
    result
}

fn is_field_code(token: &str) -> bool {
    matches!(
        token,
        "%f" | "%F" | "%u" | "%U" | "%d" | "%D" | "%n" | "%N" | "%i" | "%c" | "%k" | "%v" | "%m"
    )
}

fn strip_inline_field_codes(token: &str) -> String {
    let mut out = String::with_capacity(token.len());
    let mut chars = token.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '%'
            && let Some(&next) = chars.peek()
        {
            if next == '%' {
                chars.next();
                out.push('%');
                continue;
            }
            if matches!(
                next,
                'f' | 'F' | 'u' | 'U' | 'd' | 'D' | 'n' | 'N' | 'i' | 'c' | 'k' | 'v' | 'm'
            ) {
                chars.next();
                continue;
            }
        }
        out.push(ch);
    }
    out
}

fn classify_app(name: &str, categories: &str, icon: &str) -> (&'static str, PanelIcon) {
    let lower_name = name.to_lowercase();
    let lower_cat = categories.to_lowercase();
    let lower_icon = icon.to_lowercase();

    if lower_cat.contains("webbrowser")
        || lower_name.contains("firefox")
        || lower_name.contains("brave")
        || lower_name.contains("zen")
    {
        return ("WEB", PanelIcon::Globe);
    }
    if lower_name.contains("chromium") || lower_name.contains("chrome") {
        return ("WEB", PanelIcon::FlaskConical);
    }
    if lower_cat.contains("terminalemulator")
        || lower_name.contains("kitty")
        || lower_name.contains("alacritty")
        || lower_name.contains("foot")
        || lower_icon.contains("terminal")
    {
        return ("OUTILS", PanelIcon::Terminal);
    }
    if lower_cat.contains("development")
        || lower_cat.contains("ide")
        || lower_name.contains("neovide")
        || lower_name.contains("code")
    {
        return ("DÉV", PanelIcon::CodeXml);
    }
    if lower_cat.contains("filemanager") || lower_name.contains("fichiers") {
        return ("OUTILS", PanelIcon::Folder);
    }
    if lower_cat.contains("audiovideo")
        || lower_cat.contains("audio")
        || lower_cat.contains("music")
    {
        return ("MÉDIA", PanelIcon::Music);
    }
    if lower_cat.contains("graphics")
        || lower_cat.contains("photography")
        || lower_name.contains("loupe")
    {
        return ("MÉDIA", PanelIcon::Image);
    }
    if lower_cat.contains("office")
        || lower_name.contains("obsidian")
        || lower_name.contains("notes")
    {
        return ("NOTES", PanelIcon::BookOpen);
    }
    if lower_cat.contains("chat")
        || lower_cat.contains("instantmessaging")
        || lower_cat.contains("email")
    {
        return ("COMM", PanelIcon::MessagesSquare);
    }
    if lower_cat.contains("monitor") || lower_name.contains("btop") || lower_name.contains("htop") {
        return ("SYSTÈME", PanelIcon::Cpu);
    }
    if lower_cat.contains("settings") || lower_cat.contains("system") {
        return ("SYSTÈME", PanelIcon::SlidersHorizontal);
    }
    ("OUTILS", PanelIcon::Box)
}

/// Retourne les répertoires XDG `applications` par ordre de priorité décroissante
/// (`~/.local/share/applications` puis `XDG_DATA_DIRS`).
pub fn xdg_application_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(data_home) = std::env::var_os("XDG_DATA_HOME").filter(|s| !s.is_empty()) {
        dirs.push(PathBuf::from(data_home).join("applications"));
    } else if let Some(home) = std::env::var_os("HOME").filter(|s| !s.is_empty()) {
        dirs.push(PathBuf::from(home).join(".local/share/applications"));
    }
    let data_dirs = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    for entry in data_dirs.split(':').filter(|s| !s.is_empty()) {
        dirs.push(PathBuf::from(entry).join("applications"));
    }
    dirs
}

/// Indexe les fichiers `.desktop` depuis les répertoires fournis (priorité dans l'ordre).
pub fn index_applications_from_dirs(dirs: &[PathBuf]) -> Vec<DesktopApp> {
    let mut by_id: BTreeMap<String, DesktopApp> = BTreeMap::new();
    for root in dirs {
        if !root.is_dir() {
            continue;
        }
        collect_desktop_files(root, root, &mut by_id);
    }
    let mut apps: Vec<DesktopApp> = by_id.into_values().collect();
    apps.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.desktop_id.cmp(&b.desktop_id))
    });
    apps
}

fn collect_desktop_files(root: &Path, dir: &Path, by_id: &mut BTreeMap<String, DesktopApp>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_desktop_files(root, &path, by_id);
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
            continue;
        }
        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        let desktop_id = rel.to_string_lossy().replace('/', "-");
        if by_id.contains_key(&desktop_id) {
            continue;
        }
        if let Ok(content) = fs::read_to_string(&path)
            && let Some(app) = parse_desktop_entry(&desktop_id, &content)
        {
            by_id.insert(desktop_id, app);
        }
    }
}

pub fn index_applications() -> Vec<DesktopApp> {
    index_applications_from_dirs(&xdg_application_dirs())
}

/// Index du lanceur associant chaque item affiché dans `CardPanel` à son action concrète.
#[derive(Debug, Clone, Default)]
pub struct LauncherIndex {
    pub apps: Vec<DesktopApp>,
    actions: BTreeMap<String, LauncherAction>,
}

impl LauncherIndex {
    pub fn build(
        host_label: &str,
        apps: Vec<DesktopApp>,
        snapshot: &Snapshot,
    ) -> (Self, CardPanelSpec) {
        let mut actions = BTreeMap::new();
        let mut items = Vec::new();

        for app in &apps {
            let item_id = format!("app:{}", app.desktop_id);
            actions.insert(
                item_id.clone(),
                LauncherAction::LaunchApp {
                    desktop_id: app.desktop_id.clone(),
                    argv: app.exec_argv.clone(),
                    terminal: app.terminal,
                },
            );
            items.push(CardItem {
                id: item_id,
                title: app.name.clone(),
                subtitle: app.comment.clone(),
                badge: app.category_badge.clone(),
                group: "apps".into(),
                icon: app.icon,
                meta: app.exec_display.clone(),
                is_active: false,
                live: false,
            });
        }

        let mut has_hyprland_items = false;

        for ws in &snapshot.workspaces {
            has_hyprland_items = true;
            let is_active = snapshot.active.get(&ws.output) == Some(&ws.id);
            let win_count = snapshot
                .windows
                .iter()
                .filter(|w| w.workspace == ws.id)
                .count();
            let item_id = format!("ws:{}:{}", ws.output, ws.id);
            actions.insert(
                item_id.clone(),
                LauncherAction::FocusWorkspace {
                    workspace: ws.id.clone(),
                    output: ws.output.clone(),
                },
            );
            items.push(CardItem {
                id: item_id,
                title: format!("Espace {}", ws.name),
                subtitle: if win_count == 0 {
                    format!("Sortie {} · aucune fenêtre", ws.output)
                } else if win_count == 1 {
                    format!("Sortie {} · 1 fenêtre active", ws.output)
                } else {
                    format!("Sortie {} · {win_count} fenêtres actives", ws.output)
                },
                badge: if is_active {
                    "ACTIF".into()
                } else {
                    "ESPACE".into()
                },
                group: "workspaces".into(),
                icon: PanelIcon::Layers,
                meta: {
                    let raw = ws.id.to_string();
                    let label = raw.strip_prefix("name:").unwrap_or(&raw);
                    format!("{} · #{label}", ws.output)
                },
                is_active,
                live: is_active,
            });
        }

        for (idx, win) in snapshot.windows.iter().enumerate() {
            let Some(ws) = snapshot.workspaces.iter().find(|w| w.id == win.workspace) else {
                continue;
            };
            has_hyprland_items = true;
            let is_active = snapshot.active.get(&ws.output) == Some(&ws.id);
            let item_id = format!("win:{}:{idx}", ws.id);
            actions.insert(
                item_id.clone(),
                LauncherAction::FocusWorkspace {
                    workspace: ws.id.clone(),
                    output: ws.output.clone(),
                },
            );
            let title = if win.title.is_empty() {
                win.class.clone()
            } else {
                win.title.clone()
            };
            items.push(CardItem {
                id: item_id,
                title,
                subtitle: format!("Espace {} · {}", ws.name, ws.output),
                badge: "FENÊTRE".into(),
                group: "workspaces".into(),
                icon: PanelIcon::AppWindow,
                meta: win.class.clone(),
                is_active,
                live: is_active,
            });
        }

        let tabs = if has_hyprland_items {
            vec![
                TabSpec {
                    id: "all".into(),
                    label: "Tout".into(),
                },
                TabSpec {
                    id: "apps".into(),
                    label: "Applications".into(),
                },
                TabSpec {
                    id: "workspaces".into(),
                    label: "Espaces & Fenêtres".into(),
                },
            ]
        } else {
            Vec::new()
        };

        let spec = CardPanelSpec {
            id: "launcher".into(),
            host_label: host_label.to_owned(),
            eyebrow: "LANCEUR D'APPLICATIONS".into(),
            title_main: "Applications".into(),
            title_accent: "& Lanceur".into(),
            placeholder: "Rechercher une application…".into(),
            unit_singular: "application".into(),
            unit_plural: "applications".into(),
            cta_label: "Lancer".into(),
            cta_busy: "Lancement…".into(),
            empty_title: "Aucun résultat".into(),
            empty_message: Some("Aucune application ou fenêtre disponible.".into()),
            allow_custom_input: false,
            tabs,
            items,
        };

        (Self { apps, actions }, spec)
    }

    pub fn resolve(&self, item_id: &str) -> Option<&LauncherAction> {
        self.actions.get(item_id)
    }
}

// ============================================================================
// PANNEAUX EXTERNES CONFIGURABLES (`~/.config/greninja/panels.json`)
// ============================================================================

/// Entrée déclarative de `~/.config/greninja/panels.json` (aucun outil codé en dur).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalPanelConfig {
    pub id: String,
    pub label: String,
    pub icon: PanelIcon,
    pub command: Vec<String>,
}

pub fn default_panels_config_path() -> Option<PathBuf> {
    if let Some(cfg) = std::env::var_os("XDG_CONFIG_HOME").filter(|s| !s.is_empty()) {
        return Some(PathBuf::from(cfg).join("greninja/panels.json"));
    }
    std::env::var_os("HOME")
        .filter(|s| !s.is_empty())
        .map(|home| PathBuf::from(home).join(".config/greninja/panels.json"))
}

pub fn parse_panels_config(bytes: &[u8]) -> Result<Vec<ExternalPanelConfig>, String> {
    let value: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let array = value
        .as_array()
        .or_else(|| value.get("panels").and_then(Value::as_array))
        .ok_or_else(|| "Tableau JSON attendu dans panels.json".to_string())?;

    let mut panels = Vec::with_capacity(array.len());
    for entry in array {
        let id = entry
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Entrée panels.json sans `id`".to_string())?;
        let label = entry
            .get("label")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("Entrée `{id}` sans `label`"))?;
        let icon = entry
            .get("icon")
            .and_then(Value::as_str)
            .map(PanelIcon::from_name)
            .unwrap_or(PanelIcon::Box);
        let command = match entry.get("command") {
            Some(Value::Array(arr)) => arr
                .iter()
                .map(|v| {
                    v.as_str()
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .ok_or_else(|| format!("Argument de commande invalide dans `{id}`"))
                })
                .collect::<Result<Vec<_>, _>>()?,
            Some(Value::String(s)) => parse_exec_argv(s),
            _ => return Err(format!("Entrée `{id}` sans `command`")),
        };
        if command.is_empty() {
            return Err(format!("Commande vide pour `{id}`"));
        }
        panels.push(ExternalPanelConfig {
            id: id.to_owned(),
            label: label.to_owned(),
            icon,
            command,
        });
    }
    Ok(panels)
}

/// Charge `panels.json`. Retourne une liste vide si le fichier n'existe pas.
pub fn load_panels_config(path: &Path) -> Result<Vec<ExternalPanelConfig>, String> {
    match fs::read(path) {
        Ok(bytes) => parse_panels_config(&bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    }
}

/// Fallback propre lorsqu'aucun panneau externe n'est configuré dans `panels.json`.
pub fn empty_external_panel_spec(host_label: &str) -> CardPanelSpec {
    CardPanelSpec {
        id: "external-empty".into(),
        host_label: host_label.to_owned(),
        eyebrow: "PANEL GÉNÉRIQUE EXTERNE".into(),
        title_main: "Panneau".into(),
        title_accent: "Externe".into(),
        placeholder: "Rechercher…".into(),
        unit_singular: "élément".into(),
        unit_plural: "éléments".into(),
        cta_label: "Ouvrir".into(),
        cta_busy: "Ouverture…".into(),
        empty_title: "Aucun panneau configuré".into(),
        empty_message: Some(
            "Ajoutez une entrée dans ~/.config/greninja/panels.json ou lancez `greninja picker`."
                .into(),
        ),
        allow_custom_input: false,
        tabs: Vec::new(),
        items: Vec::new(),
    }
}

/// Exécuteur injectable pour alimenter et valider un panneau externe (`panels.json`).
pub trait ExternalPanelRunner: Send + Sync {
    fn fetch_spec(
        &self,
        config: &ExternalPanelConfig,
        host_label: &str,
    ) -> Result<CardPanelSpec, String>;
    fn activate(&self, config: &ExternalPanelConfig, selected_id: &str) -> Result<(), String>;
}

pub struct LiveExternalPanelRunner;

impl ExternalPanelRunner for LiveExternalPanelRunner {
    fn fetch_spec(
        &self,
        config: &ExternalPanelConfig,
        host_label: &str,
    ) -> Result<CardPanelSpec, String> {
        let Some((program, args)) = config.command.split_first() else {
            return Err("Commande de panneau externe vide".into());
        };
        let output = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("Échec d'exécution de {program} : {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "{program} a échoué (code {:?})",
                output.status.code()
            ));
        }
        let mut spec = CardPanelSpec::from_json(&output.stdout)?;
        if spec.host_label == "GRENINJA" {
            spec.host_label = host_label.to_owned();
        }
        Ok(spec)
    }

    fn activate(&self, config: &ExternalPanelConfig, selected_id: &str) -> Result<(), String> {
        let Some((program, args)) = config.command.split_first() else {
            return Err("Commande de panneau externe vide".into());
        };
        let mut cmd = Command::new(program);
        cmd.args(args)
            .arg("--select")
            .arg(selected_id)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("Échec de validation sur {program} : {e}"))
    }
}
