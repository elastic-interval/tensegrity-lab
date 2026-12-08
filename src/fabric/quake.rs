//! The wobble table a Medium piece stands on: a hexagonal deck hung on three
//! short ties, at alternate corners, from arms rising off a fixed hexagonal
//! base. Hung so, the deck can't tilt; it sways on its ties like a pendulum
//! and twists about its middle. An elastic ring of six segments runs round
//! it at the ties' radius: from each hook's foot, where its tie is tied, to
//! a motor on the base at the next corner, round its drum, and on to the
//! next hook's foot. A motor winding moves ring from one side of it to the
//! other, pulling one hook toward it and letting the other go as far: a
//! push along the deck's edge. All three winding the same way twist the
//! deck; winding so that they add up to nothing, they sway it. The ring's
//! own tension stays in the ring, and it centres the deck along with the
//! ties. The deck on its ties and ring is the resonator; the motors only
//! swing it. The piece's feet stand on the deck and go with it, and pull on
//! it in turn.
//!
//! The motors are driven by the piece's Autoquake (`autoquake.rs`), the
//! table's own small computer, hearing only accelerometers on the piece's
//! struts: switched on by the Quake button or, in the gallery, once the
//! piece stands, and off again by the button.

use crate::fabric::autoquake::Autoquaking;
use crate::fabric::cue::TOP_SPEED;
use crate::fabric::Fabric;
use crate::units::{Unit, EARTH_GRAVITY};
use crate::Age;
use glam::{Quat, Vec3};
use slotmap::SecondaryMap;
use crate::fabric::JointKey;
use std::f32::consts::PI;

/// The deck's top, where the piece stands, above the floor.
pub const DECK_HEIGHT: f32 = 0.45;
pub const DECK_THICKNESS: f32 = 0.04;
pub const BASE_THICKNESS: f32 = 0.05;
/// Between the deck's underside and an arm's head.
pub const HEAD_CLEARANCE: f32 = 0.03;
/// Each tie, from the arm's head down to the hook's foot: the deck sways
/// once a second on ties this long.
pub const TIE_LENGTH: f32 = 0.25;
/// The ties hang this far out from the middle, as part of the deck's radius.
pub const TIE_RADIUS: f32 = 0.75;
/// How far to each side of its tie a hook drops and an arm rises.
pub const HOOK_REACH: f32 = 0.1;
/// The hooks and the arms stand at these corners of the hexagon: one behind
/// the piece and two before it, either side, so the table has the piece's
/// own mirror symmetry and the piece faces between two of them.
pub const HANG_CORNERS: [usize; 3] = [0, 2, 4];
/// The steppers stand at the other corners: one before the piece and two
/// behind it, either side.
pub const DRUM_CORNERS: [usize; 3] = [1, 3, 5];
/// Deck and frame, per square metre: it sets how the deck sways by itself
/// on its ring, how much the piece swings it back, and how hard the motors
/// pull. A heavy deck leads the piece; a light one is led by it too.
const DECK_DENSITY: f32 = 15.0;
/// Each of the ring's six segments, a spring of this stiffness, newtons a
/// metre, stretched by this tension at rest: what it is will be found by
/// feel, on the real table.
const RING_STIFFNESS: f32 = 1000.0;
const RING_TENSION: f32 = 50.0;
/// The deck is this much larger across than the smallest that holds every
/// foot and guy anchor: just big enough to look good.
pub const ROOM: f32 = 1.3;
/// A joint this low stands on the deck.
const FOOTING: f32 = 0.02;
/// The smallest table, across its corners: room for its hooks and arms.
pub const SMALLEST: f32 = 0.4;
/// How much of its swing the deck loses each cycle, as a damping ratio.
const DAMPING: f32 = 0.05;
/// Stopping, the drums go back to their middles this fast, metres a second.
const RETURNING: f32 = 0.05;

/// Which way the hexagon's corner `index` lies, from the middle, measured
/// from +x toward +z, the way the piece faces: corners 0, 2 and 4 at 30°,
/// 150° and 270°.
pub fn corner_angle(index: usize) -> f32 {
    (index as f32 * 60.0 + 30.0).to_radians()
}

/// The radius across the corners of the smallest table that holds every
/// one of `places`, on it: each must be inside every edge.
pub fn smallest_hexagon(places: impl Iterator<Item = Vec3>) -> f32 {
    places.fold(0.0, |radius: f32, place| {
        let toward = place.z.atan2(place.x).rem_euclid(PI / 3.0);
        let off_normal = toward.min(PI / 3.0 - toward);
        radius.max(place.x.hypot(place.z) * off_normal.cos() / (PI / 6.0).cos())
    })
}

/// The y of a hook's foot, where its tie and its cable are tied.
pub fn hook_foot() -> f32 {
    -DECK_THICKNESS - HEAD_CLEARANCE - TIE_LENGTH
}

/// Which way motor `drum` pushes the deck when its DMX value rises: along
/// the deck's edge at its corner, all three the same way round. Winding so,
/// it shortens the ring toward the hook behind it and lengthens it toward
/// the one ahead.
pub fn drum_along(drum: usize) -> Vec3 {
    let angle = corner_angle(DRUM_CORNERS[drum]);
    Vec3::new(-angle.sin(), 0.0, angle.cos())
}

/// The ring on a table `radius` across its corners, at rest: each hook's
/// foot, where the ring is tied to it, on the deck; and each motor's drum,
/// on the base, as high.
pub fn ring(radius: f32) -> ([Vec3; 3], [Vec3; 3]) {
    let at = |corner: usize| {
        let angle = corner_angle(corner);
        Vec3::new(angle.cos(), 0.0, angle.sin()) * TIE_RADIUS * radius + Vec3::Y * hook_foot()
    };
    (HANG_CORNERS.map(at), DRUM_CORNERS.map(at))
}

/// Where the deck is: moved this far from where it hangs still and turned
/// this far about its middle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Deck {
    pub offset: Vec3,
    pub turn: f32,
    pub radius: f32,
}

impl Deck {
    /// Where a point resting on the deck at rest is now.
    pub fn carry(&self, point: Vec3) -> Vec3 {
        Quat::from_rotation_y(self.turn) * point + self.offset
    }

    /// Where a point is on the deck, as if it were at rest.
    fn on_deck(&self, point: Vec3) -> Vec3 {
        Quat::from_rotation_y(-self.turn) * (point - self.offset)
    }
}

#[derive(Clone, Debug)]
struct Motor {
    /// Bringing its drums back to their middles, to stop.
    stopping: bool,
    /// How far each drum has drawn its cable from its middle, and how fast
    /// it drew last tick, metres and metres a second.
    drums: [f32; 3],
    speeds: [f32; 3],
}

#[derive(Clone, Debug)]
pub struct Quake {
    deck: Deck,
    velocity: Vec3,
    spin: f32,
    /// The deck's own mass, kg.
    mass: f32,
    /// What hangs on the ties: the deck and the piece, newtons.
    weight: f32,
    motor: Option<Motor>,
    /// What the piece's feet pulled on the deck with this tick, and the
    /// twist it gave.
    pull: Vec3,
    pull_twist: f32,
    /// Whether a piece has landed on it.
    mounted: bool,
    /// Each joint standing on the deck: where on the deck, and where it was
    /// put.
    standing: SecondaryMap<JointKey, (Vec3, Vec3)>,
    /// The Autoquake driving the drums, hearing only its sensors.
    pub autoquake: Option<Autoquaking>,
}

impl Quake {
    /// A table `radius` across its corners, still, its drums in their
    /// middles, nothing on it yet.
    pub fn of_radius(radius: f32) -> Quake {
        let area = 1.5 * 3.0f32.sqrt() * radius * radius;
        let mass = DECK_DENSITY * area;
        Quake {
            deck: Deck { radius, ..Deck::default() },
            velocity: Vec3::ZERO,
            spin: 0.0,
            mass,
            weight: mass * EARTH_GRAVITY.f32(),
            motor: None,
            pull: Vec3::ZERO,
            pull_twist: 0.0,
            mounted: false,
            standing: SecondaryMap::new(),
            autoquake: None,
        }
    }

    /// The deck made `ROOM` larger than it need be for where the feet and
    /// guy anchors of the piece `fabric` stand on it, and no smaller than
    /// `SMALLEST`, unless its plan chose the table; and its weight and the
    /// piece's on the ties.
    pub fn fit(&mut self, fabric: &Fabric) {
        let feet = fabric.joints.values().filter(|joint| joint.location.y < FOOTING).map(|joint| self.deck.on_deck(joint.location));
        let fitting = match fabric.dimensions.table_scales {
            Some(_) => self.deck.radius,
            None => (ROOM * smallest_hexagon(feet)).max(SMALLEST),
        };
        let fitted = Quake::of_radius(fitting);
        (self.deck.radius, self.mass) = (fitting, fitted.mass);
        let piece = fabric.joints.values().map(|joint| joint.accumulated_mass.f32()).sum::<f32>() / 1000.0;
        self.weight = (self.mass + piece) * EARTH_GRAVITY.f32();
    }

    /// The piece landed on the table.
    pub fn mount(&mut self) {
        self.mounted = true;
    }

    /// Whether a piece has landed on it.
    pub fn mounted(&self) -> bool {
        self.mounted
    }

    pub fn deck(&self) -> Deck {
        self.deck
    }

    /// Its Autoquake switched on, driving the drums from now on.
    pub fn start(&mut self, autoquaking: Autoquaking) {
        self.autoquake = Some(autoquaking);
    }

    /// Its Autoquake switched off, the drums going back to their middles.
    pub fn stop(&mut self) {
        self.autoquake = None;
        if let Some(motor) = &mut self.motor {
            motor.stopping = true;
        }
    }

    /// What the Autoquake is doing, briefly, for the subtitle.
    pub fn describe(&self) -> String {
        match &self.autoquake {
            Some(autoquaking) => format!("Autoquake {}", autoquaking.autoquake.stage()),
            None => "stopping".to_string(),
        }
    }

    /// What the Autoquake has learned, for the side of the screen.
    pub fn report(&self) -> String {
        self.autoquake.as_ref().map_or_else(String::new, |autoquaking| autoquaking.autoquake.report())
    }

    /// Whether its Autoquake is switched on.
    pub fn running(&self) -> bool {
        self.autoquake.is_some()
    }

    /// Whether the drums are driven, or going back to their middles.
    pub fn busy(&self) -> bool {
        self.motor.is_some()
    }

    /// Whether the deck is still going, with the motor or after it.
    pub fn moving(&self) -> bool {
        self.motor.is_some() || self.velocity.length() > 1e-3 || self.spin.abs() > 1e-3
    }

    /// How fast each drum draws its cable now, metres a second: what the
    /// gallery's music plays.
    pub fn drum_speeds(&self) -> [f32; 3] {
        self.motor.as_ref().map_or([0.0; 3], |motor| motor.speeds)
    }

    /// The drums this tick: where the Autoquake tells them, as fast as they
    /// go, or switched off, back to their middles.
    fn turn_drums(&mut self, age: Age, dt: f32) {
        if let Some(autoquaking) = &self.autoquake {
            let targets = autoquaking.drums(age.as_duration().as_secs_f32());
            let motor = self.motor.get_or_insert(Motor { stopping: false, drums: [0.0; 3], speeds: [0.0; 3] });
            draw(motor, targets, TOP_SPEED, dt);
            return;
        }
        let Some(motor) = &mut self.motor else {
            return;
        };
        draw(motor, [0.0; 3], RETURNING, dt);
        if motor.drums.iter().all(|drum| drum.abs() < 1e-6) {
            self.motor = None;
        }
    }

    /// One tick of the deck: the motors, the ties pulling it back, the
    /// ring, damping, and what the piece's feet pulled with.
    fn step(&mut self, age: Age, dt: f32) {
        self.turn_drums(age, dt);
        let stiffness = self.weight / TIE_LENGTH;
        let tie_radius = TIE_RADIUS * self.deck.radius;
        let twist_stiffness = stiffness * tie_radius * tie_radius;
        let inertia = self.mass * 5.0 / 12.0 * self.deck.radius * self.deck.radius;
        // Each hook between two segments, each at 60° to the sway: the ring
        // holds the deck about as stiffly as three of them.
        let held = stiffness + 3.0 * RING_STIFFNESS;
        let sway_damping = 2.0 * DAMPING * (held * self.mass).sqrt();
        let twist_damping = 2.0 * DAMPING * (twist_stiffness * inertia).sqrt();

        let mut force = self.pull - self.deck.offset * stiffness - self.velocity * sway_damping;
        let mut torque = self.pull_twist - self.deck.turn * twist_stiffness - self.spin * twist_damping;
        let drums = self.motor.as_ref().map_or([0.0; 3], |motor| motor.drums);
        let (hooks, motors) = ring(self.deck.radius);
        let rest = TIE_RADIUS * self.deck.radius - RING_TENSION / RING_STIFFNESS;
        for (drum, &corner) in DRUM_CORNERS.iter().enumerate() {
            for (neighbour, wound) in [((corner + 5) % 6, -drums[drum]), ((corner + 1) % 6, drums[drum])] {
                let hook = HANG_CORNERS.iter().position(|&hung| hung == neighbour).unwrap();
                let at = self.deck.carry(hooks[hook]);
                let toward = motors[drum] - at;
                let stretched = (toward.length() - (rest + wound)).max(0.0);
                let pull = toward.normalize_or_zero() * RING_STIFFNESS * stretched;
                let arm = at - self.deck.offset;
                force += pull;
                torque += arm.z * pull.x - arm.x * pull.z;
            }
        }
        self.velocity += force / self.mass * dt;
        self.velocity.y = 0.0;
        self.spin += torque / inertia * dt;
        self.deck.offset += self.velocity * dt;
        self.deck.turn += self.spin * dt;
    }
}

/// Each drum drawn toward its target, as fast as `fastest` lets it.
fn draw(motor: &mut Motor, targets: [f32; 3], fastest: f32, dt: f32) {
    for ((drum, speed), target) in motor.drums.iter_mut().zip(&mut motor.speeds).zip(targets) {
        let drawn = (target - *drum).clamp(-fastest * dt, fastest * dt);
        *drum += drawn;
        *speed = drawn / dt;
    }
}

impl Fabric {
    /// The deck under a Medium piece, where it is now.
    pub fn deck(&self) -> Option<Deck> {
        self.quake.as_ref().map(Quake::deck)
    }

    /// Moved across, standing as it stands, until the middle of how far it
    /// spreads is over the middle of its table, and mounted there.
    pub fn centre_on_table(&mut self) {
        let Some(deck) = self.deck() else {
            return;
        };
        let (low, high) = self.joints.values().fold((Vec3::MAX, Vec3::MIN), |(low, high), joint| {
            (low.min(joint.location), high.max(joint.location))
        });
        let middle = (low + high) / 2.0;
        let shift = Vec3::new(deck.offset.x - middle.x, 0.0, deck.offset.z - middle.z);
        for joint in self.joints.values_mut() {
            joint.location += shift;
        }
        if let Some(quake) = &mut self.quake {
            quake.mount();
        }
    }

    /// Move every joint standing on the deck, within `contact` of it, as
    /// the deck moves in this tick. Each is put where it stands on the deck,
    /// remembered while nothing else moves it, so no rounding builds up.
    pub(crate) fn apply_quake(&mut self, contact: f32) {
        let Some(quake) = &mut self.quake else {
            return;
        };
        let before = quake.deck;
        quake.step(self.age, Age::iteration_duration().f32());
        let after = quake.deck;
        for (key, joint) in self.joints.iter_mut() {
            if joint.location.y > contact {
                quake.standing.remove(key);
                continue;
            }
            let place = match quake.standing.get(key) {
                Some(&(place, left)) if left.x == joint.location.x && left.z == joint.location.z => place,
                _ => before.on_deck(joint.location),
            };
            let moved = after.carry(place);
            (joint.location.x, joint.location.z) = (moved.x, moved.z);
            quake.standing.insert(key, (place, joint.location));
        }
    }

    /// What the joints standing on the deck pull on it with, as the
    /// intervals pull on them, for the deck's next tick.
    pub(crate) fn feel_quake(&mut self, contact: f32) {
        let Some(quake) = &mut self.quake else {
            return;
        };
        let middle = quake.deck.offset;
        let (mut pull, mut twist) = (Vec3::ZERO, 0.0);
        for joint in self.joints.values().filter(|joint| joint.location.y <= contact) {
            let force = Vec3::new(joint.force.x, 0.0, joint.force.z) / 1000.0;
            let arm = joint.location - middle;
            pull += force;
            twist += arm.z * force.x - arm.x * force.z;
        }
        (quake.pull, quake.pull_twist) = (pull, twist);
        if let Some(mut autoquaking) = quake.autoquake.take() {
            autoquaking.tick(self, self.age.as_duration().as_secs_f32());
            self.quake.as_mut().unwrap().autoquake = Some(autoquaking);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::dsl::fabric_library::{self, FabricName};
    use crate::build::dsl::fabric_plan_executor::FabricPlanExecutor;
    use crate::fabric::autoquake::{Accelerometer, Autoquake, Autoquaking};
    use crate::fabric::physics::presets::VIEWING;
    use crate::fabric::physics::Physics;

    fn medium(name: FabricName) -> (Fabric, Physics) {
        let mut executor = FabricPlanExecutor::new(fabric_library::get_fabric_plan(name).at(&crate::fabric::variant::Variant::MEDIUM));
        while !executor.is_complete() {
            let _ = executor.iterate();
        }
        let physics = Physics { surface: executor.physics.surface, ..VIEWING };
        (executor.fabric, physics)
    }

    /// How big each Medium piece's table is, and how far its feet and guy
    /// anchors reach as it stands, in metres and in its `scale`s, for
    /// choosing its table (`FabricDimensions::with_table`).
    #[test]
    #[ignore]
    fn measure_tables() {
        use strum::IntoEnumIterator;
        for name in FabricName::iter() {
            let (fabric, _) = medium(name);
            let deck = fabric.deck().unwrap();
            let standing = fabric.joints.values().filter(|joint| joint.location.y < FOOTING);
            let feet = smallest_hexagon(standing.map(|joint| joint.location));
            let scale = fabric.dimensions.scale.f32();
            eprintln!(
                "{name}: {:.2} m tall, table {:.2} m ({:.1} scales), feet and anchors within {:.2} m ({:.1} scales)",
                fabric.height().f32(),
                deck.radius,
                deck.radius / scale,
                feet,
                feet / scale
            );
        }
    }

    /// A Medium Headless Hug on its wobble table, its Autoquake switched on
    /// as the Quake button does: it listens, tries moves and finds its
    /// signature, moving the drums. Switched off, the drums go back to
    /// their middles, and the piece stands where it stood.
    #[test]
    fn medium_headless_hug_rides_the_wobble_table() {
        let (mut fabric, physics) = medium(FabricName::HeadlessHug);
        assert!(fabric.quake.as_ref().is_some_and(Quake::mounted), "it stands on its table");
        fabric.take_motion();
        let before: Vec<Vec3> = fabric.joints.values().map(|joint| joint.location).collect();
        let per_second = Age::iterations_per_second() as usize;
        let sensors = Accelerometer::chosen(&fabric);
        assert_eq!(sensors.len(), 2, "two accelerometers");
        let now = fabric.age.as_duration().as_secs_f32();
        fabric.quake.as_mut().unwrap().start(Autoquaking::new(Autoquake::new(), sensors, now));
        let mut reached = 0.0f32;
        let mut seconds = 0;
        while !fabric.quake.as_ref().unwrap().autoquake.as_ref().unwrap().autoquake.signed() {
            for _ in 0..per_second {
                fabric.iterate(&physics);
                reached = reached.max(fabric.quake.as_ref().unwrap().drum_speeds().map(f32::abs).into_iter().fold(0.0, f32::max));
            }
            seconds += 1;
            assert!(seconds < 1800, "it found its signature within half an hour");
        }
        let autoquake = &fabric.quake.as_ref().unwrap().autoquake.as_ref().unwrap().autoquake;
        eprintln!("signed after {seconds} s: {}", autoquake.report().replace('\n', " / "));
        assert!(!autoquake.signature().is_empty(), "it has a signature");
        assert!(reached > 0.0, "the drums moved");
        fabric.quake.as_mut().unwrap().stop();
        for _ in 0..30 * per_second {
            fabric.iterate(&physics);
        }
        assert!(!fabric.quake.as_ref().unwrap().busy(), "switched off, the drums are back in their middles");
        assert!(fabric.joints.values().all(|joint| joint.location.is_finite()), "the figure diverged");
        let after = fabric.joints.values().zip(&before).map(|(joint, b)| joint.location.distance(*b));
        let settled = after.fold(0.0, f32::max);
        let motion = fabric.take_motion().expect("motion was measured");
        eprintln!(
            "{settled:.3} m off after, cable max {:.0} N, strut max {:.0} N, slack {}",
            motion.max_cable_force.0, motion.max_strut_force.0, motion.slack_cable_count
        );
        assert!(settled < 0.03, "it ended {:.0} mm from where it stood", settled * 1000.0);
    }
}
