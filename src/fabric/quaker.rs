//! The Quaker: what would run on a piece's own small computer, prompting
//! the gestures the piece makes on its wobble table. It knows only what
//! such a computer could: one or two accelerometers, each mounted at the
//! middle of a strut, read `SAMPLING` times a second, and it tells the
//! drums where to go, a DMX frame at a time. It never sees the fabric.
//!
//! For now it only listens: still a moment, then one quick swing of the
//! deck side to side, fore and aft, and twisting, each heard ringing down,
//! and then still.

use crate::fabric::cue::{Cue, Ways, DMX_RATE, FORE, SIDE, TWIST, ZERO};
use crate::fabric::{Fabric, JointKey};
use crate::units::{Unit, EARTH_GRAVITY};
use glam::{Quat, Vec3};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::f32::consts::TAU;

/// Accelerometer readings a second.
pub const SAMPLING: f32 = 200.0;
/// An accelerometer's noise at that rate, metres a second squared.
const NOISE: f32 = 0.02;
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

/// What the Quaker is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Doing {
    Waiting,
    Kicking(usize),
    Listened,
}

#[derive(Clone, Debug)]
pub struct Quaker {
    doing: Doing,
    since: f32,
    kick: Option<Cue>,
    /// What each sensor read through each kick's ring-down.
    heard: Vec<Vec<Vec<Vec3>>>,
}

impl Default for Quaker {
    fn default() -> Self {
        Quaker::new()
    }
}

impl Quaker {
    pub fn new() -> Quaker {
        Quaker { doing: Doing::Waiting, since: 0.0, kick: None, heard: Vec::new() }
    }

    /// Readings from its sensors at `now`, seconds since it was switched on.
    pub fn hear(&mut self, now: f32, readings: &[Vec3]) {
        match self.doing {
            Doing::Waiting if now - self.since >= STILL => self.kick(now, 0),
            Doing::Kicking(way) => {
                let listening = self.heard.last_mut().unwrap();
                listening.resize(readings.len(), Vec::new());
                for (heard, reading) in listening.iter_mut().zip(readings) {
                    heard.push(*reading);
                }
                if now - self.since >= LISTENING {
                    match way + 1 {
                        next @ 1..=2 => self.kick(now, next),
                        _ => (self.doing, self.kick) = (Doing::Listened, None),
                    }
                }
            }
            _ => {}
        }
    }

    fn kick(&mut self, now: f32, way: usize) {
        let ways: [Ways; 3] = [SIDE, FORE, TWIST];
        self.kick = Some(Cue::new(KICK, ways[way].map(|each| each * KICK_REACH), [0.0; 3], Some((1, LISTENING))));
        (self.doing, self.since) = (Doing::Kicking(way), now);
        self.heard.push(Vec::new());
    }

    /// The DMX frame for the drums at `now`.
    pub fn frame(&self, now: f32) -> [u8; 3] {
        match &self.kick {
            Some(kick) if now - self.since < kick.seconds() => kick.frames[((now - self.since) * DMX_RATE) as usize % kick.frames.len()],
            _ => [ZERO; 3],
        }
    }

    /// Whether it has heard all it listens for.
    pub fn listened(&self) -> bool {
        self.doing == Doing::Listened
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

/// A Quaker at work on a piece: its sensors, and when it was switched on.
#[derive(Clone, Debug)]
pub struct Quaking {
    pub quaker: Quaker,
    sensors: Vec<Accelerometer>,
    random: ChaCha8Rng,
    on: f32,
    sampled: f32,
    framed: (f32, [u8; 3], [u8; 3]),
}

impl Quaking {
    pub fn new(quaker: Quaker, sensors: Vec<Accelerometer>, now: f32) -> Quaking {
        Quaking { quaker, sensors, random: ChaCha8Rng::seed_from_u64(7), on: now, sampled: now, framed: (now, [ZERO; 3], [ZERO; 3]) }
    }

    /// A tick of the piece at `now`: its sensors read when it is time, and
    /// a new DMX frame asked for when it is time.
    pub fn tick(&mut self, fabric: &Fabric, now: f32) {
        if now - self.sampled >= 1.0 / SAMPLING {
            let dt = now - self.sampled;
            self.sampled = now;
            let readings: Vec<Vec3> = self.sensors.iter_mut().map(|sensor| sensor.read(fabric, dt, &mut self.random)).collect();
            self.quaker.hear(now - self.on, &readings);
        }
        if now - self.framed.0 >= 1.0 / DMX_RATE {
            self.framed = (now, self.framed.2, self.quaker.frame(now - self.on));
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
