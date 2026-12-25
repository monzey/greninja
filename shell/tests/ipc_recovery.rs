use milotic_shell::hyprland::{
    EVENT_LIMIT, Invalidations, QUEUE_LIMIT, invalidates, read_event, request,
};
#[test]
fn overflow_is_not_lost_when_the_consumer_is_suspended() {
    let (queue, mut consumer) = Invalidations::new();
    for _ in 0..QUEUE_LIMIT {
        queue.notify();
    }
    assert!(!queue.take_overflow());
    queue.notify();
    assert!(queue.take_overflow());
    assert!(!queue.take_overflow());
    let mut count = 0;
    while consumer.try_recv().is_ok() {
        count += 1;
    }
    assert_eq!(count, 256);
    assert!(!invalidates("future-event>>anything,with,commas"));
    assert!(invalidates("workspacev2>>2,Un,avec,virgule"));
}
#[test]
fn fragmented_events_eof_and_oversized_frames_are_handled() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        use tokio::io::AsyncWriteExt;
        let (mut writer, mut reader) = tokio::io::duplex(128);
        let write = async {
            writer.write_all(b"workspacev2>>").await.unwrap();
            tokio::task::yield_now().await;
            writer.write_all(b"2,Un\n").await.unwrap();
        };
        let (_, line) = tokio::join!(write, read_event(&mut reader));
        assert_eq!(line.unwrap(), "workspacev2>>2,Un");
        drop(writer);
        assert!(read_event(&mut reader).await.is_err());
        let oversized = vec![b'a'; EVENT_LIMIT + 1];
        let mut bytes = oversized.as_slice();
        assert!(read_event(&mut bytes).await.is_err());
    });
}
#[test]
fn stalled_query_times_out_without_touching_a_real_instance() {
    use std::os::unix::fs::DirBuilderExt;
    let dir = std::env::temp_dir().join(format!("milotic-ipc-timeout-{}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let listener = tokio::net::UnixListener::bind(dir.join(".socket.sock")).unwrap();
        let server = async {
            let (_socket, _) = listener.accept().await.unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(600)).await;
        };
        let (response, ()) = tokio::join!(request(&dir, "j/monitors"), server);
        assert!(response.unwrap_err().contains("Délai IPC"));
    });
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn oversized_responses_are_rejected_before_parsing() {
    use std::os::unix::fs::DirBuilderExt;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let dir = std::env::temp_dir().join(format!("milotic-ipc-limit-{}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let listener = tokio::net::UnixListener::bind(dir.join(".socket.sock")).unwrap();
        let server = async {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut command = [0; 10];
            socket.read_exact(&mut command).await.unwrap();
            socket
                .write_all(&vec![
                    b' ';
                    (milotic_shell::hyprland::RESPONSE_LIMIT + 1) as usize
                ])
                .await
                .unwrap();
        };
        let (response, ()) = tokio::join!(request(&dir, "j/monitors"), server);
        assert!(response.unwrap_err().contains("excessive"));
    });
    std::fs::remove_dir_all(dir).unwrap();
}
