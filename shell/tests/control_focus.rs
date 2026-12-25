use iced::futures::StreamExt;
use milotic_shell::control::{Command, ControlEvent, Server, Service, client};
use std::os::unix::fs::DirBuilderExt;
#[test]
fn missing_native_confirmation_returns_failure_before_transport_timeout() {
    let dir = std::env::temp_dir().join(format!("milotic-focus-{}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let path = dir.join("milotic-shell/control.sock");
    let service = Service::new(Server::bind(&path).unwrap());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let recipe=iced::advanced::subscription::into_recipes(service.subscription()).pop().unwrap();
        let mut events=recipe.stream(Box::pin(iced::futures::stream::pending()));
        let start=std::time::Instant::now();
        let app=async {
            let request=match events.next().await.unwrap() {ControlEvent::Request(r)=>r,_=>panic!()};
            assert_eq!(request.command,Command::Focus("DP-1".into()));
            assert!(matches!(events.next().await,Some(ControlEvent::Cancel(serial)) if serial==request.serial));
            request.respond(None); // A late reply cannot turn the failed request into success.
        };
        let command = Command::Focus("DP-1".into());
        let (response,())=tokio::join!(client(&path,&command),app);
        assert_eq!(response.unwrap()["error"],"focus-failed");
        assert!(start.elapsed()<std::time::Duration::from_secs(2));
        drop(events);
    });
    drop(service);
    std::fs::remove_dir_all(dir).unwrap();
}
