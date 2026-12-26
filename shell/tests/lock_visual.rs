mod support;

use greninja::{
    control::{self, Command},
    lock::{self, AuthFailure, LockEffect, LockMessage, LockPhase, LockState},
    tokens::Design,
};
use std::{path::Path, time::Instant};

fn save_png(dir: &Path, name: &str, shot: &iced::window::Screenshot) {
    let path = dir.join(name);
    let file = std::fs::File::create(&path).unwrap();
    let mut enc = png::Encoder::new(file, shot.size.width, shot.size.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().unwrap();
    writer.write_image_data(&shot.rgba).unwrap();
}

fn fixture_state(preset: &str) -> LockState {
    let mut s = LockState::new("monzey", "gardevoir", true);
    s.clock_hours = "17".into();
    s.clock_minutes = "43".into();
    s.date = "samedi 26 décembre 2026".into();
    s.layout = "FR".into();
    let t = Instant::now();
    match preset {
        "idle" => {}
        "typing" => {
            s.apply(LockMessage::InputChanged("greninja42".into()), t);
            s.show_caret = true;
        }
        "caps-lock" => {
            s.apply(LockMessage::InputChanged("GRENINJA".into()), t);
            s.apply(LockMessage::CapsLockChanged(true), t);
            s.show_caret = true;
        }
        "error" => {
            s.apply(LockMessage::InputChanged("mauvaismdp".into()), t);
            s.apply(LockMessage::Submit, t);
            s.apply(
                LockMessage::AuthResult(Err(AuthFailure::InvalidCredentials)),
                t,
            );
        }
        "verifying" => {
            s.apply(LockMessage::InputChanged("greninja42".into()), t);
            s.apply(LockMessage::Submit, t);
        }
        "unlocked" => {
            s.apply(LockMessage::InputChanged("greninja".into()), t);
            s.apply(LockMessage::Submit, t);
            s.apply(LockMessage::AuthResult(Ok(())), t);
        }
        _ => unreachable!(),
    }
    s
}

#[test]
fn cli_parses_lock_subcommand() {
    assert_eq!(
        control::parse(&["lock".into()]).unwrap(),
        Command::Lock { reduced: false }
    );
    assert_eq!(
        control::parse(&["lock".into(), "--reduced-motion".into()]).unwrap(),
        Command::Lock { reduced: true }
    );
}

#[test]
fn lock_state_covers_lockout_escape_reveal_and_reduced_motion() {
    let mut s = LockState::new("monzey", "gardevoir", true);
    let t = Instant::now();

    // Saisie + bascule afficher/masquer
    s.apply(LockMessage::InputChanged("pass123".into()), t);
    assert_eq!(s.phase, LockPhase::Typing);
    assert!(!s.revealed);
    s.apply(LockMessage::ToggleReveal, t);
    assert!(s.revealed);

    // Effacement sur Échap (ne déverrouille pas)
    assert_eq!(s.apply(LockMessage::Clear, t), LockEffect::None);
    assert!(s.password.is_empty());
    assert_eq!(s.phase, LockPhase::Idle);

    // 3 erreurs -> verrouillage temporaire 3/3
    for attempt in 1..=3 {
        s.apply(LockMessage::InputChanged("bad".into()), t);
        s.apply(LockMessage::Submit, t);
        s.apply(
            LockMessage::AuthResult(Err(AuthFailure::InvalidCredentials)),
            t,
        );
        assert_eq!(
            s.phase,
            LockPhase::Error {
                attempt,
                locked_out: attempt == 3,
                lockout_remaining_secs: if attempt == 3 { 30 } else { 0 },
                detail: None,
            }
        );
    }
    assert!(s.is_locked_out());
    assert!(s.is_input_disabled());

    // En mouvement réduit, aucune animation de secousse/glint n'est active
    assert_eq!(s.motion.shake_offset_px(true, 1.0), 0.0);
    assert_eq!(s.motion.typing_glint(true), None);
    assert!(!s.is_animating());
}

#[test]
fn render_lock_screen_six_states_offscreen() {
    if support::isolated("render_lock_screen_six_states_offscreen") {
        return;
    }
    let mut design = Design::brand().unwrap();
    design.reduced = true;
    design.gpu_aa = false;

    let out_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("target/visual-candidates/lock-screen");
    std::fs::create_dir_all(&out_dir).unwrap();

    let presets = [
        "idle",
        "typing",
        "caps-lock",
        "error",
        "verifying",
        "unlocked",
    ];

    for preset in presets {
        let state = fixture_state(preset);
        let shot = support::render(lock::view(&state, &design), 1920.0, 1080.0, 1.0, None);
        assert_eq!(shot.size.width, 1920);
        assert_eq!(shot.size.height, 1080);
        save_png(&out_dir, &format!("lock-{preset}.png"), &shot);
    }

    // Écran secondaire (multi-moniteurs)
    let secondary_state = fixture_state("idle");
    let secondary_shot = support::render(
        lock::view_secondary(&secondary_state, &design),
        1920.0,
        1080.0,
        1.0,
        None,
    );
    save_png(&out_dir, "lock-secondary.png", &secondary_shot);
}
