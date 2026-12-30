//! Collecte temps réel des métriques système, audio PipeWire et actions de session.
//!
//! La collecte n'est exécutée que lorsque le panneau Système (`Edge::Top`) est ouvert.
//! Toutes les commandes externes (audio et session) passent par [`SystemExecutor`]
//! afin qu'aucun test ne puisse modifier l'état de l'hôte.

use std::{
    collections::VecDeque,
    fs,
    path::Path,
    process::Command,
    sync::Mutex,
    time::{Duration, Instant},
};
use sysinfo::{Components, System};

/// Intervalle minimal entre deux appels externes `nvidia-smi` (évite les micro-blocages pilote).
const NVIDIA_PROBE_INTERVAL: Duration = Duration::from_secs(3);
/// Intervalle minimal entre deux appels externes `nmcli` pour l'état réseau.
const NETWORK_PROBE_INTERVAL: Duration = Duration::from_secs(5);
/// Intervalle minimal entre deux lectures de la table des disques montés.
const DISK_PROBE_INTERVAL: Duration = Duration::from_secs(5);

/// Nombre d'échantillons conservés dans l'historique des graphes.
pub const HISTORY_LEN: usize = 44;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionAction {
    Lock,
    Reboot,
    PowerOff,
}

impl SessionAction {
    pub fn control_id(self) -> &'static str {
        match self {
            Self::Lock => "session-lock",
            Self::Reboot => "session-reboot",
            Self::PowerOff => "session-poweroff",
        }
    }

    pub fn requires_confirmation(self) -> bool {
        true
    }

    pub fn confirm_prompt(self) -> &'static str {
        match self {
            Self::Lock => "Verrouiller la session ?",
            Self::Reboot => "Confirmer le redémarrage ?",
            Self::PowerOff => "Confirmer l’extinction ?",
        }
    }

    pub fn command_spec(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Lock => ("greninja", &["lock"]),
            Self::Reboot => ("systemctl", &["reboot"]),
            Self::PowerOff => ("systemctl", &["poweroff"]),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CpuSnapshot {
    pub percent: f32,
    pub freq_ghz: Option<f32>,
    pub temp_c: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RamSnapshot {
    pub percent: f32,
    pub used_gib: f32,
    pub total_gib: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GpuSnapshot {
    pub percent: f32,
    pub vram_used_gib: Option<f32>,
    pub vram_total_gib: Option<f32>,
    pub temp_c: Option<f32>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkState {
    pub connected: bool,
    pub detail: String,
}

impl Default for LinkState {
    fn default() -> Self {
        Self {
            connected: false,
            detail: "Déconnecté".into(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NetworkSnapshot {
    pub ethernet: LinkState,
    pub wifi: LinkState,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioSnapshot {
    pub available: bool,
    pub volume: u8,
    pub muted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskStatus {
    System,
    Healthy,
    Warning,
    Critical,
    Standby,
}

impl DiskStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "SYSTÈME",
            Self::Healthy => "SAIN",
            Self::Warning => "ATTENTION",
            Self::Critical => "CRITIQUE",
            Self::Standby => "EN VEILLE",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiskSnapshot {
    pub mount: String,
    pub label: String,
    pub filesystem: String,
    pub device: String,
    pub used_bytes: u64,
    pub total_bytes: u64,
    pub percent: f32,
    pub primary: bool,
    pub mounted: bool,
}

impl DiskSnapshot {
    pub fn status(&self) -> DiskStatus {
        if !self.mounted {
            DiskStatus::Standby
        } else if self.primary {
            DiskStatus::System
        } else if self.percent >= 90.0 {
            DiskStatus::Critical
        } else if self.percent >= 75.0 {
            DiskStatus::Warning
        } else {
            DiskStatus::Healthy
        }
    }

    pub fn filled_segments(&self, total: u8) -> u8 {
        if !self.mounted {
            return 0;
        }
        ((self.percent.clamp(0.0, 100.0) / 100.0) * f32::from(total))
            .round()
            .clamp(0.0, f32::from(total)) as u8
    }

    pub fn summary_line(&self) -> String {
        if !self.mounted {
            return "Cliquer pour monter".into();
        }
        let free = self.total_bytes.saturating_sub(self.used_bytes);
        format!(
            "{} / {} · {} libres",
            format_storage_fr(self.used_bytes, false),
            format_storage_fr(self.total_bytes, true),
            format_storage_fr(free, false),
        )
    }

    pub fn fs_line(&self) -> String {
        if self.device.is_empty() {
            self.filesystem.clone()
        } else {
            format!("{} · {}", self.filesystem, self.device)
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MetricsSample {
    pub cpu: Option<CpuSnapshot>,
    pub ram: Option<RamSnapshot>,
    pub gpu: Option<GpuSnapshot>,
    pub disks: Vec<DiskSnapshot>,
    pub uptime: Option<String>,
    pub network: NetworkSnapshot,
    pub audio: AudioSnapshot,
}

/// État affiché dans le panneau Système, avec historique court par métrique.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SystemMetrics {
    pub cpu: Option<CpuSnapshot>,
    pub ram: Option<RamSnapshot>,
    pub gpu: Option<GpuSnapshot>,
    pub disks: Vec<DiskSnapshot>,
    pub uptime: Option<String>,
    pub network: NetworkSnapshot,
    pub audio: AudioSnapshot,
    pub cpu_history: VecDeque<f32>,
    pub ram_history: VecDeque<f32>,
    pub gpu_history: VecDeque<f32>,
}

impl SystemMetrics {
    pub fn push(&mut self, sample: MetricsSample) {
        let _ = self.push_tracked(sample);
    }

    /// Met à jour les métriques et renvoie pour `[CPU, RAM, GPU]` la valeur précédente
    /// ainsi que l'échantillon éventuellement évincé à gauche lorsque l'historique était plein.
    pub fn push_tracked(&mut self, sample: MetricsSample) -> [Option<(f32, Option<f32>)>; 3] {
        let track = |history: &mut VecDeque<f32>, next: Option<f32>| {
            let next = next?;
            let prev = history.back().copied();
            let dropped = (history.len() >= HISTORY_LEN)
                .then(|| history.front().copied())
                .flatten();
            push_history(history, next);
            prev.map(|p| (p, dropped))
        };
        let updates = [
            track(
                &mut self.cpu_history,
                sample.cpu.as_ref().map(|c| c.percent),
            ),
            track(
                &mut self.ram_history,
                sample.ram.as_ref().map(|r| r.percent),
            ),
            track(
                &mut self.gpu_history,
                sample.gpu.as_ref().map(|g| g.percent),
            ),
        ];
        self.cpu = sample.cpu;
        self.ram = sample.ram;
        self.gpu = sample.gpu;
        if !sample.disks.is_empty() {
            self.disks = sample.disks;
        }
        if sample.uptime.is_some() {
            self.uptime = sample.uptime;
        }
        self.network = sample.network;
        self.audio = sample.audio;
        updates
    }

    pub fn cpu_subtitle(&self) -> String {
        let Some(cpu) = &self.cpu else {
            return "indisponible".into();
        };
        match (cpu.freq_ghz, cpu.temp_c) {
            (Some(ghz), Some(temp)) => {
                format!(
                    "{} GHz   /   {} °C",
                    format_fr_decimal(ghz),
                    temp.round() as i32
                )
            }
            (Some(ghz), None) => format!("{} GHz", format_fr_decimal(ghz)),
            (None, Some(temp)) => format!("{} °C", temp.round() as i32),
            (None, None) => "CPU actif".into(),
        }
    }

    pub fn ram_subtitle(&self) -> String {
        let Some(ram) = &self.ram else {
            return "indisponible".into();
        };
        format!(
            "{} Go   /   {} Go",
            format_fr_decimal(ram.used_gib),
            format_fr_total_gib(ram.total_gib)
        )
    }

    pub fn gpu_subtitle(&self) -> String {
        let Some(gpu) = &self.gpu else {
            return "indisponible".into();
        };
        match (gpu.vram_used_gib, gpu.vram_total_gib, gpu.temp_c) {
            (Some(used), Some(total), Some(temp)) => format!(
                "VRAM  {} / {} Go · {} °C",
                format_fr_decimal(used),
                format_fr_total_gib(total),
                temp.round() as i32
            ),
            (Some(used), Some(total), None) => format!(
                "VRAM  {} / {} Go",
                format_fr_decimal(used),
                format_fr_total_gib(total)
            ),
            (_, _, Some(temp)) => match &gpu.detail {
                Some(detail) => format!("{detail} · {} °C", temp.round() as i32),
                None => format!("{} °C", temp.round() as i32),
            },
            _ => gpu.detail.clone().unwrap_or_else(|| "GPU actif".into()),
        }
    }

    /// Jeu de données réaliste pour les tests hors écran et captures candidates.
    pub fn realistic_fixture() -> Self {
        let mut metrics = Self::default();
        let cpu_series = [
            32., 25., 26., 56., 27., 36., 38., 39., 29., 38., 33., 38., 19., 35., 17., 27., 35.,
            24., 9., 12., 7., 21., 17., 12., 14., 15., 20., 29., 29., 53., 26., 43., 46., 42., 41.,
            42., 26., 31., 21., 32., 25., 23., 28., 26.,
        ];
        let ram_series = [
            44., 43., 44., 45., 45., 43., 45., 41., 42., 40., 41., 43., 39., 42., 42., 41., 38.,
            40., 41., 39., 40., 40., 43., 44., 45., 44., 44., 42., 44., 45., 45., 42., 41., 41.,
            44., 41., 41., 41., 42., 39., 41., 44., 44., 42.,
        ];
        let gpu_series = [
            80., 74., 82., 82., 72., 62., 59., 59., 52., 57., 46., 44., 47., 47., 63., 58., 80.,
            69., 61., 79., 72., 76., 79., 84., 86., 75., 86., 77., 72., 96., 77., 73., 60., 68.,
            63., 64., 58., 62., 53., 58., 62., 74., 73., 67.,
        ];
        metrics.cpu_history = cpu_series.into_iter().collect();
        metrics.ram_history = ram_series.into_iter().collect();
        metrics.gpu_history = gpu_series.into_iter().collect();
        metrics.cpu = Some(CpuSnapshot {
            percent: 26.,
            freq_ghz: Some(4.2),
            temp_c: Some(54.),
        });
        metrics.ram = Some(RamSnapshot {
            percent: 42.,
            used_gib: 13.4,
            total_gib: 32.0,
        });
        metrics.gpu = Some(GpuSnapshot {
            percent: 67.,
            vram_used_gib: Some(6.1),
            vram_total_gib: Some(12.0),
            temp_c: Some(58.),
            detail: None,
        });
        metrics.network = NetworkSnapshot {
            ethernet: LinkState {
                connected: true,
                detail: "Connecté · 1 Gbit/s".into(),
            },
            wifi: LinkState {
                connected: false,
                detail: "Déconnecté".into(),
            },
        };
        metrics.audio = AudioSnapshot {
            available: true,
            volume: 64,
            muted: false,
        };
        const GB: u64 = 1_000_000_000;
        const TB: u64 = 1_000_000_000_000;
        metrics.uptime = Some("UP 04h 18m".into());
        metrics.disks = vec![
            DiskSnapshot {
                mount: "/".into(),
                label: "NVMe Système".into(),
                filesystem: "ext4".into(),
                device: "nvme0n1p2".into(),
                used_bytes: 342 * GB,
                total_bytes: 500 * GB,
                percent: 68.0,
                primary: true,
                mounted: true,
            },
            DiskSnapshot {
                mount: "/home".into(),
                label: "NVMe Données".into(),
                filesystem: "ext4".into(),
                device: "nvme1n1p1".into(),
                used_bytes: 624 * GB,
                total_bytes: 800 * GB,
                percent: 78.0,
                primary: false,
                mounted: true,
            },
            DiskSnapshot {
                mount: "/mnt/games".into(),
                label: "SSD Jeux".into(),
                filesystem: "btrfs".into(),
                device: "nvme2n1p1".into(),
                used_bytes: 1_840 * GB,
                total_bytes: 2 * TB,
                percent: 92.0,
                primary: false,
                mounted: true,
            },
            DiskSnapshot {
                mount: "/mnt/archive".into(),
                label: "HDD Archive".into(),
                filesystem: "ext4".into(),
                device: "sda1".into(),
                used_bytes: 1_360 * GB,
                total_bytes: 4 * TB,
                percent: 34.0,
                primary: false,
                mounted: true,
            },
            DiskSnapshot {
                mount: "/mnt/backup".into(),
                label: "SSD Sauvegarde".into(),
                filesystem: "btrfs".into(),
                device: "sdb1".into(),
                used_bytes: 1_020 * GB,
                total_bytes: 2 * TB,
                percent: 51.0,
                primary: false,
                mounted: true,
            },
        ];
        metrics
    }
}

pub fn format_storage_fr(bytes: u64, total_style: bool) -> String {
    const TB: f64 = 1_000_000_000_000.0;
    const GB: f64 = 1_000_000_000.0;
    let b = bytes as f64;
    if b >= TB {
        let tb = b / TB;
        if total_style {
            format!("{} To", format!("{tb:.1}").replace('.', ","))
        } else {
            format!("{} To", format!("{tb:.2}").replace('.', ","))
        }
    } else {
        let gb = (b / GB).round() as u64;
        format!("{gb} Go")
    }
}

pub fn format_uptime(secs: u64) -> String {
    let mins = secs / 60;
    let hours = mins / 60;
    let days = hours / 24;
    if days > 0 {
        format!("UP {days}j {:02}h", hours % 24)
    } else {
        format!("UP {:02}h {:02}m", hours, mins % 60)
    }
}

fn push_history(history: &mut VecDeque<f32>, value: f32) {
    let clamped = if value.is_finite() {
        value.clamp(0., 100.)
    } else {
        0.
    };
    if history.len() >= HISTORY_LEN {
        history.pop_front();
    }
    history.push_back(clamped);
}

pub fn format_fr_decimal(value: f32) -> String {
    format!("{value:.1}").replace('.', ",")
}

pub fn format_fr_total_gib(value: f32) -> String {
    if (value - value.round()).abs() < 0.05 {
        format!("{}", value.round() as u32)
    } else {
        format_fr_decimal(value)
    }
}

/// Source de métriques injectable pour isoler la collecte système des tests.
pub trait MetricsSource: Send + Sync {
    fn sample(&self) -> MetricsSample;
    fn invalidate_disks(&self) {}
}

/// Exécuteur d'actions système injectable pour garantir qu'aucun test n'exécute
/// `greninja lock`, `systemctl` ou `wpctl` sur la machine hôte.
pub trait SystemExecutor: Send + Sync {
    fn set_volume(&self, percent: u8) -> Result<(), String>;
    fn toggle_mute(&self) -> Result<(), String>;
    fn run_session(&self, action: SessionAction) -> Result<(), String>;
}

#[derive(Default)]
struct ProbeCache {
    /// `None` avant le premier test, `Some(false)` si `nvidia-smi` est absent/inopérant
    /// (évite un fork+exec en échec chaque seconde sur hôte Intel/AMD).
    nvidia_available: Option<bool>,
    gpu: Option<(Instant, Option<GpuSnapshot>)>,
    network: Option<(Instant, NetworkSnapshot)>,
    disks: Option<(Instant, Vec<DiskSnapshot>)>,
}

/// Adaptateur Linux réel : utilisé uniquement par le binaire en mode `Run`.
pub struct LiveMetrics {
    sys: Mutex<System>,
    components: Mutex<Components>,
    cache: Mutex<ProbeCache>,
}

impl Default for LiveMetrics {
    fn default() -> Self {
        Self::new()
    }
}

impl LiveMetrics {
    pub fn new() -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        sys.refresh_cpu_frequency();
        sys.refresh_memory();
        let components = Components::new_with_refreshed_list();
        Self {
            sys: Mutex::new(sys),
            components: Mutex::new(components),
            cache: Mutex::new(ProbeCache::default()),
        }
    }

    fn cached_gpu(&self, now: Instant) -> Option<GpuSnapshot> {
        let mut cache = self.cache.lock().expect("metrics probe cache");
        cache.gpu_with(now, probe_nvidia_gpu, || {
            probe_drm_gpu(Path::new("/sys/class/drm"))
        })
    }

    fn cached_network(&self, now: Instant) -> NetworkSnapshot {
        let mut cache = self.cache.lock().expect("metrics probe cache");
        cache.network_with(now, probe_network)
    }

    fn cached_disks(&self, now: Instant) -> Vec<DiskSnapshot> {
        let mut cache = self.cache.lock().expect("metrics probe cache");
        cache.disks_with(now, probe_disks)
    }
}

impl ProbeCache {
    fn gpu_with(
        &mut self,
        now: Instant,
        mut probe_nvidia: impl FnMut() -> Option<GpuSnapshot>,
        mut probe_drm: impl FnMut() -> Option<GpuSnapshot>,
    ) -> Option<GpuSnapshot> {
        if self.nvidia_available == Some(false) {
            return probe_drm();
        }
        if let Some((at, snapshot)) = &self.gpu
            && now.saturating_duration_since(*at) < NVIDIA_PROBE_INTERVAL
        {
            return snapshot.clone();
        }
        if let Some(gpu) = probe_nvidia() {
            self.nvidia_available = Some(true);
            self.gpu = Some((now, Some(gpu.clone())));
            return Some(gpu);
        }
        self.nvidia_available = Some(false);
        self.gpu = None;
        probe_drm()
    }

    fn network_with(
        &mut self,
        now: Instant,
        mut probe: impl FnMut() -> NetworkSnapshot,
    ) -> NetworkSnapshot {
        if let Some((at, snapshot)) = &self.network
            && now.saturating_duration_since(*at) < NETWORK_PROBE_INTERVAL
        {
            return snapshot.clone();
        }
        let fresh = probe();
        self.network = Some((now, fresh.clone()));
        fresh
    }

    fn disks_with(
        &mut self,
        now: Instant,
        mut probe: impl FnMut() -> Vec<DiskSnapshot>,
    ) -> Vec<DiskSnapshot> {
        if let Some((at, snapshot)) = &self.disks
            && now.saturating_duration_since(*at) < DISK_PROBE_INTERVAL
        {
            return snapshot.clone();
        }
        let fresh = probe();
        self.disks = Some((now, fresh.clone()));
        fresh
    }
}

impl MetricsSource for LiveMetrics {
    fn invalidate_disks(&self) {
        if let Ok(mut cache) = self.cache.lock() {
            cache.disks = None;
        }
    }

    fn sample(&self) -> MetricsSample {
        let (cpu, ram) = {
            let mut sys = self.sys.lock().expect("metrics system mutex");
            sys.refresh_cpu_usage();
            sys.refresh_cpu_frequency();
            sys.refresh_memory();

            let cpu_pct = sys.global_cpu_usage().clamp(0., 100.);
            let freqs: Vec<u64> = sys
                .cpus()
                .iter()
                .map(sysinfo::Cpu::frequency)
                .filter(|&f| f > 0)
                .collect();
            let freq_ghz = if freqs.is_empty() {
                None
            } else {
                let avg_mhz = freqs.iter().sum::<u64>() as f32 / freqs.len() as f32;
                Some(avg_mhz / 1000.)
            };

            let temp_c = self.components.lock().ok().and_then(|mut components| {
                components.refresh(false);
                pick_cpu_temperature(&components)
            });

            let total_bytes = sys.total_memory();
            let used_bytes = sys.used_memory();
            let ram = if total_bytes > 0 {
                let gib = 1024_f64.powi(3);
                Some(RamSnapshot {
                    percent: ((used_bytes as f64 / total_bytes as f64) * 100.).clamp(0., 100.)
                        as f32,
                    used_gib: (used_bytes as f64 / gib) as f32,
                    total_gib: (total_bytes as f64 / gib) as f32,
                })
            } else {
                None
            };

            (
                Some(CpuSnapshot {
                    percent: cpu_pct,
                    freq_ghz,
                    temp_c,
                }),
                ram,
            )
        };

        let now = Instant::now();
        let gpu = self.cached_gpu(now);
        let network = self.cached_network(now);
        let disks = self.cached_disks(now);
        let uptime = Some(format_uptime(System::uptime()));
        let audio = probe_audio();

        MetricsSample {
            cpu,
            ram,
            gpu,
            disks,
            uptime,
            network,
            audio,
        }
    }
}

fn is_pseudo_filesystem(fs: &str, mount: &str) -> bool {
    const IGNORED_FS: &[&str] = &[
        "tmpfs",
        "devtmpfs",
        "overlay",
        "squashfs",
        "proc",
        "sysfs",
        "efivarfs",
        "ramfs",
        "tracefs",
        "debugfs",
        "cgroup",
        "cgroup2",
        "fuse.portal",
        "autofs",
    ];
    if IGNORED_FS
        .iter()
        .any(|ignored| fs.eq_ignore_ascii_case(ignored))
    {
        return true;
    }
    mount == "/boot"
        || mount.starts_with("/boot/")
        || mount == "/nix/store"
        || (mount.starts_with("/run/") && !mount.starts_with("/run/media/"))
        || mount.starts_with("/sys")
        || mount.starts_with("/proc")
        || mount.starts_with("/dev")
}

/// Déclenche le montage d'un point `x-systemd.automount` (à appeler dans une tâche bloquante).
pub fn trigger_automount(mount: &str) -> Result<(), String> {
    fs::read_dir(mount)
        .map(|_| ())
        .map_err(|e| format!("Montage {mount} : {e}"))
}

fn unescape_mount_field(raw: &str) -> String {
    raw.replace("\\040", " ").replace("\\011", "\t")
}

fn parent_block_device(device: &str) -> &str {
    if device.starts_with("nvme") || device.starts_with("mmcblk") {
        if let Some((base, part)) = device.rsplit_once('p')
            && !part.is_empty()
            && part.bytes().all(|b| b.is_ascii_digit())
        {
            return base;
        }
        return device;
    }
    device.trim_end_matches(|c: char| c.is_ascii_digit())
}

fn resolve_block_device(spec: &str) -> Option<(String, sysinfo::DiskKind)> {
    let path = if let Some(uuid) = spec.strip_prefix("UUID=") {
        Path::new("/dev/disk/by-uuid").join(uuid)
    } else if let Some(label) = spec.strip_prefix("LABEL=") {
        Path::new("/dev/disk/by-label").join(label)
    } else if let Some(part) = spec.strip_prefix("PARTUUID=") {
        Path::new("/dev/disk/by-partuuid").join(part)
    } else if spec.starts_with("/dev/") {
        Path::new(spec).to_path_buf()
    } else {
        return None;
    };
    let canonical = fs::canonicalize(path).ok()?;
    let device = canonical.file_name()?.to_string_lossy().into_owned();
    let parent = parent_block_device(&device);
    let kind = match fs::read_to_string(format!("/sys/block/{parent}/queue/rotational"))
        .ok()
        .as_deref()
        .map(str::trim)
    {
        Some("0") => sysinfo::DiskKind::SSD,
        Some("1") => sysinfo::DiskKind::HDD,
        _ => sysinfo::DiskKind::Unknown(-1),
    };
    Some((device, kind))
}

fn parse_standby_autofs(
    mounts_txt: &str,
    fstab_txt: &str,
    seen_mounts: &std::collections::BTreeSet<String>,
    resolve_device: impl Fn(&str) -> Option<(String, sysinfo::DiskKind)>,
) -> Vec<DiskSnapshot> {
    let mut fstab_by_mount = std::collections::BTreeMap::new();
    for line in fstab_txt.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut fields = trimmed.split_whitespace();
        let (Some(spec), Some(mount), Some(fs_type)) =
            (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let mount = unescape_mount_field(mount);
        fstab_by_mount.insert(mount, (spec.to_owned(), fs_type.to_owned()));
    }

    let mut standby = Vec::new();
    let mut seen_autofs = std::collections::BTreeSet::new();
    for line in mounts_txt.lines() {
        let mut fields = line.split_whitespace();
        let (Some(_src), Some(raw_mount), Some(fs_type)) =
            (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if !fs_type.eq_ignore_ascii_case("autofs") {
            continue;
        }
        let mount = unescape_mount_field(raw_mount);
        if seen_mounts.contains(&mount) || !seen_autofs.insert(mount.clone()) {
            continue;
        }
        let Some((spec, fstab_fs)) = fstab_by_mount.get(&mount) else {
            continue;
        };
        if is_pseudo_filesystem(fstab_fs, &mount) {
            continue;
        }
        let Some((device, kind)) = resolve_device(spec) else {
            continue;
        };
        standby.push(DiskSnapshot {
            label: infer_disk_label(&mount, &device, kind),
            mount,
            filesystem: fstab_fs.clone(),
            device,
            used_bytes: 0,
            total_bytes: 0,
            percent: 0.0,
            primary: false,
            mounted: false,
        });
    }
    standby
}

fn infer_disk_label(mount: &str, device: &str, kind: sysinfo::DiskKind) -> String {
    let media = if device.starts_with("nvme") {
        "NVMe"
    } else {
        match kind {
            sysinfo::DiskKind::SSD => "SSD",
            sysinfo::DiskKind::HDD => "HDD",
            sysinfo::DiskKind::Unknown(_) => "Disque",
        }
    };
    let role = match mount {
        "/" => "Système".to_owned(),
        "/home" => "Données".to_owned(),
        other => other
            .rsplit('/')
            .find(|s| !s.is_empty())
            .map(|seg| {
                let mut chars = seg.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => "Volume".to_owned(),
                }
            })
            .unwrap_or_else(|| "Volume".to_owned()),
    };
    format!("{media} {role}")
}

fn statvfs_space(mount: &str) -> Option<(u64, u64)> {
    let st = rustix::fs::statvfs(mount).ok()?;
    let unit = if st.f_frsize > 0 {
        st.f_frsize
    } else {
        st.f_bsize
    };
    if unit == 0 || st.f_blocks == 0 {
        return None;
    }
    let total = st.f_blocks.saturating_mul(unit);
    let avail = st.f_bavail.saturating_mul(unit).min(total);
    Some((total, avail))
}

fn probe_disks_from(
    mounts_txt: &str,
    fstab_txt: &str,
    resolve_device: impl Fn(&str) -> Option<(String, sysinfo::DiskKind)>,
    measure_space: impl Fn(&str) -> Option<(u64, u64)>,
) -> Vec<DiskSnapshot> {
    // Dernier montage réel non-autofs par point de montage (gère les montages empilés
    // sur x-systemd.automount où la ligne autofs précède le vrai ext4/btrfs).
    let mut real_mounts = std::collections::BTreeMap::new();
    for line in mounts_txt.lines() {
        let mut fields = line.split_whitespace();
        let (Some(spec), Some(raw_mount), Some(fs_type)) =
            (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let mount = unescape_mount_field(raw_mount);
        if fs_type.eq_ignore_ascii_case("autofs") || is_pseudo_filesystem(fs_type, &mount) {
            continue;
        }
        real_mounts.insert(mount, (spec.to_owned(), fs_type.to_owned()));
    }

    let mut seen_mounts = std::collections::BTreeSet::new();
    let mut result = Vec::new();
    for (mount, (spec, fs)) in real_mounts {
        let Some((total, avail)) = measure_space(&mount) else {
            continue;
        };
        if total == 0 {
            continue;
        }
        seen_mounts.insert(mount.clone());
        let used = total.saturating_sub(avail);
        let percent = ((used as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32;
        let (device, kind) = resolve_device(&spec).unwrap_or_else(|| {
            let short = spec.rsplit('/').next().unwrap_or(&spec).to_owned();
            (short, sysinfo::DiskKind::Unknown(-1))
        });
        let primary = mount == "/";
        result.push(DiskSnapshot {
            label: infer_disk_label(&mount, &device, kind),
            mount,
            filesystem: fs,
            device,
            used_bytes: used,
            total_bytes: total,
            percent,
            primary,
            mounted: true,
        });
    }

    result.extend(parse_standby_autofs(
        mounts_txt,
        fstab_txt,
        &seen_mounts,
        &resolve_device,
    ));
    result.sort_by(|a, b| {
        b.primary
            .cmp(&a.primary)
            .then_with(|| b.mounted.cmp(&a.mounted))
            .then_with(|| a.mount.cmp(&b.mount))
    });
    result
}

fn probe_disks() -> Vec<DiskSnapshot> {
    let Ok(mounts_txt) = fs::read_to_string("/proc/mounts") else {
        return Vec::new();
    };
    let fstab_txt = fs::read_to_string("/etc/fstab").unwrap_or_default();
    probe_disks_from(&mounts_txt, &fstab_txt, resolve_block_device, statvfs_space)
}

fn pick_cpu_temperature(components: &Components) -> Option<f32> {
    let preferred = [
        "tctl",
        "package id 0",
        "k10temp",
        "coretemp",
        "zenpower",
        "cpu",
    ];
    let mut fallback = None;
    for comp in components.list() {
        let Some(temp) = comp.temperature() else {
            continue;
        };
        if !(0.0..=125.0).contains(&temp) {
            continue;
        }
        let label = comp.label().to_lowercase();
        if preferred.iter().any(|needle| label.contains(needle)) {
            return Some(temp);
        }
        if fallback.is_none() {
            fallback = Some(temp);
        }
    }
    fallback
}

/// Exécuteur Linux réel : `wpctl`, `greninja lock`, `systemctl`.
#[derive(Debug, Default)]
pub struct LiveExecutor;

impl SystemExecutor for LiveExecutor {
    fn set_volume(&self, percent: u8) -> Result<(), String> {
        let clamped = percent.min(100);
        let value = format!("{:.2}", clamped as f32 / 100.0);
        run_status("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &value])
    }

    fn toggle_mute(&self) -> Result<(), String> {
        run_status("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
    }

    fn run_session(&self, action: SessionAction) -> Result<(), String> {
        let (program, args) = action.command_spec();
        if matches!(action, SessionAction::Lock) {
            let exe = std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from(program));
            let mut child = Command::new(&exe)
                .args(args)
                .spawn()
                .map_err(|e| format!("{} : {e}", exe.display()))?;
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            Ok(())
        } else {
            run_status(program, args)
        }
    }
}

fn run_status(program: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new(program)
        .args(args)
        .status()
        .map_err(|e| format!("{program} : {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} a échoué ({status})"))
    }
}

fn run_stdout(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

fn probe_nvidia_gpu() -> Option<GpuSnapshot> {
    run_stdout(
        "nvidia-smi",
        &[
            "--query-gpu=utilization.gpu,memory.used,memory.total,temperature.gpu",
            "--format=csv,noheader,nounits",
        ],
    )
    .and_then(|out| parse_nvidia_smi(&out))
}

pub fn parse_nvidia_smi(output: &str) -> Option<GpuSnapshot> {
    let line = output.lines().find(|l| !l.trim().is_empty())?;
    let parts: Vec<&str> = line.split(',').map(str::trim).collect();
    if parts.len() < 3 {
        return None;
    }
    let percent = parts[0].parse::<f32>().ok()?.clamp(0., 100.);
    let used_mib = parts[1].parse::<f32>().ok();
    let total_mib = parts[2].parse::<f32>().ok().filter(|&v| v > 0.);
    let temp_c = parts.get(3).and_then(|s| s.parse::<f32>().ok());
    Some(GpuSnapshot {
        percent,
        vram_used_gib: used_mib.map(|m| m / 1024.),
        vram_total_gib: total_mib.map(|m| m / 1024.),
        temp_c,
        detail: None,
    })
}

pub fn probe_drm_gpu(drm_root: &Path) -> Option<GpuSnapshot> {
    let entries = std::fs::read_dir(drm_root).ok()?;
    let mut cards: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("card") && !n.contains('-'))
        })
        .collect();
    cards.sort();

    for card in cards {
        let device = card.join("device");
        let temp_c = read_hwmon_temp(&device.join("hwmon"));

        // AMD / DRM générique avec gpu_busy_percent
        if let Some(busy) = read_f32(&device.join("gpu_busy_percent")) {
            let used =
                read_f64(&device.join("mem_info_vram_used")).map(|b| (b / 1024_f64.powi(3)) as f32);
            let total = read_f64(&device.join("mem_info_vram_total"))
                .filter(|&b| b > 0.)
                .map(|b| (b / 1024_f64.powi(3)) as f32);
            return Some(GpuSnapshot {
                percent: busy.clamp(0., 100.),
                vram_used_gib: used,
                vram_total_gib: total,
                temp_c,
                detail: Some("DRM".into()),
            });
        }

        // Intel i915 / xe : fréquences GPU
        let cur_mhz = read_f32(&card.join("gt_cur_freq_mhz"))
            .or_else(|| read_f32(&card.join("gt_act_freq_mhz")))
            .or_else(|| read_f32(&card.join("gt/gt0/rps_cur_freq_mhz")));
        let max_mhz = read_f32(&card.join("gt_max_freq_mhz"))
            .or_else(|| read_f32(&card.join("gt/gt0/rps_max_freq_mhz")));
        if let (Some(cur), Some(max)) = (cur_mhz, max_mhz)
            && max > 0.
        {
            let pct = ((cur / max) * 100.).clamp(0., 100.);
            let detail = Some(format!("Intel · {} MHz", cur.round() as u32));
            return Some(GpuSnapshot {
                percent: pct,
                vram_used_gib: None,
                vram_total_gib: None,
                temp_c,
                detail,
            });
        }
    }
    None
}

fn read_hwmon_temp(hwmon_dir: &Path) -> Option<f32> {
    let entries = std::fs::read_dir(hwmon_dir).ok()?;
    for entry in entries.filter_map(Result::ok) {
        if let Some(millideg) = read_f32(&entry.path().join("temp1_input")) {
            let deg = millideg / 1000.;
            if (0.0..=125.0).contains(&deg) {
                return Some(deg);
            }
        }
    }
    None
}

fn read_f32(path: &Path) -> Option<f32> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn read_f64(path: &Path) -> Option<f64> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn probe_network() -> NetworkSnapshot {
    let nmcli_out = run_stdout(
        "nmcli",
        &["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "dev"],
    );
    probe_network_from(Path::new("/sys/class/net"), nmcli_out.as_deref())
}

pub fn probe_network_from(sys_net: &Path, nmcli_output: Option<&str>) -> NetworkSnapshot {
    let mut snapshot = NetworkSnapshot::default();
    let mut wifi_ssid: Option<String> = None;

    if let Some(out) = nmcli_output {
        for line in out.lines() {
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() < 4 {
                continue;
            }
            let (dev, kind, state, conn) = (parts[0], parts[1], parts[2], parts[3]);
            if state != "connected" {
                continue;
            }
            if kind == "wifi" && !conn.is_empty() {
                wifi_ssid = Some(conn.to_owned());
                snapshot.wifi = LinkState {
                    connected: true,
                    detail: format!("Connecté · {conn}"),
                };
            } else if kind == "ethernet" {
                let speed = read_net_speed(&sys_net.join(dev));
                let detail = match speed {
                    Some(s) => format!("Connecté · {s}"),
                    None if !conn.is_empty() => format!("Connecté · {conn}"),
                    None => format!("Connecté · {dev}"),
                };
                snapshot.ethernet = LinkState {
                    connected: true,
                    detail,
                };
            }
        }
    }

    let Ok(entries) = std::fs::read_dir(sys_net) else {
        return snapshot;
    };
    let mut ifaces: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    ifaces.sort();

    for iface in ifaces {
        let Some(name) = iface.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name == "lo"
            || name.starts_with("docker")
            || name.starts_with("veth")
            || name.starts_with("br-")
            || name.starts_with("virbr")
            || name.starts_with("wg")
            || name.starts_with("tailscale")
        {
            continue;
        }
        let operstate = std::fs::read_to_string(iface.join("operstate"))
            .unwrap_or_default()
            .trim()
            .to_owned();
        if operstate != "up" {
            continue;
        }
        let is_wifi = iface.join("wireless").exists() || name.starts_with("wl");
        if is_wifi {
            if !snapshot.wifi.connected {
                let detail = match &wifi_ssid {
                    Some(ssid) => format!("Connecté · {ssid}"),
                    None => format!("Connecté · {name}"),
                };
                snapshot.wifi = LinkState {
                    connected: true,
                    detail,
                };
            }
        } else if !snapshot.ethernet.connected {
            let detail = match read_net_speed(&iface) {
                Some(speed) => format!("Connecté · {speed}"),
                None => format!("Connecté · {name}"),
            };
            snapshot.ethernet = LinkState {
                connected: true,
                detail,
            };
        }
    }
    snapshot
}

fn read_net_speed(iface: &Path) -> Option<String> {
    let mbps: i32 = std::fs::read_to_string(iface.join("speed"))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    if mbps <= 0 {
        return None;
    }
    if mbps >= 1000 {
        let gbps = mbps as f32 / 1000.;
        if (gbps - gbps.round()).abs() < 0.05 {
            Some(format!("{} Gbit/s", gbps.round() as u32))
        } else {
            Some(format!("{} Gbit/s", format_fr_decimal(gbps)))
        }
    } else {
        Some(format!("{mbps} Mbit/s"))
    }
}

fn probe_audio() -> AudioSnapshot {
    run_stdout("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .and_then(|out| parse_wpctl_volume(&out))
        .unwrap_or_default()
}

pub fn parse_wpctl_volume(output: &str) -> Option<AudioSnapshot> {
    let trimmed = output.trim();
    let rest = trimmed.strip_prefix("Volume:")?.trim();
    let muted = rest.contains("[MUTED]");
    let number = rest.split_whitespace().next()?.parse::<f32>().ok()?;
    let volume = (number * 100.0).round().clamp(0., 100.) as u8;
    Some(AudioSnapshot {
        available: true,
        volume,
        muted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_nvidia_smi_extracts_utilization_vram_and_temp() {
        let gpu = parse_nvidia_smi("67, 6246, 12288, 58\n").unwrap();
        assert_eq!(gpu.percent, 67.);
        assert!((gpu.vram_used_gib.unwrap() - 6.1).abs() < 0.05);
        assert!((gpu.vram_total_gib.unwrap() - 12.0).abs() < 0.05);
        assert_eq!(gpu.temp_c, Some(58.));
    }

    #[test]
    fn parse_wpctl_handles_normal_and_muted() {
        let normal = parse_wpctl_volume("Volume: 0.64\n").unwrap();
        assert_eq!(
            normal,
            AudioSnapshot {
                available: true,
                volume: 64,
                muted: false,
            }
        );
        let muted = parse_wpctl_volume("Volume: 0.35 [MUTED]\n").unwrap();
        assert_eq!(
            muted,
            AudioSnapshot {
                available: true,
                volume: 35,
                muted: true,
            }
        );
        assert!(parse_wpctl_volume("invalid").is_none());
    }

    #[test]
    fn history_ring_caps_at_history_len() {
        let mut metrics = SystemMetrics::default();
        for i in 0..(HISTORY_LEN + 16) {
            metrics.push(MetricsSample {
                cpu: Some(CpuSnapshot {
                    percent: i as f32,
                    freq_ghz: Some(3.8),
                    temp_c: Some(50.),
                }),
                ..Default::default()
            });
        }
        assert_eq!(metrics.cpu_history.len(), HISTORY_LEN);
        assert_eq!(*metrics.cpu_history.front().unwrap(), 16.);
        assert_eq!(
            *metrics.cpu_history.back().unwrap(),
            (HISTORY_LEN + 15) as f32
        );
    }

    #[test]
    fn probe_drm_gpu_supports_amd_and_intel_layouts() {
        let base = std::env::temp_dir().join(format!("greninja-drm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);

        // Intel layout
        let intel = base.join("intel");
        std::fs::create_dir_all(intel.join("card0/device")).unwrap();
        std::fs::write(intel.join("card0/gt_cur_freq_mhz"), "900\n").unwrap();
        std::fs::write(intel.join("card0/gt_max_freq_mhz"), "1500\n").unwrap();
        let gpu = probe_drm_gpu(&intel).unwrap();
        assert!((gpu.percent - 60.).abs() < 0.01);
        assert_eq!(gpu.detail.as_deref(), Some("Intel · 900 MHz"));

        // AMD layout
        let amd = base.join("amd");
        std::fs::create_dir_all(amd.join("card0/device/hwmon/hwmon0")).unwrap();
        std::fs::write(amd.join("card0/device/gpu_busy_percent"), "45\n").unwrap();
        std::fs::write(
            amd.join("card0/device/mem_info_vram_used"),
            format!("{}\n", 4_u64 * 1024 * 1024 * 1024),
        )
        .unwrap();
        std::fs::write(
            amd.join("card0/device/mem_info_vram_total"),
            format!("{}\n", 8_u64 * 1024 * 1024 * 1024),
        )
        .unwrap();
        std::fs::write(amd.join("card0/device/hwmon/hwmon0/temp1_input"), "62000\n").unwrap();
        let gpu = probe_drm_gpu(&amd).unwrap();
        assert_eq!(gpu.percent, 45.);
        assert_eq!(gpu.vram_used_gib, Some(4.0));
        assert_eq!(gpu.vram_total_gib, Some(8.0));
        assert_eq!(gpu.temp_c, Some(62.0));

        // Empty fallback
        let empty = base.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert!(probe_drm_gpu(&empty).is_none());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn probe_network_from_parses_sysfs_and_nmcli() {
        let base = std::env::temp_dir().join(format!("greninja-net-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("enp5s0")).unwrap();
        std::fs::write(base.join("enp5s0/operstate"), "up\n").unwrap();
        std::fs::write(base.join("enp5s0/speed"), "1000\n").unwrap();

        let nmcli = "enp5s0:ethernet:connected:Wired\nwlan0:wifi:disconnected:\n";
        let net = probe_network_from(&base, Some(nmcli));
        assert!(net.ethernet.connected);
        assert_eq!(net.ethernet.detail, "Connecté · 1 Gbit/s");
        assert!(!net.wifi.connected);
        assert_eq!(net.wifi.detail, "Déconnecté");

        let nmcli_wifi = "wlan0:wifi:connected:MonReseau\n";
        let net2 = probe_network_from(&base, Some(nmcli_wifi));
        assert!(net2.wifi.connected);
        assert_eq!(net2.wifi.detail, "Connecté · MonReseau");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn session_actions_confirmation_policy() {
        assert!(SessionAction::Lock.requires_confirmation());
        assert!(SessionAction::Reboot.requires_confirmation());
        assert!(SessionAction::PowerOff.requires_confirmation());
    }

    #[test]
    fn probe_cache_avoids_redundant_nvidia_and_network_spawns() {
        let t0 = Instant::now();
        let mut nvidia_cache = ProbeCache::default();
        let mut nvidia_calls = 0_u32;
        let sample = |pct| GpuSnapshot {
            percent: pct,
            vram_used_gib: None,
            vram_total_gib: None,
            temp_c: None,
            detail: None,
        };
        let g1 = nvidia_cache.gpu_with(
            t0,
            || {
                nvidia_calls += 1;
                Some(sample(50.))
            },
            || unreachable!(),
        );
        let g2 = nvidia_cache.gpu_with(
            t0 + Duration::from_secs(1),
            || {
                nvidia_calls += 1;
                Some(sample(99.))
            },
            || unreachable!(),
        );
        let g3 = nvidia_cache.gpu_with(
            t0 + NVIDIA_PROBE_INTERVAL,
            || {
                nvidia_calls += 1;
                Some(sample(75.))
            },
            || unreachable!(),
        );
        assert_eq!(nvidia_calls, 2);
        assert_eq!(g1.unwrap().percent, 50.);
        assert_eq!(g2.unwrap().percent, 50.);
        assert_eq!(g3.unwrap().percent, 75.);

        // Sans nvidia-smi : ne retente plus le binaire externe et lit DRM directement.
        let mut drm_cache = ProbeCache::default();
        let mut missing_nvidia_calls = 0_u32;
        let mut drm_calls = 0_u32;
        for step in 0..3 {
            let _ = drm_cache.gpu_with(
                t0 + Duration::from_secs(step),
                || {
                    missing_nvidia_calls += 1;
                    None
                },
                || {
                    drm_calls += 1;
                    Some(sample(20.))
                },
            );
        }
        assert_eq!(missing_nvidia_calls, 1);
        assert_eq!(drm_calls, 3);

        // Cache réseau de 5 secondes.
        let mut net_cache = ProbeCache::default();
        let mut net_calls = 0_u32;
        let _ = net_cache.network_with(t0, || {
            net_calls += 1;
            NetworkSnapshot::default()
        });
        let _ = net_cache.network_with(t0 + Duration::from_secs(2), || {
            net_calls += 1;
            NetworkSnapshot::default()
        });
        let _ = net_cache.network_with(t0 + NETWORK_PROBE_INTERVAL, || {
            net_calls += 1;
            NetworkSnapshot::default()
        });
        assert_eq!(net_calls, 2);
    }

    #[test]
    fn disk_snapshot_thresholds_segments_and_filtering() {
        let fixture = SystemMetrics::realistic_fixture();
        assert_eq!(fixture.disks.len(), 5);
        assert_eq!(fixture.disks[0].mount, "/");
        assert_eq!(fixture.disks[0].status(), DiskStatus::System);
        assert_eq!(fixture.disks[0].filled_segments(22), 15);
        assert_eq!(
            fixture.disks[0].summary_line(),
            "342 Go / 500 Go · 158 Go libres"
        );
        assert_eq!(fixture.disks[1].status(), DiskStatus::Warning);
        assert_eq!(fixture.disks[1].filled_segments(22), 17);
        assert_eq!(fixture.disks[2].status(), DiskStatus::Critical);
        assert_eq!(fixture.disks[2].filled_segments(22), 20);
        assert_eq!(
            fixture.disks[2].summary_line(),
            "1,84 To / 2,0 To · 160 Go libres"
        );
        assert_eq!(fixture.disks[3].status(), DiskStatus::Healthy);
        assert_eq!(fixture.disks[3].filled_segments(22), 7);
        assert!(is_pseudo_filesystem("tmpfs", "/run/user/1000"));
        assert!(!is_pseudo_filesystem("vfat", "/run/media/monzey/BONSLY"));
        assert!(is_pseudo_filesystem("ext4", "/boot"));
        assert!(is_pseudo_filesystem("ext4", "/nix/store"));
        assert!(!is_pseudo_filesystem("ext4", "/"));
        assert!(!is_pseudo_filesystem("btrfs", "/mnt/games"));
        assert_eq!(format_uptime(4 * 3600 + 18 * 60), "UP 04h 18m");

        let mounts = "\
systemd-1 /mnt/games autofs rw 0 0\n\
systemd-1 /mnt/media autofs rw 0 0\n\
systemd-1 /mnt/missing autofs rw 0 0\n\
systemd-1 /proc/sys/fs/binfmt_misc autofs rw 0 0\n";
        let fstab = "\
/dev/disk/by-uuid/games /mnt/games ext4 nofail,x-systemd.automount 0 2\n\
/dev/disk/by-uuid/media /mnt/media ext4 nofail,x-systemd.automount 0 2\n\
/dev/disk/by-uuid/missing /mnt/missing ext4 nofail,x-systemd.automount 0 2\n";
        let mut seen = std::collections::BTreeSet::new();
        seen.insert("/mnt/games".to_owned());
        let standby = parse_standby_autofs(mounts, fstab, &seen, |spec| match spec {
            "/dev/disk/by-uuid/media" => Some(("sdc1".to_owned(), sysinfo::DiskKind::HDD)),
            _ => None,
        });
        assert_eq!(standby.len(), 1);
        assert_eq!(standby[0].mount, "/mnt/media");
        assert_eq!(standby[0].label, "HDD Media");
        assert_eq!(standby[0].status(), DiskStatus::Standby);
        assert_eq!(standby[0].filled_segments(22), 0);
        assert_eq!(standby[0].summary_line(), "Cliquer pour monter");
        assert_eq!(standby[0].fs_line(), "ext4 · sdc1");

        // Montage réel empilé après autofs : doit apparaître monté (et jamais rester EN VEILLE)
        // tandis que /mnt/misc (autofs seul) reste EN VEILLE sans appeler statvfs dessus.
        let stacked_mounts = "\
/dev/nvme0n1p2 / ext4 rw 0 0\n\
systemd-1 /mnt/media autofs rw 0 0\n\
systemd-1 /mnt/misc autofs rw 0 0\n\
/dev/sdc1 /mnt/media ext4 rw 0 0\n";
        let stacked_fstab = "\
/dev/disk/by-uuid/media /mnt/media ext4 nofail,x-systemd.automount 0 2\n\
/dev/disk/by-uuid/misc /mnt/misc ext4 nofail,x-systemd.automount 0 2\n";
        let probed = probe_disks_from(
            stacked_mounts,
            stacked_fstab,
            |spec| match spec {
                "/dev/nvme0n1p2" => Some(("nvme0n1p2".into(), sysinfo::DiskKind::SSD)),
                "/dev/sdc1" | "/dev/disk/by-uuid/media" => {
                    Some(("sdc1".into(), sysinfo::DiskKind::HDD))
                }
                "/dev/disk/by-uuid/misc" => Some(("sda1".into(), sysinfo::DiskKind::SSD)),
                _ => None,
            },
            |mount| match mount {
                "/" => Some((500_000_000_000, 160_000_000_000)),
                "/mnt/media" => Some((1_000_000_000_000, 800_000_000_000)),
                other => panic!("statvfs ne doit jamais toucher un autofs non monté : {other}"),
            },
        );
        assert_eq!(probed.len(), 3);
        assert_eq!(probed[0].mount, "/");
        assert!(probed[0].mounted);
        assert_eq!(probed[1].mount, "/mnt/media");
        assert!(probed[1].mounted);
        assert_eq!(probed[1].filesystem, "ext4");
        assert_eq!(probed[1].device, "sdc1");
        assert_eq!(probed[1].status(), DiskStatus::Healthy);
        assert_eq!(probed[2].mount, "/mnt/misc");
        assert!(!probed[2].mounted);
        assert_eq!(probed[2].status(), DiskStatus::Standby);
    }
}
