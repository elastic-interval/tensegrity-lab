//! A beat in the gallery's music: each time one of the table's drums turns
//! round, as the Autoquake drives it, how hard it was going. The music
//! comes from these, so it accompanies the platform, played by what drives
//! it, not by how the piece answers.

/// How many ticks between readings: a thousand a second.
pub const SENSING: usize = 20;
/// How long the drum's speed is smoothed over, seconds, so a DMX frame's
/// step isn't taken for a turn.
const SMOOTHING: f32 = 0.03;
/// Slower than this, metres a second, the drum is between swings.
const STILL: f32 = 0.002;
/// The shortest time between turns, seconds.
const SHORTEST: f32 = 0.12;
/// A drum this fast at its fastest, metres a second, turns as a full beat.
const FULL: f32 = 0.06;

/// One drum, followed: its speed, smoothed; its fastest since it last
/// turned; and when it turned, seconds.
pub struct Beat {
    speed: f32,
    fastest: f32,
    turned: f32,
}

impl Beat {
    pub fn new() -> Beat {
        Beat { speed: 0.0, fastest: 0.0, turned: f32::MIN }
    }

    /// The drum going at `speed`, metres a second, at `now`, `dt` after the
    /// last reading: how hard, if it turned round.
    pub fn feel(&mut self, speed: f32, now: f32, dt: f32) -> Option<f32> {
        self.speed += (speed - self.speed) * (dt / SMOOTHING).min(1.0);
        if self.speed.abs() > self.fastest.abs() {
            self.fastest = self.speed;
        }
        if self.speed.abs() < STILL || self.fastest * self.speed >= 0.0 || now - self.turned < SHORTEST {
            return None;
        }
        let hard = (self.fastest.abs() / FULL).min(1.5);
        (self.fastest, self.turned) = (self.speed, now);
        Some(hard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    /// A drum swinging to and fro turns at each end, twice a cycle, as hard
    /// as it swung.
    #[test]
    fn a_swing_turns_at_each_end() {
        let mut beat = Beat::new();
        let (hertz, dt) = (1.5, 0.001);
        let turns: Vec<f32> = (0..4000)
            .filter_map(|tick| {
                let now = tick as f32 * dt;
                beat.feel(FULL * (TAU * hertz * now).cos(), now, dt)
            })
            .collect();
        assert_eq!(turns.len(), 12, "{turns:?}");
        assert!(turns.iter().skip(1).all(|hard| (hard - 1.0).abs() < 0.1), "{turns:?}");
    }
}
