//! The Autoquake: what would run on a piece's own small computer, prompting
//! the gestures the piece makes on its wobble table. It knows only what
//! such a computer could: one or two accelerometers, each mounted at the
//! middle of a strut, read `SAMPLING` times a second, and it tells the
//! drums where to go, a DMX frame at a time. It never sees the fabric.
//!
//! It listens first: still a moment, then one quick swing of the deck side
//! to side, fore and aft, and twisting, each heard ringing down, for the
//! piece's own swings. Then it tries moves at each, and as each plays
//! steadily, draws the figure each sensor makes, like a pen in space. Of
//! those, the largest it can tell apart are its signature moves, and it
//! plays them in turn, letting the piece ring still between. Now and then
//! it tries a variation of one instead, and keeps it if the piece swings to
//! it more readily, or if it is a move unlike the others.
//!
//! Its memory is small: its signature, at most `SIGNATURE` moves, and the
//! last `TRIED_KEPT` moves it tried. Every `RELISTEN` seconds it listens
//! again, in case the piece has changed, and chooses its signature afresh
//! from moves at the swings it hears then and its signature moves tried
//! again. Switched on remembering a signature, or moves at the piece's own
//! swings (`remembering`, `moves_at`), it tries those moves at once, without
//! listening first, and so is playing within seconds; it first listens
//! `RELISTEN` seconds later.

use crate::fabric::cue::{Cue, Ways, DMX_RATE, FORE, SIDE, TWIST, ZERO};
use crate::fabric::interval::Interval;
use crate::fabric::{Fabric, JointKey};
use crate::units::{Unit, EARTH_GRAVITY};
use glam::{Quat, Vec3};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::f32::consts::TAU;
use std::path::{Path, PathBuf};

/// Accelerometer readings a second.
pub const SAMPLING: f32 = 200.0;
/// An accelerometer's noise at that rate, metres a second squared.
const NOISE: f32 = 0.02;
/// The longest the drums are ever still while it plays, seconds: before it
/// begins playing what it remembers, between moves, and within a jolting
/// move.
const PAUSE: f32 = 0.5;
/// Still before listening begins, and how long each kick is heard.
const STILL: f32 = 2.0;
pub const LISTENING: f32 = 20.0;
/// A kick: one quick swing of the deck, this long, this far at the drums.
const KICK: f32 = 0.36;
const KICK_REACH: f32 = 50.0;

/// An accelerometer at the middle of a strut, its axes turning with the
/// strut: what it feels, gravity and all, as the strut moves.
#[derive(Clone, Debug)]
pub struct Accelerometer {
    ends: (JointKey, JointKey),
    rest: Vec3,
    velocity: Option<Vec3>,
}

impl Accelerometer {
    /// At the middle of the strut between the joints named `alpha` and
    /// `omega` in `fabric`, if it has such a strut.
    pub fn on(fabric: &Fabric, alpha: &str, omega: &str) -> Option<Accelerometer> {
        let named = |name: &str| fabric.joints.iter().find(|(_, joint)| joint.label.is_some_and(|label| label.to_string() == name)).map(|(key, _)| key);
        let ends = (named(alpha)?, named(omega)?);
        let strut = fabric.intervals.values().find(|interval| interval.is_push_interval() && interval.touches(ends.0) && interval.touches(ends.1))?;
        let rest = fabric.joints[strut.omega_key].location - fabric.joints[strut.alpha_key].location;
        Some(Accelerometer { ends: (strut.alpha_key, strut.omega_key), rest: rest.normalize(), velocity: None })
    }

    /// Two for a piece without struts chosen for them: on the strut
    /// highest up, where the piece swings most, and on the strut in its
    /// upper half farthest from that one, to feel another part of it.
    pub fn chosen(fabric: &Fabric) -> Vec<Accelerometer> {
        let middle = |strut: &&Interval| (fabric.joints[strut.alpha_key].location + fabric.joints[strut.omega_key].location) / 2.0;
        let struts: Vec<&Interval> = fabric.intervals.values().filter(|interval| interval.is_push_interval()).collect();
        let Some(highest) = struts.iter().max_by(|a, b| middle(a).y.total_cmp(&middle(b).y)) else {
            return Vec::new();
        };
        let top = middle(highest);
        let other = struts.iter().filter(|strut| middle(strut).y > top.y / 2.0).max_by(|a, b| middle(a).distance(top).total_cmp(&middle(b).distance(top)));
        let on = |strut: &Interval| {
            let rest = fabric.joints[strut.omega_key].location - fabric.joints[strut.alpha_key].location;
            Accelerometer { ends: (strut.alpha_key, strut.omega_key), rest: rest.normalize(), velocity: None }
        };
        std::iter::once(*highest).chain(other.copied().filter(|other| !std::ptr::eq(*other, *highest))).map(on).collect()
    }

    /// What it reads now, `dt` after its last reading, in its own axes.
    pub fn read(&mut self, fabric: &Fabric, dt: f32, random: &mut ChaCha8Rng) -> Vec3 {
        let (alpha, omega) = (&fabric.joints[self.ends.0], &fabric.joints[self.ends.1]);
        let velocity = (alpha.velocity + omega.velocity) / 2.0;
        let acceleration = self.velocity.replace(velocity).map_or(Vec3::ZERO, |last| (velocity - last) / dt);
        let felt = acceleration + Vec3::Y * EARTH_GRAVITY.f32();
        let turned = Quat::from_rotation_arc((omega.location - alpha.location).normalize(), self.rest);
        turned * felt + Vec3::new(noise(random), noise(random), noise(random))
    }

    /// Where it is on the piece: the middle of its strut, and the strut's way.
    pub fn place(&self, fabric: &Fabric) -> (Vec3, Vec3) {
        let (alpha, omega) = (fabric.joints[self.ends.0].location, fabric.joints[self.ends.1].location);
        ((alpha + omega) / 2.0, (omega - alpha).normalize())
    }
}

/// An accelerometer's noise in one reading: normal, `NOISE` across.
fn noise(random: &mut ChaCha8Rng) -> f32 {
    let (a, b): (f32, f32) = (random.gen_range(f32::EPSILON..1.0), random.gen());
    NOISE * (-2.0 * a.ln()).sqrt() * (TAU * b).cos()
}

/// What the Autoquake is doing: waiting to begin, kicking the deck one way and
/// listening, trying one of its moves, playing one of its signature moves,
/// its signature found, or now and then instead trying a variation of one,
/// the signature move to play after it said.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Doing {
    Waiting,
    Kicking(usize),
    Trying(usize),
    Playing(usize),
    Exploring(usize),
}

/// Where a move tried has got to: still settling in or being drawn, drawn
/// just now, or rested after it.
enum Trial {
    Going,
    Drawn(Move),
    Rested,
}

/// A move: the deck swung at one of the piece's own swings, a way or two
/// at once, as a cue makes it.
#[derive(Clone, Debug)]
pub struct Move {
    /// The cue as the drive was turned to, once it swung as it should.
    pub cue: Cue,
    /// What the sensors drew while it played steadily.
    pub figure: Figure,
    /// How readily the piece swings so: the figure's size for each DMX
    /// value the drums reach, metres.
    pub ease: f32,
}

/// A move's drive turned up or down, a swing at a time, until its sensors
/// swing `SWING`: the drive's share of the move as tried, and each sensor's
/// swing at the move's speed, heard as it goes (the readings at the swing's
/// pace, in step and a quarter out of step, smoothed over `FOLLOWING`
/// swings), gravity and the strut's lean taken out first (`STEADY`).
#[derive(Clone, Debug)]
struct Gain {
    base: Cue,
    gain: f32,
    steady: Vec<Option<Vec3>>,
    heard: Vec<(Vec3, Vec3)>,
    swings: usize,
}

impl Gain {
    fn new(base: Cue) -> Gain {
        Gain { base, gain: 1.0, steady: Vec::new(), heard: Vec::new(), swings: 0 }
    }

    fn cue(&self) -> Cue {
        let Cue { period, reach, timing, pulse, .. } = &self.base;
        Cue::new(*period, reach.map(|each| each * self.gain), *timing, *pulse)
    }

    /// How far its sensors swing at the move's speed, the farthest of them.
    fn swing(&self) -> f32 {
        let omega = TAU / self.base.seconds();
        let swing = |(inphase, quarter): &(Vec3, Vec3)| (*inphase * *inphase + *quarter * *quarter).map(f32::sqrt).length() * 2.0 / (omega * omega);
        self.heard.iter().map(swing).fold(0.0, f32::max)
    }

    /// The most it can be turned up: no drum past `DRUM_MOST` from its
    /// middle.
    fn most(&self) -> f32 {
        let Cue { reach, timing, .. } = &self.base;
        let farthest = (0..FIGURE_BINS)
            .map(|bin| {
                let along = bin as f32 / FIGURE_BINS as f32;
                let ways: Ways = [0, 1, 2].map(|way| reach[way] * (TAU * (along + timing[way])).sin());
                Cue::drums(ways).iter().map(|drum| drum.abs()).fold(0.0, f32::max)
            })
            .fold(0.0, f32::max);
        DRUM_MOST / farthest.max(1e-6)
    }

    /// Readings `elapsed` into the move, `dt` apart: the cue to play now, if
    /// the drive was turned, once a swing, while it may still turn.
    fn hear(&mut self, elapsed: f32, dt: f32, readings: &[Vec3], turning: bool) -> Option<Cue> {
        let period = self.base.seconds();
        let (sin, cos) = (TAU * elapsed / period).sin_cos();
        let follow = (dt / (FOLLOWING * period)).min(1.0);
        self.heard.resize(readings.len(), (Vec3::ZERO, Vec3::ZERO));
        self.steady.resize(readings.len(), None);
        let settle = (dt / (STEADY * period)).min(1.0);
        for (((inphase, quarter), steady), reading) in self.heard.iter_mut().zip(&mut self.steady).zip(readings) {
            let steady = steady.get_or_insert(*reading);
            *steady += (*reading - *steady) * settle;
            let reading = *reading - *steady;
            *inphase += (reading * cos - *inphase) * follow;
            *quarter += (reading * sin - *quarter) * follow;
        }
        let swung = (elapsed / period) as usize;
        if !turning || swung <= self.swings || elapsed < FOLLOWING * period {
            return None;
        }
        self.swings = swung;
        let wanted = (SWING / self.swing().max(1e-4)).sqrt().clamp(0.7, 1.4);
        let mut gain = (self.gain * wanted).clamp(GAIN_LEAST, self.most());
        let followable = |gain: f32| Gain { gain, ..self.clone() }.cue().followable();
        while gain > GAIN_LEAST && !followable(gain) {
            gain *= 0.9;
        }
        ((gain - self.gain).abs() > 0.02 * self.gain).then(|| {
            self.gain = gain;
            self.cue()
        })
    }
}

/// The loop each sensor draws in one swing of a move, like a pen in space:
/// `FIGURE_BINS` places, one after another round the swing, every sensor's
/// in turn, metres, in each sensor's own axes.
#[derive(Clone, Debug, Default)]
pub struct Figure {
    pub places: Vec<Vec3>,
}

impl Figure {
    /// From what the sensors read, `readings[sensor]`, each at `phases`, its
    /// place in the swing, 0 to 1, as the deck swings every `period`.
    fn drawn(readings: &[Vec<Vec3>], phases: &[f32], period: f32) -> Figure {
        let mut places = Vec::new();
        for track in readings {
            let mut folded = vec![(Vec3::ZERO, 0); FIGURE_BINS];
            for (reading, phase) in track.iter().zip(phases) {
                let bin = (phase * FIGURE_BINS as f32) as usize % FIGURE_BINS;
                folded[bin] = (folded[bin].0 + *reading, folded[bin].1 + 1);
            }
            let felt: Vec<Vec3> = folded.iter().map(|(sum, count)| *sum / (*count).max(1) as f32).collect();
            let mean = felt.iter().sum::<Vec3>() / FIGURE_BINS as f32;
            // Each harmonic of how hard it was moved, over its own ω², is how
            // far it moved.
            let mut moved = vec![Vec3::ZERO; FIGURE_BINS];
            for harmonic in 1..=HARMONICS {
                let (mut re, mut im) = (Vec3::ZERO, Vec3::ZERO);
                for (bin, felt) in felt.iter().enumerate() {
                    let (sin, cos) = (TAU * (harmonic * bin) as f32 / FIGURE_BINS as f32).sin_cos();
                    (re, im) = (re + (*felt - mean) * cos, im + (*felt - mean) * sin);
                }
                let omega = TAU * harmonic as f32 / period;
                for (bin, place) in moved.iter_mut().enumerate() {
                    let (sin, cos) = (TAU * (harmonic * bin) as f32 / FIGURE_BINS as f32).sin_cos();
                    *place -= (re * cos + im * sin) * 2.0 / FIGURE_BINS as f32 / (omega * omega);
                }
            }
            places.extend(moved);
        }
        Figure { places }
    }

    /// How far it reaches from its middle, at most.
    pub fn size(&self) -> f32 {
        self.places.iter().map(|place| place.length()).fold(0.0, f32::max)
    }

    /// How alike two figures' shapes are, whatever their size, wherever in
    /// the swing they start and whichever way round they go: one for the
    /// same, zero for nothing alike.
    pub fn alike(&self, other: &Figure) -> f32 {
        let norm = |figure: &Figure| figure.places.iter().map(|place| place.length_squared()).sum::<f32>().sqrt().max(1e-12);
        let (na, nb) = (norm(self), norm(other));
        let sensors = self.places.len() / FIGURE_BINS;
        if sensors == 0 || other.places.len() != self.places.len() {
            return 0.0;
        }
        let at = |figure: &Figure, sensor: usize, bin: usize| figure.places[sensor * FIGURE_BINS + bin % FIGURE_BINS];
        let mut best = 0.0f32;
        for shift in 0..FIGURE_BINS {
            for reversed in [false, true] {
                let mut dot = 0.0;
                for sensor in 0..sensors {
                    for bin in 0..FIGURE_BINS {
                        let theirs = if reversed { FIGURE_BINS - bin + shift } else { bin + shift };
                        dot += at(self, sensor, bin).dot(at(other, sensor, theirs));
                    }
                }
                best = best.max(dot.abs() / (na * nb));
            }
        }
        best
    }
}

/// Places round a swing in a figure, and the harmonics drawn.
pub const FIGURE_BINS: usize = 24;
const HARMONICS: usize = 3;
/// How many of the piece's swings it tries moves at, and those only
/// between so many seconds: slower ones it can't tell from drift in its
/// listening, nor the drums drive; quicker ones the drums can't follow.
const SWINGS: usize = 5;
const DRIVABLE: (f32, f32) = (0.4, 2.5);
/// How far a move swings the deck each way, at the drums, DMX values.
const REACH: f32 = 50.0;
/// How far each move should swing its sensors, metres, the drive turned
/// until it does, but no drum past so far from its middle, DMX values, nor
/// turned below a share of the move as first tried; and how many swings
/// the swing heard is smoothed over.
const SWING: f32 = 0.04;
const DRUM_MOST: f32 = 120.0;
const GAIN_LEAST: f32 = 0.2;
const FOLLOWING: f32 = 2.0;
const STEADY: f32 = 4.0;
/// A move settles in for so many swings, and is drawn for so many, but
/// never less than so many seconds; then the piece is let ring still.
const SETTLING: (f32, f32) = (8.0, 10.0);
const DRAWING: (f32, f32) = (4.0, 4.0);
const RESTING: f32 = PAUSE;
/// Each signature move is played so long, then the piece is let ring still;
/// and after each, this is the chance of trying a variation of one next.
const SHOWING: f32 = 15.0;
const EXPLORING: f64 = 0.3;
/// Two moves are told apart when their figures are less alike than this:
/// by their shapes, not their speeds, as the same figure drawn quicker is
/// hardly another move.
pub const DISTINCT: f32 = 0.6;
/// A move is in the signature only if its figure reaches at least this
/// share of `SWING`, and there are at most so many.
const SEEN: f32 = 0.5;
pub const SIGNATURE: usize = 5;
/// It remembers this many of the moves it tried last.
const TRIED_KEPT: usize = 48;
/// It listens again after playing this long, seconds.
const RELISTEN: f32 = 600.0;

#[derive(Clone, Debug)]
pub struct Autoquake {
    doing: Doing,
    since: f32,
    playing: Option<Cue>,
    /// What each sensor read through each kick's ring-down.
    heard: Vec<Vec<Vec<Vec3>>>,
    /// The moves to try, those tried, and what the sensors read while the
    /// one being tried was drawn, with its place in the swing.
    moves: Vec<Cue>,
    tried: Vec<Move>,
    drawing: (Vec<Vec<Vec3>>, Vec<f32>),
    /// The drive of the move playing, turned to swing as it should.
    gain: Option<Gain>,
    heard_at: f32,
    /// Its signature moves, most distinct; the move being tried now; how
    /// many times what it found playing has changed its signature; and its
    /// own chance, for exploring.
    signature: Vec<Move>,
    trial: Option<Cue>,
    learned: usize,
    random: ChaCha8Rng,
    /// The moves it was switched on knowing, to try first; when it
    /// last finished listening; and how many times its signature has
    /// changed, for whoever keeps it.
    remembered: Vec<Cue>,
    listened_at: f32,
    revision: usize,
}

impl Default for Autoquake {
    fn default() -> Self {
        Autoquake::new()
    }
}

impl Autoquake {
    pub fn new() -> Autoquake {
        Autoquake {
            doing: Doing::Waiting,
            since: 0.0,
            playing: None,
            heard: Vec::new(),
            moves: Vec::new(),
            tried: Vec::new(),
            drawing: (Vec::new(), Vec::new()),
            gain: None,
            heard_at: 0.0,
            signature: Vec::new(),
            trial: None,
            learned: 0,
            random: ChaCha8Rng::seed_from_u64(11),
            remembered: Vec::new(),
            listened_at: 0.0,
            revision: 0,
        }
    }

    /// Switched on remembering the signature `cues`, kept from before.
    pub fn remembering(cues: Vec<Cue>) -> Autoquake {
        Autoquake { remembered: cues, ..Autoquake::new() }
    }

    /// Readings from its sensors at `now`, seconds since it was switched on.
    pub fn hear(&mut self, now: f32, readings: &[Vec3]) {
        let elapsed = now - self.since;
        let dt = (now - std::mem::replace(&mut self.heard_at, now)).max(0.0);
        match self.doing {
            // Knowing what to try, it tries it at once, and listens later.
            Doing::Waiting if elapsed >= PAUSE && !self.remembered.is_empty() => {
                self.listened_at = now;
                self.moves = std::mem::take(&mut self.remembered);
                self.next_move(now, 0);
            }
            Doing::Waiting if elapsed >= STILL => self.kick(now, 0),
            Doing::Kicking(way) => {
                let listening = self.heard.last_mut().unwrap();
                listening.resize(readings.len(), Vec::new());
                for (heard, reading) in listening.iter_mut().zip(readings) {
                    heard.push(*reading);
                }
                if elapsed >= LISTENING {
                    match way + 1 {
                        next @ 1..=2 => self.kick(now, next),
                        _ => {
                            self.listened_at = now;
                            self.moves = if self.remembered.is_empty() {
                                let drivable = |period: &f32| (DRIVABLE.0..=DRIVABLE.1).contains(period);
                                let swings: Vec<f32> = self.swings(SWINGS + 3).into_iter().filter(drivable).take(SWINGS).collect();
                                let signed = self.signature.iter().map(|signed| signed.cue.clone());
                                swings.iter().flat_map(|&period| moves(period)).chain(signed).collect()
                            } else {
                                std::mem::take(&mut self.remembered)
                            };
                            self.tried.clear();
                            self.next_move(now, 0);
                        }
                    }
                }
            }
            Doing::Trying(index) => match self.trial(elapsed, dt, readings) {
                Trial::Drawn(tried) => self.keep_tried(tried),
                Trial::Rested => self.next_move(now, index + 1),
                Trial::Going => {}
            },
            Doing::Playing(index) => {
                if let Some(turned) = self.gain.as_mut().and_then(|gain| gain.hear(elapsed, dt, readings, elapsed < SHOWING)) {
                    self.playing = Some(turned);
                }
                if elapsed >= SHOWING && self.playing.is_some() {
                    self.playing = None;
                } else if elapsed >= SHOWING + RESTING {
                    // With no signature found, or after a while, it listens again.
                    if self.signature.is_empty() || now - self.listened_at >= RELISTEN {
                        self.heard.clear();
                        self.kick(now, 0);
                    } else if self.random.gen_bool(EXPLORING) {
                        self.explore(now, index + 1);
                    } else {
                        self.show(now, index + 1);
                    }
                }
            }
            Doing::Exploring(next) => match self.trial(elapsed, dt, readings) {
                Trial::Drawn(found) => self.consider(found),
                Trial::Rested => self.show(now, next),
                Trial::Going => {}
            },
            _ => {}
        }
    }

    /// The move being tried, `elapsed` into it, readings `dt` apart: its
    /// drive turned while it settles in, its figure drawn, and then rest.
    fn trial(&mut self, elapsed: f32, dt: f32, readings: &[Vec3]) -> Trial {
        let period = self.trial.as_ref().map_or(1.0, Cue::seconds);
        let settled = (SETTLING.0 * period).max(SETTLING.1);
        let drawn = settled + ((DRAWING.0 * period).max(DRAWING.1) / period).ceil() * period;
        if let Some(turned) = self.gain.as_mut().and_then(|gain| gain.hear(elapsed, dt, readings, elapsed < settled)) {
            self.playing = Some(turned);
        }
        if elapsed >= settled && elapsed < drawn {
            let (tracks, phases) = &mut self.drawing;
            tracks.resize(readings.len(), Vec::new());
            for (track, reading) in tracks.iter_mut().zip(readings) {
                track.push(*reading);
            }
            phases.push((elapsed / period).fract());
            Trial::Going
        } else if elapsed >= drawn && self.playing.is_some() {
            let (tracks, phases) = std::mem::take(&mut self.drawing);
            let (cue, figure) = (self.gain.take().unwrap().cue(), Figure::drawn(&tracks, &phases, period));
            let reach = cue.frames.iter().flatten().map(|&value| (value as f32 - ZERO as f32).abs()).fold(1.0, f32::max);
            self.playing = None;
            Trial::Drawn(Move { ease: figure.size() / reach, cue, figure })
        } else if elapsed >= drawn + RESTING {
            Trial::Rested
        } else {
            Trial::Going
        }
    }

    /// Try `cue` from `now`.
    fn begin_trial(&mut self, now: f32, cue: Cue) {
        self.since = now;
        self.drawing = (Vec::new(), Vec::new());
        self.gain = Some(Gain::new(cue.clone()));
        (self.trial, self.playing) = (Some(cue.clone()), Some(cue));
    }

    /// A variation on one of its signature moves tried, from `now`, the
    /// signature move `next` played after it.
    fn explore(&mut self, now: f32, next: usize) {
        let parent = self.signature[self.random.gen_range(0..self.signature.len())].cue.clone();
        let child = (0..10).map(|_| vary(&parent, &mut self.random)).find(Cue::followable).unwrap_or(parent);
        self.begin_trial(now, child);
        self.doing = Doing::Exploring(next);
    }

    /// A move found exploring, perhaps kept: unlike every signature move,
    /// it joins them, or takes the place of the one the piece swings to
    /// least readily if it is readier; like one of them, it takes that
    /// one's place if the piece swings to it more readily.
    fn consider(&mut self, found: Move) {
        self.keep_tried(found.clone());
        if found.figure.size() < SEEN * SWING {
            return;
        }
        let alike: Vec<usize> = (0..self.signature.len()).filter(|&index| !distinct(&self.signature[index], &found)).collect();
        let replaced = match alike[..] {
            [] if self.signature.len() < SIGNATURE => {
                self.signature.push(found);
                true
            }
            [] => {
                let least = (0..self.signature.len()).min_by(|&a, &b| self.signature[a].ease.total_cmp(&self.signature[b].ease)).unwrap();
                let readier = found.ease > self.signature[least].ease;
                if readier {
                    self.signature[least] = found;
                }
                readier
            }
            [index] if found.ease > self.signature[index].ease => {
                self.signature[index] = found;
                true
            }
            _ => false,
        };
        self.learned += replaced as usize;
        self.revision += replaced as usize;
    }

    /// A move tried, remembered among the last `TRIED_KEPT`.
    fn keep_tried(&mut self, tried: Move) {
        if self.tried.len() == TRIED_KEPT {
            self.tried.remove(0);
        }
        self.tried.push(tried);
    }

    /// How many times its signature has been chosen or changed.
    pub fn revision(&self) -> usize {
        self.revision
    }

    /// How many times what it found playing has changed its signature.
    pub fn learned(&self) -> usize {
        self.learned
    }

    /// Play the signature move `index`, round again past the last.
    fn show(&mut self, now: f32, index: usize) {
        let index = index % self.signature.len().max(1);
        self.since = now;
        self.gain = self.signature.get(index).map(|signed| Gain::new(signed.cue.clone()));
        (self.doing, self.playing) = (Doing::Playing(index), self.gain.as_ref().map(Gain::cue));
    }

    fn kick(&mut self, now: f32, way: usize) {
        let ways: [Ways; 3] = [SIDE, FORE, TWIST];
        self.playing = Some(Cue::new(KICK, ways[way].map(|each| each * KICK_REACH), [0.0; 3], Some((1, LISTENING))));
        (self.doing, self.since) = (Doing::Kicking(way), now);
        self.heard.push(Vec::new());
    }

    /// Try the move `index`, or with none left, choose the signature.
    fn next_move(&mut self, now: f32, index: usize) {
        self.since = now;
        match self.moves.get(index).cloned() {
            Some(cue) => {
                self.begin_trial(now, cue);
                self.doing = Doing::Trying(index);
            }
            None => {
                self.signature = signature(&self.tried);
                self.revision += 1;
                self.show(now, 0);
            }
        }
    }

    /// The DMX frame for the drums at `now`.
    pub fn frame(&self, now: f32) -> [u8; 3] {
        let elapsed = now - self.since;
        match &self.playing {
            Some(cue) if matches!(self.doing, Doing::Trying(_) | Doing::Playing(_) | Doing::Exploring(_)) || elapsed < cue.seconds() => cue.frames[(elapsed * DMX_RATE) as usize % cue.frames.len()],
            _ => [ZERO; 3],
        }
    }

    /// Whether it has heard all it listens for.
    pub fn listened(&self) -> bool {
        !matches!(self.doing, Doing::Waiting | Doing::Kicking(_))
    }

    /// What it is doing, in a few words.
    pub fn stage(&self) -> String {
        match self.doing {
            Doing::Waiting => "waiting".to_string(),
            Doing::Kicking(way) => format!("listening {}", ["side", "fore", "twist"][way]),
            Doing::Trying(index) => format!("trying {} of {}", index + 1, self.moves.len()),
            Doing::Playing(index) => format!("playing {} of {}", (b'A' + index as u8) as char, self.signature.len()),
            Doing::Exploring(_) => format!("exploring, {} learned", self.learned),
        }
    }

    /// What it has learned, for the side of the screen: what it does, the
    /// swings it heard, and its signature moves, with how far each swings
    /// its sensors.
    pub fn report(&self) -> String {
        let mut lines = vec![format!("Autoquake: {}", self.stage())];
        let swings: Vec<String> = self.swings(SWINGS).iter().map(|period| format!("{period:.2}s")).collect();
        if !swings.is_empty() {
            lines.push(format!("Swings heard: {}", swings.join(" ")));
        }
        lines.push(String::new());
        lines.push("Signature:".to_string());
        if self.signature.is_empty() {
            lines.push("none yet".to_string());
        }
        for (index, signed) in self.signature.iter().enumerate() {
            let marker = if self.doing == Doing::Playing(index) { "→ " } else { "" };
            lines.push(format!("{marker}{} {}  {:.0} mm", (b'A' + index as u8) as char, signed.cue.describe(), signed.figure.size() * 1000.0));
        }
        lines.push(String::new());
        lines.push(format!("Changed {} times by exploring,", self.learned));
        lines.push(format!("{} moves remembered", self.tried.len()));
        lines.join("\n")
    }

    /// The cues of its signature moves, to keep for next time.
    pub fn signature_cues(&self) -> Vec<Cue> {
        self.signature.iter().map(|signed| signed.cue.clone()).collect()
    }

    /// Whether it has found its signature.
    pub fn signed(&self) -> bool {
        matches!(self.doing, Doing::Playing(_) | Doing::Exploring(_))
    }

    /// Its signature moves, largest first.
    pub fn signature(&self) -> &[Move] {
        &self.signature
    }

    /// The moves it tried last, at most `TRIED_KEPT`.
    pub fn tried(&self) -> &[Move] {
        &self.tried
    }

    /// The swings it has heard, periods, strongest first: where what its
    /// sensors felt through the ring-downs peaks, at most `most` of them.
    pub fn swings(&self, most: usize) -> Vec<f32> {
        let bins: Vec<f32> = (0..BINS).map(|bin| LOWEST + bin as f32 * STEP).collect();
        let mut power = vec![0.0f32; bins.len()];
        for track in self.heard.iter().flatten() {
            // Gravity, and how the strut leans, out: only how it moves.
            let mean = track.iter().sum::<Vec3>() / track.len().max(1) as f32;
            let track: Vec<Vec3> = track.iter().map(|reading| *reading - mean).collect();
            let track = &track[..];
            for (power, &hertz) in power.iter_mut().zip(&bins) {
                // As far as it moved rather than how hard: acceleration over ω².
                *power += (amplitude(track, 1.0 / SAMPLING, hertz) / (TAU * hertz).powi(2)).length_squared();
            }
        }
        peaks(&power, most).into_iter().map(|bin| 1.0 / bins[bin]).collect()
    }
}

/// The moves tried at a swing every `period`: swaying side to side, fore
/// and aft, twisting and circling; and jolting, a kick at the start of each
/// swing and then still, side, fore and twisting, as quakes do.
/// The moves it would try at the piece's own swings, `periods`, those the
/// drums can drive.
pub fn moves_at(periods: &[f32]) -> Vec<Cue> {
    let drivable = |period: &&f32| (DRIVABLE.0..=DRIVABLE.1).contains(*period);
    periods.iter().filter(drivable).take(SWINGS).flat_map(|&period| moves(period)).collect()
}

fn moves(period: f32) -> Vec<Cue> {
    let swaying = [(SIDE, [0.0; 3]), (FORE, [0.0; 3]), (TWIST, [0.0; 3]), ([0.7, 0.7, 0.0], [0.0, 0.25, 0.0])];
    let swaying = swaying.into_iter().map(|(way, timing)| Cue::new(period, way.map(|each| each * REACH), timing, None));
    let jolting = [SIDE, FORE, TWIST].into_iter().filter(|_| period > KICK).map(|way| Cue::new(KICK, way.map(|each| each * REACH), [0.0; 3], Some((1, (period - KICK).min(PAUSE)))));
    swaying.chain(jolting).filter(Cue::followable).collect()
}

/// A variation on `cue`: its swing slower or quicker, or its jolts further
/// apart or closer; one way's timing slid; one way reaching further or
/// less, begun or left out; or side and fore turned a little.
fn vary(cue: &Cue, random: &mut ChaCha8Rng) -> Cue {
    let (mut period, mut reach, mut timing, mut pulse) = (cue.period, cue.reach, cue.timing, cue.pulse);
    let way = random.gen_range(0..3);
    match random.gen_range(0..4) {
        0 => match &mut pulse {
            Some((_, hold)) => *hold = (*hold * random.gen_range(0.8..1.25)).clamp(0.05, PAUSE),
            None => period *= random.gen_range(0.92..1.08),
        },
        1 => timing[way] = (timing[way] + random.gen_range(-0.25..0.25)).rem_euclid(1.0),
        2 => {
            reach[way] = if reach[way] == 0.0 { random.gen_range(-REACH..REACH) / 2.0 } else { reach[way] * random.gen_range(0.0..1.5) };
            if reach.iter().all(|each| each.abs() < 1.0) {
                reach = cue.reach;
            }
        }
        _ => {
            let (sin, cos) = random.gen_range(-0.4f32..0.4).sin_cos();
            (reach[0], reach[1]) = (reach[0] * cos - reach[1] * sin, reach[0] * sin + reach[1] * cos);
        }
    }
    Cue::new(period, reach, timing, pulse)
}

/// Two moves told apart: their figures unlike.
pub fn distinct(a: &Move, b: &Move) -> bool {
    a.figure.alike(&b.figure) < DISTINCT
}

/// The signature among `tried`: those the piece swings to most readily
/// first, each kept only if told apart from all kept and swinging near
/// enough as far as it should, at most `SIGNATURE`.
fn signature(tried: &[Move]) -> Vec<Move> {
    let mut readiest: Vec<&Move> = tried.iter().filter(|tried| tried.figure.size() >= SEEN * SWING).collect();
    readiest.sort_by(|a, b| b.ease.total_cmp(&a.ease));
    let mut kept: Vec<Move> = Vec::new();
    for candidate in readiest {
        if kept.len() < SIGNATURE && kept.iter().all(|kept| distinct(kept, candidate)) {
            kept.push(candidate.clone());
        }
    }
    kept
}

/// The spectrum looked at: these many steps of `STEP` hertz from `LOWEST`.
pub const LOWEST: f32 = 0.2;
pub const STEP: f32 = 0.02;
pub const BINS: usize = 290;

/// How far `track`, sampled every `dt`, swings at `hertz` on each axis,
/// through a Hann window.
pub fn amplitude(track: &[Vec3], dt: f32, hertz: f32) -> Vec3 {
    let samples = track.len();
    let (mut re, mut im) = (Vec3::ZERO, Vec3::ZERO);
    for (i, value) in track.iter().enumerate() {
        let window = 0.5 - 0.5 * (TAU * i as f32 / samples as f32).cos();
        let (sin, cos) = (TAU * hertz * i as f32 * dt).sin_cos();
        re += *value * window * cos;
        im += *value * window * sin;
    }
    (re * re + im * im).map(f32::sqrt) * 4.0 / samples.max(1) as f32
}

/// The bins where `power` peaks, above a fiftieth of the strongest,
/// strongest first, at most `most`.
pub fn peaks(power: &[f32], most: usize) -> Vec<usize> {
    let strongest = power.iter().cloned().fold(0.0, f32::max).max(1e-20);
    let mut peaks: Vec<usize> = (1..power.len() - 1)
        .filter(|&bin| power[bin] > power[bin - 1] && power[bin] >= power[bin + 1] && power[bin] > 0.02 * strongest)
        .collect();
    peaks.sort_by(|&a, &b| power[b].total_cmp(&power[a]));
    peaks.truncate(most);
    peaks
}

/// Where the signature of the piece `name` is kept between runs, as a real
/// Autoquake would keep it in its own memory.
pub fn memory_file(name: &str) -> PathBuf {
    PathBuf::from("autoquake").join(format!("{}.txt", name.to_lowercase().replace(' ', "-")))
}

/// The signature kept in `path`, if any: each line a move, its cue's
/// numbers after the first `|`.
pub fn remembered(path: &Path) -> Vec<Cue> {
    recalled(&std::fs::read_to_string(path).unwrap_or_default())
}

/// The signature kept as `text`, as `remember` writes it, none of its
/// moves held still longer than `PAUSE`.
pub fn recalled(text: &str) -> Vec<Cue> {
    let held = |cue: Cue| match cue.pulse {
        Some((swings, hold)) if hold > PAUSE => Cue::new(cue.period, cue.reach, cue.timing, Some((swings, PAUSE))),
        _ => cue,
    };
    text.lines().filter(|line| !line.starts_with('#')).filter_map(|line| Cue::parse(line.split('|').nth(1)?)).map(held).collect()
}

/// Keep `autoquake`'s signature in `path`: each move described, its cue's
/// numbers, and its DMX frames, for the electronics; none kept while it
/// has no signature, so as not to forget the last.
fn remember(path: &Path, autoquake: &Autoquake) {
    if autoquake.signature.is_empty() {
        return;
    }
    let mut text = String::from("# An Autoquake's signature, kept between runs and tried first next time.\n");
    text += "# what it is | its numbers: period, each way mm at the drums @ when, x swings + held | DMX frames, 44 a second, 128 the middles\n";
    for cue in autoquake.signature_cues() {
        text += &format!("{} | {} | {}\n", cue.describe(), cue.numbers(), cue.written());
    }
    let written = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(path, text));
    if let Err(error) = written {
        eprintln!("Couldn't keep the signature in {}: {error}", path.display());
    }
}

/// An Autoquake at work on a piece: its sensors, when it was switched on,
/// and where it keeps its signature, if anywhere.
#[derive(Clone, Debug)]
pub struct Autoquaking {
    pub autoquake: Autoquake,
    sensors: Vec<Accelerometer>,
    random: ChaCha8Rng,
    on: f32,
    sampled: f32,
    framed: (f32, [u8; 3], [u8; 3]),
    memory: Option<(PathBuf, usize)>,
}

impl Autoquaking {
    pub fn new(autoquake: Autoquake, sensors: Vec<Accelerometer>, now: f32) -> Autoquaking {
        Autoquaking { autoquake, sensors, random: ChaCha8Rng::seed_from_u64(7), on: now, sampled: now, framed: (now, [ZERO; 3], [ZERO; 3]), memory: None }
    }

    /// Switched on with the signature kept in `path`, keeping it there.
    pub fn keeping_in(path: PathBuf, sensors: Vec<Accelerometer>, now: f32) -> Autoquaking {
        Autoquaking::new(Autoquake::remembering(remembered(&path)), sensors, now).kept_in(path)
    }

    /// Its signature kept in `path` from now on, each time it changes.
    pub fn kept_in(self, path: PathBuf) -> Autoquaking {
        Autoquaking { memory: Some((path, 0)), ..self }
    }

    /// A tick of the piece at `now`: its sensors read when it is time, and
    /// a new DMX frame asked for when it is time.
    pub fn tick(&mut self, fabric: &Fabric, now: f32) {
        if now - self.sampled >= 1.0 / SAMPLING {
            let dt = now - self.sampled;
            self.sampled = now;
            let readings: Vec<Vec3> = self.sensors.iter_mut().map(|sensor| sensor.read(fabric, dt, &mut self.random)).collect();
            self.autoquake.hear(now - self.on, &readings);
            if let Some((path, kept)) = &mut self.memory {
                if *kept != self.autoquake.revision() {
                    *kept = self.autoquake.revision();
                    remember(path, &self.autoquake);
                }
            }
        }
        if now - self.framed.0 >= 1.0 / DMX_RATE {
            self.framed = (now, self.framed.2, self.autoquake.frame(now - self.on));
        }
    }

    /// Where the drums are told to be at `now`, metres from their middles:
    /// from the last frame to the newest across a frame's time, as the
    /// steppers' controller does.
    pub fn drums(&self, now: f32) -> [f32; 3] {
        let (at, from, to) = self.framed;
        let along = ((now - at) * DMX_RATE).clamp(0.0, 1.0);
        [0, 1, 2].map(|drum| (from[drum] as f32 + (to[drum] as f32 - from[drum] as f32) * along - ZERO as f32) * crate::fabric::cue::PER_VALUE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a sensor at `place(t)` would read, every sample over `seconds`.
    fn felt(place: impl Fn(f32) -> Vec3, seconds: f32, period: f32) -> (Vec<Vec3>, Vec<f32>) {
        let dt = 1.0 / SAMPLING;
        let samples = (seconds * SAMPLING) as usize;
        let acceleration = |t: f32| (place(t + dt) - 2.0 * place(t) + place(t - dt)) / (dt * dt);
        let readings = (0..samples).map(|i| acceleration(i as f32 * dt)).collect();
        let phases = (0..samples).map(|i| (i as f32 * dt / period).fract()).collect();
        (readings, phases)
    }

    /// A line across a circle's plane and the circle are told apart, as are
    /// lines different ways; the same circle, begun elsewhere, going the
    /// other way round, or larger, is alike; and a figure's size is how far
    /// the pen went. (A line in the circle's own plane is 0.71 alike: by
    /// shape alone, half a circle.)
    #[test]
    fn figures_tell_moves_apart() {
        let period = 0.8;
        let omega = TAU / period;
        let figure = |place: &dyn Fn(f32) -> Vec3| {
            let (readings, phases) = felt(place, 8.0, period);
            Figure::drawn(&[readings], &phases, period)
        };
        let line = figure(&|t| Vec3::Y * 0.03 * (omega * t).sin());
        let across = figure(&|t| Vec3::X * 0.03 * (omega * t).sin());
        let circle = figure(&|t| Vec3::new((omega * t).cos(), 0.0, (omega * t).sin()) * 0.02);
        let other_way = figure(&|t| Vec3::new((omega * t + 1.0).cos(), 0.0, -(omega * t + 1.0).sin()) * 0.05);
        assert!((line.size() - 0.03).abs() < 0.003, "the line reaches {:.4} m", line.size());
        assert!((circle.size() - 0.02).abs() < 0.002, "the circle reaches {:.4} m", circle.size());
        assert!(line.alike(&circle) < DISTINCT, "a line and a circle are {:.2} alike", line.alike(&circle));
        assert!(line.alike(&across) < DISTINCT, "lines different ways are {:.2} alike", line.alike(&across));
        assert!(circle.alike(&other_way) > 0.95, "a circle and itself the other way round are {:.2} alike", circle.alike(&other_way));
    }
}
