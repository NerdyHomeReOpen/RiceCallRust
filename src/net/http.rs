//! HTTP requests to Main Service, with the rules of `shared/api-error.ts` for failures and repeats.

use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use base64::prelude::*;
use serde_json::{Value, json};

use super::{APP_VERSION, tls};

const MAX_RETRIES: u32 = 3;
/// Reads give up after this long. Writes wait, since a lost answer may still mean that the write happened.
const READ_TIMEOUT: Duration = Duration::from_secs(15);

/// Why something did not work; `message` is the translation key that identifies it. Status 0 means that no answer came.
#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    pub status: u16,
    pub message: String,
    pub data: Value,
}

impl Failure {
    pub fn no_answer(message: &str) -> Self {
        Self { status: 0, message: message.to_owned(), data: Value::Null }
    }

    /// Gateways answer with HTML or nothing; that means the service cannot be reached.
    pub fn from_body(status: u16, body: &Value) -> Self {
        match body["message"].as_str() {
            Some(message) => Self { status, message: message.to_owned(), data: body["data"].clone() },
            None => Self { status: if status == 0 { 502 } else { status }, message: "message:service-unavailable".to_owned(), data: Value::Null },
        }
    }

    /// The token is no longer valid.
    pub fn is_session(&self) -> bool {
        self.message == "message:login-required"
    }

    /// The login is refused for good. Anything else, such as no answer, says nothing about it.
    pub fn ends_login(&self) -> bool {
        self.is_session() || matches!(self.message.as_str(), "message:account-suspended" | "message:unactivated-account")
    }

    fn should_retry(&self, is_read: bool) -> bool {
        if is_read { matches!(self.status, 0 | 502..=504 | 520..=524) } else { self.status == 503 }
    }
}

/// Where the service runs. Only this computer is allowed, so that the trial can never reach a real one.
#[derive(Clone, Debug, PartialEq)]
pub struct Address {
    pub host: String,
    pub port: u16,
    /// HTTPS and WSS instead of HTTP and WS.
    pub is_secure: bool,
}

impl Address {
    pub fn parse(url: &str) -> Result<Self, String> {
        let refuse = |why: &str| Err(format!("{url}: {why}"));
        let Some((scheme, rest)) = url.trim().split_once("://") else { return refuse("must start with http:// or https://") };
        let is_secure = match scheme {
            "http" | "ws" => false,
            "https" | "wss" => true,
            _ => return refuse("must start with http:// or https://"),
        };
        let rest = rest.trim_end_matches('/');
        let (host, port) = match rest.rsplit_once(':') {
            Some((host, port)) => (host, port.parse().ok()),
            None => (rest, Some(if is_secure { 443 } else { 80 })),
        };
        match port {
            Some(port) if matches!(host, "localhost" | "127.0.0.1" | "[::1]") => Ok(Self { host: host.to_owned(), port, is_secure }),
            Some(_) => refuse("only a service on this computer is allowed"),
            None => refuse("the port is not a number"),
        }
    }
}

impl std::fmt::Display for Address {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}://{}:{}", if self.is_secure { "https" } else { "http" }, self.host, self.port)
    }
}

/// Whether a file is on this computer; nothing else is ever read.
pub fn is_here(url: &str) -> bool {
    url.char_indices().filter(|(_, c)| *c == '/').nth(2).is_some_and(|(end, _)| Address::parse(&url[..end]).is_ok())
}

/// The id of the user, which is written in the middle part of the token.
pub fn user_id_of(token: &str) -> Option<String> {
    let content = BASE64_URL_SAFE_NO_PAD.decode(token.split('.').nth(1)?).ok()?;
    Some(serde_json::from_slice::<Value>(&content).ok()?["userId"].as_str()?.to_owned())
}

/// The token of the signed-in user. The service may send a new one at any time.
pub type Token = Arc<Mutex<String>>;

pub struct Service {
    pub base: String,
    agent: ureq::Agent,
    pub token: Token,
    /// Held while the token is renewed. Each renewal ends the token before it, so there may only be one.
    renewal: Mutex<()>,
}

impl Service {
    pub fn new(address: &Address) -> Self {
        // No proxy and no redirects: both would lead away from this computer.
        let config = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).max_redirects_will_error(false).proxy(None).tls_config(tls::for_requests());
        Self { base: address.to_string(), agent: config.build().into(), token: Token::default(), renewal: Mutex::default() }
    }

    /// Whether one request is answered at all.
    #[cfg(test)]
    pub fn try_once(&self, path: &str) -> bool {
        self.agent.get(format!("{}{path}", self.base)).call().is_ok()
    }

    pub fn get(&self, path: &str, query: &[(&str, String)]) -> Result<Value, Failure> {
        self.ask(true, |token| {
            let mut request = self.agent.get(format!("{}{path}", self.base)).header("Authorization", token);
            for (name, value) in query.iter().filter(|(_, value)| !value.is_empty()) {
                request = request.query(name, value);
            }
            read(request.config().timeout_global(Some(READ_TIMEOUT)).build().call())
        })
    }

    pub fn post(&self, path: &str, body: &Value) -> Result<Value, Failure> {
        self.ask(false, |token| {
            let request = self.agent.post(format!("{}{path}", self.base)).header("Authorization", token);
            read(request.content_type("application/json").send(body.to_string()))
        })
    }

    /// Sends the file of a picture; the service keeps it in its own format.
    pub fn upload(&self, folder: &str, name: &str, picture: &[u8]) -> Result<Value, Failure> {
        const BOUNDARY: &str = "ricecall-rust-7f3a91c04e";
        let mut body = Vec::new();
        for (field, value) in [("folder", folder), ("imageName", name)] {
            body.extend(format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{field}\"\r\n\r\n{value}\r\n").into_bytes());
        }
        body.extend(format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"image\"; filename=\"{name}.png\"\r\nContent-Type: image/png\r\n\r\n").into_bytes());
        body.extend(picture);
        body.extend(format!("\r\n--{BOUNDARY}--\r\n").into_bytes());
        self.ask(false, |token| {
            let request = self.agent.post(format!("{}/upload/image", self.base)).header("Authorization", token);
            read(request.content_type(format!("multipart/form-data; boundary={BOUNDARY}")).send(&body[..]))
        })
    }

    /// The bytes of a file on this service, for pictures.
    pub fn file(&self, url: &str) -> Option<Vec<u8>> {
        if !is_here(url) {
            return None;
        }
        let mut answer = self.agent.get(url).config().timeout_global(Some(READ_TIMEOUT)).build().call().ok()?;
        answer.status().is_success().then(|| answer.body_mut().read_to_vec().ok())?
    }

    pub fn token(&self) -> String {
        self.token.lock().unwrap().clone()
    }

    /// Sends a request with the token, and once more with a new one when it was too old.
    fn ask(&self, is_read: bool, send: impl Fn(&str) -> Result<Value, Failure>) -> Result<Value, Failure> {
        let token = self.token();
        let result = repeat(is_read, || send(&format!("Bearer {token}")));
        if token.is_empty() || !result.as_ref().is_err_and(Failure::is_session) {
            return result;
        }
        self.renew(&token)?;
        let token = self.token();
        repeat(is_read, || send(&format!("Bearer {token}")))
    }

    /// The service gives a new token for the last one of a user, also when that one is too old for requests.
    fn renew(&self, old: &str) -> Result<(), Failure> {
        let _turn = self.renewal.lock().unwrap();
        // Another request was faster.
        if self.token() != old {
            return Ok(());
        }
        let body = json!({ "token": old, "version": APP_VERSION }).to_string();
        let answer = repeat(false, || read(self.agent.post(format!("{}/token/verify", self.base)).content_type("application/json").send(&body)))?;
        *self.token.lock().unwrap() = answer["token"].as_str().unwrap_or_default().to_owned();
        Ok(())
    }
}

fn read(answer: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, Failure> {
    let mut answer = answer.map_err(|error| Failure::no_answer(if matches!(error, ureq::Error::Timeout(_)) { "message:request-timeout" } else { "message:service-unavailable" }))?;
    let status = answer.status();
    let body = answer.body_mut().read_to_string().ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()).unwrap_or_default();
    // An answer without a JSON object is not one of the service.
    if status.is_success() && body.is_object() { Ok(body["data"].clone()) } else { Err(Failure::from_body(status.as_u16(), if status.is_success() { &Value::Null } else { &body })) }
}

/// Reads are repeated when no answer or a gateway error came back, writes only when the service says that it did not do them.
fn repeat(is_read: bool, send: impl Fn() -> Result<Value, Failure>) -> Result<Value, Failure> {
    let mut attempt = 0;
    loop {
        match send() {
            Err(failure) if attempt < MAX_RETRIES && failure.should_retry(is_read) => thread::sleep(Duration::from_millis(500 << attempt)),
            result => return result,
        }
        attempt += 1;
    }
}

#[cfg(test)]
pub mod tests {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
    };

    use super::*;

    /// A service that answers one request after the other with these statuses and bodies, and gives back what was asked.
    /// It has no events: whoever wants a connection for them is sent away.
    pub fn answer_with(answers: Vec<(u16, &'static str)>) -> (Address, thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = Address { host: "127.0.0.1".into(), port: listener.local_addr().unwrap().port(), is_secure: false };
        let server = thread::spawn(move || {
            let (mut asked, mut answers) = (Vec::new(), answers.into_iter().peekable());
            while let Some((status, body)) = answers.peek() {
                let mut stream = (0..500).find_map(|_| listener.accept().ok().or_else(|| { thread::sleep(Duration::from_millis(10)); None })).expect("nobody asked").0;
                stream.set_nonblocking(false).unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let (mut head, mut length) = (String::new(), 0);
                while !head.ends_with("\r\n\r\n") {
                    let start = head.len();
                    reader.read_line(&mut head).unwrap();
                    if let Some(value) = head[start..].to_ascii_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                }
                let mut content = vec![0; length];
                reader.read_exact(&mut content).unwrap();
                if head.starts_with("GET /socket.io/") {
                    continue;
                }
                asked.push(format!("{}|{}", head.lines().next().unwrap(), String::from_utf8(content).unwrap()));
                write!(stream, "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
                answers.next();
            }
            asked
        });
        (address, server)
    }

    #[test]
    fn only_this_computer_is_allowed() {
        assert_eq!(Address::parse("http://localhost:4500/"), Ok(Address { host: "localhost".into(), port: 4500, is_secure: false }));
        assert_eq!(Address::parse("ws://127.0.0.1:4500").unwrap().port, 4500);
        assert_eq!(Address::parse("https://localhost"), Ok(Address { host: "localhost".into(), port: 443, is_secure: true }));
        for url in ["ftp://localhost:4500", "localhost:4500", "https://example.com", "http://example.com", "http://192.168.0.2:4500", "http://localhost.example.com:80", "http://user@localhost.evil:80", "http://localhost:x"] {
            assert!(Address::parse(url).is_err(), "{url}");
        }
        assert!(is_here("http://localhost:4500/images/a.webp?t=1"));
        assert!(!is_here("http://example.com/a.webp") && !is_here("http://localhost:4500@example.com/a") && !is_here("http://localhost"));
    }

    #[test]
    fn a_read_is_repeated_when_a_gateway_fails() {
        let (address, server) = answer_with(vec![(502, "<html>"), (200, r#"{"data":[1],"message":""}"#)]);
        let service = Service::new(&address);
        assert_eq!(service.get("/friends", &[("userId", "a b".into()), ("page", String::new())]), Ok(json!([1])));
        assert_eq!(server.join().unwrap(), ["GET /friends?userId=a%20b HTTP/1.1|"; 2]);
    }

    #[test]
    fn a_refused_write_is_sent_once() {
        let (address, server) = answer_with(vec![(429, r#"{"message":"message:too-many-requests","data":{"retryAfterSeconds":3}}"#)]);
        let service = Service::new(&address);
        let failure = service.post("/account/login", &json!({ "account": "a" })).unwrap_err();
        assert_eq!((failure.status, failure.message.as_str(), &failure.data["retryAfterSeconds"]), (429, "message:too-many-requests", &json!(3)));
        assert_eq!(server.join().unwrap(), [r#"POST /account/login HTTP/1.1|{"account":"a"}"#]);
    }

    const TOO_OLD: (u16, &str) = (401, r#"{"message":"message:login-required"}"#);

    #[test]
    fn a_token_that_is_too_old_is_renewed_and_the_request_repeated() {
        let (address, server) = answer_with(vec![TOO_OLD, (200, r#"{"data":{"token":"new"}}"#), (200, r#"{"data":[1]}"#)]);
        let service = Service::new(&address);
        *service.token.lock().unwrap() = "old".into();
        assert_eq!(service.get("/friends", &[]), Ok(json!([1])));
        assert_eq!(*service.token.lock().unwrap(), "new");
        assert_eq!(server.join().unwrap(), ["GET /friends HTTP/1.1|".to_owned(), format!(r#"POST /token/verify HTTP/1.1|{{"token":"old","version":"{APP_VERSION}"}}"#), "GET /friends HTTP/1.1|".into()]);
    }

    #[test]
    fn a_renewal_that_gets_no_answer_does_not_end_the_session() {
        let (address, server) = answer_with(vec![TOO_OLD, (500, r#"{"message":"message:verify-token-failed"}"#)]);
        let service = Service::new(&address);
        *service.token.lock().unwrap() = "old".into();
        let failure = service.post("/friend", &json!({})).unwrap_err();
        assert!(!failure.is_session() && failure.message == "message:verify-token-failed");
        assert_eq!(*service.token.lock().unwrap(), "old");
        server.join().unwrap();
    }

    #[test]
    fn a_refused_login_is_not_renewed() {
        let (address, server) = answer_with(vec![TOO_OLD]);
        let service = Service::new(&address);
        assert!(service.post("/token/verify", &json!({ "token": "old" })).unwrap_err().is_session());
        assert_eq!(server.join().unwrap().len(), 1);
    }

    #[test]
    fn requests_at_the_same_time_share_one_renewal() {
        let (address, server) = answer_with(vec![TOO_OLD, TOO_OLD, (200, r#"{"data":{"token":"new"}}"#), (200, r#"{"data":[1]}"#), (200, r#"{"data":[1]}"#)]);
        let service = Service::new(&address);
        *service.token.lock().unwrap() = "old".into();
        thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| assert_eq!(service.get("/friends", &[]), Ok(json!([1]))));
            }
        });
        assert_eq!(server.join().unwrap().iter().filter(|asked| asked.starts_with("POST /token/verify")).count(), 1);
    }

    #[test]
    fn a_redirect_is_not_followed() {
        let (address, server) = answer_with(vec![(302, "")]);
        let service = Service::new(&address);
        assert_eq!(service.get("/user", &[]).unwrap_err().message, "message:service-unavailable");
        server.join().unwrap();
    }
}
