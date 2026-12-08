//! A cue for the wobble table's three motors: a smooth swing, the same loop
//! over and over. It is made in the deck's own three ways of moving, side to
//! side, fore and aft, and twisting about its middle: one period for the
//! loop, and for each way how far and when in the swing. All three motors
//! winding the same way twist the deck; winding so that they add up to
//! nothing, they sway it (`Cue::drums`). Only smooth swings: the deck on its
//! ties and its elastic ring is the resonator, and a motor's quick moves are
//! swallowed by the ring anyway. A cue may also swing a few times and then
//! hold still, so the piece rings on by itself.
//!
//! What the electronics play is made from those numbers: a loop of DMX
//! frames, `DMX_RATE` a second, each three values, one for each motor's
//! drum, how far it has wound the ring, 128 its middle.
//!
//! The Autoquake (`autoquake.rs`) makes its moves as cues.

use crate::fabric::quake::drum_along;
use std::f32::consts::TAU;

/// DMX frames a second.
pub const DMX_RATE: f32 = 44.0;
/// A drum's middle, as a DMX value.
pub const ZERO: u8 = 128;
/// How far a drum winds the ring for each DMX value: 20 mm either way.
pub const PER_VALUE: f32 = 0.02 / 127.0;
/// How fast a drum can wind, metres a second: 10 mm round, four turns a
/// second.
pub const TOP_SPEED: f32 = 0.25;
/// The shortest and longest swings, seconds.
const PERIODS: (f32, f32) = (0.36, 4.0);
/// The deck's ways of moving, as weights of side, fore and twist: a twist
/// swings a piece more than a sway does, so a seed twists not as far.
pub const SIDE: [f32; 3] = [1.0, 0.0, 0.0];
pub const FORE: [f32; 3] = [0.0, 1.0, 0.0];
pub const TWIST: [f32; 3] = [0.0, 0.0, 0.6];
const WAYS: [&str; 3] = ["side", "fore", "twist"];

/// Side, fore and twist.
pub type Ways = [f32; 3];

#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    /// How long one swing takes, seconds, a whole number of frames.
    pub period: f32,
    /// For side, fore and twist: how far the deck goes each way, in DMX
    /// values from the middle, and when, as a part of the swing.
    pub reach: Ways,
    pub timing: Ways,
    /// Swung this many times and then held still this many seconds, the
    /// piece ringing on; or swung on and on.
    pub pulse: Option<(usize, f32)>,
    /// What the electronics play: each frame the three drums' values.
    pub frames: Vec<[u8; 3]>,
}

impl Cue {
    /// A cue swinging every `period` seconds, each way as far as `reach`,
    /// at `timing`, perhaps pulsing.
    pub fn new(period: f32, reach: Ways, timing: Ways, pulse: Option<(usize, f32)>) -> Cue {
        let swing = (period.clamp(PERIODS.0, PERIODS.1) * DMX_RATE).round().max(1.0) as usize;
        let period = swing as f32 / DMX_RATE;
        // Kept to the steps it is written in, so it reads back the same.
        let reach = reach.map(|each| (each * 1000.0).round() / 1000.0);
        let timing = timing.map(|at| (at.rem_euclid(1.0) * 10000.0).round() / 10000.0);
        let (driving, holding) = match pulse {
            Some((cycles, hold)) => (cycles.max(1) * swing, (hold.max(0.0) * DMX_RATE).round() as usize),
            None => (swing, 0),
        };
        let value = |at: f32| (ZERO as f32 + at).round().clamp(0.0, 255.0) as u8;
        let frames = (0..driving + holding)
            .map(|i| {
                let ways: Ways = if i < driving {
                    let along = i as f32 / swing as f32;
                    [0, 1, 2].map(|way| reach[way] * (TAU * (along + timing[way])).sin())
                } else {
                    [0.0; 3]
                };
                Cue::drums(ways).map(value)
            })
            .collect();
        Cue { period, reach, timing, pulse, frames }
    }

    /// What the drums do, from the middle, for the deck to move `ways`: each
    /// drum pushes the deck along its edge, so sways it by how much the
    /// sway goes its way, and twists it by the twist.
    pub fn drums(ways: Ways) -> [f32; 3] {
        [0, 1, 2].map(|drum| {
            let along = drum_along(drum);
            ways[0] * along.x + ways[1] * along.z + ways[2]
        })
    }

    /// How long the loop lasts.
    pub fn seconds(&self) -> f32 {
        self.frames.len() as f32 / DMX_RATE
    }

    /// What it is, tersely, for people: the period, how far it goes each
    /// way, millimetres either way at the drums, a way out of step with the
    /// first by how much of a swing, and its pulsing: `1.25s side 8 twist 5
    /// +0.25 x3+2s`.
    pub fn describe(&self) -> String {
        let mut words = vec![format!("{:.2}s", self.period)];
        let first = (0..3).find(|&way| self.reach[way].abs() * PER_VALUE >= 0.0005);
        for (way, name) in WAYS.iter().enumerate() {
            let millimetres = self.reach[way] * PER_VALUE * 1000.0;
            if millimetres.abs() < 0.5 {
                continue;
            }
            words.push(format!("{name} {millimetres:.0}"));
            let late = (self.timing[way] - first.map_or(0.0, |first| self.timing[first])).rem_euclid(1.0);
            if late > 0.02 && late < 0.98 {
                words.push(format!("+{late:.2}"));
            }
        }
        if let Some((cycles, hold)) = self.pulse {
            words.push(format!("x{cycles}+{hold:.0}s"));
        }
        words.join(" ")
    }

    /// What it is, in its own numbers, as written and read back (`parse`):
    /// the period, each way it goes, millimetres either way at the drums
    /// and when, and its pulsing: `1.250s side 7.8740@0.0000 x3+2.0s`.
    pub fn numbers(&self) -> String {
        let mut words = vec![format!("{:.3}s", self.period)];
        for (way, name) in WAYS.iter().enumerate() {
            if self.reach[way].abs() > 0.0 {
                words.push(format!("{name} {:.4}@{:.4}", self.reach[way] * PER_VALUE * 1000.0, self.timing[way]));
            }
        }
        if let Some((cycles, hold)) = self.pulse {
            words.push(format!("x{cycles}+{hold:.1}s"));
        }
        words.join(" ")
    }

    /// A cue from what `numbers` wrote.
    pub fn parse(text: &str) -> Option<Cue> {
        let mut words = text.split_whitespace();
        let period: f32 = words.next()?.strip_suffix('s')?.parse().ok()?;
        let (mut reach, mut timing, mut pulse) = ([0.0; 3], [0.0; 3], None);
        while let Some(word) = words.next() {
            if let Some(way) = WAYS.iter().position(|name| *name == word) {
                let (millimetres, at) = words.next()?.split_once('@')?;
                reach[way] = millimetres.parse::<f32>().ok()? / 1000.0 / PER_VALUE;
                timing[way] = at.parse().ok()?;
            } else {
                let (cycles, hold) = word.strip_prefix('x')?.split_once('+')?;
                pulse = Some((cycles.parse().ok()?, hold.strip_suffix('s')?.parse().ok()?));
            }
        }
        Some(Cue::new(period, reach, timing, pulse))
    }

    /// Its DMX frames as written: each frame the three drums' values.
    pub fn written(&self) -> String {
        let frames: Vec<String> = self.frames.iter().map(|[a, b, c]| format!("{a}/{b}/{c}")).collect();
        frames.join(" ")
    }

    /// Whether the drums can follow it: none must wind faster than
    /// `TOP_SPEED`.
    pub fn followable(&self) -> bool {
        let fastest = TOP_SPEED / DMX_RATE / PER_VALUE;
        let frames = self.frames.len();
        let mut steps = (0..frames).map(|i| (self.frames[i], self.frames[(i + 1) % frames]));
        steps.all(|(from, to)| (0..3).all(|drum| (to[drum] as f32 - from[drum] as f32).abs() <= fastest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rocking `way`, `hertz` times a second.
    fn rocking(way: Ways, hertz: f32) -> Cue {
        Cue::new(1.0 / hertz, way.map(|each| each * 50.0), [0.0; 3], None)
    }

    #[test]
    fn cues_sway_twist_and_circle() {
        let side = rocking(SIDE, 2.0);
        assert_eq!(side.frames[0], [ZERO; 3]);
        assert_eq!(side.frames.len(), 22);
        let twist = rocking(TWIST, 2.0);
        let quarter = twist.frames[5];
        assert!(quarter[0] == quarter[1] && quarter[1] == quarter[2] && quarter[0] > ZERO, "twisting, all drums go alike");
        assert!(side.followable() && twist.followable());
        let pulse = Cue::new(0.5, FORE.map(|each| each * 50.0), [0.0; 3], Some((3, 2.0)));
        assert_eq!(pulse.frames.len(), 3 * 22 + 88);
        assert_eq!(pulse.frames[pulse.frames.len() - 1], [ZERO; 3], "it holds still in the middle");
        let circling = Cue::new(1.0 / 1.3, [50.0, 50.0, 0.0], [0.0, 0.25, 0.0], None);
        let read = Cue::parse(&circling.numbers()).unwrap();
        assert_eq!(read.frames, circling.frames, "{} read back as {}", circling.numbers(), read.numbers());
        assert_eq!(Cue::parse(&pulse.numbers()).unwrap().frames, pulse.frames);
        assert_eq!(circling.describe(), "0.77s side 8 fore 8 +0.25");
        assert_eq!(pulse.describe(), "0.50s fore 8 x3+2s");
    }
}
