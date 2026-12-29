//! Collecte temps réel des métriques système, audio PipeWire et actions de session.
//!
//! La collecte n'est exécutée que lorsque le panneau Système (`Edge::Top`) est ouvert.
//! Toutes les commandes externes (audio et session) passent par [`SystemExecutor`]
//! afin qu'aucun test ne puisse modifier l'état de l'hôte.

use std::{
    collections::VecDeque,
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

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MetricsSample {
    pub cpu: Option<CpuSnapshot>,
    pub ram: Option<RamSnapshot>,
    pub gpu: Option<GpuSnapshot>,
    pub network: NetworkSnapshot,
    pub audio: AudioSnapshot,
}

/// État affiché dans le panneau Système, avec historique court par métrique.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SystemMetrics {
    pub cpu: Option<CpuSnapshot>,
    pub ram: Option<RamSnapshot>,
    pub gpu: Option<GpuSnapshot>,
    pub network: NetworkSnapshot,
    pub audio: AudioSnapshot,
    pub cpu_history: VecDeque<f32>,
    pub ram_history: VecDeque<f32>,
    pub gpu_history: VecDeque<f32>,
}

impl SystemMetrics {
    pub fn push(&mut self, sample: MetricsSample) {
        if let Some(cpu) = &sample.cpu {
            push_history(&mut self.cpu_history, cpu.percent);
        }
        if let Some(ram) = &sample.ram {
            push_history(&mut self.ram_history, ram.percent);
        }
        if let Some(gpu) = &sample.gpu {
            push_history(&mut self.gpu_history, gpu.percent);
        }
        self.cpu = sample.cpu;
        self.ram = sample.ram;
        self.gpu = sample.gpu;
        self.network = sample.network;
        self.audio = sample.audio;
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
        metrics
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
}

impl MetricsSource for LiveMetrics {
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
        let audio = probe_audio();

        MetricsSample {
            cpu,
            ram,
            gpu,
            network,
            audio,
        }
    }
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
            Command::new(&exe)
                .args(args)
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("{} : {e}", exe.display()))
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
}
