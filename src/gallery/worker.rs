//! On the web, each gallery piece simulated in a web worker of its own, so
//! that all of them keep their time on one thread each: the room tells it
//! how far on to go, and it answers with how it is seen (`Seen`).
//!
//! The room's side is an `Away`; the worker's is `serve`, run by the
//! `gallery_worker` binary. They speak in words, `begin <station>` and
//! `step <ticks> <seconds>`, and the worker answers each step with the
//! bytes of its `Seen`, and once, when it is ready to listen, `ready`.

use super::{Seen, Simulation};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{DedicatedWorkerGlobalScope, MessageEvent, Worker};

/// Where the worker's script is, beside the page.
const SCRIPT: &str = "./gallery_worker_loader.js";
/// At most this many ticks are owed a worker that has fallen behind: the
/// rest of the time is let go, as a slow frame's is.
const MOST_OWED: usize = 5000;

/// A piece in a worker of its own, as the room holds it: whether it is
/// listening yet, whether the piece has been begun there, and whether a
/// step is under way; the ticks and seconds owed it meanwhile; and what it
/// last answered, the beats felt in every answer since kept.
pub struct Away {
    worker: Worker,
    station: usize,
    ready: Rc<Cell<bool>>,
    begun: bool,
    busy: Rc<Cell<bool>>,
    owed: (usize, f32),
    answered: Rc<RefCell<Option<Seen>>>,
    _listening: Closure<dyn FnMut(MessageEvent)>,
}

impl Away {
    /// The piece at `station` in a worker of its own, if one can be had.
    pub fn begun(station: usize) -> Option<Away> {
        let worker = Worker::new(SCRIPT).ok()?;
        let (ready, busy) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
        let answered: Rc<RefCell<Option<Seen>>> = Rc::default();
        let listening = {
            let (ready, busy, answered) = (ready.clone(), busy.clone(), answered.clone());
            Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
                let data = event.data();
                if data.as_string().as_deref() == Some("ready") {
                    ready.set(true);
                    return;
                }
                let Ok(bytes) = data.dyn_into::<js_sys::Uint8Array>() else {
                    return;
                };
                let mut seen = Seen::decode(&bytes.to_vec());
                if let Some(before) = answered.borrow_mut().take() {
                    seen.felt.splice(0..0, before.felt);
                }
                *answered.borrow_mut() = Some(seen);
                busy.set(false);
            })
        };
        worker.set_onmessage(Some(listening.as_ref().unchecked_ref()));
        Some(Away { worker, station, ready, begun: false, busy, owed: (0, 0.0), answered, _listening: listening })
    }

    /// `ticks` and `seconds` further: asked for now, with any owed, unless
    /// it is still busy with the last.
    pub fn advance(&mut self, ticks: usize, seconds: f32) {
        if !self.ready.get() {
            return;
        }
        if !self.begun {
            self.begun = self.worker.post_message(&format!("begin {}", self.station).into()).is_ok();
        }
        self.owed = ((self.owed.0 + ticks).min(MOST_OWED), self.owed.1 + seconds);
        if self.busy.get() {
            return;
        }
        let (ticks, seconds) = std::mem::take(&mut self.owed);
        if self.worker.post_message(&format!("step {ticks} {seconds}").into()).is_ok() {
            self.busy.set(true);
        }
    }

    /// How it answered last, if it has since it was last asked.
    pub fn seen(&mut self) -> Option<Seen> {
        self.answered.borrow_mut().take()
    }
}

impl Drop for Away {
    fn drop(&mut self) {
        self.worker.terminate();
    }
}

/// The worker's side: a piece begun when the room says, and stepped as it
/// says, answering each step with how it is seen.
pub fn serve() {
    console_error_panic_hook::set_once();
    let scope: DedicatedWorkerGlobalScope = js_sys::global().unchecked_into();
    let simulation: Rc<RefCell<Option<Simulation>>> = Rc::default();
    let answering = scope.clone();
    let listening = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
        let Some(said) = event.data().as_string() else {
            return;
        };
        let words: Vec<&str> = said.split(' ').collect();
        let mut simulation = simulation.borrow_mut();
        match words[..] {
            ["begin", station] => *simulation = station.parse().ok().map(Simulation::begun),
            ["step", ticks, seconds] => {
                if let Some(simulation) = simulation.as_mut() {
                    simulation.advance(ticks.parse().unwrap_or(0), seconds.parse().unwrap_or(0.0));
                    let bytes = simulation.seen().encode();
                    let _ = answering.post_message(&js_sys::Uint8Array::from(&bytes[..]));
                }
            }
            _ => {}
        }
    });
    scope.set_onmessage(Some(listening.as_ref().unchecked_ref()));
    listening.forget();
    let _ = scope.post_message(&"ready".into());
}
