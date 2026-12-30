//! The connection to Main Service: requests, events, and handing what comes back to the App's thread.

pub mod http;
#[cfg(test)]
pub mod middle;
pub mod session;
#[cfg_attr(not(feature = "voice"), allow(dead_code))]
mod socket;
pub mod tls;

use std::{
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender},
    },
    thread,
};

use eframe::egui::Context;
use serde_json::Value;

use self::{
    http::{Address, Failure, Service},
    socket::Socket,
};
pub use self::socket::{Asker, Signal};
use crate::app::App;

/// The version of the App this one stands in for. The service refuses versions that are too old.
pub const APP_VERSION: &str = "0.5.3";

type Then = Box<dyn FnOnce(&mut App) + Send>;

/// Something that arrived on another thread.
pub enum Incoming {
    Signal(Signal),
    /// What to do with an answer.
    Then(Then),
}

/// Hands things to the App and wakes it up.
#[derive(Clone)]
struct Outbox {
    sender: Sender<Incoming>,
    ctx: Context,
}

impl Outbox {
    fn send(&self, incoming: Incoming) {
        if self.sender.send(incoming).is_ok() {
            self.ctx.request_repaint();
        }
    }
}

/// One signed-in session. What arrives after it was dropped goes nowhere.
pub struct Link {
    pub service: Arc<Service>,
    address: Address,
    socket: Option<Socket>,
    outbox: Outbox,
    #[cfg(test)]
    pub sent: std::cell::RefCell<Vec<(&'static str, Vec<Value>)>>,
    #[cfg(test)]
    pub asked: std::cell::RefCell<Vec<String>>,
}

impl Link {
    pub fn new(address: Address, ctx: &Context) -> (Self, Receiver<Incoming>) {
        let (sender, inbox) = mpsc::channel();
        let link = Self {
            service: Arc::new(Service::new(&address)),
            address,
            socket: None,
            outbox: Outbox { sender, ctx: ctx.clone() },
            #[cfg(test)]
            sent: Default::default(),
            #[cfg(test)]
            asked: Default::default(),
        };
        (link, inbox)
    }

    pub fn ctx(&self) -> &Context {
        &self.outbox.ctx
    }

    pub fn connect(&mut self) {
        let outbox = self.outbox.clone();
        self.socket = Some(Socket::connect(self.address.clone(), self.service.token.clone(), APP_VERSION, move |signal| outbox.send(Incoming::Signal(signal))));
    }

    pub fn emit(&self, event: &'static str, payloads: Vec<Value>) {
        #[cfg(test)]
        self.sent.borrow_mut().push((event, payloads.clone()));
        if let Some(socket) = &self.socket
            && !payloads.is_empty()
        {
            socket.emit(event, payloads);
        }
    }

    /// For questions over the connection, to be asked on another thread.
    pub fn asker(&self) -> Option<Asker> {
        self.socket.as_ref().map(Socket::asker)
    }

    pub fn get(&self, path: &'static str, query: Vec<(&'static str, String)>, then: impl FnOnce(&mut App, Result<Value, Failure>) + Send + 'static) {
        #[cfg(test)]
        self.asked.borrow_mut().push(path.to_owned());
        self.run(move |service| service.get(path, &query), then);
    }

    pub fn post(&self, path: &'static str, body: Value, then: impl FnOnce(&mut App, Result<Value, Failure>) + Send + 'static) {
        self.run(move |service| service.post(path, &body), then);
    }

    /// Does something slow on another thread and hands the result to the App.
    pub fn run<T: Send + 'static>(&self, work: impl FnOnce(&Service) -> T + Send + 'static, then: impl FnOnce(&mut App, T) + Send + 'static) {
        let (service, outbox) = (self.service.clone(), self.outbox.clone());
        thread::spawn(move || {
            let token = service.token();
            let result = work(&service);
            let is_renewed = service.token() != token;
            outbox.send(Incoming::Then(Box::new(move |app| {
                if is_renewed {
                    app.save_soon();
                }
                then(app, result);
            })));
        });
    }

    /// Tells the service that the user left. Waits for it only when the program ends.
    pub fn leave(mut self, is_exit: bool) {
        if let Some(socket) = self.socket.take() {
            if is_exit {
                socket.leave();
            } else {
                thread::spawn(move || socket.leave());
            }
        }
    }
}
