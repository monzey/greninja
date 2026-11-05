use iced::futures::{SinkExt, StreamExt};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemMotion {
    Unknown,
    NoPreference,
    Reduce,
}
pub fn reduced(system: SystemMotion, local: bool) -> bool {
    system != SystemMotion::NoPreference || local
}
fn convert(v: ashpd::desktop::settings::ReducedMotion) -> SystemMotion {
    match v {
        ashpd::desktop::settings::ReducedMotion::ReducedMotion => SystemMotion::Reduce,
        _ => SystemMotion::NoPreference,
    }
}
pub fn subscription(retry: u64) -> iced::Subscription<(SystemMotion, String)> {
    iced::Subscription::run(|| {
        iced::stream::channel(
            8,
            |mut output: iced::futures::channel::mpsc::Sender<(SystemMotion, String)>| async move {
                let result = async {
                    let proxy = ashpd::desktop::settings::Settings::new()
                        .await
                        .map_err(|e| e.to_string())?;
                    let changes = proxy
                        .receive_reduced_motion_changed()
                        .await
                        .map_err(|e| e.to_string())?;
                    let initial = proxy.reduced_motion().await.map_err(|e| e.to_string())?;
                    let _ = output.send((convert(initial), String::new())).await;
                    relay(changes.map(|value| Ok(convert(value))), output.clone()).await
                }
                .await;
                if let Err(e) = result {
                    let _ = output
                        .send((
                            SystemMotion::Unknown,
                            format!("Préférence système inconnue : {e}"),
                        ))
                        .await;
                }
                std::future::pending::<()>().await;
            },
        )
    })
    .with(retry)
    .map(|(_, value)| value)
}

/// Relay the settings source without spawning a detached worker: dropping the subscription
/// drops its source as well. The same boundary accepts controlled streams in tests.
pub async fn relay(
    mut source: impl iced::futures::Stream<Item = Result<SystemMotion, String>> + Unpin,
    mut output: iced::futures::channel::mpsc::Sender<(SystemMotion, String)>,
) -> Result<(), String> {
    while let Some(value) = source.next().await {
        output
            .send((value?, String::new()))
            .await
            .map_err(|_| "Fenêtre fermée".to_owned())?;
    }
    Err("Le suivi de la préférence système a été interrompu.".into())
}
