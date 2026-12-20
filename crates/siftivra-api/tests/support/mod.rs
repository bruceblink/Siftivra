use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// A one-request local HTTP server used by native transport integration tests.
///
/// The fixture binds only to loopback, records the request bytes for assertions,
/// and returns one bounded synthetic response. It never reaches a remote host.
pub struct HttpFixture {
    pub url: String,
    accepted: Arc<AtomicBool>,
    request: Arc<Mutex<Vec<u8>>>,
    worker: JoinHandle<()>,
}

impl HttpFixture {
    pub fn start(status: u16, body: impl AsRef<[u8]>, delay: Duration) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind local fixture");
        let address = listener.local_addr().expect("fixture address");
        let accepted = Arc::new(AtomicBool::new(false));
        let accepted_by_worker = Arc::clone(&accepted);
        let request = Arc::new(Mutex::new(Vec::new()));
        let request_by_worker = Arc::clone(&request);
        let body = body.as_ref().to_vec();
        let worker = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept fixture request");
            accepted_by_worker.store(true, Ordering::Release);
            let request_bytes = read_request(&mut stream);
            *request_by_worker.lock().expect("request mutex") = request_bytes;
            thread::sleep(delay);
            let reason = match status {
                200 => "OK",
                500 => "Internal Server Error",
                503 => "Service Unavailable",
                _ => "Fixture Response",
            };
            let response = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.write_all(&body);
        });
        Self {
            url: format!("http://{address}/fixture"),
            accepted,
            request,
            worker,
        }
    }

    pub fn wait_until_accepted(&self) {
        for _ in 0..1_000 {
            if self.accepted.load(Ordering::Acquire) {
                return;
            }
            thread::sleep(Duration::from_millis(1));
        }
        panic!("fixture did not accept a request");
    }

    pub fn join(self) -> Vec<u8> {
        let Self {
            request, worker, ..
        } = self;
        worker.join().expect("fixture worker");
        request.lock().expect("request mutex").clone()
    }
}

fn read_request(stream: &mut std::net::TcpStream) -> Vec<u8> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut request = Vec::new();
    let mut chunk = [0_u8; 1_024];
    while request.len() < 16 * 1_024 {
        let count = match stream.read(&mut chunk) {
            Ok(count) => count,
            Err(_) => break,
        };
        if count == 0 {
            break;
        }
        request.extend_from_slice(&chunk[..count]);
        if request.windows(4).any(|window| window == b"\r\n\r\n") {
            break;
        }
    }
    request
}
