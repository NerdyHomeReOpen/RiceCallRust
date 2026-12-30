//! A client for Socket.IO 4 over a WebSocket, as far as the App uses it: events both ways, answers to events, and
//! connecting again.
//!
//! One thread reads, one writes; both sleep until there is something to do.

use std::{
    collections::HashMap,
    io,
    net::{Shutdown, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket, protocol::Role};

use super::{
    http::{Address, Failure, Token},
    tls::{self, Pipe, Rules},
};

const HEARTBEAT: Duration = Duration::from_secs(30);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(5);
/// The longest wait before connecting again.
const MAX_DELAY: Duration = Duration::from_secs(20);

/// What the connection tells the App.
#[derive(Debug, PartialEq)]
pub enum Signal {
    Connected,
    /// The connection is lost. It comes back by itself unless the service ended it.
    Disconnected,
    /// The service does not let the user in, and the client stops trying.
    Refused(Failure),
    Event(String, Vec<Value>),
    /// How many milliseconds an answer took.
    Latency(u32),
}

type Answer = Box<dyn FnOnce(Value) + Send>;
type Stream = WebSocket<Pipe>;

enum Command {
    /// A new connection to write to.
    Attach(Box<Stream>),
    Detach,
    Raw(&'static str),
    Emit(&'static str, Vec<Value>, Option<Answer>),
    Leave,
}

pub struct Socket {
    commands: Sender<Command>,
    has_left: Arc<AtomicBool>,
    reader: JoinHandle<()>,
}

impl Socket {
    pub fn connect(address: Address, token: Token, version: &'static str, tell: impl Fn(Signal) + Send + Sync + 'static) -> Self {
        let (commands, inbox) = mpsc::channel();
        let has_left = Arc::new(AtomicBool::new(false));
        let answers: Answers = Default::default();
        let tell: Arc<Tell> = Arc::new(tell);
        // Without rules there is no encrypted connection either.
        let rules = address.is_secure.then(|| tls::rules().inspect_err(|error| eprintln!("no encrypted connection is possible: {error}")).ok()).flatten();
        thread::spawn({
            let (answers, tell) = (answers.clone(), tell.clone());
            move || write(&inbox, &answers, &tell)
        });
        let reader = thread::spawn({
            let (commands, has_left) = (commands.clone(), has_left.clone());
            move || stay_connected(&address, rules.as_ref(), &token, version, &commands, &has_left, &answers, &*tell)
        });
        Self { commands, has_left, reader }
    }

    /// Without a connection the event waits for the next one, as in Socket.IO.
    pub fn emit(&self, event: &'static str, payloads: Vec<Value>) {
        let _ = self.commands.send(Command::Emit(event, payloads, None));
    }

    /// Hands out something that asks the service and waits for the answer, for other threads.
    pub fn asker(&self) -> Asker {
        Asker { commands: self.commands.clone() }
    }

    /// Tells the service that the user leaves and waits a moment for it to close the connection.
    pub fn leave(self) {
        self.has_left.store(true, Ordering::Relaxed);
        let _ = self.commands.send(Command::Leave);
        let end = Instant::now() + Duration::from_secs(1);
        while !self.reader.is_finished() && Instant::now() < end {
            thread::sleep(Duration::from_millis(10));
        }
    }
}

/// Asks the service over the connection. Not for the App's thread, because it waits.
#[derive(Clone)]
pub struct Asker {
    commands: Sender<Command>,
}

impl Asker {
    /// Gives up as soon as `is_wanted` says no.
    pub fn ask(&self, event: &'static str, payload: Value, is_wanted: impl Fn() -> bool) -> Result<Value, Failure> {
        const LOOK_EVERY: Duration = Duration::from_millis(20);
        let (sender, answer) = mpsc::channel();
        let _ = self.commands.send(Command::Emit(event, vec![payload], Some(Box::new(move |value| drop(sender.send(value))))));
        // A lost connection forgets its questions, which ends the wait early.
        let end = Instant::now() + ANSWER_TIMEOUT;
        let answer = loop {
            match answer.recv_timeout(LOOK_EVERY) {
                Err(RecvTimeoutError::Timeout) if is_wanted() && Instant::now() < end => {}
                other => break other,
            }
        };
        match answer {
            Ok(mut answer) if answer["ok"] == true => Ok(answer["data"].take()),
            Ok(answer) => Err(Failure::from_body(answer["error"]["status"].as_u64().unwrap_or(0) as u16, &answer["error"])),
            Err(_) => Err(Failure::no_answer("message:request-timeout")),
        }
    }
}

type Tell = dyn Fn(Signal) + Send + Sync;
type Answers = Arc<Mutex<HashMap<u64, Answer>>>;

fn write(inbox: &Receiver<Command>, answers: &Answers, tell: &Arc<Tell>) {
    let mut stream: Option<Stream> = None;
    let mut waiting: Vec<String> = Vec::new();
    let (mut next_id, mut beats) = (0, 0);
    let mut beat_at = Instant::now();
    loop {
        let command = match &stream {
            Some(_) => inbox.recv_timeout(beat_at.saturating_duration_since(Instant::now())),
            None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let command = match command {
            Ok(command) => command,
            Err(RecvTimeoutError::Timeout) => {
                beat_at = Instant::now() + HEARTBEAT;
                beats += 1;
                let (start, tell) = (Instant::now(), tell.clone());
                Command::Emit("heartbeat", vec![json!({ "seq": beats })], Some(Box::new(move |_| tell(Signal::Latency(start.elapsed().as_millis() as u32)))))
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        // A failed write shows in the reading thread, which connects again.
        match command {
            Command::Attach(new) => {
                let new = stream.insert(*new);
                beat_at = Instant::now();
                for text in waiting.drain(..) {
                    let _ = new.send(Message::text(text));
                }
            }
            Command::Detach => {
                stream = None;
                answers.lock().unwrap().clear();
            }
            Command::Raw(text) => {
                if let Some(stream) = &mut stream {
                    let _ = stream.send(Message::text(text));
                }
            }
            // Whoever waits for an answer asks again. Questions from the time without a connection would only keep the service busy later.
            Command::Emit(_, _, Some(answer)) if stream.is_none() => drop(answer),
            Command::Emit(event, payloads, answer) => {
                let id = answer.map(|answer| {
                    next_id += 1;
                    answers.lock().unwrap().insert(next_id, answer);
                    next_id
                });
                let content = Value::Array(std::iter::once(json!(event)).chain(payloads).collect());
                let text = format!("42{}{content}", id.map_or(String::new(), |id| id.to_string()));
                match &mut stream {
                    Some(stream) => drop(stream.send(Message::text(text))),
                    None => waiting.push(text),
                }
            }
            Command::Leave => {
                if let Some(stream) = &mut stream {
                    // The service closes the connection when it knows that the user left.
                    let _ = stream.send(Message::text(r#"42["disconnectUser"]"#));
                    let _ = stream.get_ref().stream.set_read_timeout(Some(Duration::from_millis(800)));
                }
                return;
            }
        }
    }
}

/// How a connection ended.
enum End {
    /// Never there or lost: try again.
    Lost { was_connected: bool },
    /// The service ended it, and Socket.IO does not come back from that.
    Final,
}

#[allow(clippy::too_many_arguments)]
fn stay_connected(address: &Address, rules: Option<&Rules>, token: &Token, version: &str, commands: &Sender<Command>, has_left: &AtomicBool, answers: &Answers, tell: &Tell) {
    let mut delay = Duration::from_secs(1);
    while !has_left.load(Ordering::Relaxed) {
        // A statement of its own, so that the lock is not held while connected.
        let current = token.lock().unwrap().clone();
        let end = open(address, rules, &current, version).map_or(End::Lost { was_connected: false }, |stream| read(stream, commands, answers, tell));
        let _ = commands.send(Command::Detach);
        match end {
            End::Final => return,
            End::Lost { was_connected: true } => {
                tell(Signal::Disconnected);
                delay = Duration::from_secs(1);
            }
            End::Lost { .. } => {}
        }
        if has_left.load(Ordering::Relaxed) {
            return;
        }
        thread::sleep(delay);
        delay = (delay * 2).min(MAX_DELAY);
    }
}

fn open(address: &Address, rules: Option<&Rules>, token: &str, version: &str) -> Option<Stream> {
    use std::net::ToSocketAddrs;
    let host = format!("{}:{}", address.host, address.port);
    let url = format!("ws://{host}/socket.io/?EIO=4&transport=websocket&token={}&version={version}", encoded(token));
    // "localhost" can be two addresses, of which the service may listen on one.
    let stream = host.to_socket_addrs().ok()?.filter(|address| address.ip().is_loopback()).find_map(|address| TcpStream::connect_timeout(&address, CONNECT_TIMEOUT).ok())?;
    stream.set_nodelay(true).ok()?;
    stream.set_read_timeout(Some(CONNECT_TIMEOUT)).ok()?;
    let pipe = if address.is_secure { Pipe::encrypted(stream, &address.host, rules?.clone()).ok()? } else { Pipe::plain(stream) };
    // "ws" also for an encrypted connection: the pipe takes care of that.
    Some(tungstenite::client(url, pipe).ok()?.0)
}

fn read(mut stream: Stream, commands: &Sender<Command>, answers: &Answers, tell: &Tell) -> End {
    let mut is_connected = false;
    let end = loop {
        let text = match stream.read() {
            Ok(Message::Text(text)) => text,
            Ok(Message::Close(_)) | Err(_) => break End::Lost { was_connected: is_connected },
            Ok(_) => continue,
        };
        let (kind, rest) = text.split_at_checked(1).unwrap_or(("", ""));
        match kind {
            // The connection is open; ask for the namespace. Silence for longer than this means that it is lost.
            "0" => {
                let open: Value = serde_json::from_str(rest).unwrap_or_default();
                let silence = open["pingInterval"].as_u64().unwrap_or(25_000) + open["pingTimeout"].as_u64().unwrap_or(20_000);
                let writer = stream.get_ref().stream.set_read_timeout(Some(Duration::from_millis(silence))).and_then(|()| stream.get_ref().try_clone());
                if stream.send(Message::text("40")).is_err() || writer.is_err() {
                    break End::Lost { was_connected: false };
                }
            }
            "1" => break End::Lost { was_connected: is_connected },
            "2" => drop(commands.send(Command::Raw("3"))),
            "4" => match packet(rest) {
                Some(Packet::Connected) => {
                    let Ok(writer) = writer_of(&stream) else { break End::Lost { was_connected: false } };
                    is_connected = true;
                    let _ = commands.send(Command::Attach(Box::new(writer)));
                    tell(Signal::Connected);
                }
                Some(Packet::Refused(failure)) => {
                    tell(Signal::Refused(failure));
                    break End::Final;
                }
                Some(Packet::Disconnected) => {
                    tell(Signal::Disconnected);
                    break End::Final;
                }
                Some(Packet::Event(name, payloads)) => tell(Signal::Event(name, payloads)),
                Some(Packet::Answer(id, value)) => {
                    let answer = answers.lock().unwrap().remove(&id);
                    if let Some(answer) = answer {
                        answer(value);
                    }
                }
                None => {}
            },
            _ => {}
        }
    };
    let _ = stream.get_ref().stream.shutdown(Shutdown::Both);
    end
}

/// A second end of the same connection, for the thread that writes.
fn writer_of(stream: &Stream) -> io::Result<Stream> {
    Ok(WebSocket::from_raw_socket(stream.get_ref().try_clone()?, Role::Client, None))
}

#[derive(Debug, PartialEq)]
enum Packet {
    Connected,
    Disconnected,
    Event(String, Vec<Value>),
    Answer(u64, Value),
    Refused(Failure),
}

/// Reads a Socket.IO packet, such as `2["name",{…}]`. Packets with binary parts are not used.
fn packet(text: &str) -> Option<Packet> {
    let (kind, rest) = text.split_at_checked(1)?;
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (id, content) = rest.split_at(digits);
    let content: Value = serde_json::from_str(content).unwrap_or_default();
    match kind {
        "0" => Some(Packet::Connected),
        "1" => Some(Packet::Disconnected),
        "2" => {
            let Value::Array(mut parts) = content else { return None };
            let payloads = parts.split_off(1.min(parts.len()));
            Some(Packet::Event(parts.first()?.as_str()?.to_owned(), payloads))
        }
        "3" => Some(Packet::Answer(id.parse().ok()?, content.get(0).cloned().unwrap_or_default())),
        "4" => Some(Packet::Refused(Failure::from_body(content["data"]["status"].as_u64().unwrap_or(0) as u16, &content["data"]))),
        _ => None,
    }
}

fn encoded(text: &str) -> String {
    text.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) { (byte as char).to_string() } else { format!("%{byte:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use tungstenite::handshake::server::{ErrorResponse, Request, Response};

    use super::*;

    const WAIT: Duration = Duration::from_secs(5);

    fn start() -> (TcpListener, Socket, Receiver<Signal>) {
        start_with(Arc::new(Mutex::new("a+b".to_owned())))
    }

    fn start_with(token: Token) -> (TcpListener, Socket, Receiver<Signal>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = Address { host: "127.0.0.1".into(), port: listener.local_addr().unwrap().port(), is_secure: false };
        let (tell, told) = mpsc::channel();
        let socket = Socket::connect(address, token, "0.5.3", move |signal| drop(tell.send(signal)));
        (listener, socket, told)
    }

    #[allow(clippy::result_large_err)]
    fn accept(listener: &TcpListener) -> (Stream, String) {
        let mut path = String::new();
        let look = |request: &Request, response: Response| -> Result<Response, ErrorResponse> {
            path = request.uri().to_string();
            Ok(response)
        };
        let mut stream = tungstenite::accept_hdr(Pipe::plain(listener.accept().unwrap().0), look).unwrap();
        stream.send(Message::text(r#"0{"sid":"x","pingInterval":25000,"pingTimeout":20000}"#)).unwrap();
        assert_eq!(text(&mut stream), "40");
        (stream, path)
    }

    fn text(stream: &mut Stream) -> String {
        stream.read().unwrap().into_text().unwrap().to_string()
    }

    #[test]
    fn a_question_does_not_wait_for_a_connection_or_when_nobody_wants_the_answer() {
        // Nobody listens at this port.
        let port = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
        let socket = Socket::connect(Address::parse(&format!("http://localhost:{port}")).unwrap(), Default::default(), "", |_| ());
        let start = Instant::now();
        assert!(socket.asker().ask("createSfuTransport", json!({}), || true).is_err());
        assert!(start.elapsed() < Duration::from_secs(1), "no connection: {:?}", start.elapsed());

        // A connection that never answers
        let (commands, _inbox) = mpsc::channel();
        let start = Instant::now();
        assert!(Asker { commands }.ask("createSfuTransport", json!({}), || start.elapsed() < Duration::from_millis(100)).is_err());
        assert!(start.elapsed() < Duration::from_secs(1), "not wanted: {:?}", start.elapsed());
    }

    #[test]
    fn requests_can_use_the_token_while_connected() {
        let token: Token = Arc::new(Mutex::new("a".to_owned()));
        let (listener, _socket, told) = start_with(token.clone());
        let (mut stream, _) = accept(&listener);
        stream.send(Message::text(r#"40{"sid":"y"}"#)).unwrap();
        assert_eq!(told.recv_timeout(WAIT), Ok(Signal::Connected));
        assert!(token.try_lock().is_ok());
    }

    #[test]
    fn events_go_both_ways() {
        let (listener, socket, told) = start();
        socket.emit("early", vec![]);
        let (mut stream, path) = accept(&listener);
        assert_eq!(path, "/socket.io/?EIO=4&transport=websocket&token=a%2Bb&version=0.5.3");
        stream.send(Message::text(r#"40{"sid":"y"}"#)).unwrap();
        assert_eq!(told.recv_timeout(WAIT), Ok(Signal::Connected));
        // What was sent before there was a connection comes first, then the heartbeat, whose answer gives the latency.
        assert_eq!(text(&mut stream), r#"42["early"]"#);
        assert_eq!(text(&mut stream), r#"421["heartbeat",{"seq":1}]"#);
        stream.send(Message::text(r#"431[{"seq":1,"t":5}]"#)).unwrap();
        assert!(matches!(told.recv_timeout(WAIT), Ok(Signal::Latency(_))));
        stream.send(Message::text("2")).unwrap();
        assert_eq!(text(&mut stream), "3");
        stream.send(Message::text(r#"42["friendAdd",{"data":1},{"data":2}]"#)).unwrap();
        assert_eq!(told.recv_timeout(WAIT), Ok(Signal::Event("friendAdd".into(), vec![json!({ "data": 1 }), json!({ "data": 2 })])));
        socket.emit("connectServer", vec![json!({ "serverId": "s" })]);
        assert_eq!(text(&mut stream), r#"42["connectServer",{"serverId":"s"}]"#);
        let server = thread::spawn(move || text(&mut stream));
        socket.leave();
        assert_eq!(server.join().unwrap(), r#"42["disconnectUser"]"#);
    }

    #[test]
    fn questions_wait_for_their_answers() {
        let (listener, socket, told) = start();
        let (mut stream, _) = accept(&listener);
        stream.send(Message::text(r#"40{"sid":"y"}"#)).unwrap();
        assert_eq!(told.recv_timeout(WAIT), Ok(Signal::Connected));
        let asker = socket.asker();
        let answers = thread::spawn(move || [1, 2, 3].map(|number| asker.ask("question", json!(number), || true)));
        // The heartbeat asks too.
        let question = |stream: &mut Stream| loop {
            if let Some((id, _)) = text(stream).split_once("[\"question\"") {
                break id[2..].to_owned();
            }
        };
        for answer in [r#"{"ok":true,"data":{"id":"x"}}"#, r#"{"ok":false,"error":{"status":403,"message":"message:permission-denied"}}"#] {
            let id = question(&mut stream);
            stream.send(Message::text(format!("43{id}[{answer}]"))).unwrap();
        }
        // The third one is lost with the connection, long before the time is over.
        question(&mut stream);
        drop(stream);
        let start = Instant::now();
        let [first, second, third] = answers.join().unwrap();
        assert!(start.elapsed() < Duration::from_secs(2));
        assert_eq!(first, Ok(json!({ "id": "x" })));
        assert_eq!(second.unwrap_err().message, "message:permission-denied");
        assert_eq!(third.unwrap_err().status, 0);
    }

    #[test]
    fn a_lost_connection_comes_back() {
        let (listener, socket, told) = start();
        let (mut stream, _) = accept(&listener);
        stream.send(Message::text("40")).unwrap();
        assert_eq!(told.recv_timeout(WAIT), Ok(Signal::Connected));
        drop(stream);
        assert_eq!(told.recv_timeout(WAIT), Ok(Signal::Disconnected));
        let (mut stream, _) = accept(&listener);
        stream.send(Message::text("40")).unwrap();
        assert_eq!(told.recv_timeout(WAIT), Ok(Signal::Connected));
        drop(stream);
        socket.leave();
    }

    #[test]
    fn a_refused_user_is_not_tried_again() {
        let (listener, socket, told) = start();
        let (mut stream, _) = accept(&listener);
        stream.send(Message::text(r#"44{"message":"x","data":{"status":401,"message":"message:login-required"}}"#)).unwrap();
        let Ok(Signal::Refused(failure)) = told.recv_timeout(WAIT) else { panic!("not refused") };
        assert!(failure.is_session() && failure.status == 401);
        listener.set_nonblocking(true).unwrap();
        thread::sleep(Duration::from_millis(1200));
        assert!(listener.accept().is_err());
        socket.leave();
    }
}
