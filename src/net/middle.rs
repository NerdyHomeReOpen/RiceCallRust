//! Stands between the App and the test service, for tests: loses connections, changes answers and says what the service seldom says.

use std::{
    collections::HashMap,
    io::{self, ErrorKind, Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream, UdpSocket},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
    },
    thread,
    time::Duration,
};

use serde_json::{Value, json};

use super::tls::tests::Identity;

const SERVICE: &str = "localhost:4500";
const TURN: Duration = Duration::from_millis(50);

type Change = Box<dyn Fn(&mut Value) + Send>;

#[derive(Default)]
struct State {
    is_cut: AtomicBool,
    /// The first line of every request, with the token it came with.
    asked: Mutex<Vec<(String, String)>>,
    /// Answers that are changed, by the start of the path.
    changes: Mutex<Vec<(&'static str, Change)>>,
    /// Events to be said on the connections that are open.
    events: Mutex<Vec<String>>,
}

/// Passes everything on to the service until it is cut.
pub struct Middleman {
    pub port: u16,
    state: Arc<State>,
}

impl Middleman {
    pub fn start() -> Self {
        Self::start_at(0)
    }

    pub fn start_at(port: u16) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
        let state = Arc::new(State::default());
        let port = listener.local_addr().unwrap().port();
        thread::spawn({
            let state = state.clone();
            move || {
                for incoming in listener.incoming().filter_map(Result::ok) {
                    let state = state.clone();
                    // Without a connection, nothing answers.
                    if !state.is_cut.load(Relaxed) {
                        thread::spawn(move || serve(incoming, &state));
                    }
                }
            }
        });
        Self { port, state }
    }

    pub fn address(&self) -> String {
        format!("http://localhost:{}", self.port)
    }

    /// Another door that only takes encrypted connections. Returns its address.
    pub fn encrypt(&self, identity: Identity) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let (own, inner) = (listener.local_addr().unwrap().port(), self.port);
        let identity = Arc::new(identity);
        thread::spawn(move || {
            for incoming in listener.incoming().filter_map(Result::ok) {
                let identity = identity.clone();
                thread::spawn(move || {
                    let Ok(mut client) = identity.accept(incoming) else { return };
                    let mut service = TcpStream::connect(("127.0.0.1", inner)).unwrap();
                    let (mut to_service, mut to_client) = (service.try_clone().unwrap(), client.try_clone().unwrap());
                    thread::spawn(move || {
                        let _ = io::copy(&mut client, &mut to_service);
                        let _ = to_service.shutdown(Shutdown::Write);
                    });
                    let _ = io::copy(&mut service, &mut to_client);
                    let _ = to_client.stream.shutdown(Shutdown::Both);
                });
            }
        });
        format!("https://localhost:{own}")
    }

    /// How many requests came.
    pub fn count(&self) -> usize {
        self.state.asked.lock().unwrap().len()
    }

    pub fn cut(&self, is_cut: bool) {
        self.state.is_cut.store(is_cut, Relaxed);
    }

    /// Changes the data of every answer to requests that start with `path`.
    pub fn change(&self, path: &'static str, change: impl Fn(&mut Value) + Send + 'static) {
        self.state.changes.lock().unwrap().push((path, Box::new(change)));
    }

    /// Says an event as if it came from the service.
    pub fn say(&self, event: &str, payload: Value) {
        self.state.events.lock().unwrap().push(format!("42{}", json!([event, payload])));
    }

    /// The tokens of the requests that start with `path`, the oldest first.
    pub fn tokens(&self, path: &str) -> Vec<String> {
        self.state.asked.lock().unwrap().iter().filter(|(asked, _)| asked.starts_with(path)).map(|(_, token)| token.clone()).collect()
    }
}

fn serve(mut client: TcpStream, state: &Arc<State>) {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        if !matches!(client.read(&mut byte), Ok(1)) {
            return;
        }
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).unwrap();
    let path = head.split(' ').nth(1).unwrap_or_default().to_owned();
    let is_socket = path.starts_with("/socket.io/");
    let token = if is_socket { path.split(['?', '&']).find_map(|part| part.strip_prefix("token=")) } else { head.lines().find_map(|line| line.strip_prefix("authorization: Bearer ").or(line.strip_prefix("Authorization: Bearer "))) };
    state.asked.lock().unwrap().push((path.clone(), token.unwrap_or_default().to_owned()));

    // One request for each connection, so that every request is seen here.
    let head = if is_socket { head } else { head.replacen("\r\n", "\r\nConnection: close\r\n", 1) };
    let is_changed = state.changes.lock().unwrap().iter().any(|(start, _)| path.starts_with(start));
    // An answer to HTTP/1.0 comes in one piece.
    let head = if is_changed { head.replacen("HTTP/1.1", "HTTP/1.0", 1) } else { head };
    let mut service = TcpStream::connect(SERVICE).unwrap();
    service.write_all(head.as_bytes()).unwrap();

    if is_changed {
        let mut answer = Vec::new();
        let _ = service.read_to_end(&mut answer);
        let _ = client.write_all(&changed(&answer, &path, state));
        return;
    }
    let (from_client, from_service) = (client.try_clone().unwrap(), service.try_clone().unwrap());
    let others = state.clone();
    thread::spawn(move || pass(from_client, service, &others, false));
    pass(from_service, client, state, is_socket);
}

fn changed(answer: &[u8], path: &str, state: &State) -> Vec<u8> {
    let end = answer.windows(4).position(|four| four == b"\r\n\r\n").unwrap() + 4;
    let head = String::from_utf8_lossy(&answer[..end]).to_lowercase();
    assert!(!head.contains("chunked") && !head.contains("content-encoding"), "{head}");
    let mut body: Value = serde_json::from_slice(&answer[end..]).unwrap();
    for (start, change) in &*state.changes.lock().unwrap() {
        if path.starts_with(start) {
            change(&mut body["data"]);
        }
    }
    let body = body.to_string();
    format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).into_bytes()
}

fn pass(mut from: TcpStream, mut to: TcpStream, state: &State, says_events: bool) {
    from.set_read_timeout(Some(TURN)).unwrap();
    let mut bytes = [0; 4096];
    while !state.is_cut.load(Relaxed) {
        match from.read(&mut bytes) {
            Ok(0) => break,
            Ok(count) if to.write_all(&bytes[..count]).is_err() => break,
            Err(error) if !matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => break,
            // The service is silent now, so this is not in the middle of what it says.
            Err(_) if says_events => {
                for event in state.events.lock().unwrap().drain(..) {
                    let _ = to.write_all(&frame(&event));
                }
            }
            _ => {}
        }
    }
    let _ = to.shutdown(Shutdown::Both);
}

/// A text of a WebSocket, as a service sends it.
fn frame(text: &str) -> Vec<u8> {
    let mut frame = vec![0x81];
    match text.len() {
        length @ 0..126 => frame.push(length as u8),
        length => {
            frame.push(126);
            frame.extend((length as u16).to_be_bytes());
        }
    }
    frame.extend(text.as_bytes());
    frame
}

/// Leads the voice of all rooms through this program until it is dropped, so that it can be lost.
pub struct Detour {
    line: Arc<Line>,
}

#[derive(Default)]
struct Line {
    is_cut: AtomicBool,
    /// Bytes on their way to the service.
    sent: AtomicUsize,
}

/// The ports of the service and the ones that stand for them.
static DETOUR: Mutex<Option<(Arc<Line>, HashMap<u16, u16>)>> = Mutex::new(None);

impl Detour {
    pub fn start() -> Self {
        let line = Arc::new(Line::default());
        *DETOUR.lock().unwrap() = Some((line.clone(), HashMap::new()));
        Self { line }
    }

    pub fn cut(&self, is_cut: bool) {
        self.line.is_cut.store(is_cut, Relaxed);
    }

    /// The bytes that all rooms sent since the last time this was asked.
    pub fn take_sent(&self) -> usize {
        self.line.sent.swap(0, Relaxed)
    }
}

impl Drop for Detour {
    fn drop(&mut self) {
        *DETOUR.lock().unwrap() = None;
    }
}

/// Changes the ways to the service that a transport offers.
pub fn lead_around(candidates: &mut Vec<Value>) {
    let mut detour = DETOUR.lock().unwrap();
    let Some((line, ports)) = &mut *detour else { return };
    candidates.retain(|candidate| candidate["protocol"] == "udp");
    for candidate in candidates {
        let port = candidate["port"].as_u64().unwrap() as u16;
        candidate["port"] = (*ports.entry(port).or_insert_with(|| relay(port, line.clone()))).into();
    }
}

fn relay(port: u16, line: Arc<Line>) -> u16 {
    let front = UdpSocket::bind("127.0.0.1:0").unwrap();
    let own = front.local_addr().unwrap().port();
    thread::spawn(move || {
        let mut ways: HashMap<SocketAddr, UdpSocket> = HashMap::new();
        let mut bytes = [0; 2048];
        while let Ok((count, client)) = front.recv_from(&mut bytes) {
            let back = ways.entry(client).or_insert_with(|| {
                let back = UdpSocket::bind("127.0.0.1:0").unwrap();
                back.connect(("127.0.0.1", port)).unwrap();
                let (from, front, line) = (back.try_clone().unwrap(), front.try_clone().unwrap(), line.clone());
                thread::spawn(move || {
                    let mut bytes = [0; 2048];
                    while let Ok(count) = from.recv(&mut bytes) {
                        if !line.is_cut.load(Relaxed) {
                            let _ = front.send_to(&bytes[..count], client);
                        }
                    }
                });
                back
            });
            if !line.is_cut.load(Relaxed) {
                line.sent.fetch_add(count, Relaxed);
                let _ = back.send(&bytes[..count]);
            }
        }
    });
    own
}
