use super::{reload_callback, PendingReload};

#[derive(Debug)]
enum Event {
    Css(PendingReload),
    Config(PendingReload),
    Busy,
}

#[test]
fn edits_coalesce_until_the_handler_starts_reading() {
    let (tx, rx) = async_channel::bounded(3);
    let css = reload_callback(&tx, Event::Css);
    let config = reload_callback(&tx, Event::Config);
    css();
    css();
    config();
    let Event::Css(first) = rx.try_recv().expect("CSS event") else {
        panic!("wrong initial event");
    };
    first.begin();
    // New writes during the read need a trailing event even while config is waiting
    css();
    css();
    let Event::Config(request) = rx.try_recv().expect("config change") else {
        panic!("config was not independent");
    };
    request.begin();
    assert!(matches!(rx.try_recv(), Ok(Event::Css(_))));
    assert!(rx.is_empty());
}

#[gtk::test]
fn full_queue_wakes_on_capacity_and_keeps_both_files_pending() {
    let (tx, rx) = async_channel::bounded(1);
    tx.try_send(Event::Busy).expect("fill queue");
    let css = reload_callback(&tx, Event::Css);
    let config = reload_callback(&tx, Event::Config);
    css();
    config();
    css();
    let context = gtk::glib::MainContext::default();
    context.block_on(async {
        gtk::glib::future_with_timeout(std::time::Duration::from_secs(2), async {
            let mut received = [false; 2];
            assert!(matches!(rx.recv().await, Ok(Event::Busy)));
            for _ in 0..2 {
                match rx.recv().await.expect("deferred reload") {
                    Event::Css(request) => {
                        received[0] = true;
                        request.begin();
                    }
                    Event::Config(request) => {
                        received[1] = true;
                        request.begin();
                    }
                    Event::Busy => panic!("duplicate event"),
                }
            }
            assert_eq!(received, [true, true]);
        })
        .await
        .expect("pending reloads must drain");
    });
    assert!(rx.is_empty());
}

#[test]
fn simultaneous_changes_publish_one_event() {
    let (tx, rx) = async_channel::bounded(8);
    let config = reload_callback(&tx, Event::Config);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(&config);
        }
    });
    assert_eq!(rx.len(), 1);
}

#[test]
fn immediate_receiver_can_accept_a_follow_up() {
    use std::future::Future;
    use std::sync::Arc;
    use std::task::{Context, Wake, Waker};

    // A waiting receiver can start processing synchronously inside try_send
    struct ReadOnWake(async_channel::Receiver<Event>);
    impl Wake for ReadOnWake {
        fn wake(self: Arc<Self>) {
            let Event::Config(request) = self.0.try_recv().expect("immediate delivery") else {
                panic!("wrong reload");
            };
            request.begin();
        }
    }

    let (tx, rx) = async_channel::bounded(1);
    let config = reload_callback(&tx, Event::Config);
    {
        let waker = Waker::from(Arc::new(ReadOnWake(rx.clone())));
        let mut receive = std::pin::pin!(rx.recv());
        assert!(receive
            .as_mut()
            .poll(&mut Context::from_waker(&waker))
            .is_pending());
        config();
    }
    config();
    assert!(matches!(rx.try_recv(), Ok(Event::Config(_))));
}
