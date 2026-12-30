//! The voice connections to Main Service: one that sends the user's sound and one that receives everybody else's.
//!
//! This does what mediasoup-client does in the current App, for sound only. Everything here waits, so it belongs on a
//! thread of its own.

use std::fmt::Display;

use futures_executor::block_on;
use libwebrtc::{
    audio_frame::AudioFrame,
    audio_source::{AudioSourceOptions, native::NativeAudioSource},
    audio_stream::native::{NativeAudioStream, NativeAudioStreamOptions},
    media_stream_track::MediaStreamTrack,
    peer_connection::{AnswerOptions, OfferOptions, PeerConnection, PeerConnectionState},
    peer_connection_factory::{PeerConnectionFactory, RtcConfiguration, native::PeerConnectionFactoryExt},
    rtp_parameters::RtpEncodingParameters,
    rtp_sender::RtpSender,
    rtp_transceiver::{RtpTransceiverDirection, RtpTransceiverInit},
    session_description::{SdpType, SessionDescription},
    stats::{IceCandidatePairState, RtcStats},
};
use serde_json::{Value, json};

use super::{
    Frame, Speaker,
    devices::{BLOCK, RATE},
    sdp::{self, Incoming, Offered, Remote},
};

pub const CHANNELS: u32 = 2;
/// How many blocks of 10 ms wait at most until they are played.
const WAITING_BLOCKS: usize = 10;

/// Asks Main Service something and waits for the answer.
pub type Ask<'a> = &'a dyn Fn(&'static str, Value) -> Result<Value, Trouble>;

/// Why something did not work.
#[derive(Debug)]
pub struct Trouble {
    pub text: String,
    /// The service does not have what it was asked about.
    pub is_unknown: bool,
}

impl<T: Display> From<T> for Trouble {
    fn from(error: T) -> Self {
        Self { text: error.to_string(), is_unknown: false }
    }
}

/// The user's sound on its way to the others.
pub struct Sending {
    connection: PeerConnection,
    source: NativeAudioSource,
    sender: RtpSender,
    /// The id of the sound.
    pub producer: String,
}

/// The sound of the others in the channel.
pub struct Receiving {
    connection: PeerConnection,
    remote: Remote,
    transport: String,
    channel: String,
    abilities: Value,
    incoming: Vec<Incoming>,
    version: u32,
    is_connected: bool,
}

impl Sending {
    /// Takes the microphone: from here on, what `give` gets reaches the channel.
    pub fn start(factory: &PeerConnectionFactory, ask: Ask, channel: &str, bitrate: u32) -> Result<Self, Trouble> {
        let transport = ask("createSfuTransport", json!({ "direction": "send", "channelId": channel }))?;
        let remote = Remote::read(&transport);
        let connection = factory.create_peer_connection(RtcConfiguration::default())?;
        // Echo and noise are removed before the sound gets here, and without a queue nothing adds a delay.
        let source = NativeAudioSource::new(AudioSourceOptions::default(), RATE, CHANNELS, 0);
        let track = factory.create_audio_track("microphone", source.clone());
        let encoding = RtpEncodingParameters { max_bitrate: Some(bitrate.into()), ..Default::default() };
        let init = RtpTransceiverInit { direction: RtpTransceiverDirection::SendOnly, stream_ids: vec!["ricecall".into()], send_encodings: vec![encoding] };
        let sender = connection.add_transceiver(MediaStreamTrack::Audio(track), init)?.sender();
        // From here on, a failure closes the connection.
        let mut sending = Self { connection, source, sender, producer: String::new() };
        let connection = &sending.connection;

        let offer = block_on(connection.create_offer(OfferOptions::default()))?;
        let description = offer.to_string();
        let offered = Offered::read(&description).ok_or("the offer has no Opus sound")?;
        connect(ask, &transport["id"], &description)?;
        block_on(connection.set_local_description(offer))?;
        let answer = SessionDescription::parse(&remote.answer(1, &offered, bitrate), SdpType::Answer)?;
        block_on(connection.set_remote_description(answer))?;

        let producer = ask("createSfuProducer", json!({ "transportId": transport["id"], "kind": "audio", "rtpParameters": offered.parameters(bitrate), "channelId": channel }))?;
        sending.producer = text(&producer["id"]);
        Ok(sending)
    }

    /// Takes sound for the channel.
    pub fn give(&self) -> impl Fn(&[Frame; BLOCK]) + Send + use<> {
        let source = self.source.clone();
        move |block| {
            let frame = AudioFrame { data: to_samples(block).into(), sample_rate: RATE, num_channels: CHANNELS, samples_per_channel: BLOCK as u32 };
            let _ = block_on(source.capture_frame(&frame));
        }
    }

    pub fn set_bitrate(&self, bitrate: u32) -> Result<(), Trouble> {
        let mut parameters = self.sender.parameters();
        for encoding in &mut parameters.encodings {
            encoding.max_bitrate = Some(bitrate.into());
        }
        Ok(self.sender.set_parameters(parameters)?)
    }

    pub fn state(&self) -> PeerConnectionState {
        self.connection.connection_state()
    }

    pub fn round_trip(&self) -> Option<u32> {
        round_trip(&self.connection)
    }
}

impl Receiving {
    /// Also returns who is already sending.
    pub fn start(factory: &PeerConnectionFactory, ask: Ask, channel: &str) -> Result<(Self, Vec<Speaker>), Trouble> {
        let transport = ask("createSfuTransport", json!({ "direction": "recv", "channelId": channel }))?;
        let producers = transport["producers"].as_array().into_iter().flatten();
        let producers = producers.filter(|producer| producer["kind"] == "audio").map(|producer| Speaker { user: text(&producer["userId"]), producer: text(&producer["id"]) }).collect();
        let receiving = Self {
            connection: factory.create_peer_connection(RtcConfiguration::default())?,
            remote: Remote::read(&transport),
            transport: text(&transport["id"]),
            channel: channel.to_owned(),
            abilities: sdp::capabilities(&transport["routerRtpCapabilities"]),
            incoming: Vec::new(),
            version: 0,
            is_connected: false,
        };
        Ok((receiving, producers))
    }

    /// Listens to a sound and returns its stream.
    pub fn listen(&mut self, ask: Ask, producer: &str) -> Result<(String, NativeAudioStream), Trouble> {
        let question = json!({ "transportId": self.transport, "producerId": producer, "rtpCapabilities": self.abilities, "channelId": self.channel });
        let consumer = ask("createSfuConsumer", question)?;
        let parameters = consumer["rtpParameters"].clone();
        let mid = parameters["mid"].as_str().map_or_else(|| self.incoming.len().to_string(), str::to_owned);
        self.incoming.push(Incoming { mid: mid.clone(), consumer: text(&consumer["id"]), parameters, is_open: true });
        self.agree(Some(ask))?;

        let transceivers = self.connection.transceivers();
        let transceiver = transceivers.iter().find(|transceiver| transceiver.mid().as_ref() == Some(&mid)).ok_or("the sound has no place")?;
        match transceiver.receiver().track() {
            Some(MediaStreamTrack::Audio(track)) => Ok((mid, NativeAudioStream::with_options(track, RATE as i32, CHANNELS as i32, NativeAudioStreamOptions { queue_size_frames: Some(WAITING_BLOCKS) }))),
            _ => Err("the sound has no track".into()),
        }
    }

    /// Stops listening to the sound at this place.
    pub fn forget(&mut self, mid: &str) -> Result<(), Trouble> {
        for incoming in self.incoming.iter_mut().filter(|incoming| incoming.mid == mid) {
            incoming.is_open = false;
        }
        self.agree(None)
    }

    pub fn state(&self) -> PeerConnectionState {
        self.connection.connection_state()
    }

    pub fn round_trip(&self) -> Option<u32> {
        round_trip(&self.connection)
    }

    /// Tells libwebrtc what the server sends now. The first time, the server also learns how to reach this side.
    fn agree(&mut self, ask: Option<Ask>) -> Result<(), Trouble> {
        self.version += 1;
        let offer = self.remote.offer(self.version, &self.incoming);
        let offer = SessionDescription::parse(&offer, SdpType::Offer)?;
        block_on(self.connection.set_remote_description(offer))?;
        let answer = block_on(self.connection.create_answer(AnswerOptions::default()))?;
        // Without this, both sides of the sound would be mixed into one.
        let answer = answer.to_string().replace("useinbandfec=1", "useinbandfec=1;stereo=1");
        if let Some(ask) = ask
            && !self.is_connected
        {
            connect(ask, &json!(self.transport), &answer)?;
            self.is_connected = true;
        }
        let answer = SessionDescription::parse(&answer, SdpType::Answer)?;
        Ok(block_on(self.connection.set_local_description(answer))?)
    }
}

impl Drop for Sending {
    fn drop(&mut self) {
        self.connection.close();
    }
}

impl Drop for Receiving {
    fn drop(&mut self) {
        self.connection.close();
    }
}

fn connect(ask: Ask, transport: &Value, sdp: &str) -> Result<(), Trouble> {
    let parameters = sdp::dtls_parameters(sdp).ok_or("the description has no fingerprint")?;
    ask("connectSfuTransport", json!({ "transportId": transport, "dtlsParameters": parameters })).map(drop)
}

/// Milliseconds to the service and back.
fn round_trip(connection: &PeerConnection) -> Option<u32> {
    if connection.connection_state() != PeerConnectionState::Connected {
        return None;
    }
    let seconds = block_on(connection.get_stats()).ok()?.iter().find_map(|entry| match entry {
        RtcStats::CandidatePair(pair) if pair.candidate_pair.state == Some(IceCandidatePairState::Succeeded) => Some(pair.candidate_pair.current_round_trip_time),
        _ => None,
    })?;
    // Less than a millisecond is still a connection.
    Some(((seconds * 1000.0).round() as u32).max(1))
}

/// Left and right in turn, as libwebrtc wants them.
pub fn to_samples(block: &[Frame]) -> Vec<i16> {
    block.iter().flatten().map(|value| (value * 32767.0).round() as i16).collect()
}

pub fn from_samples(samples: &[i16], block: &mut [Frame]) {
    for (frame, moment) in block.iter_mut().zip(frames(samples)) {
        *frame = moment;
    }
}

pub fn frames(samples: &[i16]) -> impl Iterator<Item = Frame> {
    samples.as_chunks::<2>().0.iter().map(|moment| moment.map(|value| f32::from(value) / 32768.0))
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}
