//! Encrypted connections. The operating system decides which certificates are good, in every build.
//!
//! Only the tests of this crate may trust a certificate of their own; the program has no switch for it.

use std::{
    io::{self, ErrorKind, Read, Write},
    net::TcpStream,
    sync::{Arc, Mutex, MutexGuard},
};

use rustls::{ClientConfig, ClientConnection, Connection, crypto::CryptoProvider, pki_types::ServerName};
use rustls_platform_verifier::BuilderVerifierExt as _;
use ureq::tls::{RootCerts, TlsConfig};

/// rustls discourages ring only because it has no post-quantum key exchange. The other choice, aws-lc-rs, builds a large
/// library in C, which matters more here for now.
#[allow(deprecated)]
fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// The rules for requests.
pub fn for_requests() -> TlsConfig {
    TlsConfig::builder().unversioned_rustls_crypto_provider(provider()).root_certs(roots()).build()
}

fn roots() -> RootCerts {
    #[cfg(test)]
    if let Some(certificate) = tests::trusted() {
        return RootCerts::from(vec![ureq::tls::Certificate::from_der(&certificate).to_owned()]);
    }
    RootCerts::PlatformVerifier
}

/// The same rules for connections that stay open.
pub type Rules = Arc<ClientConfig>;

pub fn rules() -> Result<Rules, rustls::Error> {
    let builder = ClientConfig::builder_with_provider(provider()).with_safe_default_protocol_versions()?;
    #[cfg(test)]
    if let Some(certificate) = tests::trusted() {
        let mut roots = rustls::RootCertStore::empty();
        roots.add(certificate)?;
        return Ok(Arc::new(builder.with_root_certificates(roots).with_no_client_auth()));
    }
    Ok(Arc::new(builder.with_platform_verifier()?.with_no_client_auth()))
}

/// A connection, encrypted or not, whose two ends may be used by two threads: one that reads and one that writes.
pub struct Pipe {
    pub stream: TcpStream,
    secret: Option<Arc<Secret>>,
}

/// Neither lock is held while waiting for something to arrive, and `state` never while waiting for the network at all:
/// two sides that both send much would wait for each other.
struct Secret {
    state: Mutex<State>,
    /// Held by whoever sends, so that everything leaves in the order in which it was encrypted.
    turn: Mutex<()>,
}

struct State {
    connection: Connection,
    /// What has arrived and is not decrypted yet.
    arrived: Vec<u8>,
}

impl Pipe {
    pub fn plain(stream: TcpStream) -> Self {
        Self { stream, secret: None }
    }

    /// The certificate has to be a good one for `host`, or there is no connection.
    pub fn encrypted(stream: TcpStream, host: &str, rules: Rules) -> io::Result<Self> {
        let name = ServerName::try_from(host.trim_matches(['[', ']']).to_owned()).map_err(io::Error::other)?;
        let connection = ClientConnection::new(rules, name).map_err(io::Error::other)?;
        Self::greet(stream, connection.into())
    }

    /// Both sides agree on their keys, before anybody else uses the connection.
    fn greet(mut stream: TcpStream, mut connection: Connection) -> io::Result<Self> {
        while connection.is_handshaking() {
            connection.complete_io(&mut stream)?;
        }
        let state = Mutex::new(State { connection, arrived: Vec::new() });
        Ok(Self { stream, secret: Some(Arc::new(Secret { state, turn: Mutex::default() })) })
    }

    pub fn try_clone(&self) -> io::Result<Self> {
        Ok(Self { stream: self.stream.try_clone()?, secret: self.secret.clone() })
    }
}

impl State {
    /// Reads what can be read without waiting; `None` when more has to arrive first.
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<Option<usize>> {
        loop {
            match self.connection.reader().read(bytes) {
                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                done => return done.map(Some),
            }
            if self.arrived.is_empty() {
                return Ok(None);
            }
            let count = self.connection.read_tls(&mut &self.arrived[..])?;
            self.arrived.drain(..count);
            self.connection.process_new_packets().map_err(|error| io::Error::new(ErrorKind::InvalidData, error))?;
        }
    }
}

impl Secret {
    /// Sends everything that is encrypted. The one who has the turn sees to what comes up meanwhile.
    fn send(&self, stream: &mut TcpStream, _turn: MutexGuard<()>) -> io::Result<()> {
        loop {
            let mut bytes = Vec::new();
            {
                let mut state = self.state.lock().unwrap();
                while state.connection.wants_write() {
                    state.connection.write_tls(&mut bytes)?;
                }
            }
            if bytes.is_empty() {
                return Ok(());
            }
            stream.write_all(&bytes)?;
        }
    }
}

impl Read for Pipe {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let Some(secret) = &self.secret else { return self.stream.read(bytes) };
        let mut arrived = [0; 8192];
        loop {
            let result = secret.state.lock().unwrap().read(bytes);
            // The encryption may have something to say, for example why it refuses. If the other end is sending, it goes along.
            if let Ok(turn) = secret.turn.try_lock() {
                let _ = secret.send(&mut self.stream, turn);
            }
            if let Some(count) = result? {
                return Ok(count);
            }
            let count = self.stream.read(&mut arrived)?;
            if count == 0 {
                return Err(ErrorKind::UnexpectedEof.into());
            }
            secret.state.lock().unwrap().arrived.extend(&arrived[..count]);
        }
    }
}

impl Write for Pipe {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let Some(secret) = &self.secret else { return self.stream.write(bytes) };
        let turn = secret.turn.lock().unwrap();
        let count = secret.state.lock().unwrap().connection.writer().write(bytes)?;
        secret.send(&mut self.stream, turn)?;
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

#[cfg(test)]
pub mod tests {
    use std::{cell::RefCell, net::TcpListener, thread, time::Duration};

    use rustls::{
        ServerConfig, ServerConnection,
        pki_types::{CertificateDer, PrivateKeyDer},
    };

    use super::*;
    use crate::net::http::{Address, Service};

    thread_local! {
        static TRUSTED: RefCell<Option<CertificateDer<'static>>> = const { RefCell::new(None) };
    }

    /// The certificate that this test trusts instead of the system's.
    pub fn trusted() -> Option<CertificateDer<'static>> {
        TRUSTED.with_borrow(Clone::clone)
    }

    pub fn trust(certificate: CertificateDer<'static>) {
        TRUSTED.set(Some(certificate));
    }

    /// Whom a certificate is for and whether its time is over.
    pub struct Identity {
        pub certificate: CertificateDer<'static>,
        rules: Arc<ServerConfig>,
    }

    impl Identity {
        pub fn new(name: &str, is_over: bool) -> Self {
            let mut parameters = rcgen::CertificateParams::new([name.to_owned()]).unwrap();
            if is_over {
                parameters.not_before = rcgen::date_time_ymd(2020, 1, 1);
                parameters.not_after = rcgen::date_time_ymd(2021, 1, 1);
            }
            let key = rcgen::KeyPair::generate().unwrap();
            let certificate = parameters.self_signed(&key).unwrap().der().clone();
            let key = PrivateKeyDer::try_from(key.serialize_der()).unwrap();
            let rules = ServerConfig::builder_with_provider(provider()).with_safe_default_protocol_versions().unwrap();
            let rules = rules.with_no_client_auth().with_single_cert(vec![certificate.clone()], key).unwrap();
            Self { certificate, rules: Arc::new(rules) }
        }

        /// The service's end of an encrypted connection.
        pub fn accept(&self, stream: TcpStream) -> io::Result<Pipe> {
            Pipe::greet(stream, ServerConnection::new(self.rules.clone()).unwrap().into())
        }
    }

    /// Answers every request on this computer with `{"data":1}`.
    fn answering(identity: Identity) -> Address {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            for stream in listener.incoming().filter_map(Result::ok) {
                stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                let Ok(mut pipe) = identity.accept(stream) else { continue };
                let mut head = Vec::new();
                let mut byte = [0];
                while !head.ends_with(b"\r\n\r\n") && matches!(pipe.read(&mut byte), Ok(1)) {
                    head.push(byte[0]);
                }
                if head.ends_with(b"\r\n\r\n") {
                    let _ = pipe.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\n{\"data\":1}");
                }
            }
        });
        Address::parse(&format!("https://localhost:{port}")).unwrap()
    }

    fn is_let_in(address: &Address) -> bool {
        let request = Service::new(address).try_once("/");
        let stream = TcpStream::connect(("127.0.0.1", address.port)).unwrap();
        let connection = Pipe::encrypted(stream, &address.host, rules().unwrap()).map(|mut pipe| {
            pipe.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
            let mut bytes = [0; 15];
            pipe.read_exact(&mut bytes).unwrap();
            assert_eq!(&bytes, b"HTTP/1.1 200 OK");
        });
        assert_eq!(request, connection.is_ok(), "requests and connections have different rules: {connection:?}");
        if let Err(error) = connection {
            println!("refused: {error}");
            assert!(error.to_string().contains("certificate"), "refused for another reason: {error}");
        }
        request
    }

    #[test]
    fn a_certificate_that_nobody_vouches_for_is_refused() {
        // Nothing is trusted here, as in the program itself.
        assert!(trusted().is_none());
        assert!(!is_let_in(&answering(Identity::new("localhost", false))));
    }

    #[test]
    fn a_good_certificate_is_accepted() {
        let identity = Identity::new("localhost", false);
        trust(identity.certificate.clone());
        assert!(is_let_in(&answering(identity)));
    }

    #[test]
    fn a_certificate_for_another_name_or_time_is_refused() {
        for identity in [Identity::new("example.com", false), Identity::new("localhost", true)] {
            trust(identity.certificate.clone());
            assert!(!is_let_in(&answering(identity)));
        }
    }

    #[test]
    fn much_goes_both_ways_at_once() {
        const LENGTH: usize = 3_000_000;
        let identity = Identity::new("localhost", false);
        trust(identity.certificate.clone());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let server = thread::spawn(move || identity.accept(listener.accept().unwrap().0).unwrap());
        let ends = [Pipe::encrypted(client, "localhost", rules().unwrap()).unwrap(), server.join().unwrap()];
        let threads: Vec<_> = ends
            .into_iter()
            .flat_map(|mut reader| {
                let mut writer = reader.try_clone().unwrap();
                let write = thread::spawn(move || {
                    let bytes: Vec<u8> = (0..LENGTH).map(|index| (index % 251) as u8).collect();
                    bytes.chunks(50_000).for_each(|piece| writer.write_all(piece).unwrap());
                });
                let read = thread::spawn(move || {
                    let mut bytes = vec![0; LENGTH];
                    reader.read_exact(&mut bytes).unwrap();
                    assert!(bytes.iter().enumerate().all(|(index, byte)| *byte == (index % 251) as u8));
                });
                [write, read]
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
    }
}
