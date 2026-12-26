use super::*;

struct PanicAfterRelease {
    entered: Sender<()>,
    release: Receiver<()>,
}

impl HttpTransport for PanicAfterRelease {
    fn send(&mut self, _: HttpRequest) -> Result<HttpResponse, TransportError> {
        self.entered.send(()).unwrap();
        self.release.recv_timeout(WAIT).unwrap();
        panic!("synthetic blocked transport panic")
    }
}

impl RedirectFreeTransport for PanicAfterRelease {
    fn send_without_redirects(
        &mut self,
        request: HttpRequest,
    ) -> Result<HttpResponse, TransportError> {
        self.send(request)
    }
}

#[test]
fn panic_stops_admission_and_reports_the_latest_accepted_request() {
    for supersede in [false, true] {
        let (entered, entering) = mpsc::channel();
        let (release, blocked) = mpsc::channel();
        let (waking, woke) = mpsc::channel();
        let (resume, wake_blocked) = mpsc::channel();
        let wake_blocked = Mutex::new(wake_blocked);
        let wake = Arc::new(move || {
            let _ = waking.send(());
            let _ = wake_blocked.lock().unwrap().recv_timeout(WAIT);
        });
        let mut owner = ReadOwner::spawn(
            PanicAfterRelease {
                entered,
                release: blocked,
            },
            wake,
        )
        .unwrap();
        let client = owner.client();
        let first = connect(&client).unwrap();
        entering.recv_timeout(WAIT).unwrap();
        let accepted = if supersede {
            let next = connect(&client).unwrap();
            assert_ne!(first, next);
            next
        } else {
            first
        };
        release.send(()).unwrap();
        woke.recv_timeout(WAIT)
            .expect("terminal result wakes the host");
        // The wake is held open so the worker has not unwound or dropped its
        // receiver. Admission must already be stopped and preserve the result.
        assert_eq!(connect(&client), Err(ReadError::WorkerStopped));
        let event = client.poll().expect("terminal result remains available");
        assert_eq!(event.request_id, accepted);
        assert!(matches!(event.outcome, ReadOutcome::Panicked));
        assert!(client.poll().is_none());
        resume.send(()).unwrap();
        assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Panicked);
        assert_eq!(connect(&client), Err(ReadError::Closed));
    }
}

#[test]
fn panic_does_not_publish_after_cancel_or_close() {
    for close in [false, true] {
        let (entered, entering) = mpsc::channel();
        let (release, blocked) = mpsc::channel();
        let (wake, wakes) = wake_channel();
        let mut owner = ReadOwner::spawn(
            PanicAfterRelease {
                entered,
                release: blocked,
            },
            wake,
        )
        .unwrap();
        let client = owner.client();
        connect(&client).unwrap();
        entering.recv_timeout(WAIT).unwrap();
        if close {
            client.close();
        } else {
            client.cancel();
        }
        release.send(()).unwrap();
        let deadline = Instant::now() + WAIT;
        while !lock(&client.mailbox).stopped {
            assert!(Instant::now() < deadline, "worker did not stop");
            thread::yield_now();
        }
        assert!(client.poll().is_none());
        assert!(wakes.try_recv().is_err());
        assert_eq!(
            connect(&client),
            Err(if close {
                ReadError::Closed
            } else {
                ReadError::WorkerStopped
            })
        );
        assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Panicked);
    }
}

struct Panics;

impl HttpTransport for Panics {
    fn send(&mut self, _: HttpRequest) -> Result<HttpResponse, TransportError> {
        panic!("synthetic transport panic")
    }
}

impl RedirectFreeTransport for Panics {
    fn send_without_redirects(
        &mut self,
        request: HttpRequest,
    ) -> Result<HttpResponse, TransportError> {
        self.send(request)
    }
}

#[test]
fn a_panicked_transport_reports_failure_and_is_joined_as_panicked() {
    let (wake, wakes) = wake_channel();
    let mut owner = ReadOwner::spawn(Panics, wake).unwrap();
    let client = owner.client();
    connect(&client).unwrap();
    wakes.recv_timeout(WAIT).unwrap();
    assert!(matches!(
        client.poll().unwrap().outcome,
        ReadOutcome::Panicked
    ));
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Panicked);
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Panicked);
}
