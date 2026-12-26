//! The voice connections of the channel the user is in, and what happens when they break.

use std::{
    collections::VecDeque,
    pin::Pin,
    sync::atomic::Ordering::Relaxed,
    task::{Context, Poll, Waker},
    time::{Duration, Instant},
};

use futures_core::Stream;
use libwebrtc::{peer_connection::PeerConnectionState, peer_connection_factory::PeerConnectionFactory};

use super::{
    Engine, Frame, Wanted,
    devices::BLOCK,
    mixer::Talker,
    sfu::{self, Receiving, Sending},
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
}

#[derive(Default)]
struct Tries {
    count: u32,
    next: Option<Instant>,
}

impl Tries {
    /// Looks at the state of a connection; true when it is time to make it anew.
    fn is_due(&mut self, state: Option<PeerConnectionState>, now: Instant) -> bool {
        use PeerConnectionState::*;
        match state {
            Some(Connected) => *self = Self::default(),
            Some(New | Connecting) => {}
            Some(Disconnected | Failed | Closed) | None => {
                if self.next.is_none() && self.count < MAX_TRIES {
                    self.count += 1;
                    self.next = Some(now + Duration::from_secs(2) * self.count);
                }
            }
        }
        let is_due = self.next.is_some_and(|next| next <= now);
        if is_due {
            self.next = None;
        }
        is_due
    }
}

impl Engine {
    pub fn enter(&mut self, asker: Asker, channel: String) {
        // After a lost connection the service says it again, though the sound may have gone on.
        if let Some(room) = &self.room
            && room.channel == channel
            && room.receiving.as_ref().is_some_and(|receiving| receiving.state() == PeerConnectionState::Connected)
            && (!self.wanted.is_taken || room.sending.as_ref().is_some_and(|sending| sending.state() == PeerConnectionState::Connected))
        {
            return;
        }
        let factory = self.close().unwrap_or_default();
        self.room = Some(Room { factory, asker, channel, receiving: None, sending: None, receive_tries: Tries::default(), send_tries: Tries::default() });
        self.receive();
        if self.wanted.is_taken {
            self.send();
        }
    }

    pub fn leave(&mut self) {
        self.close();
        self.shared.round_trip.store(0, Relaxed);
    }

    pub fn add(&mut self, user: &str, producer: &str) {
        let Some(room) = &mut self.room else { return };
        let Some(receiving) = &mut room.receiving else { return };
        if self.mixer.talkers.lock().unwrap().iter().any(|talker| talker.producer == producer) {
            return;
        }
        match receiving.listen(&asks(&room.asker), producer) {
            Ok((place, mut stream)) => {
                let source = move |waiting: &mut VecDeque<Frame>| {
                    while let Poll::Ready(Some(piece)) = Pin::new(&mut stream).poll_next(&mut Context::from_waker(Waker::noop())) {
                        waiting.extend(sfu::frames(&piece.data));
                    }
                };
                self.mixer.talkers.lock().unwrap().push(Talker::new(user, producer, place, Box::new(source)));
            }
            Err(error) => eprintln!("a voice cannot be heard: {error}"),
        }
    }

    pub fn remove(&mut self, producer: &str) {
        let gone = self.mixer.remove(|talker| talker.producer == producer);
        let places: Vec<String> = gone.into_iter().map(|talker| talker.place).collect();
        if let Some(receiving) = self.room.as_mut().and_then(|room| room.receiving.as_mut()) {
            for place in places {
                if let Err(error) = receiving.forget(&place) {
                    eprintln!("a voice cannot be ended: {error}");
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
            eprintln!("the bit rate cannot be changed: {error}");
        }
    }

    pub fn is_connected(&self) -> bool {
        self.room.is_some()
    }

    /// Makes broken connections anew and measures the way to the service.
    pub fn check(&mut self) {
        let Some(room) = &mut self.room else { return };
        let now = Instant::now();
        let should_receive = room.receive_tries.is_due(room.receiving.as_ref().map(Receiving::state), now);
        let should_send = self.wanted.is_taken && room.send_tries.is_due(room.sending.as_ref().map(Sending::state), now);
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
        match Receiving::start(&room.factory, &asks(&room.asker), &room.channel) {
            Ok((receiving, producers)) => {
                room.receiving = Some(receiving);
                for (user, producer) in producers {
                    self.add(&user, &producer);
                }
            }
            Err(error) => eprintln!("the voice of the channel cannot be heard: {error}"),
        }
    }

    fn send(&mut self) {
        self.stop_sending();
        let Some(room) = &mut self.room else { return };
        match Sending::start(&room.factory, &asks(&room.asker), &room.channel, self.wanted.bitrate) {
            Ok(sending) => {
                let give = sending.give();
                *self.outlet.lock().unwrap() = Some(Box::new(move |block: &[Frame; BLOCK]| give(block)));
                room.sending = Some(sending);
            }
            Err(error) => eprintln!("the channel cannot hear the user: {error}"),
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

fn asks(asker: &Asker) -> impl Fn(&'static str, serde_json::Value) -> Result<serde_json::Value, String> + use<> {
    let asker = asker.clone();
    move |event, payload| asker.ask(event, payload).map_err(|failure| format!("{event}: {}", failure.message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_connection_is_made_anew_three_times() {
        let start = Instant::now();
        let mut tries = Tries::default();
        let mut times = Vec::new();
        for half in 0..60 {
            if tries.is_due(Some(PeerConnectionState::Failed), start + Duration::from_millis(500) * half) {
                times.push(half / 2);
            }
        }
        // Every try starts half a second after the one before was given up.
        assert_eq!(times, [2, 6, 13]);
        assert!(!tries.is_due(Some(PeerConnectionState::Connected), start));
        assert!(!tries.is_due(Some(PeerConnectionState::Disconnected), start));
        assert!(tries.is_due(Some(PeerConnectionState::Disconnected), start + Duration::from_secs(2)));
    }
}
