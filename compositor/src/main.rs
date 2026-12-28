#![allow(irrefutable_let_patterns)]

mod grabs;
mod handlers;
mod input;
mod state;
mod winit;

use smithay::reexports::{
    calloop::EventLoop,
    wayland_server::{Display, DisplayHandle},
};
pub use state::Compositor;
use std::time::{Duration, Instant};

pub struct CalloopData {
    state: Compositor,
    display_handle: DisplayHandle,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return Err("WAYLAND_DISPLAY requis pour le mode imbriqué".into());
    }
    let mut args = std::env::args_os().skip(1);
    let mut command = match args.next() {
        None => None,
        Some(flag) if flag == "--" => Some(args.next().ok_or("commande manquante")?),
        _ => return Err("usage: greninja-compositor [-- programme arguments…]".into()),
    };
    let mut event_loop: EventLoop<CalloopData> = EventLoop::try_new()?;

    let display: Display<Compositor> = Display::new()?;
    let display_handle = display.handle();
    let state = Compositor::new(&mut event_loop, display)?;

    let mut data = CalloopData {
        state,
        display_handle,
    };

    let mut scene = winit::Scene::new(&mut event_loop, &mut data)?;
    println!(
        "WAYLAND_DISPLAY={}",
        data.state.socket_name.to_string_lossy()
    );
    // Give the host a first frame before the automatically launched client maps.
    let mut launch_at = None;
    let mut next_frame = Instant::now();
    while !data.state.quit {
        let timeout = frame_timeout(data.state.dirty, next_frame, launch_at, Instant::now());
        event_loop.dispatch(timeout, &mut data)?;
        if data.state.quit {
            break;
        }
        let now = Instant::now();
        if data.state.dirty && now >= next_frame {
            next_frame = now + Duration::from_secs_f64(1.0 / 60.0);
            data.state.dirty = false;
            let presented = scene.draw(&mut data.state)?;
            if command.is_some() && launch_at.is_none() && presented {
                launch_at = Some(Instant::now() + scene.host_reveal);
            }
        }
        data.display_handle.flush_clients()?;
        if launch_at.is_some_and(|deadline| Instant::now() >= deadline) {
            launch_at = None;
            let program = command.take().unwrap();
            std::process::Command::new(&program)
                .args(&mut args)
                .env("WAYLAND_DISPLAY", &data.state.socket_name)
                .env_remove("WAYLAND_SOCKET")
                .env_remove("DISPLAY")
                .spawn()
                .map_err(|error| {
                    format!("Impossible de lancer le client Wayland {program:?} : {error}")
                })?;
        }
    }
    Ok(())
}

fn frame_timeout(
    dirty: bool,
    next: Instant,
    launch: Option<Instant>,
    now: Instant,
) -> Option<Duration> {
    let frame = dirty.then_some(next);
    frame
        .into_iter()
        .chain(launch)
        .min()
        .map(|deadline| deadline.saturating_duration_since(now))
}

#[test]
fn first_client_wakes_the_idle_loop_once_without_delaying_redraws() {
    let now = Instant::now();
    let delay = Duration::from_millis(280);
    let launch = Some(now + delay);
    assert_eq!(frame_timeout(false, now, launch, now), Some(delay));
    assert_eq!(frame_timeout(true, now, launch, now), Some(Duration::ZERO));
    assert_eq!(
        frame_timeout(false, now, launch, now + delay),
        Some(Duration::ZERO)
    );
}

#[test]
fn idle_waits_indefinitely_and_dirty_frames_are_paced() {
    let now = Instant::now();
    let interval = Duration::from_millis(16);
    assert_eq!(frame_timeout(false, now, None, now), None);
    assert_eq!(
        frame_timeout(true, now + interval, None, now),
        Some(interval)
    );
    assert_eq!(
        frame_timeout(true, now, None, now + interval),
        Some(Duration::ZERO)
    );
}
