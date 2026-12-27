//! La commande reste locale. Le flux de contrôle est fermé à la fin de l'enfant.
use greninja::control;
use rustix::process::{Pid, Signal, kill_process};
use std::{ffi::OsString, os::unix::process::ExitStatusExt};
use tokio::signal::unix::{SignalKind, signal};

pub fn run(args: &[OsString]) -> Result<u8, (u8, String)> {
    let usage = || {
        (
            2,
            "Usage : greninja loading [--texte TEXTE] -- COMMANDE [ARG…]".to_owned(),
        )
    };
    let separator = args.iter().position(|a| a == "--").ok_or_else(usage)?;
    let options = args[..separator]
        .iter()
        .map(|arg| arg.to_str().map(str::to_owned))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(usage)?;
    let control::Command::Loading(label) = control::parse(&options).map_err(|_| usage())? else {
        return Err(usage());
    };
    let (program, argv) = args[separator + 1..].split_first().ok_or_else(usage)?;
    if program.is_empty() {
        return Err(usage());
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| (1, e.to_string()))?;
    runtime.block_on(async {
        let listen = |kind| signal(kind).map_err(|e| (1,e.to_string()));
        let mut interrupt = listen(SignalKind::interrupt())?;
        let mut terminate = listen(SignalKind::terminate())?;
        let mut hangup = listen(SignalKind::hangup())?;
        let mut quit = listen(SignalKind::quit())?;

        // L'affichage est facultatif. Ne jamais retarder la commande sur un shell bloqué.
        let mut child = tokio::process::Command::new(program).args(argv).spawn()
            .map_err(|e| (if e.kind()==std::io::ErrorKind::NotFound {127} else {126},
                format!("{} : {e}",program.to_string_lossy())))?;
        let pid = child.id().and_then(|id| Pid::from_raw(id as i32))
            .ok_or_else(|| (1, "PID enfant absent".to_owned()))?;
        let connect = async {
            let path = control::socket_path()?;
            control::loading_session(&path, &label).await
        };
        tokio::pin!(connect);
        let mut session = None;
        loop {
            let sig = tokio::select! {
                status = child.wait() => {
                    let status = status.map_err(|e| (1,e.to_string()))?;
                    return Ok(status.code().unwrap_or_else(||128+status.signal().unwrap_or(0)) as u8);
                }
                _ = interrupt.recv() => Signal::INT,
                _ = terminate.recv() => Signal::TERM,
                _ = hangup.recv() => Signal::HUP,
                _ = quit.recv() => Signal::QUIT,
                result = &mut connect, if session.is_none() => {
                    // Conserver le flux même si le serveur ne répond qu'après le début du travail.
                    session = Some(result);
                    continue;
                }
            };
            let _ = kill_process(pid,sig);
        }
    })
}
