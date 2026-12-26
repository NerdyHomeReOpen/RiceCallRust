//! HTTP requests to Main Service, with the rules of `shared/api-error.ts` for failures and repeats.

use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use serde_json::Value;

use super::tls;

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

/// Whether a file is on this computer; nothing else is ever read.
pub fn is_here(url: &str) -> bool {
    url.char_indices().filter(|(_, c)| *c == '/').nth(2).is_some_and(|(end, _)| Address::parse(&url[..end]).is_ok())
}

/// The token of the signed-in user. The service may send a new one at any time.
pub type Token = Arc<Mutex<String>>;

pub struct Service {
    base: String,
    agent: ureq::Agent,
    pub token: Token,
}

impl Service {
    pub fn new(address: &Address) -> Self {
        // No proxy and no redirects: both would lead away from this computer.
        let config = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).max_redirects_will_error(false).proxy(None).tls_config(tls::for_requests());
        let scheme = if address.is_secure { "https" } else { "http" };
        Self { base: format!("{scheme}://{}:{}", address.host, address.port), agent: config.build().into(), token: Token::default() }
    }

    /// Whether one request is answered at all.
    #[cfg(test)]
    pub fn try_once(&self, path: &str) -> bool {
        self.agent.get(format!("{}{path}", self.base)).call().is_ok()
    }

    pub fn get(&self, path: &str, query: &[(&str, String)]) -> Result<Value, Failure> {
        repeat(true, || {
            let mut request = self.agent.get(format!("{}{path}", self.base)).header("Authorization", self.authorization());
            for (name, value) in query.iter().filter(|(_, value)| !value.is_empty()) {
                request = request.query(name, value);
            }
            read(request.config().timeout_global(Some(READ_TIMEOUT)).build().call())
        })
    }

    pub fn post(&self, path: &str, body: &Value) -> Result<Value, Failure> {
        repeat(false, || {
            let request = self.agent.post(format!("{}{path}", self.base)).header("Authorization", self.authorization());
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
        repeat(false, || {
            let request = self.agent.post(format!("{}/upload/image", self.base)).header("Authorization", self.authorization());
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

    fn authorization(&self) -> String {
        format!("Bearer {}", self.token.lock().unwrap())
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
mod tests {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
    };

    use serde_json::json;

    use super::*;

    /// Answers one request after the other with these statuses and bodies, and gives back what was asked.
    fn answer_with(answers: Vec<(u16, &'static str)>) -> (Service, thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = Address { host: "127.0.0.1".into(), port: listener.local_addr().unwrap().port(), is_secure: false };
        let server = thread::spawn(move || {
            let mut asked = Vec::new();
            for (status, body) in answers {
                let (mut stream, _) = listener.accept().unwrap();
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
                asked.push(format!("{}|{}", head.lines().next().unwrap(), String::from_utf8(content).unwrap()));
                write!(stream, "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
            asked
        });
        (Service::new(&address), server)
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
        let (service, server) = answer_with(vec![(502, "<html>"), (200, r#"{"data":[1],"message":""}"#)]);
        assert_eq!(service.get("/friends", &[("userId", "a b".into()), ("page", String::new())]), Ok(json!([1])));
        assert_eq!(server.join().unwrap(), ["GET /friends?userId=a%20b HTTP/1.1|"; 2]);
    }

    #[test]
    fn a_refused_write_is_sent_once() {
        let (service, server) = answer_with(vec![(429, r#"{"message":"message:too-many-requests","data":{"retryAfterSeconds":3}}"#)]);
        let failure = service.post("/account/login", &json!({ "account": "a" })).unwrap_err();
        assert_eq!((failure.status, failure.message.as_str(), &failure.data["retryAfterSeconds"]), (429, "message:too-many-requests", &json!(3)));
        assert_eq!(server.join().unwrap(), [r#"POST /account/login HTTP/1.1|{"account":"a"}"#]);
    }

    #[test]
    fn a_redirect_is_not_followed() {
        let (service, server) = answer_with(vec![(302, "")]);
        assert_eq!(service.get("/user", &[]).unwrap_err().message, "message:service-unavailable");
        server.join().unwrap();
    }
}
