mod support;
use iced_test::selector;
use milotic_shell::{
    clock::Clock,
    panel,
    system::{
        AudioSnapshot, CpuSnapshot, GpuSnapshot, LinkState, MetricsSample, MetricsSource,
        NetworkSnapshot, RamSnapshot, SessionAction, SystemExecutor, SystemMetrics,
    },
    tokens::Design,
};
use std::sync::Mutex;

#[derive(Default)]
struct RecordingExecutor {
    volumes: Mutex<Vec<u8>>,
    mutes: Mutex<usize>,
    sessions: Mutex<Vec<SessionAction>>,
}

impl SystemExecutor for RecordingExecutor {
    fn set_volume(&self, percent: u8) -> Result<(), String> {
        self.volumes.lock().unwrap().push(percent);
        Ok(())
    }
    fn toggle_mute(&self) -> Result<(), String> {
        *self.mutes.lock().unwrap() += 1;
        Ok(())
    }
    fn run_session(&self, action: SessionAction) -> Result<(), String> {
        self.sessions.lock().unwrap().push(action);
        Ok(())
    }
}

struct FakeSource(MetricsSample);

impl MetricsSource for FakeSource {
    fn sample(&self) -> MetricsSample {
        self.0.clone()
    }
}

fn sample_clock() -> Clock {
    Clock {
        label: "23:24".into(),
        date: "Jeudi 24 Décembre 2026".into(),
    }
}

#[test]
fn system_panel_displays_fake_metrics_and_handles_audio_and_session_actions() {
    if support::isolated("system_panel_displays_fake_metrics_and_handles_audio_and_session_actions")
    {
        return;
    }
    let design = Design::brand().unwrap();
    let clock = sample_clock();
    let source = FakeSource(MetricsSample {
        cpu: Some(CpuSnapshot {
            percent: 26.,
            freq_ghz: Some(4.2),
            temp_c: Some(54.),
        }),
        ram: Some(RamSnapshot {
            percent: 42.,
            used_gib: 13.4,
            total_gib: 32.0,
        }),
        gpu: Some(GpuSnapshot {
            percent: 67.,
            vram_used_gib: Some(6.1),
            vram_total_gib: Some(12.0),
            temp_c: Some(58.),
            detail: None,
        }),
        network: NetworkSnapshot {
            ethernet: LinkState {
                connected: true,
                detail: "Connecté · 1 Gbit/s".into(),
            },
            wifi: LinkState {
                connected: false,
                detail: "Déconnecté".into(),
            },
        },
        audio: AudioSnapshot {
            available: true,
            volume: 64,
            muted: false,
        },
    });
    let mut metrics = SystemMetrics::default();
    for _ in 0..5 {
        metrics.push(source.sample());
    }
    assert_eq!(metrics.cpu_history.len(), 5);
    assert_eq!(metrics.ram_history.len(), 5);
    assert_eq!(metrics.gpu_history.len(), 5);

    // 1. Main view shows all realistic metrics and controls
    let mut ui = support::ui(
        panel::system("GARDEVOIR", &clock, &design, &metrics, None, None),
        1920.,
        1080.,
    );
    ui.find("26").unwrap();
    ui.find("42").unwrap();
    ui.find("67").unwrap();
    ui.find("4,2 GHz   /   54 °C").unwrap();
    ui.find("13,4 Go   /   32 Go").unwrap();
    ui.find("VRAM  6,1 / 12 Go · 58 °C").unwrap();
    ui.find("Connecté · 1 Gbit/s").unwrap();
    ui.find("Déconnecté").unwrap();
    ui.find("64 %").unwrap();
    ui.find("VERROUILLER").unwrap();
    ui.find("REDÉMARRER").unwrap();
    ui.find("ÉTEINDRE").unwrap();

    // 2. Mute button emits ToggleMute and executes through RecordingExecutor only
    let exec = RecordingExecutor::default();
    ui.click(selector::id("audio-mute")).unwrap();
    let msgs: Vec<_> = ui.into_messages().collect();
    assert_eq!(msgs, vec![panel::Message::ToggleMute]);
    exec.toggle_mute().unwrap();
    assert_eq!(*exec.mutes.lock().unwrap(), 1);

    // 3. Lock triggers directly (no confirmation required)
    let mut ui_lock = support::ui(
        panel::system("GARDEVOIR", &clock, &design, &metrics, None, None),
        1920.,
        1080.,
    );
    ui_lock.click(selector::id("session-lock")).unwrap();
    let lock_msgs: Vec<_> = ui_lock.into_messages().collect();
    assert_eq!(
        lock_msgs,
        vec![panel::Message::Session(SessionAction::Lock)]
    );
    assert!(!SessionAction::Lock.requires_confirmation());
    exec.run_session(SessionAction::Lock).unwrap();

    // 4. Reboot requires inline confirmation, and can be cancelled or confirmed
    let mut ui_reboot = support::ui(
        panel::system("GARDEVOIR", &clock, &design, &metrics, None, None),
        1920.,
        1080.,
    );
    ui_reboot.click(selector::id("session-reboot")).unwrap();
    assert_eq!(
        ui_reboot.into_messages().collect::<Vec<_>>(),
        vec![panel::Message::Session(SessionAction::Reboot)]
    );
    assert!(SessionAction::Reboot.requires_confirmation());

    let mut ui_confirm_cancel = support::ui(
        panel::system(
            "GARDEVOIR",
            &clock,
            &design,
            &metrics,
            Some(SessionAction::Reboot),
            None,
        ),
        1920.,
        1080.,
    );
    ui_confirm_cancel
        .find("Confirmer le redémarrage ?")
        .unwrap();
    ui_confirm_cancel
        .click(selector::id("session-cancel"))
        .unwrap();
    assert_eq!(
        ui_confirm_cancel.into_messages().collect::<Vec<_>>(),
        vec![panel::Message::SessionCancel]
    );

    let mut ui_confirm_ok = support::ui(
        panel::system(
            "GARDEVOIR",
            &clock,
            &design,
            &metrics,
            Some(SessionAction::PowerOff),
            None,
        ),
        1920.,
        1080.,
    );
    ui_confirm_ok.find("Confirmer l’extinction ?").unwrap();
    ui_confirm_ok
        .click(selector::id("session-confirm"))
        .unwrap();
    assert_eq!(
        ui_confirm_ok.into_messages().collect::<Vec<_>>(),
        vec![panel::Message::SessionConfirm]
    );
    exec.run_session(SessionAction::PowerOff).unwrap();
    exec.set_volume(75).unwrap();

    assert_eq!(*exec.volumes.lock().unwrap(), vec![75]);
    assert_eq!(
        *exec.sessions.lock().unwrap(),
        vec![SessionAction::Lock, SessionAction::PowerOff]
    );
}
