use component_gallery::settings::{SystemMotion, reduced};
#[test]
fn all_six_combinations_preserve_system_priority() {
    for system in [
        SystemMotion::Unknown,
        SystemMotion::NoPreference,
        SystemMotion::Reduce,
    ] {
        for local in [false, true] {
            assert_eq!(
                reduced(system, local),
                system != SystemMotion::NoPreference || local
            );
        }
    }
}

#[test]
fn source_failure_and_retry_preserve_order_and_release_resources() {
    use component_gallery::settings::relay;
    use iced::futures::{StreamExt, channel::mpsc, stream};
    let mut scenario = std::pin::pin!(async {
        let (tx, mut rx) = mpsc::channel(8);
        let source = stream::iter(vec![
            Ok(SystemMotion::NoPreference),
            Ok(SystemMotion::Reduce),
            Err("bus interrompu".into()),
            Ok(SystemMotion::NoPreference),
        ]);
        assert_eq!(
            relay(source, tx.clone()).await.unwrap_err(),
            "bus interrompu"
        );
        assert_eq!(rx.next().await.unwrap().0, SystemMotion::NoPreference);
        assert_eq!(rx.next().await.unwrap().0, SystemMotion::Reduce);
        // A new attempt uses a fresh source; nothing from the failed source leaks through.
        assert!(
            relay(stream::iter(vec![Ok(SystemMotion::NoPreference)]), tx)
                .await
                .is_err()
        );
        assert_eq!(rx.next().await.unwrap().0, SystemMotion::NoPreference);
    });
    assert!(
        std::future::Future::poll(
            scenario.as_mut(),
            &mut std::task::Context::from_waker(std::task::Waker::noop())
        )
        .is_ready()
    );
}
#[test]
fn cancelling_a_pending_subscription_drops_its_source() {
    use iced::futures::{Stream, channel::mpsc};
    use std::{
        pin::Pin,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        task::{Context, Poll},
    };
    struct Pending(Arc<AtomicBool>);
    impl Stream for Pending {
        type Item = Result<SystemMotion, String>;
        fn poll_next(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
            Poll::Pending
        }
    }
    impl Drop for Pending {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }
    let dropped = Arc::new(AtomicBool::new(false));
    let (tx, _rx) = mpsc::channel(8);
    let future = Box::pin(component_gallery::settings::relay(
        Pending(dropped.clone()),
        tx,
    ));
    drop(future);
    assert!(dropped.load(Ordering::SeqCst));
}
