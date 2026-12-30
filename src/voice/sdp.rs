//! Session descriptions for libwebrtc. mediasoup speaks in parameters instead, so the server's half of the talk is
//! written here from what it sent, and what it wants to know is read from libwebrtc's half. Only Opus is known.

use std::fmt::Write;

use serde_json::{Value, json};

/// The header extensions that both libwebrtc and mediasoup use for sound.
const EXTENSIONS: [&str; 4] = [
    "urn:ietf:params:rtp-hdrext:sdes:mid",
    "http://www.webrtc.org/experiments/rtp-hdrext/abs-send-time",
    "http://www.ietf.org/id/draft-holmer-rmcat-transport-wide-cc-extensions-01",
    "urn:ietf:params:rtp-hdrext:ssrc-audio-level",
];

/// The server's end of a transport, from the answer to `createSfuTransport`.
pub struct Remote {
    ice: Value,
    candidates: Vec<Value>,
    fingerprints: Vec<Value>,
}

/// The sound of one other user, from the answer to `createSfuConsumer`.
pub struct Incoming {
    pub mid: String,
    pub consumer: String,
    pub parameters: Value,
    /// A closed one keeps its place, because the media sections of a connection may not move.
    pub is_open: bool,
}

/// What libwebrtc offers to send.
#[derive(Debug, PartialEq)]
pub struct Offered {
    pub mid: String,
    payload: u64,
    extensions: Vec<(u64, String)>,
    ssrc: u64,
    cname: String,
}

impl Remote {
    pub fn read(transport: &Value) -> Self {
        let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
        #[allow(unused_mut)]
        let mut candidates = list(&transport["iceCandidates"]);
        #[cfg(test)]
        crate::net::middle::lead_around(&mut candidates);
        Self { ice: transport["iceParameters"].clone(), candidates, fingerprints: list(&transport["dtlsParameters"]["fingerprints"]) }
    }

    /// The server offers the sound of others.
    pub fn offer(&self, version: u32, incoming: &[Incoming]) -> String {
        // The first place only rests, as in mediasoup-client: closing it ends the connection of all others.
        let is_closed = |place: usize| place > 0 && !incoming[place].is_open;
        let mut sdp = self.head(version, (0..incoming.len()).filter(|place| !is_closed(*place)).map(|place| &incoming[place].mid));
        for (place, Incoming { mid, consumer, parameters, is_open }) in incoming.iter().enumerate() {
            if is_closed(place) {
                let _ = write!(sdp, "m=audio 0 UDP/TLS/RTP/SAVPF 0\r\nc=IN IP4 127.0.0.1\r\na=inactive\r\na=mid:{mid}\r\n");
                continue;
            }
            let codec = &parameters["codecs"][0];
            let payload = &codec["payloadType"];
            self.section(&mut sdp, mid, payload, "actpass", if *is_open { "sendonly" } else { "inactive" });
            let _ = write!(sdp, "a=msid:{consumer} {consumer}\r\n");
            let settings: Vec<String> = codec["parameters"].as_object().into_iter().flatten().map(|(name, value)| format!("{name}={value}")).collect();
            let _ = write!(sdp, "a=fmtp:{payload} {}\r\n", settings.join(";"));
            for feedback in codec["rtcpFeedback"].as_array().into_iter().flatten() {
                let line = format!("a=rtcp-fb:{payload} {} {}", text(&feedback["type"]), text(&feedback["parameter"]));
                let _ = write!(sdp, "{}\r\n", line.trim_end());
            }
            for extension in parameters["headerExtensions"].as_array().into_iter().flatten() {
                let _ = write!(sdp, "a=extmap:{} {}\r\n", extension["id"], text(&extension["uri"]));
            }
            let _ = write!(sdp, "a=ssrc:{} cname:{}\r\n", parameters["encodings"][0]["ssrc"], text(&parameters["rtcp"]["cname"]));
        }
        sdp
    }

    /// The server takes the sound of the user.
    pub fn answer(&self, version: u32, offered: &Offered, bitrate: u32) -> String {
        let mut sdp = self.head(version, [&offered.mid].into_iter());
        let payload = offered.payload;
        self.section(&mut sdp, &offered.mid, &json!(payload), "passive", "recvonly");
        let _ = write!(sdp, "a=fmtp:{payload} minptime=10;useinbandfec=1;stereo=1;sprop-stereo=1;usedtx=0;maxplaybackrate=48000;maxaveragebitrate={bitrate}\r\n");
        let _ = write!(sdp, "a=rtcp-fb:{payload} transport-cc\r\n");
        for (id, uri) in &offered.extensions {
            let _ = write!(sdp, "a=extmap:{id} {uri}\r\n");
        }
        sdp
    }

    fn head<'a>(&self, version: u32, mids: impl Iterator<Item = &'a String>) -> String {
        let mut sdp = format!("v=0\r\no=ricecall 10000 {version} IN IP4 0.0.0.0\r\ns=-\r\nt=0 0\r\n");
        if self.ice["iceLite"] == true {
            sdp.push_str("a=ice-lite\r\n");
        }
        // The last one is the strongest, as in mediasoup-client.
        if let Some(print) = self.fingerprints.last() {
            let _ = write!(sdp, "a=fingerprint:{} {}\r\n", text(&print["algorithm"]), text(&print["value"]));
        }
        let mids: String = mids.map(|mid| format!(" {mid}")).collect();
        let _ = write!(sdp, "a=msid-semantic: WMS *\r\na=extmap-allow-mixed\r\na=group:BUNDLE{mids}\r\n");
        sdp
    }

    fn section(&self, sdp: &mut String, mid: &str, payload: &Value, setup: &str, direction: &str) {
        let _ = write!(sdp, "m=audio 7 UDP/TLS/RTP/SAVPF {payload}\r\nc=IN IP4 127.0.0.1\r\na=mid:{mid}\r\na={direction}\r\na=setup:{setup}\r\n");
        let _ = write!(sdp, "a=ice-ufrag:{}\r\na=ice-pwd:{}\r\na=ice-options:renomination\r\n", text(&self.ice["usernameFragment"]), text(&self.ice["password"]));
        for candidate in &self.candidates {
            let address = candidate["address"].as_str().unwrap_or(text(&candidate["ip"]));
            let _ = write!(sdp, "a=candidate:{} 1 {} {} {address} {} typ {}", text(&candidate["foundation"]), text(&candidate["protocol"]), candidate["priority"], candidate["port"], text(&candidate["type"]));
            if let Some(kind) = candidate["tcpType"].as_str() {
                let _ = write!(sdp, " tcptype {kind}");
            }
            sdp.push_str("\r\n");
        }
        let _ = write!(sdp, "a=end-of-candidates\r\na=rtcp-mux\r\na=rtcp-rsize\r\na=rtpmap:{payload} opus/48000/2\r\n");
    }
}

impl Offered {
    pub fn read(sdp: &str) -> Option<Self> {
        let payload = lines(sdp, "rtpmap:").find_map(|line| line.split_once(" opus/48000/2"))?.0.parse().ok()?;
        let extensions = lines(sdp, "extmap:").filter_map(|line| {
            let (id, uri) = line.split_once(' ')?;
            EXTENSIONS.contains(&uri).then(|| Some((id.parse().ok()?, uri.to_owned())))?
        });
        let (ssrc, cname) = lines(sdp, "ssrc:").find_map(|line| line.split_once(" cname:"))?;
        Some(Self { mid: lines(sdp, "mid:").next()?.to_owned(), payload, extensions: extensions.collect(), ssrc: ssrc.parse().ok()?, cname: cname.to_owned() })
    }

    /// What `createSfuProducer` wants to know.
    pub fn parameters(&self, bitrate: u32) -> Value {
        json!({
            "mid": self.mid,
            "codecs": [{
                "mimeType": "audio/opus",
                "payloadType": self.payload,
                "clockRate": 48000,
                "channels": 2,
                "parameters": { "minptime": 10, "useinbandfec": 1, "sprop-stereo": 1, "usedtx": 0 },
                "rtcpFeedback": [{ "type": "transport-cc" }],
            }],
            "headerExtensions": self.extensions.iter().map(|(id, uri)| json!({ "id": id, "uri": uri, "encrypt": false, "parameters": {} })).collect::<Vec<_>>(),
            "encodings": [{ "ssrc": self.ssrc, "maxBitrate": bitrate, "dtx": false }],
            "rtcp": { "cname": self.cname, "reducedSize": true },
        })
    }
}

/// What `connectSfuTransport` wants to know. The user's side always starts the encryption.
pub fn dtls_parameters(sdp: &str) -> Option<Value> {
    let (algorithm, value) = lines(sdp, "fingerprint:").next()?.split_once(' ')?;
    Some(json!({ "role": "client", "fingerprints": [{ "algorithm": algorithm, "value": value }] }))
}

/// What this side can hear, for `createSfuConsumer`: the part of the server's abilities that libwebrtc knows too.
pub fn capabilities(router: &Value) -> Value {
    let is_known = |kind: &Value, is_wanted: bool| kind == "audio" && is_wanted;
    let of = |list: &Value, is_wanted: &dyn Fn(&Value) -> bool| -> Vec<Value> { list.as_array().into_iter().flatten().filter(|entry| is_known(&entry["kind"], is_wanted(entry))).cloned().collect() };
    json!({
        "codecs": of(&router["codecs"], &|codec| text(&codec["mimeType"]).eq_ignore_ascii_case("audio/opus")),
        "headerExtensions": of(&router["headerExtensions"], &|extension| EXTENSIONS.contains(&text(&extension["uri"]))),
    })
}

fn lines<'a>(sdp: &'a str, name: &'a str) -> impl Iterator<Item = &'a str> {
    sdp.lines().filter_map(move |line| line.strip_prefix("a=")?.strip_prefix(name))
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const OFFER: &str = "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\na=group:BUNDLE 0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111 63 9\r\na=ice-ufrag:AbCd\r\na=fingerprint:sha-256 AA:BB\r\na=setup:actpass\r\na=mid:0\r\na=extmap:1 urn:ietf:params:rtp-hdrext:ssrc-audio-level\r\na=extmap:9 urn:something-else\r\na=sendonly\r\na=rtpmap:111 opus/48000/2\r\na=fmtp:111 minptime=10;useinbandfec=1\r\na=rtpmap:9 G722/8000\r\na=ssrc:1234 cname:me\r\na=ssrc:1234 msid:- track\r\n";

    fn remote() -> Remote {
        Remote::read(&json!({
            "iceParameters": { "usernameFragment": "user", "password": "secret", "iceLite": true },
            "iceCandidates": [
                { "foundation": "udpcandidate", "priority": 1076302079, "ip": "127.0.0.1", "address": "127.0.0.1", "protocol": "udp", "port": 40001, "type": "host" },
                { "foundation": "tcpcandidate", "priority": 1076276479, "ip": "127.0.0.1", "protocol": "tcp", "port": 40002, "type": "host", "tcpType": "passive" },
            ],
            "dtlsParameters": { "role": "auto", "fingerprints": [{ "algorithm": "sha-1", "value": "00" }, { "algorithm": "sha-256", "value": "11:22" }] },
        }))
    }

    #[test]
    fn an_offer_becomes_parameters() {
        let offered = Offered::read(OFFER).unwrap();
        let parameters = offered.parameters(64000);
        assert_eq!(parameters["mid"], "0");
        assert_eq!(parameters["codecs"][0]["payloadType"], 111);
        assert_eq!(parameters["encodings"][0], json!({ "ssrc": 1234, "maxBitrate": 64000, "dtx": false }));
        assert_eq!(parameters["headerExtensions"].as_array().unwrap().len(), 1);
        assert_eq!(dtls_parameters(OFFER).unwrap()["fingerprints"][0], json!({ "algorithm": "sha-256", "value": "AA:BB" }));
    }

    #[test]
    fn the_answer_takes_what_was_offered() {
        let answer = remote().answer(3, &Offered::read(OFFER).unwrap(), 64000);
        for line in [
            "a=ice-lite",
            "a=fingerprint:sha-256 11:22",
            "a=group:BUNDLE 0",
            "m=audio 7 UDP/TLS/RTP/SAVPF 111",
            "a=setup:passive",
            "a=recvonly",
            "a=candidate:udpcandidate 1 udp 1076302079 127.0.0.1 40001 typ host",
            "a=candidate:tcpcandidate 1 tcp 1076276479 127.0.0.1 40002 typ host tcptype passive",
            "a=extmap:1 urn:ietf:params:rtp-hdrext:ssrc-audio-level",
        ] {
            assert!(answer.lines().any(|found| found == line), "{line} is missing in\n{answer}");
        }
    }

    /// libwebrtc gives up the whole connection with its first section, and the server knows nothing of that.
    #[test]
    fn the_first_place_is_never_closed() {
        let remote = Remote::read(&json!({ "iceParameters": { "usernameFragment": "u", "password": "p", "iceLite": true }, "iceCandidates": [], "dtlsParameters": { "fingerprints": [] } }));
        let incoming = |mid: &str, is_open| Incoming { mid: mid.into(), consumer: mid.into(), parameters: json!({ "codecs": [{ "payloadType": 100 }], "encodings": [{ "ssrc": 1 }] }), is_open };
        let parts = |incoming: &[Incoming]| remote.offer(1, incoming).split("m=").skip(1).map(|part| (part[..7].to_owned(), part.contains("a=inactive"))).collect::<Vec<_>>();
        let gone = [incoming("a", false), incoming("b", false), incoming("c", true)];
        assert_eq!(parts(&gone), [("audio 7".into(), true), ("audio 0".into(), true), ("audio 7".into(), false)]);
        assert!(remote.offer(1, &gone).contains("a=group:BUNDLE a c\r\n"));
        assert_eq!(parts(&gone[..1]), [("audio 7".into(), true)]);
    }

    #[test]
    fn who_left_keeps_the_place_in_the_offer() {
        let parameters = json!({
            "codecs": [{ "mimeType": "audio/opus", "payloadType": 100, "clockRate": 48000, "channels": 2, "parameters": { "useinbandfec": 1 }, "rtcpFeedback": [{ "type": "nack", "parameter": "" }] }],
            "headerExtensions": [{ "uri": "urn:ietf:params:rtp-hdrext:sdes:mid", "id": 1 }],
            "encodings": [{ "ssrc": 77 }],
            "rtcp": { "cname": "other" },
        });
        let incoming = |mid: &str, is_open| Incoming { mid: mid.into(), consumer: format!("c{mid}"), parameters: parameters.clone(), is_open };
        let offer = remote().offer(1, &[incoming("9", true), incoming("0", false), incoming("1", true)]);
        assert!(offer.contains("a=group:BUNDLE 9 1\r\n"));
        assert!(offer.contains("m=audio 0 UDP/TLS/RTP/SAVPF 0\r\n"));
        assert!(offer.contains("a=msid:c1 c1\r\n"));
        assert!(offer.contains("a=rtcp-fb:100 nack\r\n"));
        assert!(offer.contains("a=ssrc:77 cname:other\r\n"));
        assert!(offer.find("a=mid:0").unwrap() < offer.find("a=mid:1").unwrap());
    }

    #[test]
    fn only_shared_abilities_are_told() {
        let router = json!({
            "codecs": [{ "kind": "audio", "mimeType": "audio/opus" }, { "kind": "video", "mimeType": "video/VP8" }],
            "headerExtensions": [{ "kind": "audio", "uri": "urn:ietf:params:rtp-hdrext:sdes:mid" }, { "kind": "video", "uri": "urn:ietf:params:rtp-hdrext:sdes:mid" }, { "kind": "audio", "uri": "urn:other" }],
        });
        let known = capabilities(&router);
        assert_eq!(known["codecs"].as_array().unwrap().len(), 1);
        assert_eq!(known["headerExtensions"].as_array().unwrap().len(), 1);
    }
}
