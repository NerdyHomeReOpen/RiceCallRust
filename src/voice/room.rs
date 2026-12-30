//! The voice connections of the channel the user is in, and what happens when they break.

use std::{
    collections::VecDeque,
    pin::Pin,
    sync::{Arc, atomic::Ordering::Relaxed},
    task::{Context, Poll, Waker},
    time::{Duration, Instant},
};

use futures_core::Stream;
use libwebrtc::{peer_connection::PeerConnectionState, peer_connection_factory::PeerConnectionFactory};

use super::{
    Engine, Frame, Shared, Speaker, Wanted,
    devices::BLOCK,
    mixer::Talker,
    sfu::{self, Receiving, Sending, Trouble},
};
use crate::net::Asker;

/// How often a broken connection is made anew, waiting 2 seconds longer each time.
const MAX_TRIES: u32 = 3;

pub struct Room {
    factory: PeerConnectionFactory,
    asker: Asker,
    channel: String,
    receiving: Option<Receiving>,
    sending: Option<Sending>,
    receive_tries: Tries,
    send_tries: Tries,
    /// The connection that sends was broken at the last look.
    is_broken: bool,
    /// Sounds that the service did not find. If they have not ended by the next look, it has forgotten the connection.
    unknown: Vec<String>,
}

#[derive(Default)]
struct Tries {
    /// How often the connection broke, and how often it could not even be made, since it was good.
    broken: u32,
    failed: u32,
    next: Option<Instant>,
    /// Since when both sides try to agree.
    connecting: Option<Instant>,
}

/// So long a connection may take to get ready.
const PATIENCE: Duration = Duration::from_secs(10);

impl Tries {
    /// Looks at the state of a connection, or at none when it could not even be made; true when it is time to make it anew.
    fn is_due(&mut self, state: Option<PeerConnectionState>, is_endless: bool, now: Instant) -> bool {
        use PeerConnectionState::*;
        if state != Some(Connecting) {
            self.connecting = None;
        } else if now.duration_since(*self.connecting.get_or_insert(now)) >= PATIENCE && self.broken < MAX_TRIES {
            (self.connecting, self.next) = (None, None);
            self.broken += 1;
            return true;
        }
        match state {
            Some(Connected) => *self = Self::default(),
            Some(New | Connecting) => self.failed = 0,
            _ if self.next.is_some() => {}
            Some(Disconnected | Failed | Closed) if self.broken < MAX_TRIES => {
                self.broken += 1;
                self.next = Some(now + Duration::from_secs(2) * self.broken);
            }
            None if is_endless || self.failed < MAX_TRIES => {
                self.failed += 1;
                self.next = Some(now + Duration::from_secs(2) * self.failed.min(MAX_TRIES));
            }
            _ => {}
        }
        let is_due = self.next.is_some_and(|next| next <= now);
        if is_due {
            self.next = None;
        }
        is_due
    }
}

#[derive(Debug, Default, PartialEq)]
struct Kept {
    receiving: bool,
    sending: bool,
}

/// Which connections stay when the service says again that the user is in the channel, as it does after a lost connection.
fn what_stays(is_same_channel: bool, receiving: Option<PeerConnectionState>, sending: Option<(PeerConnectionState, &str)>, speakers: Option<&[Speaker]>) -> Kept {
    let is_good = |state| is_same_channel && state == PeerConnectionState::Connected;
    Kept {
        // Without the list, only a new connection shows who speaks.
        receiving: speakers.is_some() && receiving.is_some_and(is_good),
        sending: sending.is_some_and(|(state, own)| is_good(state) && speakers.is_none_or(|speakers| speakers.iter().any(|speaker| speaker.producer == own))),
    }
}

/// Which of the heard sounds have ended, and who else speaks now.
fn changes(heard: &[String], speakers: &[Speaker], me: &str) -> (Vec<String>, Vec<Speaker>) {
    let gone = heard.iter().filter(|producer| !speakers.iter().any(|speaker| speaker.producer == **producer)).cloned().collect();
    let new = speakers.iter().filter(|speaker| speaker.user != me && !heard.contains(&speaker.producer)).cloned().collect();
    (gone, new)
}

impl Engine {
    /// Lets the user hear the channel and speak in it. `speakers` is who does so now, with the own voice.
    pub fn enter(&mut self, asker: Asker, channel: String, me: &str, speakers: Option<&[Speaker]>) {
        // After a lost connection the service says it again, though the sound may have gone on.
        let kept = self.room.as_ref().map_or(Kept::default(), |room| {
            let sending = room.sending.as_ref().map(|sending| (sending.state(), sending.producer.as_str()));
            what_stays(room.channel == channel, room.receiving.as_ref().map(Receiving::state), sending, speakers)
        });
        if self.room.as_ref().is_none_or(|room| room.channel != channel) {
            let factory = self.close().unwrap_or_default();
            self.room =
                Some(Room { factory, asker, channel, receiving: None, sending: None, receive_tries: Tries::default(), send_tries: Tries::default(), unknown: Vec::new(), is_broken: false });
        } else if let Some(room) = &mut self.room {
            (room.asker, room.receive_tries, room.send_tries) = (asker, Tries::default(), Tries::default());
        }
        if let Some(speakers) = speakers.filter(|_| kept.receiving) {
            let heard: Vec<String> = self.mixer.talkers.lock().unwrap().iter().map(|talker| talker.producer.clone()).collect();
            let (gone, new) = changes(&heard, speakers, me);
            gone.iter().for_each(|producer| self.remove(producer));
            new.iter().for_each(|speaker| self.add(speaker));
        } else {
            self.receive();
        }
        if self.wanted.is_taken && !kept.sending {
            self.send();
        }
    }

    pub fn leave(&mut self) {
        self.close();
        self.shared.round_trip.store(0, Relaxed);
    }

    pub fn add(&mut self, speaker: &Speaker) {
        if !self.listen(speaker)
            && let Some(room) = &mut self.room
        {
            room.unknown.push(speaker.producer.clone());
        }
    }

    /// False when the service does not know the connection or the sound.
    fn listen(&mut self, Speaker { user, producer }: &Speaker) -> bool {
        let Some(room) = &mut self.room else { return true };
        let Some(receiving) = &mut room.receiving else { return true };
        if self.mixer.talkers.lock().unwrap().iter().any(|talker| talker.producer == *producer) {
            return true;
        }
        match receiving.listen(&asks(&room.asker, &self.shared), producer) {
            Ok((place, mut stream)) => {
                let source = move |waiting: &mut VecDeque<Frame>| {
                    while let Poll::Ready(Some(piece)) = Pin::new(&mut stream).poll_next(&mut Context::from_waker(Waker::noop())) {
                        waiting.extend(sfu::frames(&piece.data));
                    }
                };
                self.mixer.talkers.lock().unwrap().push(Talker::new(user, producer, place, Box::new(source)));
                true
            }
            Err(trouble) => {
                eprintln!("a voice cannot be heard: {}", trouble.text);
                !trouble.is_unknown
            }
        }
    }

    pub fn remove(&mut self, producer: &str) {
        let gone = self.mixer.remove(|talker| talker.producer == producer);
        let places: Vec<String> = gone.into_iter().map(|talker| talker.place).collect();
        let Some(room) = &mut self.room else { return };
        room.unknown.retain(|unknown| unknown != producer);
        if let Some(receiving) = &mut room.receiving {
            for place in places {
                if let Err(error) = receiving.forget(&place) {
                    eprintln!("a voice cannot be ended: {}", error.text);
                }
            }
        }
    }

    /// Follows the user who takes or gives back the microphone, and the channel's bit rate.
    pub fn change_sending(&mut self, old: &Wanted) {
        if self.wanted.is_taken != old.is_taken {
            if self.wanted.is_taken {
                self.send();
            } else {
                self.stop_sending();
            }
        } else if self.wanted.bitrate != old.bitrate
            && let Some(sending) = self.room.as_ref().and_then(|room| room.sending.as_ref())
            && let Err(error) = sending.set_bitrate(self.wanted.bitrate)
        {
            eprintln!("the bit rate cannot be changed: {}", error.text);
        }
    }

    pub fn is_connected(&self) -> bool {
        self.room.is_some()
    }

    /// Makes broken connections anew and measures the way to the service.
    pub fn check(&mut self) {
        let Some(room) = &mut self.room else { return };
        let now = Instant::now();
        let should_receive = !std::mem::take(&mut room.unknown).is_empty() || room.receive_tries.is_due(room.receiving.as_ref().map(Receiving::state), false, now);
        let is_broken = room.sending.as_ref().is_some_and(|sending| sending.state() == PeerConnectionState::Disconnected);
        if is_broken && !std::mem::replace(&mut room.is_broken, is_broken) {
            self.shared.breaks.fetch_add(1, Relaxed);
            self.shared.ctx.request_repaint();
        }
        room.is_broken = is_broken;
        let should_send = self.wanted.is_taken && room.send_tries.is_due(room.sending.as_ref().map(Sending::state), true, now);
        if should_receive {
            self.receive();
        }
        if should_send {
            self.send();
        }
        let Some(room) = &self.room else { return };
        let round_trip = room.sending.as_ref().and_then(Sending::round_trip).or_else(|| room.receiving.as_ref().and_then(Receiving::round_trip)).unwrap_or(0);
        if self.shared.round_trip.swap(round_trip, Relaxed) != round_trip {
            self.shared.ctx.request_repaint();
        }
        self.tend_speaker();
    }

    fn receive(&mut self) {
        self.mixer.remove(|_| true);
        let Some(room) = &mut self.room else { return };
        room.receiving = None;
        room.unknown.clear();
        match Receiving::start(&room.factory, &asks(&room.asker, &self.shared), &room.channel) {
            Ok((receiving, speakers)) => {
                room.receiving = Some(receiving);
                for speaker in &speakers {
                    self.listen(speaker);
                }
            }
            Err(error) => eprintln!("the voice of the channel cannot be heard: {}", error.text),
        }
    }

    fn send(&mut self) {
        self.stop_sending();
        let Some(room) = &mut self.room else { return };
        match Sending::start(&room.factory, &asks(&room.asker, &self.shared), &room.channel, self.wanted.bitrate) {
            Ok(sending) => {
                let give = sending.give();
                *self.outlet.lock().unwrap() = Some(Box::new(move |block: &[Frame; BLOCK]| give(block)));
                room.sending = Some(sending);
            }
            Err(error) => eprintln!("the channel cannot hear the user: {}", error.text),
        }
    }

    fn stop_sending(&mut self) {
        *self.outlet.lock().unwrap() = None;
        if let Some(room) = &mut self.room {
            room.sending = None;
            room.send_tries = Tries::default();
        }
    }

    /// Ends everything of the channel. libwebrtc itself can be used again.
    fn close(&mut self) -> Option<PeerConnectionFactory> {
        self.stop_sending();
        self.mixer.remove(|_| true);
        self.room.take().map(|room| room.factory)
    }
}

/// Asks the service, until the user is let into a channel anew: that begins from the start and does not wait for old answers.
fn asks(asker: &Asker, shared: &Arc<Shared>) -> impl Fn(&'static str, serde_json::Value) -> Result<serde_json::Value, Trouble> + use<> {
    let (asker, shared) = (asker.clone(), shared.clone());
    let entry = shared.entries.load(Relaxed);
    move |event, payload| asker.ask(event, payload, || shared.entries.load(Relaxed) == entry).map_err(|failure| Trouble { text: format!("{event}: {}", failure.message), is_unknown: failure.status == 404 })
}

#[cfg(test)]
mod tests {
    use PeerConnectionState::*;

    use super::*;

    fn speakers(names: &str) -> Vec<Speaker> {
        names.split_whitespace().map(|name| Speaker { user: name[..1].to_owned(), producer: name.to_owned() }).collect()
    }

    /// The times in seconds at which a connection is made anew, when it always has this state.
    fn times(state: Option<PeerConnectionState>) -> Vec<u32> {
        let start = Instant::now();
        let mut tries = Tries::default();
        (0..80).filter(|half| tries.is_due(state, true, start + Duration::from_millis(500) * *half)).map(|half| half / 2).collect()
    }

    #[test]
    fn a_broken_connection_is_made_anew_three_times() {
        let start = Instant::now();
        // Every try starts half a second after the one before was given up.
        assert_eq!(times(Some(Failed)), [2, 6, 13]);
        let mut tries = Tries::default();
        assert!(!tries.is_due(Some(Disconnected), true, start));
        assert!(!tries.is_due(Some(Connected), true, start + Duration::from_secs(1)));
        assert!(!tries.is_due(Some(Disconnected), true, start + Duration::from_secs(2)));
        assert!(tries.is_due(Some(Disconnected), true, start + Duration::from_secs(4)));
    }

    #[test]
    fn a_connection_that_does_not_get_ready_is_made_anew() {
        assert_eq!(times(Some(Connecting)), [10, 20, 31]);
        // One that nobody speaks to waits for its first sound.
        assert!(times(Some(New)).is_empty());
        let start = Instant::now();
        let mut tries = Tries::default();
        assert!(!tries.is_due(Some(Connecting), false, start));
        assert!(!tries.is_due(Some(Connected), false, start + Duration::from_secs(9)));
        assert!(!tries.is_due(Some(Connecting), false, start + Duration::from_secs(11)));
    }

    #[test]
    fn a_microphone_that_could_not_be_connected_is_tried_until_it_is() {
        assert_eq!(times(None), [2, 6, 13, 19, 26, 32, 39]);
        // Listening is given up, as the service tells anew who speaks.
        let start = Instant::now();
        let mut tries = Tries::default();
        assert_eq!((0..80).filter(|half| tries.is_due(None, false, start + Duration::from_millis(500) * *half)).count(), 3);
    }

    #[test]
    fn good_connections_stay_after_a_short_break() {
        let all = speakers("a1 me");
        let kept = |receiving, sending, speakers| what_stays(true, receiving, sending, speakers);
        assert_eq!(kept(Some(Connected), Some((Connected, "me")), Some(&all)), Kept { receiving: true, sending: true });
        assert_eq!(kept(Some(Disconnected), Some((Connecting, "me")), Some(&all)), Kept { receiving: false, sending: false });
        assert_eq!(kept(None, None, Some(&all)), Kept { receiving: false, sending: false });
        // The service has forgotten the own voice.
        assert_eq!(kept(Some(Connected), Some((Connected, "other")), Some(&all)), Kept { receiving: true, sending: false });
        // An older service does not say who speaks.
        assert_eq!(kept(Some(Connected), Some((Connected, "me")), None), Kept { receiving: false, sending: true });
        // Another channel
        assert_eq!(what_stays(false, Some(Connected), Some((Connected, "me")), Some(&all)), Kept { receiving: false, sending: false });
    }

    #[test]
    fn after_a_break_everybody_who_speaks_now_is_heard() {
        let heard = ["a1".to_owned(), "b1".to_owned(), "c1".to_owned()];
        let (gone, new) = changes(&heard, &speakers("a1 b2 d1 m1"), "m");
        assert_eq!(gone, ["b1", "c1"]);
        assert_eq!(new, speakers("b2 d1"));
    }
}
