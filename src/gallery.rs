//! The gallery (`--gallery`): Medium pieces on their wobble tables, each
//! quaked by its own Quaker (`fabric/quaker.rs`): once it stands, listening,
//! trying moves, and then playing the signature moves it found, from its
//! strut sensors alone (the cues evolved for it, `cues/gallery/`, only
//! without one), in a room walked through with
//! the trackpad or the arrow keys: a two-finger swipe walks and turns, a
//! pinch rises and sinks, dragging looks round and up; smoothly, as on a
//! gimbal. Nothing on the screen but the room and
//! what stands in it; Esc leaves.

use crate::build::dsl::fabric_library::{self, FabricName};
use crate::build::dsl::fabric_plan::FabricPlan;
use crate::build::dsl::fabric_plan_executor::{ExecutorStage, FabricPlanExecutor};
use crate::camera::OPENGL_TO_WGPU_MATRIX;
use crate::fabric::cue::{Cue, SIDE};
use crate::fabric::dimensions::{MEDIUM_HEIGHT, MEDIUM_PRETENSION};
use crate::fabric::variant::{Table, Variant};
use crate::fabric::physics::presets::VIEWING;
use crate::fabric::physics::Physics;
use crate::fabric::quake::{self, Deck, DECK_HEIGHT};
use crate::fabric::Fabric;
use crate::wgpu::sign_renderer::LETTER_UNITS;
use crate::units::Unit;
use crate::Age;
use crate::units::Meters;
use glam::{Mat4, Quat, Vec3, Vec4};
use std::f32::consts::{PI, TAU};
use std::sync::mpsc::{channel, Receiver};
#[cfg(target_arch = "wasm32")]
use std::sync::mpsc::Sender;

mod sensor;
use sensor::Sensor;
use crate::fabric::quaker::{Accelerometer, Quaker, Quaking};
use crate::wgpu::cylinder_renderer::{CylinderInstance, CylinderRenderer};
#[cfg(target_arch = "wasm32")]
pub mod worker;
mod sound;

/// A piece in the gallery: where its table stands on the floor, x across
/// (to the left seen from the start) and z deep; how far it is turned,
/// degrees; how much taller than Medium it is made; how much of its
/// Medium pretension it keeps, less to sway more slowly and further; and
/// the joints carrying its movement sensors, the music's, as the ignored
/// `place_sensors` places them.
struct Station {
    name: FabricName,
    at: [f32; 2],
    facing: f32,
    taller: f32,
    pretension: f32,
    /// How high its seed is placed above the deck, metres, for it to build
    /// in mid-air, as far from the deck as from the ceiling; and how far
    /// across, for one that leans out from its foot to land centred.
    seed: f32,
    seed_shift: [f32; 2],
    /// How long it grows and is shaped, seconds of its own time.
    growing: f32,
    sensors: [&'static str; 3],
    /// The struts its Quaker's accelerometers are mounted on, at their
    /// middles, by their ends (by `place_quaker_sensors`).
    quaker: &'static [(&'static str, &'static str)],
    /// Its own swings on its table, periods (by `ring_down_gallery_pieces`):
    /// its cues are evolved one at each.
    #[cfg_attr(not(test), allow(dead_code))]
    resonances: &'static [f32],
}

/// Every table the same, for making them: this far from the middle to a
/// corner, metres.
const TABLE: f32 = 1.4;
/// How long a Quaker's sensor is, along its strut.
const SENSOR_LENGTH: f32 = 0.05;
/// Each piece's sign, on the deck at its front corner: how far out, as part
/// of the table's radius; tilted this far up toward the visitor, degrees;
/// its plate's half width and half depth and how thick, and how tall its
/// letters, metres.
const SIGN_OUT: f32 = 0.76;
const SIGN_TILT: f32 = 35.0;
pub const SIGN_PLATE: (f32, f32) = (0.45, 0.105);
pub const SIGN_THICK: f32 = 0.012;
const SIGN_LETTERS: f32 = 0.083;
/// How many pieces the gallery shows.
pub const PIECES: usize = 5;

/// The tables at the corners of a pentagon 6 m from the middle of the
/// room, each piece facing the middle: Halo by Crane its ring's hole.
const STATIONS: [Station; PIECES] = [
    Station {
        name: FabricName::OpenClaw,
        at: [5.71, 1.85],
        facing: 252.0,
        taller: 1.25,
        pretension: 0.02,
        seed: 1.58,
        seed_shift: [0.0, 0.0],
        growing: 5.0,
        sensors: ["C19", "A14", "B11"],
        quaker: &[("Z1", "Z2"), ("C19", "C20")],
        resonances: &[1.02, 0.93, 0.68],
    },
    Station {
        name: FabricName::HeadlessHug,
        at: [0.00, 6.00],
        facing: 180.0,
        taller: 1.25,
        pretension: 0.25,
        seed: 1.85,
        seed_shift: [0.0, 0.0],
        growing: 7.3,
        sensors: ["R62", "L62", "R47"],
        quaker: &[("L61", "L62"), ("R61", "R62")],
        resonances: &[1.72, 1.35, 0.96, 0.69, 0.62, 0.40],
    },
    Station {
        name: FabricName::WaterStrider,
        at: [-5.71, 1.85],
        facing: 108.0,
        taller: 0.95,
        pretension: 0.25,
        seed: 1.99,
        seed_shift: [0.0, 0.0],
        growing: 6.9,
        sensors: ["L2", "R2", "R43"],
        quaker: &[("L2", "R2")],
        resonances: &[3.85, 2.50, 1.52, 0.93, 0.71],
    },
    Station {
        name: FabricName::HaloByCrane,
        at: [3.53, -4.85],
        facing: 263.0,
        taller: 1.25,
        pretension: 1.0,
        seed: 0.81,
        seed_shift: [0.0, 0.0],
        growing: 14.1,
        sensors: ["A12.2", "A08.4", "A07.6"],
        quaker: &[("A13.5", "A13.6")],
        resonances: &[1.09, 0.83, 0.67],
    },
    Station {
        name: FabricName::Swagger,
        at: [-3.53, -4.85],
        facing: 36.0,
        taller: 1.3,
        pretension: 0.25,
        seed: 0.65,
        seed_shift: [0.257, -0.637],
        growing: 4.2,
        sensors: ["A09.6", "A05.5", "A05.6"],
        quaker: &[("A09.1", "A09.2")],
        resonances: &[1.61, 0.70, 0.52],
    },
];
/// The room, across and deep, and its walls' height, metres.
pub const WIDTH: f32 = 18.0;
pub const DEPTH: f32 = 26.0;
pub const WALL_HEIGHT: f32 = 3.5;
/// Where the walk starts, in the middle of the room, each piece watched
/// building there in turn; and home, where the visitor backs off to
/// afterwards, and where a tour ends: by the far wall, every table in view,
/// gone back to as fast as this, metres a second.
const START: [f32; 2] = [0.0, 0.0];
const OVERVIEW: [f32; 2] = [0.0, -12.4];
const BACKING_OFF: f32 = 2.5;
/// Within this of home, metres, they are at home.
const HOME_NEAR: f32 = 0.5;
/// The piece built first, and the others in turn round the room from it.
const FIRST: FabricName = FabricName::Swagger;
/// Watching a piece build from the middle, how high over its deck to look.
const WATCHING_HEIGHT: f32 = 1.3;
/// The visitor's eyes above the floor, how fast they walk and turn, and
/// how close they come to a wall or a table.
const EYE: f32 = 1.7;
const WALK: f32 = 1.2;
const TURN: f32 = 1.0;
const KEEP_OFF: f32 = 0.4;
/// How far up and down the visitor can look, up far enough to see the
/// shadows on the ceiling, and how wide they see, radians.
const LOOK_UP_MOST: f32 = 0.7;
const LOOK_DOWN_MOST: f32 = 0.5;
const VIEW: f32 = 1.0;
/// Taken to a piece: how far from its table's edge they stop, toward the
/// middle of the room, and how high on it they look.
const VIEWING_DISTANCE: f32 = 2.4;
const VIEWING_HEIGHT: f32 = 0.65;
/// A press that moves the pointer less than this, pixels, is a click; a
/// click within this of a piece, radians, takes the visitor to it.
const CLICK: f32 = 6.0;
const CLICK_NEAR: f32 = 0.25;
/// On tour, how long they stay at each piece, seconds.
const TOUR_STAY: f32 = 10.0;
/// A two-finger swipe: metres walked and radians turned for each pixel;
/// a line of a mouse wheel is this many pixels. Dragging: radians looked
/// for each pixel.
const SWIPE_WALK: f32 = 0.01;
const SWIPE_TURN: f32 = 0.003;
const LINE: f32 = 30.0;
const DRAG_LOOK: f32 = 0.004;
/// A pinch: metres risen for spreading the fingers as far as a pinch
/// counts one; and the lowest the eyes go.
const PINCH_RISE: f32 = 1.5;
const LOWEST_EYE: f32 = 0.4;
/// How long the eyes take to follow, moving and looking, about.
const MOVING: f32 = 0.8;
const LOOKING: f32 = 0.35;
/// What the trackpad and mouse do, along the bottom of the screen.
pub const INSTRUCTIONS: &str =
    "Click a piece to go to it  ·  drag to look  ·  arrows or two-finger swipe to walk and turn  ·  pinch to rise and sink";
/// Each table's light: how far below the deck's top, in the table, and
/// how bright.
const LIGHT_DEPTH: f32 = 0.1;
const LIGHT: f32 = 1.0;
/// Each table's spot, in the middle of its deck under the piece, this high
/// and shining straight up at the ceiling, its cone this wide either side,
/// degrees, and how bright.
const SPOT_HEIGHT: f32 = 0.03;
const SPOT_CONE: f32 = 40.0;
const SPOT: f32 = 2.5;
/// For a piece with no cues evolved: rocking side to side.
const ROCKING: f32 = 1.0;
/// How long each cue plays before the next.
const PLAYING: f32 = 20.0;
/// How long each frame spends at most building. Each piece grows and is
/// shaped in `GROWING` seconds, whatever its own time (`growing`), so each
/// can be watched alike; is pretensioned faster than real time, falls in
/// real time, and settles faster again, while the next is begun.
const BUILDING: std::time::Duration = std::time::Duration::from_millis(30);
const GROWING: f32 = 5.0;
const PRETENSING_PACE: f32 = 3.0;
const SETTLING_PACE: f32 = 5.0;
/// Watching from the middle, how long to stay with a piece once it has
/// landed, seeing and hearing it settle in real time, before turning to
/// the next.
const LINGER: f32 = 4.0;
/// With nothing done for this long, seconds, the tour begins by itself.
const IDLE: f32 = 30.0;
/// Building goes round the pieces this many ticks at a time.
const BUILD_STEP: usize = 100;

/// The power cable on the floor: round the tables in a pentagon, and off
/// to the wall from the side of it nearest one.
pub fn cable_run() -> Vec<(Vec3, Vec3)> {
    let corners: Vec<Vec3> = ring().iter().map(|&station| floor_at(station)).collect();
    let mut run: Vec<(Vec3, Vec3)> = (0..PIECES).map(|index| (corners[index], corners[(index + 1) % PIECES])).collect();
    let to_wall = |point: Vec3| {
        let (x, z) = (WIDTH / 2.0 - point.x.abs(), DEPTH / 2.0 - point.z.abs());
        let wall = if x < z { Vec3::new(WIDTH / 2.0 * point.x.signum(), 0.0, point.z) } else { Vec3::new(point.x, 0.0, DEPTH / 2.0 * point.z.signum()) };
        (point, wall)
    };
    let branch = run.iter().map(|(a, b)| to_wall((*a + *b) / 2.0)).min_by(|(a, b), (c, d)| a.distance(*b).total_cmp(&c.distance(*d)));
    run.extend(branch);
    run
}

/// The stations in turn round the room.
fn ring() -> [usize; PIECES] {
    let mut ring: [usize; PIECES] = std::array::from_fn(|index| index);
    ring.sort_by(|&a, &b| {
        let angle = |station: usize| floor_at(station).x.atan2(floor_at(station).z);
        angle(a).total_cmp(&angle(b))
    });
    ring
}

/// Where to look from the middle to watch the piece at `station` build.
fn watching(station: usize) -> Vec3 {
    floor_at(station) + Vec3::Y * (DECK_HEIGHT + WATCHING_HEIGHT)
}

/// Where the piece at `station` stands, and which way it faces.
fn place(station: usize) -> Mat4 {
    Mat4::from_rotation_translation(Quat::from_rotation_y(STATIONS[station].facing.to_radians()), floor_at(station))
}

/// The first station from `index` on whose Large build is not yet known,
/// begun unseen; each before it known already, sent to be begun.
#[cfg(target_arch = "wasm32")]
fn next_to_learn(index: usize, send: &Sender<usize>) -> Option<(usize, FabricPlanExecutor)> {
    for index in index..PIECES {
        let plan = fabric_library::get_fabric_plan(STATIONS[index].name);
        if !plan.is_known() {
            return Some((index, plan.unseen()));
        }
        let _ = send.send(index);
    }
    None
}

/// Where the sign of the piece at `station` lies on its deck, `radius`
/// across its corners, at rest: toward the middle of the room, whichever
/// way the piece is turned.
pub fn sign_on_table(station: usize, radius: f32) -> Mat4 {
    let inward = Quat::from_rotation_y(-STATIONS[station].facing.to_radians()) * -floor_at(station);
    Mat4::from_rotation_y(inward.x.atan2(inward.z)) * sign_on_deck(radius)
}

/// Where a sign lies on a deck `radius` across its corners, at rest, on
/// the side toward +z: its face's middle, x along it to the visitor's
/// right, y down it toward them, z out of it, up and toward them.
fn sign_on_deck(radius: f32) -> Mat4 {
    let tilt = SIGN_TILT.to_radians();
    let (right, down) = (Vec3::X, Vec3::new(0.0, -tilt.sin(), tilt.cos()));
    let out = Vec3::new(0.0, tilt.cos(), tilt.sin());
    let middle = Vec3::new(0.0, SIGN_PLATE.1 * tilt.sin() + SIGN_THICK, radius * SIGN_OUT);
    Mat4::from_cols(right.extend(0.0), down.extend(0.0), out.extend(0.0), middle.extend(1.0))
}

/// Where the table of the piece at `station` stands on the floor.
fn floor_at(station: usize) -> Vec3 {
    let [x, z] = STATIONS[station].at;
    Vec3::new(x, 0.0, z)
}

/// The spots on the tables: each one's view for its shadow map, where it
/// is and how bright, and which way it shines with its cone's cosine.
pub struct Spots {
    pub views: [Mat4; PIECES],
    pub places: [Vec4; PIECES],
    pub aims: [Vec4; PIECES],
}

/// What the room needs of a piece, from wherever it is simulated: how far
/// it is built (none once it stands), its deck, its cylinders and its
/// Quaker's sensor sleeves where it stands itself, its own time, seconds,
/// and the beats its music sensors felt since the room last heard: which
/// sensor, when, and how hard.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    pub stage: Option<ExecutorStage>,
    pub deck: Option<Deck>,
    pub cylinders: Vec<CylinderInstance>,
    pub sleeves: Vec<(Vec3, Vec3)>,
    pub now: f32,
    pub felt: Vec<(usize, f32, f32)>,
}

impl Seen {
    /// As bytes, to pass from a web worker to the room.
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut put = |value: f32| bytes.extend(value.to_le_bytes());
        let stages = [ExecutorStage::Building, ExecutorStage::Pretensing, ExecutorStage::Falling, ExecutorStage::Settling, ExecutorStage::Complete];
        put(self.stage.as_ref().and_then(|stage| stages.iter().position(|each| each == stage)).map_or(-1.0, |index| index as f32));
        put(self.now);
        match self.deck {
            Some(Deck { offset, turn, radius }) => [1.0, offset.x, offset.y, offset.z, turn, radius].into_iter().for_each(&mut put),
            None => [0.0; 6].into_iter().for_each(&mut put),
        }
        put(self.sleeves.len() as f32);
        self.sleeves.iter().flat_map(|(from, to)| [from.x, from.y, from.z, to.x, to.y, to.z]).for_each(&mut put);
        put(self.felt.len() as f32);
        self.felt.iter().flat_map(|&(sensor, at, hard)| [sensor as f32, at, hard]).for_each(&mut put);
        put(self.cylinders.len() as f32);
        bytes.extend_from_slice(bytemuck::cast_slice(&self.cylinders));
        bytes
    }

    /// As `encode` made it.
    pub fn decode(bytes: &[u8]) -> Seen {
        let mut at = 0;
        let mut take = || {
            let value = f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
            at += 4;
            value
        };
        let stages = [ExecutorStage::Building, ExecutorStage::Pretensing, ExecutorStage::Falling, ExecutorStage::Settling, ExecutorStage::Complete];
        let index = take();
        let stage = (index >= 0.0).then(|| stages[index as usize].clone());
        let now = take();
        let deck: [f32; 6] = std::array::from_fn(|_| take());
        let deck = (deck[0] > 0.5).then(|| Deck { offset: Vec3::new(deck[1], deck[2], deck[3]), turn: deck[4], radius: deck[5] });
        let sleeves = (0..take() as usize).map(|_| (Vec3::new(take(), take(), take()), Vec3::new(take(), take(), take()))).collect();
        let felt = (0..take() as usize).map(|_| (take() as usize, take(), take())).collect();
        let count = take() as usize;
        let cylinders = bytemuck::pod_collect_to_vec(&bytes[at..at + count * std::mem::size_of::<CylinderInstance>()]);
        Seen { stage, deck, cylinders, sleeves, now, felt }
    }
}

/// A piece's simulation, wherever it runs: its fabric, built and then
/// quaked by its Quaker on its table, and its music sensors.
pub struct Simulation {
    station: usize,
    fabric: Fabric,
    physics: Physics,
    /// Its cues, the one playing, and how long it has played, played only
    /// without a Quaker.
    cues: Vec<Cue>,
    playing: usize,
    played: f32,
    /// Its movement sensors, the ticks since one last read, and the turns
    /// they felt since the music last heard: which sensor, when, seconds of
    /// the piece's own time, and how hard.
    sensors: Vec<Sensor>,
    /// Its Quaker's accelerometers, on their struts.
    accelerometers: Vec<Accelerometer>,
    unread: usize,
    felt: Vec<(usize, f32, f32)>,
    /// Being built where it will stand, until it does.
    building: Option<FabricPlanExecutor>,
}

impl Simulation {
    /// The piece at `station` begun on its table.
    pub fn begun(station: usize) -> Simulation {
        let Station { name, taller, pretension, .. } = STATIONS[station];
        let executor = FabricPlanExecutor::new(medium_plan(&STATIONS[station], taller, pretension));
        let mut cues = cues(name);
        if cues.is_empty() {
            cues.push(Cue::rocking(SIDE, ROCKING));
        }
        Simulation {
            station,
            fabric: executor.fabric.clone(),
            physics: executor.physics.clone(),
            playing: cues.len() - 1,
            cues,
            played: PLAYING,
            sensors: Vec::new(),
            accelerometers: Vec::new(),
            unread: 0,
            felt: Vec::new(),
            building: Some(executor),
        }
    }

    /// `ticks` further: built, while it is being built, or else moving
    /// `seconds` on.
    pub fn advance(&mut self, ticks: usize, seconds: f32) {
        if self.building.is_some() {
            self.build(ticks);
        } else {
            self.stand(ticks, seconds);
        }
    }

    /// Built `ticks` further, if it is still being built: once it has
    /// landed its music sensors feel it settle, and once it stands its
    /// Quaker is switched on.
    fn build(&mut self, ticks: usize) {
        let Simulation { fabric, building, sensors, unread, felt, station, .. } = self;
        let Some(executor) = building else {
            return;
        };
        std::mem::swap(fabric, &mut executor.fabric);
        for _ in 0..ticks {
            if executor.is_complete() {
                break;
            }
            let _ = executor.iterate();
            if sensors.is_empty() && matches!(executor.stage(), ExecutorStage::Settling) {
                *sensors = STATIONS[*station].sensors.iter().filter_map(|name| Sensor::on(&executor.fabric, name)).collect();
            }
            feel(sensors, unread, felt, &executor.fabric);
        }
        std::mem::swap(fabric, &mut executor.fabric);
        if executor.is_complete() {
            self.physics = Physics { surface: executor.physics.surface, ..VIEWING };
            self.building = None;
            let struts = STATIONS[self.station].quaker;
            self.accelerometers = struts.iter().filter_map(|(alpha, omega)| Accelerometer::on(&self.fabric, alpha, omega)).collect();
            let now = self.fabric.age.as_duration().as_secs_f32();
            if let (Some(table), false) = (&mut self.fabric.quake, self.accelerometers.is_empty()) {
                table.quaking = Some(Quaking::new(Quaker::new(), self.accelerometers.clone(), now));
            }
        }
    }

    /// Standing, `ticks` on, `seconds` of the room's time: playing its
    /// cues if it has no Quaker, and its music sensors feeling it move.
    fn stand(&mut self, ticks: usize, seconds: f32) {
        let quaking = self.fabric.quake.as_ref().is_some_and(|table| table.quaking.is_some());
        self.played += seconds;
        if !quaking && self.played >= PLAYING {
            self.played = 0.0;
            self.playing = (self.playing + 1) % self.cues.len();
            let (age, cue) = (self.fabric.age, self.cues[self.playing].clone());
            if let Some(table) = &mut self.fabric.quake {
                table.play(age, cue);
            }
        }
        for _ in 0..ticks {
            self.fabric.iterate(&self.physics);
            feel(&mut self.sensors, &mut self.unread, &mut self.felt, &self.fabric);
        }
    }

    /// How the room sees it now, the beats felt handed over.
    pub fn seen(&mut self) -> Seen {
        let sleeves = self.accelerometers.iter().map(|sensor| {
            let (middle, along) = sensor.place(&self.fabric);
            let half = along * SENSOR_LENGTH / 2.0;
            (middle - half, middle + half)
        });
        Seen {
            stage: self.building.as_ref().map(|executor| executor.stage().clone()),
            deck: self.fabric.deck(),
            cylinders: CylinderRenderer::plainly(&self.fabric),
            sleeves: sleeves.collect(),
            now: self.fabric.age.as_duration().as_secs_f32(),
            felt: std::mem::take(&mut self.felt),
        }
    }
}

/// A tick of `fabric` felt by its music `sensors`, read every so many
/// (`unread` since the last): each turn of a swing they feel is `felt`.
fn feel(sensors: &mut [Sensor], unread: &mut usize, felt: &mut Vec<(usize, f32, f32)>, fabric: &Fabric) {
    *unread += 1;
    if *unread < sensor::SENSING {
        return;
    }
    *unread = 0;
    let now = fabric.age.as_duration().as_secs_f32();
    let dt = sensor::SENSING as f32 * Age::iteration_duration().f32();
    for (index, sensor) in sensors.iter_mut().enumerate() {
        if let Some(hard) = sensor.read(fabric, now, dt) {
            felt.push((index, now, hard));
        }
    }
}

/// Where a piece is simulated: here, or on the web, in a worker of its own.
enum Runner {
    Here(Box<Simulation>),
    #[cfg(target_arch = "wasm32")]
    Away(worker::Away),
}

/// A piece on its table, where it stands in the room, as last seen.
pub struct Piece {
    station: usize,
    pub place: Mat4,
    pub seen: Seen,
    runner: Runner,
}

impl Piece {
    /// The piece at `station` begun on its table, in view; on the web, in a
    /// worker of its own if one can be had.
    fn begun(station: usize) -> Piece {
        let seen = Seen { stage: Some(ExecutorStage::Building), ..Seen::default() };
        #[cfg(target_arch = "wasm32")]
        if let Some(away) = worker::Away::begun(station) {
            return Piece { station, place: place(station), seen, runner: Runner::Away(away) };
        }
        let mut simulation = Box::new(Simulation::begun(station));
        let seen = Seen { stage: seen.stage, ..simulation.seen() };
        Piece { station, place: place(station), seen, runner: Runner::Here(simulation) }
    }

    /// Being built, still.
    fn building(&self) -> bool {
        self.seen.stage.is_some()
    }

    /// Landed on its table, settling or standing.
    fn landed(&self) -> bool {
        matches!(self.seen.stage, None | Some(ExecutorStage::Settling | ExecutorStage::Complete))
    }

    /// `ticks` further, building or standing, `seconds` of the room's time
    /// on; seen anew if it can be.
    fn advance(&mut self, ticks: usize, seconds: f32) {
        let seen = match &mut self.runner {
            Runner::Here(simulation) => {
                simulation.advance(ticks, seconds);
                Some(simulation.seen())
            }
            #[cfg(target_arch = "wasm32")]
            Runner::Away(away) => {
                away.advance(ticks, seconds);
                away.seen()
            }
        };
        if let Some(seen) = seen {
            let mut felt = std::mem::take(&mut self.seen.felt);
            felt.extend(seen.felt.iter().copied());
            self.seen = Seen { felt, ..seen };
        }
    }

    /// Here, built a step further, `ticks`, as time allows; or not here.
    fn build_here(&mut self, ticks: usize) -> bool {
        match &mut self.runner {
            Runner::Here(simulation) => {
                simulation.build(ticks);
                true
            }
            #[cfg(target_arch = "wasm32")]
            Runner::Away(_) => false,
        }
    }

    /// Seen anew, here.
    #[cfg_attr(not(target_arch = "wasm32"), allow(irrefutable_let_patterns))]
    fn look(&mut self) {
        if let Runner::Here(simulation) = &mut self.runner {
            let mut felt = std::mem::take(&mut self.seen.felt);
            let seen = simulation.seen();
            felt.extend(seen.felt.iter().copied());
            self.seen = Seen { felt, ..seen };
        }
    }

    /// Where the table stands, and how far out it reaches.
    fn footprint(&self) -> (Vec3, f32) {
        let middle = self.place.transform_point3(Vec3::ZERO);
        let radius = self.seen.deck.map_or(0.0, |deck| deck.radius);
        (middle, radius)
    }
}

/// The arrow keys held down.
#[derive(Default)]
pub struct Arrows {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
}

/// The visitor, moved as a camera on a gimbal is: what they ask for moves
/// where they mean to be, and their eyes follow it smoothly, easing in and
/// out without overshooting.
pub struct Walker {
    /// Where the eyes are, the floor at zero, and which way they look:
    /// heading, zero along the room's depth, and pitch, up above zero.
    at: Vec3,
    look: Vec3,
    /// How fast each is changing, following where they mean to be.
    moving: Vec3,
    looking: Vec3,
    /// Where they mean to be, and to look.
    goal: Vec3,
    goal_look: Vec3,
    pub arrows: Arrows,
    /// Where the pointer is while dragging, and where it was pressed.
    dragging: Option<(f32, f32)>,
    pressed: Option<(f32, f32)>,
    /// Where they are being taken, and what they look at on the way.
    going: Option<(Vec3, Vec3, f32)>,
    /// Whether they moved or looked by themselves since last asked.
    steered: bool,
}

impl Walker {
    /// Standing at home, by the far wall, looking at `sight`.
    fn new(sight: Vec3) -> Walker {
        let at = Vec3::new(OVERVIEW[0], EYE, OVERVIEW[1]);
        let seen = sight - at;
        let look = Vec3::new(seen.x.atan2(seen.z), seen.y.atan2(seen.x.hypot(seen.z)), 0.0);
        Walker {
            at,
            look,
            moving: Vec3::ZERO,
            looking: Vec3::ZERO,
            goal: at,
            goal_look: look,
            arrows: Arrows::default(),
            dragging: None,
            pressed: None,
            going: None,
            steered: false,
        }
    }

    /// Taken to `to`, at eye height, looking at `sight` on the way.
    fn go(&mut self, to: Vec3, sight: Vec3) {
        self.go_at(to, sight, WALK);
    }

    /// As `go`, `speed` metres a second.
    fn go_at(&mut self, to: Vec3, sight: Vec3, speed: f32) {
        self.going = Some((Vec3::new(to.x, EYE, to.z), sight, speed));
    }

    fn steer(&mut self) {
        self.going = None;
        self.steered = true;
    }

    /// Whether they moved or looked by themselves since last asked.
    fn take_steered(&mut self) -> bool {
        std::mem::take(&mut self.steered)
    }

    /// A two-finger swipe, or a mouse wheel's lines: forward and back
    /// walks, as it zooms in elsewhere; across turns.
    pub fn swipe(&mut self, across: f32, forward: f32, lines: bool) {
        self.steer();
        let pixels = if lines { LINE } else { 1.0 };
        self.goal += ahead(self.goal_look.x) * forward * pixels * SWIPE_WALK;
        self.goal_look.x += across * pixels * SWIPE_TURN;
    }

    /// A pinch: spreading the fingers rises, closing them sinks.
    pub fn pinch(&mut self, spread: f32) {
        self.steer();
        self.goal.y += spread * PINCH_RISE;
    }

    /// Pressed or let go: dragging from where the pointer is then. Let go
    /// where it was pressed, it was a click there.
    pub fn press(&mut self, pressed: bool, pointer: Option<(f32, f32)>) -> Option<(f32, f32)> {
        self.dragging = if pressed { pointer } else { None };
        if pressed {
            self.pressed = pointer;
            return None;
        }
        let (from, to) = (self.pressed.take()?, pointer?);
        ((from.0 - to.0).hypot(from.1 - to.1) < CLICK).then_some(to)
    }

    /// The pointer moved to `x`, `y`: dragging, the room is turned with it,
    /// and tilted.
    pub fn pointer_moved(&mut self, x: f32, y: f32) {
        if let Some((from_x, from_y)) = self.dragging.as_mut().map(|at| std::mem::replace(at, (x, y))) {
            if self.pressed.is_some_and(|(px, py)| (x - px).hypot(y - py) >= CLICK) {
                self.steer();
            }
            self.goal_look.x += (x - from_x) * DRAG_LOOK;
            self.goal_look.y += (y - from_y) * DRAG_LOOK;
        }
    }

    /// `seconds` on: the arrows move where they mean to be, kept off the
    /// walls and the tables, within reach of floor and ceiling; and the
    /// eyes follow.
    fn walk(&mut self, seconds: f32, tables: impl Iterator<Item = (Vec3, f32)>) {
        let Arrows { forward, back, left, right } = self.arrows;
        if forward || back || left || right {
            self.steer();
        }
        let arrow = |held: bool| if held { 1.0 } else { 0.0 };
        self.goal_look.x += (arrow(left) - arrow(right)) * TURN * seconds;
        let step = (arrow(forward) - arrow(back)) * WALK * seconds;
        let mut goal = self.goal + ahead(self.goal_look.x) * step;
        if let Some((to, sight, speed)) = self.going {
            // Walked there at its pace, turning to what they will see.
            let toward = to - goal;
            goal += toward.clamp_length_max(speed * seconds);
            let seen = sight - goal;
            let heading = seen.x.atan2(seen.z);
            let turn = (heading - self.goal_look.x + PI).rem_euclid(TAU) - PI;
            self.goal_look.x += turn.clamp(-TURN * seconds, TURN * seconds);
            let pitch = seen.y.atan2(seen.x.hypot(seen.z));
            self.goal_look.y += (pitch - self.goal_look.y).clamp(-TURN * seconds, TURN * seconds) / 2.0;
            if toward.length() < 0.01 && turn.abs() < 0.01 {
                self.going = None;
            }
        }
        for (middle, radius) in tables {
            let away = Vec3::new(goal.x - middle.x, 0.0, goal.z - middle.z);
            let clear = radius + KEEP_OFF;
            if away.length() < clear {
                goal += away.try_normalize().unwrap_or(Vec3::X) * (clear - away.length());
            }
        }
        let (x, z) = (WIDTH / 2.0 - KEEP_OFF, DEPTH / 2.0 - KEEP_OFF);
        (goal.x, goal.z) = (goal.x.clamp(-x, x), goal.z.clamp(-z, z));
        goal.y = goal.y.clamp(LOWEST_EYE, WALL_HEIGHT - KEEP_OFF);
        self.goal = goal;
        self.goal_look.y = self.goal_look.y.clamp(-LOOK_DOWN_MOST, LOOK_UP_MOST);
        self.at = follow(self.at, self.goal, &mut self.moving, MOVING, seconds);
        self.look = follow(self.look, self.goal_look, &mut self.looking, LOOKING, seconds);
    }

    /// Where the eyes are in the pieces' frame, whose decks are at zero.
    pub fn eye(&self) -> Vec3 {
        self.at - Vec3::Y * DECK_HEIGHT
    }

    pub fn mvp(&self, width: f32, height: f32) -> Mat4 {
        let look = ahead(self.look.x) * self.look.y.cos() + Vec3::Y * self.look.y.sin();
        let view = Mat4::look_at_rh(self.eye(), self.eye() + look, Vec3::Y);
        let projection = Mat4::perspective_rh(VIEW, width / height, 0.05, 100.0);
        OPENGL_TO_WGPU_MATRIX * projection * view
    }
}

/// Along the floor, `heading` from the room's depth.
fn ahead(heading: f32) -> Vec3 {
    Vec3::new(heading.sin(), 0.0, heading.cos())
}

/// `now` following `goal` for `seconds` on a critically damped spring that
/// takes about `smoothing` to get there, `speed` how fast it goes.
fn follow(now: Vec3, goal: Vec3, speed: &mut Vec3, smoothing: f32, seconds: f32) -> Vec3 {
    let stiffness = 2.0 / smoothing;
    let x = stiffness * seconds;
    let decay = 1.0 / (1.0 + x + 0.48 * x * x + 0.235 * x * x * x);
    let off = now - goal;
    let pull = (*speed + off * stiffness) * seconds;
    *speed = (*speed - pull * stiffness) * decay;
    goal + (off + pull) * decay
}

pub struct Gallery {
    /// The stations whose pieces can be begun: how each builds Large,
    /// unseen, is known.
    known: Receiver<usize>,
    pub pieces: Vec<Piece>,
    pub walker: Walker,
    /// The music, where there is an output to play it on, and whether it
    /// is silenced.
    sound: Option<sound::Sound>,
    muted: bool,
    /// On tour: the station visited, how long they have stayed there, and
    /// how many they have visited.
    touring: Option<(usize, f32, usize)>,
    /// The stations whose pieces can be begun, the order they are built in,
    /// one after another, and how many have been begun.
    ready: [bool; PIECES],
    order: [usize; PIECES],
    begun: usize,
    /// Shown each piece building from the middle, then backed off to see
    /// them all, until they look round by themselves.
    showing: bool,
    /// How long since the visitor last did anything, and whether the tour
    /// under way began by itself for that.
    idle: f32,
    wandering: bool,
    /// Watching from the middle: how long the last piece has been lingered
    /// on since it landed, and the station turned to next.
    lingered: f32,
    aimed: Option<usize>,
    /// Whether the visitor has come in yet, choosing sound or silence; the
    /// show begins only then.
    entered: bool,
    /// On the web, with no threads, the unseen Large builds are done a
    /// little each frame, one after another.
    #[cfg(target_arch = "wasm32")]
    learning: Option<(usize, FabricPlanExecutor)>,
    #[cfg(target_arch = "wasm32")]
    send: Sender<usize>,
}

impl Gallery {
    /// The tables stand lit from the start, and each piece is built on
    /// its own once it is known how it builds Large.
    pub fn new() -> Gallery {
        let (send, known) = channel();
        #[cfg(not(target_arch = "wasm32"))]
        for (index, station) in STATIONS.iter().enumerate() {
            let send = send.clone();
            std::thread::spawn(move || {
                let plan = fabric_library::get_fabric_plan(station.name);
                if !plan.is_known() {
                    let mut executor = plan.unseen();
                    while !plan.learn(&mut executor) {
                        let _ = executor.iterate();
                    }
                }
                let _ = send.send(index);
            });
        }
        let ring = ring();
        let first = ring.iter().position(|&station| STATIONS[station].name == FIRST).unwrap_or(0);
        let order: [usize; PIECES] = std::array::from_fn(|index| ring[(first + index) % PIECES]);
        Gallery {
            known,
            pieces: Vec::new(),
            walker: Walker::new(Vec3::Y * (DECK_HEIGHT + VIEWING_HEIGHT)),
            // The web plays sound only once the visitor has done something.
            #[cfg(not(target_arch = "wasm32"))]
            sound: sound::Sound::new(),
            #[cfg(target_arch = "wasm32")]
            sound: None,
            muted: false,
            touring: None,
            ready: [false; PIECES],
            order,
            begun: 0,
            showing: true,
            idle: 0.0,
            wandering: false,
            lingered: 0.0,
            aimed: None,
            entered: false,
            #[cfg(target_arch = "wasm32")]
            learning: next_to_learn(0, &send),
            #[cfg(target_arch = "wasm32")]
            send,
        }
    }

    /// Where a visitor stands to see the piece at `station`: off its table
    /// toward the middle of the room, looking at it.
    fn viewpoint(&self, station: usize) -> (Vec3, Vec3) {
        let middle = floor_at(station);
        let radius = self.pieces.iter().find(|piece| piece.station == station).map_or(1.0, |piece| piece.footprint().1);
        let inward = (-middle).try_normalize().unwrap_or(Vec3::Z);
        (middle + inward * (radius + VIEWING_DISTANCE), middle + Vec3::Y * (DECK_HEIGHT + VIEWING_HEIGHT))
    }

    fn visit(&mut self, station: usize) {
        let (to, sight) = self.viewpoint(station);
        self.walker.go(to, sight);
    }

    /// What the tour's button says: Take the tour whenever none is under
    /// way, at home counting down the seconds until it begins by itself;
    /// Stop the tour, on a tour the visitor began; and nothing on a tour
    /// that began by itself, which any move of theirs stops.
    pub fn tour_button(&self) -> Option<String> {
        match (self.touring.is_some(), self.wandering) {
            (true, true) => None,
            (true, false) => Some("Stop the tour".to_string()),
            _ if self.at_home() => Some(format!("Take the tour  {:02}", (IDLE - self.idle).max(0.0).ceil() as u32)),
            _ => Some("Take the tour".to_string()),
        }
    }

    /// Standing at home, by the far wall, every piece in view.
    fn at_home(&self) -> bool {
        let [x, z] = OVERVIEW;
        self.walker.going.is_none() && !self.showing && self.walker.at.with_y(0.0).distance(Vec3::new(x, 0.0, z)) < HOME_NEAR
    }

    /// The tour begun, in the order they were built, or ended.
    pub fn toggle_tour(&mut self) {
        if self.touring.take().is_some() {
            self.go_home();
            return;
        }
        let first = self.order[0];
        self.walker.take_steered();
        self.showing = false;
        self.wandering = false;
        self.visit(first);
        self.touring = Some((first, 0.0, 1));
    }

    /// Back to where every piece is in view: by the far wall, looking into
    /// the room.
    fn go_home(&mut self) {
        let [x, z] = OVERVIEW;
        self.walker.go_at(Vec3::new(x, 0.0, z), Vec3::Y * (DECK_HEIGHT + VIEWING_HEIGHT), BACKING_OFF);
    }

    /// A click at `x`, `y` in a window `width` by `height`: on or near a
    /// piece, the visitor is taken to it.
    pub fn clicked(&mut self, (x, y): (f32, f32), (width, height): (f32, f32)) {
        let unseen = self.walker.mvp(width, height).inverse();
        let (across, up) = (2.0 * x / width - 1.0, 1.0 - 2.0 * y / height);
        let near = unseen.project_point3(Vec3::new(across, up, 0.0));
        let far = unseen.project_point3(Vec3::new(across, up, 1.0));
        let ray = (far - near).normalize();
        let eye = self.walker.at;
        let off = |station: usize| {
            let sight = floor_at(station) + Vec3::Y * (DECK_HEIGHT + VIEWING_HEIGHT);
            ray.angle_between(sight - eye)
        };
        let Some(station) = (0..PIECES).min_by(|&a, &b| off(a).total_cmp(&off(b))).filter(|&station| off(station) < CLICK_NEAR) else {
            return;
        };
        self.touring = None;
        self.showing = false;
        self.visit(station);
    }

    /// What the sound's button says, turning it on or off, and whether it
    /// sounds now.
    pub fn sound_button(&self) -> (&'static str, bool) {
        let sounding = self.sound.is_some() && !self.muted;
        (if sounding { "Sound off" } else { "Sound on" }, sounding)
    }

    /// Whether the visitor has come in.
    pub fn entered(&self) -> bool {
        self.entered
    }

    /// The visitor comes in, choosing to hear the music or not; the show
    /// begins.
    pub fn enter(&mut self, sound: bool) {
        self.entered = true;
        let sounding = self.sound.is_some() && !self.muted;
        if sound != sounding {
            self.toggle_sound();
        }
    }

    /// The music started, or silenced, or heard again. On the web it starts
    /// only so, from the visitor's own press.
    pub fn toggle_sound(&mut self) {
        match &self.sound {
            None => {
                self.sound = sound::Sound::new();
                self.muted = false;
            }
            Some(sound) => {
                self.muted = !self.muted;
                sound.mute(self.muted);
            }
        }
    }

    /// The visitor did something: any key, click or drag.
    pub fn hear(&mut self) {
        self.idle = 0.0;
        if std::mem::take(&mut self.wandering) && self.touring.take().is_some() {
            self.walker.going = None;
        }
    }

    /// The next piece begun once the one before stands, and shown; once
    /// all stand, the visitor backs off to see them all.
    fn begin_next(&mut self, seconds: f32) {
        if !self.entered || self.pieces.iter().any(|piece| piece.building() && !piece.landed()) {
            return;
        }
        if self.showing && !self.pieces.is_empty() && self.lingered < LINGER {
            self.lingered += seconds;
            return;
        }
        let Some(&station) = self.order.get(self.begun) else {
            if std::mem::take(&mut self.showing) {
                self.go_home();
                self.idle = 0.0;
            }
            return;
        };
        if !self.ready[station] {
            return;
        }
        if self.showing {
            // Turned to it first, and only then begun.
            if self.aimed != Some(station) {
                self.aimed = Some(station);
                let [x, z] = START;
                self.walker.go(Vec3::new(x, 0.0, z), watching(station));
            }
            // The first grows as the visitor walks in from home.
            if self.walker.going.is_some() && self.begun > 0 {
                return;
            }
        }
        self.pieces.push(Piece::begun(station));
        self.begun += 1;
        self.lingered = 0.0;
    }

    /// The unseen Large builds done on for a while, each piece begun as
    /// soon as its is.
    #[cfg(target_arch = "wasm32")]
    fn learn_on(&mut self, until: instant::Instant) {
        while instant::Instant::now() < until {
            let Some((index, executor)) = &mut self.learning else {
                return;
            };
            if fabric_library::get_fabric_plan(STATIONS[*index].name).learn(executor) {
                let _ = self.send.send(*index);
                self.learning = next_to_learn(*index + 1, &self.send);
            } else {
                for _ in 0..BUILD_STEP {
                    let _ = executor.iterate();
                }
            }
        }
    }

    /// The pieces still being built, built on together, each as far as its
    /// pace makes `iterations` of real time, until `until`.
    fn build_on(&mut self, iterations: usize, seconds: f32, until: instant::Instant) {
        let watched = if self.showing { self.pieces.len().checked_sub(1) } else { None };
        let pace = |(index, piece): (usize, &Piece)| match &piece.seen.stage {
            Some(ExecutorStage::Building) => STATIONS[piece.station].growing / GROWING,
            Some(ExecutorStage::Pretensing) => PRETENSING_PACE,
            _ if Some(index) == watched => 1.0,
            Some(ExecutorStage::Falling) => 1.0,
            _ => SETTLING_PACE,
        };
        let ticks: Vec<usize> = self.pieces.iter().enumerate().map(|each| (iterations as f32 * pace(each)) as usize).collect();
        let mut built = vec![0; self.pieces.len()];
        'here: loop {
            let mut building = false;
            for ((piece, built), &ticks) in self.pieces.iter_mut().zip(&mut built).zip(&ticks) {
                if !piece.building() || *built >= ticks {
                    continue;
                }
                if instant::Instant::now() >= until {
                    break 'here;
                }
                let step = BUILD_STEP.min(ticks - *built);
                if piece.build_here(step) {
                    *built += step;
                    building = true;
                } else {
                    piece.advance(ticks, seconds);
                    *built = ticks;
                }
            }
            if !building {
                break;
            }
        }
        for piece in self.pieces.iter_mut().filter(|piece| piece.building()) {
            piece.look();
        }
    }

    /// Each piece's Quaker sensors, where they are in the room: a sleeve
    /// `SENSOR_LENGTH` long at the middle of its strut.
    pub fn sensors(&self) -> Vec<(Vec3, Vec3)> {
        let sleeves = self.pieces.iter().flat_map(|piece| piece.seen.sleeves.iter().map(|(from, to)| (piece.place.transform_point3(*from), piece.place.transform_point3(*to))));
        sleeves.collect()
    }

    /// Each piece's sign: its name, and the frame its letters are laid out
    /// in, on its plate, going with the deck.
    pub fn signs(&self) -> Vec<(Mat4, String)> {
        let lettering = Mat4::from_translation(Vec3::Z * 0.001) * Mat4::from_scale(Vec3::splat(SIGN_LETTERS / LETTER_UNITS));
        self.tables()
            .into_iter()
            .enumerate()
            .map(|(station, (place, deck))| {
                let carried = Mat4::from_translation(deck.offset) * Mat4::from_rotation_y(deck.turn);
                (place * carried * sign_on_table(station, deck.radius) * lettering, STATIONS[station].name.to_string())
            })
            .collect()
    }

    /// Each station's table: where it stands, and its deck, still until
    /// its piece is there.
    pub fn tables(&self) -> [(Mat4, Deck); PIECES] {
        std::array::from_fn(|station| {
            let piece = self.pieces.iter().find(|piece| piece.station == station);
            let deck = piece.and_then(|piece| piece.seen.deck).unwrap_or(Deck { radius: TABLE, ..Deck::default() });
            (place(station), deck)
        })
    }

    /// The light in each table, where it is and how bright. Before every
    /// piece has joined the room the missing ones are as good as dark, so
    /// the room is dark from the start.
    pub fn lights(&self) -> [Vec4; PIECES] {
        self.tables().map(|(place, deck)| place.transform_point3(deck.offset - Vec3::Y * LIGHT_DEPTH).extend(LIGHT))
    }

    /// The spots, going with their decks; none dark until its piece is in
    /// the room.
    pub fn spots(&self) -> Spots {
        let mut spots = Spots { views: [Mat4::IDENTITY; PIECES], places: [Vec4::ZERO; PIECES], aims: [Vec4::Z; PIECES] };
        for (index, (place, deck)) in self.tables().into_iter().enumerate() {
            let at = |local: Vec3| place.transform_point3(deck.carry(local));
            let from = at(Vec3::Y * SPOT_HEIGHT);
            let aim = Vec3::Y;
            let cone = SPOT_CONE.to_radians();
            let projection = Mat4::perspective_rh(2.0 * cone, 1.0, 0.05, 30.0);
            spots.views[index] = projection * Mat4::look_at_rh(from, from + aim, Vec3::Z);
            spots.places[index] = from.extend(SPOT);
            spots.aims[index] = aim.extend(cone.cos());
        }
        spots
    }

    /// `seconds` on: pieces built since join the room, the visitor walks,
    /// and every piece moves on `iterations`.
    pub fn advance(&mut self, seconds: f32, iterations: usize) {
        let until = instant::Instant::now() + BUILDING;
        #[cfg(target_arch = "wasm32")]
        self.learn_on(until);
        for station in self.known.try_iter() {
            self.ready[station] = true;
        }
        self.begin_next(seconds);
        self.build_on(iterations, seconds, until);
        let tables = self.tables().map(|(place, deck)| (place.transform_point3(Vec3::ZERO), deck.radius));
        self.walker.walk(seconds, tables.into_iter());
        self.idle += seconds;
        if self.walker.take_steered() {
            self.touring = None;
            self.showing = false;
            self.wandering = false;
            self.idle = 0.0;
        }
        if !self.at_home() {
            self.idle = 0.0;
        }
        if self.idle >= IDLE && self.touring.is_none() && self.at_home() {
            self.toggle_tour();
            self.wandering = true;
        }
        if let Some((station, stayed, visited)) = &mut self.touring {
            if self.walker.going.is_none() {
                *stayed += seconds;
                if *stayed > TOUR_STAY {
                    let next = self.order[(self.order.iter().position(|at| at == station).unwrap() + 1) % PIECES];
                    if *visited == PIECES {
                        self.touring = None;
                        self.wandering = false;
                        self.idle = 0.0;
                        self.go_home();
                    } else {
                        self.touring = Some((next, 0.0, *visited + 1));
                        self.visit(next);
                    }
                }
            }
        }
        for piece in self.pieces.iter_mut().filter(|piece| !piece.building()) {
            piece.advance(iterations, seconds);
        }
        self.listen();
    }

    /// Tell the music what each piece's sensors felt, and where it is from
    /// the visitor.
    fn listen(&mut self) {
        let Some(sound) = &self.sound else {
            return;
        };
        let right = Vec3::new(-self.walker.look.x.cos(), 0.0, self.walker.look.x.sin());
        // A piece settling is heard only while it is watched, in real time.
        let watched = if self.showing { self.pieces.len().checked_sub(1) } else { None };
        for (index, piece) in self.pieces.iter_mut().enumerate() {
            if piece.building() && Some(index) != watched {
                piece.seen.felt.clear();
            }
            let (middle, _) = piece.footprint();
            let toward = Vec3::new(middle.x - self.walker.at.x, 0.0, middle.z - self.walker.at.z);
            let side = toward.try_normalize().map_or(0.0, |toward| toward.dot(right));
            sound.tell(piece.station, piece.seen.now, &piece.seen.felt, toward.length(), side);
            piece.seen.felt.clear();
        }
    }
}

/// The piece at `station` built at Medium, as tall and as tight as it
/// says, on its table.
#[cfg(test)]
fn medium(station: &Station) -> (Fabric, Physics) {
    medium_made(station, station.taller, station.pretension)
}

/// The piece at `station` built at Medium, `taller` than Medium, keeping
/// `pretension` of its Medium pretension.
#[cfg(test)]
fn medium_made(station: &Station, taller: f32, pretension: f32) -> (Fabric, Physics) {
    let mut executor = FabricPlanExecutor::new(medium_plan(station, taller, pretension));
    while !executor.is_complete() {
        let _ = executor.iterate();
    }
    let physics = Physics { surface: executor.physics.surface, ..VIEWING };
    (executor.fabric, physics)
}

fn medium_plan(station: &Station, taller: f32, pretension: f32) -> FabricPlan {
    fabric_library::get_fabric_plan(station.name).at(&gallery(taller, pretension, station.seed, station.seed_shift))
}

/// A gallery piece: hand-built as Medium is, but `taller` than Medium,
/// keeping `pretension` of Medium's pretension, on the gallery's table,
/// its seed `seed` above it and moved across by `x`, `z`.
fn gallery(taller: f32, pretension: f32, seed: f32, [x, z]: [f32; 2]) -> Variant {
    Variant {
        name: "Gallery",
        height: Some(MEDIUM_HEIGHT * taller),
        pretension: MEDIUM_PRETENSION * pretension,
        table: Table::Given(Meters(TABLE)),
        seed_altitude: Some(Meters(seed)),
        seed_shift: Vec3::new(x, 0.0, z),
        ..Variant::MEDIUM
    }
}

/// The cues evolved for the piece `name` at its gallery size, built in.
fn cues(name: FabricName) -> Vec<Cue> {
    quake::kept_cues(match name {
        FabricName::OpenClaw => include_str!("../cues/gallery/open-claw.txt"),
        FabricName::HeadlessHug => include_str!("../cues/gallery/headless-hug.txt"),
        FabricName::WaterStrider => include_str!("../cues/gallery/water-strider.txt"),
        FabricName::HaloByCrane => include_str!("../cues/gallery/halo-by-crane.txt"),
        FabricName::Swagger => include_str!("../cues/gallery/swagger.txt"),
        _ => "",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fabric::quake::Scoring;
    use crate::fabric::JointKey;

    /// How the gallery's cues are evolved: a swing seen from across the
    /// room, half again the Quake button's, still slow.
    const SCORING: Scoring = Scoring { expressive: 0.06, ..Scoring::QUAKE };

    /// Where to place each gallery piece's movement sensors: every joint's
    /// movement measured, as an accelerometer on it would feel it, while
    /// each of its cues plays from rest, each cue counting alike; the three
    /// moving most, each at least `APART` of the piece's height from the
    /// others, so they feel different parts of it.
    #[test]
    #[ignore]
    fn place_sensors() {
        const SETTLING: f32 = 4.0;
        const LISTENING: f32 = 12.0;
        const APART: f32 = 0.3;
        for station in &STATIONS {
            let (fabric, physics) = medium(station);
            let per_second = crate::Age::iterations_per_second() as usize;
            let moved: Vec<Vec<f32>> = std::thread::scope(|scope| {
                let tries: Vec<_> = cues(station.name)
                    .into_iter()
                    .map(|cue| {
                        let (mut fabric, physics) = (fabric.clone(), &physics);
                        scope.spawn(move || {
                            let age = fabric.age;
                            fabric.quake.as_mut().unwrap().play(age, cue);
                            let mut moved = vec![0.0f32; fabric.joints.len()];
                            for tick in 0..((SETTLING + LISTENING) * per_second as f32) as usize {
                                fabric.iterate(physics);
                                if tick >= SETTLING as usize * per_second && tick % sensor::SENSING == 0 {
                                    for (sum, joint) in moved.iter_mut().zip(fabric.joints.values()) {
                                        *sum += joint.velocity.length_squared();
                                    }
                                }
                            }
                            let most = moved.iter().copied().fold(f32::MIN_POSITIVE, f32::max);
                            moved.iter().map(|sum| sum / most).collect()
                        })
                    })
                    .collect();
                tries.into_iter().map(|try_| try_.join().unwrap()).collect()
            });
            let joints: Vec<_> = fabric.joints.values().collect();
            let mut ranked: Vec<usize> = (0..joints.len()).collect();
            let score = |index: usize| moved.iter().map(|cue| cue[index]).sum::<f32>();
            ranked.sort_by(|&a, &b| score(b).total_cmp(&score(a)));
            let apart = APART * fabric.height().0;
            let mut placed: Vec<usize> = Vec::new();
            for index in ranked {
                if placed.len() < 3 && placed.iter().all(|&other| joints[other].location.distance(joints[index].location) >= apart) {
                    placed.push(index);
                }
            }
            let names: Vec<String> = placed
                .iter()
                .map(|&index| {
                    let label = joints[index].label.map_or("?".to_string(), |label| label.to_string());
                    format!("{label} ({:.2}, {:.2} m up)", score(index) / moved.len() as f32, joints[index].location.y)
                })
                .collect();
            eprintln!("{}: {}", station.name, names.join(", "));
        }
    }

    /// How each gallery piece moves at a spread of pretensions (`PRETENSIONS`,
    /// fractions of its Medium pretension; `PROBE` names one piece, or a
    /// fabric not yet in the gallery, a quarter taller than Medium; `TALLER`
    /// makes it so much taller than Medium instead of as its station says;
    /// `CUES` a folder of kept cues to play instead of the seeds, `SPEEDS`
    /// the seeds' speeds, cycles a second): how
    /// tall it stands and how many cables are slack at rest, and for each
    /// seed cue, played from rest, the joint swinging farthest and how far
    /// either way about its own middle, how far that middle leans from where
    /// it stood, how quickly the piece sways (cycles a second, as
    /// `Kept::quickness`), how many more cables go slack than at rest, at
    /// most and on average, how often a guy line hangs slack, and how low
    /// it sank. At rest it tells each guy line's strain, per mille.
    #[test]
    #[ignore]
    fn measure_gallery_motion() {
        use crate::fabric::cue::{FORE, TWIST};
        const SETTLING: f32 = 4.0;
        const LISTENING: f32 = 12.0;
        const READING: usize = 50;
        let probe: Option<FabricName> = std::env::var("PROBE").ok().and_then(|name| name.parse().ok());
        let pretensions: Vec<f32> = std::env::var("PRETENSIONS")
            .ok()
            .map(|list| list.split(',').filter_map(|value| value.parse().ok()).collect())
            .unwrap_or(vec![1.0, 0.5, 0.25, 0.1]);
        let speeds: Vec<f32> = std::env::var("SPEEDS")
            .ok()
            .map(|list| list.split(',').filter_map(|value| value.parse().ok()).collect())
            .unwrap_or(vec![0.4, 0.6, 0.8, 1.0, 1.3, 1.6, 2.0]);
        let seeds: Vec<(String, Cue)> = [(SIDE, "side"), (FORE, "fore"), (TWIST, "twist")]
            .into_iter()
            .flat_map(|(way, name)| speeds.iter().map(move |&hertz| (format!("{name} {hertz}Hz"), Cue::rocking(way, hertz))))
            .collect();
        let taller: Option<f32> = std::env::var("TALLER").ok().and_then(|taller| taller.parse().ok());
        let folder = std::env::var("CUES").ok();
        let guys = |fabric: &Fabric| -> Vec<f32> {
            let guys = fabric.intervals.values().filter(|interval| interval.has_role(crate::fabric::interval::Role::GuyLine));
            guys.map(|interval| interval.strain).collect()
        };
        let slack = |fabric: &Fabric| fabric.intervals.values().filter(|interval| interval.role.is_pull_like() && interval.strain <= 0.0).count();
        let unplaced = probe.filter(|probe| STATIONS.iter().all(|station| station.name != *probe));
        let unplaced = unplaced.map(|name| Station { name, at: [0.0, 0.0], facing: 0.0, taller: 1.25, pretension: 1.0, seed: 1.5, seed_shift: [0.0, 0.0], growing: 6.0, sensors: ["", "", ""], quaker: &[], resonances: &[] });
        let stations = STATIONS.iter().filter(|station| probe.is_none_or(|probe| probe == station.name)).chain(&unplaced);
        for station in stations {
            for &pretension in &pretensions {
                let (fabric, physics) = medium_made(station, taller.unwrap_or(station.taller), pretension);
                let (standing, at_rest) = (fabric.height().0, slack(&fabric));
                let cables = fabric.intervals.values().filter(|interval| interval.role.is_pull_like()).count();
                let strains: Vec<String> = guys(&fabric).iter().map(|strain| format!("{:.2}", strain * 1000.0)).collect();
                let pushing = |key| fabric.intervals.values().any(|interval| interval.has_role(crate::fabric::interval::Role::Pushing) && interval.touches(key));
                let feet: Vec<Vec3> = fabric.joints.iter().filter(|(key, joint)| joint.location.y < 0.02 && pushing(*key)).map(|(_, joint)| joint.location).collect();
                let between = feet.iter().sum::<Vec3>() / feet.len().max(1) as f32;
                let mass: f32 = fabric.joints.values().map(|joint| joint.accumulated_mass.f32()).sum();
                let gravity = fabric.joints.values().map(|joint| joint.location * joint.accumulated_mass.f32()).sum::<Vec3>() / mass;
                eprintln!(
                    "{} at {pretension}: {standing:.2} m tall, {} feet {:.2} m across, {at_rest} of {cables} cables slack at rest, centre of gravity {:+.0} mm fore of the feet, guy lines {}",
                    station.name,
                    feet.len(),
                    feet.iter().flat_map(|a| feet.iter().map(move |b| a.distance(*b))).fold(0.0, f32::max),
                    (gravity.z - between.z) * 1000.0,
                    strains.join(" ")
                );
                let per_second = crate::Age::iterations_per_second() as usize;
                let seeds = match &folder {
                    Some(folder) => {
                        let file = std::path::PathBuf::from(folder).join(quake::cues_file(&station.name.to_string()).file_name().unwrap());
                        let cues = quake::remembered(&file).into_iter().enumerate();
                        cues.map(|(index, cue)| (format!("{} {}", (b'A' + index as u8) as char, cue.describe()), cue)).collect()
                    }
                    None => seeds.clone(),
                };
                let rows: Vec<String> = std::thread::scope(|scope| {
                    let tries: Vec<_> = seeds
                        .iter()
                        .map(|(name, cue)| {
                            let (mut fabric, physics) = (fabric.clone(), &physics);
                            scope.spawn(move || {
                                let rest: Vec<Vec3> = fabric.joints.values().map(|joint| joint.location).collect();
                                let age = fabric.age;
                                fabric.quake.as_mut().unwrap().play(age, cue.clone());
                                let mut bounds = vec![(Vec3::MAX, Vec3::MIN, Vec3::ZERO); rest.len()];
                                let mut previous: Vec<Option<Vec3>> = vec![None; rest.len()];
                                let (mut moved, mut speed, mut lowest) = (0.0f32, 0.0f32, f32::MAX);
                                let (mut readings, mut slack_sum, mut most_slack, mut guys_slack) = (0, 0, 0, 0);
                                let dt = READING as f32 * crate::Age::iteration_duration().f32();
                                for tick in 0..((SETTLING + LISTENING) * per_second as f32) as usize {
                                    fabric.iterate(physics);
                                    if tick < SETTLING as usize * per_second || tick % READING != 0 {
                                        continue;
                                    }
                                    let deck = fabric.deck().unwrap();
                                    let back = Quat::from_rotation_y(-deck.turn);
                                    for (((bound, last), joint), rest) in bounds.iter_mut().zip(&mut previous).zip(fabric.joints.values()).zip(&rest) {
                                        let away = back * (joint.location - deck.offset) - *rest;
                                        *bound = (bound.0.min(away), bound.1.max(away), bound.2 + away);
                                        moved += away.length_squared();
                                        if let Some(last) = last.replace(away) {
                                            speed += ((away - last) / dt).length_squared();
                                        }
                                    }
                                    let slack = slack(&fabric).saturating_sub(at_rest);
                                    readings += 1;
                                    slack_sum += slack;
                                    guys_slack += guys(&fabric).iter().any(|&strain| strain <= 0.0) as usize;
                                    most_slack = most_slack.max(slack);
                                    lowest = lowest.min(fabric.height().0);
                                }
                                let swing = |&(low, high, _): &(Vec3, Vec3, Vec3)| (high - low).length() / 2.0;
                                let joints: Vec<_> = fabric.joints.values().collect();
                                let most = (0..joints.len()).max_by(|&a, &b| swing(&bounds[a]).total_cmp(&swing(&bounds[b]))).unwrap();
                                let label = joints[most].label.map_or("?".to_string(), |label| label.to_string());
                                format!(
                                    "  {name:28} {label:>5} swing {:4.0} mm  lean {:3.0} mm  {:.2}/s  slack +{most_slack} (mean {:.1})  sank {:.0} mm  guys slack {:.0}%",
                                    swing(&bounds[most]) * 1000.0,
                                    (bounds[most].2 / readings as f32).length() * 1000.0,
                                    (speed / moved.max(1e-12)).sqrt() / std::f32::consts::TAU,
                                    slack_sum as f32 / readings as f32,
                                    (standing - lowest) * 1000.0,
                                    100.0 * guys_slack as f32 / readings as f32
                                )
                            })
                        })
                        .collect();
                    tries.into_iter().map(|try_| try_.join().unwrap()).collect()
                });
                for row in rows {
                    eprintln!("{row}");
                }
            }
        }
    }

    /// Each gallery piece's own resonances (`PROBE` names one): standing on
    /// its table, the deck is given one quick swing side to side, fore and
    /// aft, and twisting, the drums then held, and the piece listened to
    /// ringing down. For each kick it tells the speeds the joints swing at,
    /// against the deck (strongest first, how strong against the strongest),
    /// the joint swinging most at each and which way, and how much of it is
    /// the deck swinging too.
    #[test]
    #[ignore]
    fn ring_down_gallery_pieces() {
        use crate::fabric::cue::{FORE, TWIST};
        const LISTENING: f32 = 20.0;
        const READING: usize = 100;
        const LOWEST: f32 = 0.2;
        const HIGHEST: f32 = 6.0;
        const STEP: f32 = 0.02;
        const KICK: f32 = 50.0;
        let probe: Option<FabricName> = std::env::var("PROBE").ok().and_then(|name| name.parse().ok());
        let stations: Vec<&Station> = STATIONS.iter().filter(|station| probe.is_none_or(|probe| probe == station.name)).collect();
        let built: Vec<_> = std::thread::scope(|scope| {
            let building: Vec<_> = stations.iter().map(|&station| scope.spawn(move || (station, medium(station)))).collect();
            building.into_iter().map(|piece| piece.join().unwrap()).collect()
        });
        let reports: Vec<String> = std::thread::scope(|scope| {
            let runs: Vec<_> = built
                .iter()
                .flat_map(|(station, piece)| [(SIDE, "side"), (FORE, "fore"), (TWIST, "twist")].map(|kick| (*station, piece, kick)))
                .map(|(station, (fabric, physics), (way, kicked))| {
                    scope.spawn(move || {
                        let (mut fabric, physics) = (fabric.clone(), physics.clone());
                        let rest: Vec<Vec3> = fabric.joints.values().map(|joint| joint.location).collect();
                        let age = fabric.age;
                        let kick = Cue::new(0.36, way.map(|each| each * KICK), [0.0; 3], Some((1, LISTENING + 5.0)));
                        fabric.quake.as_mut().unwrap().play(age, kick);
                        let per_second = Age::iterations_per_second() as usize;
                        let mut motion: Vec<Vec<Vec3>> = vec![vec![]; rest.len()];
                        let mut deck_motion: Vec<Vec3> = vec![];
                        for tick in 0..(LISTENING * per_second as f32) as usize {
                            fabric.iterate(&physics);
                            if tick % READING != 0 {
                                continue;
                            }
                            let deck = fabric.deck().unwrap();
                            let back = Quat::from_rotation_y(-deck.turn);
                            for ((track, joint), rest) in motion.iter_mut().zip(fabric.joints.values()).zip(&rest) {
                                track.push(back * (joint.location - deck.offset) - *rest);
                            }
                            deck_motion.push(Vec3::new(deck.offset.x, deck.turn * deck.radius, deck.offset.z));
                        }
                        let dt = READING as f32 / per_second as f32;
                        let bins: Vec<f32> = (0..((HIGHEST - LOWEST) / STEP) as usize).map(|bin| LOWEST + bin as f32 * STEP).collect();
                        let samples = deck_motion.len();
                        let window: Vec<f32> = (0..samples).map(|i| 0.5 - 0.5 * (TAU * i as f32 / samples as f32).cos()).collect();
                        let amplitude = |track: &[Vec3], hertz: f32| -> Vec3 {
                            let (mut re, mut im) = (Vec3::ZERO, Vec3::ZERO);
                            for (i, value) in track.iter().enumerate() {
                                let (sin, cos) = (TAU * hertz * i as f32 * dt).sin_cos();
                                re += *value * window[i] * cos;
                                im += *value * window[i] * sin;
                            }
                            (re * re + im * im).map(f32::sqrt) * 4.0 / samples as f32
                        };
                        let joints: Vec<_> = fabric.joints.values().collect();
                        let spectra: Vec<Vec<Vec3>> = motion.iter().map(|track| bins.iter().map(|&hertz| amplitude(track, hertz)).collect()).collect();
                        let power: Vec<f32> = (0..bins.len()).map(|bin| spectra.iter().map(|spectrum| spectrum[bin].length_squared()).sum()).collect();
                        let deck_power: Vec<f32> = bins.iter().map(|&hertz| amplitude(&deck_motion, hertz).length_squared()).collect();
                        let strongest = power.iter().cloned().fold(0.0, f32::max).max(1e-20);
                        let deck_strongest = deck_power.iter().cloned().fold(0.0, f32::max).max(1e-20);
                        let mut peaks: Vec<usize> = (1..bins.len() - 1)
                            .filter(|&bin| power[bin] > power[bin - 1] && power[bin] >= power[bin + 1] && power[bin] > 0.02 * strongest)
                            .collect();
                        peaks.sort_by(|&a, &b| power[b].total_cmp(&power[a]));
                        let names = ["side", "up", "fore"];
                        let rows: Vec<String> = peaks
                            .iter()
                            .take(5)
                            .map(|&bin| {
                                let most = (0..joints.len()).max_by(|&a, &b| spectra[a][bin].length().total_cmp(&spectra[b][bin].length())).unwrap();
                                let swing = spectra[most][bin];
                                let mut order = [0, 1, 2];
                                order.sort_by(|&a, &b| swing[b].total_cmp(&swing[a]));
                                let energy = swing * swing;
                                let way = if energy[order[0]] / energy.element_sum().max(1e-20) >= 0.7 {
                                    names[order[0]].to_string()
                                } else {
                                    format!("{}+{}", names[order[0]], names[order[1]])
                                };
                                let label = joints[most].label.map_or("?".to_string(), |label| label.to_string());
                                format!(
                                    "{:.2} Hz ({:.2} s) {:3.0}%  {label:>6} {way:10} {:4.1} mm  deck {:3.0}%",
                                    bins[bin],
                                    1.0 / bins[bin],
                                    100.0 * power[bin] / strongest,
                                    swing.length() * 1000.0,
                                    100.0 * deck_power[bin] / deck_strongest
                                )
                            })
                            .collect();
                        format!("{} kicked {kicked}:\n    {}", station.name, rows.join("\n    "))
                    })
                })
                .collect();
            runs.into_iter().map(|run| run.join().unwrap()).collect()
        });
        for report in reports {
            eprintln!("{report}");
        }
    }

    /// Where each gallery piece's Quaker sensors should go (`PROBE` names
    /// one): the strut, or pair of struts, whose middles best feel every one
    /// of the piece's own swings (`Station::resonances`), heard as the deck
    /// is kicked each way and the piece rings down. For each strut and swing,
    /// how far its middle swings against the deck, over the farthest any
    /// strut's does; a strut is as good as the swing it feels least, a pair
    /// as the swing the better of the two feels least.
    #[test]
    #[ignore]
    fn place_quaker_sensors() {
        use crate::fabric::cue::{FORE, TWIST};
        use crate::fabric::quaker::amplitude;
        const LISTENING: f32 = 20.0;
        const READING: usize = 100;
        let probe: Option<FabricName> = std::env::var("PROBE").ok().and_then(|name| name.parse().ok());
        let stations: Vec<&Station> = STATIONS.iter().filter(|station| probe.is_none_or(|probe| probe == station.name)).collect();
        let reports: Vec<String> = std::thread::scope(|scope| {
            let runs: Vec<_> = stations
                .iter()
                .map(|&station| {
                    scope.spawn(move || {
                        let (fabric, physics) = medium(station);
                        let struts: Vec<(JointKey, JointKey)> =
                            fabric.intervals.values().filter(|interval| interval.is_push_interval()).map(|interval| (interval.alpha_key, interval.omega_key)).collect();
                        let middle = |fabric: &Fabric, &(alpha, omega): &(JointKey, JointKey)| (fabric.joints[alpha].location + fabric.joints[omega].location) / 2.0;
                        let felt: Vec<Vec<f32>> = std::thread::scope(|scope| {
                            let kicks: Vec<_> = [SIDE, FORE, TWIST]
                                .into_iter()
                                .map(|way| {
                                    let (mut fabric, physics, struts) = (fabric.clone(), &physics, &struts);
                                    scope.spawn(move || {
                                        let rest: Vec<Vec3> = struts.iter().map(|strut| middle(&fabric, strut)).collect();
                                        let age = fabric.age;
                                        fabric.quake.as_mut().unwrap().play(age, Cue::new(0.36, way.map(|each| each * 50.0), [0.0; 3], Some((1, LISTENING + 5.0))));
                                        let per_second = Age::iterations_per_second() as usize;
                                        let mut tracks: Vec<Vec<Vec3>> = vec![vec![]; struts.len()];
                                        for tick in 0..(LISTENING * per_second as f32) as usize {
                                            fabric.iterate(physics);
                                            if tick % READING == 0 {
                                                let deck = fabric.deck().unwrap();
                                                let back = Quat::from_rotation_y(-deck.turn);
                                                for ((track, strut), rest) in tracks.iter_mut().zip(struts).zip(&rest) {
                                                    track.push(back * (middle(&fabric, strut) - deck.offset) - *rest);
                                                }
                                            }
                                        }
                                        let dt = READING as f32 / per_second as f32;
                                        tracks.iter().map(|track| station.resonances.iter().map(|period| amplitude(track, dt, 1.0 / period).length()).collect::<Vec<f32>>()).collect::<Vec<_>>()
                                    })
                                })
                                .collect();
                            let kicks: Vec<Vec<Vec<f32>>> = kicks.into_iter().map(|kick| kick.join().unwrap()).collect();
                            (0..struts.len()).map(|strut| (0..station.resonances.len()).map(|swing| kicks.iter().map(|kick| kick[strut][swing]).sum()).collect()).collect()
                        });
                        let farthest: Vec<f32> = (0..station.resonances.len()).map(|swing| felt.iter().map(|strut| strut[swing]).fold(1e-12, f32::max)).collect();
                        let share: Vec<Vec<f32>> = felt.iter().map(|strut| strut.iter().zip(&farthest).map(|(felt, farthest)| felt / farthest).collect()).collect();
                        let least = |shares: &[f32]| shares.iter().cloned().fold(f32::MAX, f32::min);
                        let name = |&(alpha, omega): &(JointKey, JointKey)| {
                            let label = |key: JointKey| fabric.joints[key].label.map_or("?".to_string(), |label| label.to_string());
                            format!("{}-{}", label(alpha), label(omega))
                        };
                        let shares = |shares: &[f32]| shares.iter().map(|share| format!("{:.0}%", share * 100.0)).collect::<Vec<_>>().join(" ");
                        let best = (0..struts.len()).max_by(|&a, &b| least(&share[a]).total_cmp(&least(&share[b]))).unwrap();
                        let pairs = (0..struts.len()).flat_map(|a| (a + 1..struts.len()).map(move |b| (a, b)));
                        let both = |(a, b): (usize, usize)| share[a].iter().zip(&share[b]).map(|(a, b)| a.max(*b)).collect::<Vec<f32>>();
                        let pair = pairs.max_by(|&p, &q| least(&both(p)).total_cmp(&least(&both(q)))).unwrap();
                        let swings = station.resonances.iter().map(|period| format!("{period:.2}s")).collect::<Vec<_>>().join(" ");
                        format!(
                            "{} (swings {swings}):\n    one:  {:16} {}\n    pair: {:16} {:16} {}",
                            station.name,
                            name(&struts[best]),
                            shares(&share[best]),
                            name(&struts[pair.0]),
                            name(&struts[pair.1]),
                            shares(&both(pair))
                        )
                    })
                })
                .collect();
            runs.into_iter().map(|run| run.join().unwrap()).collect()
        });
        for report in reports {
            eprintln!("{report}");
        }
    }

    /// Each gallery piece's Quaker, hearing only its accelerometers, kicks
    /// the deck each way and listens to the piece ring down: the swings it
    /// hears are the piece's own (`Station::resonances`, found by watching
    /// every joint), each as near one it heard as its listening can tell,
    /// one cycle in all the time it listens to a kick. A swing ringing
    /// fewer than `CYCLES` times in that time can't be told, and isn't
    /// asked for.
    #[test]
    fn quakers_hear_their_pieces_swing() {
        use crate::fabric::quaker::{Quaker, Quaking, LISTENING};
        const CYCLES: f32 = 10.0;
        let probe: Option<FabricName> = std::env::var("PROBE").ok().and_then(|name| name.parse().ok());
        let stations: Vec<&Station> = STATIONS.iter().filter(|station| probe.is_none_or(|probe| probe == station.name)).collect();
        let heard: Vec<(&Station, Vec<f32>)> = std::thread::scope(|scope| {
            let runs: Vec<_> = stations
                .iter()
                .map(|&station| {
                    scope.spawn(move || {
                        let (mut fabric, physics) = medium(station);
                        let sensors: Vec<Accelerometer> = station.quaker.iter().filter_map(|(alpha, omega)| Accelerometer::on(&fabric, alpha, omega)).collect();
                        assert_eq!(sensors.len(), station.quaker.len(), "{}: every sensor on its strut", station.name);
                        let now = fabric.age.as_duration().as_secs_f32();
                        fabric.quake.as_mut().unwrap().quaking = Some(Quaking::new(Quaker::new(), sensors, now));
                        let listening = |fabric: &Fabric| !fabric.quake.as_ref().unwrap().quaking.as_ref().unwrap().quaker.listened();
                        let limit = 80 * Age::iterations_per_second() as usize;
                        for _ in 0..limit {
                            if !listening(&fabric) {
                                break;
                            }
                            fabric.iterate(&physics);
                        }
                        assert!(!listening(&fabric), "{}: it listened to every kick", station.name);
                        (station, fabric.quake.as_ref().unwrap().quaking.as_ref().unwrap().quaker.swings(10))
                    })
                })
                .collect();
            runs.into_iter().map(|run| run.join().unwrap()).collect()
        });
        let mut missed = Vec::new();
        for (station, swings) in heard {
            let heard: Vec<String> = swings.iter().map(|period| format!("{period:.2}s")).collect();
            eprintln!("{}: heard {}", station.name, heard.join(" "));
            for period in station.resonances.iter().filter(|&&period| LISTENING / period >= CYCLES) {
                if !swings.iter().any(|swing| (1.0 / swing - 1.0 / period).abs() <= 1.0 / LISTENING) {
                    missed.push(format!("{} {period:.2}s", station.name));
                }
            }
        }
        assert!(missed.is_empty(), "not heard: {}", missed.join(", "));
    }

    /// Each gallery piece's Quaker finds its signature (`PROBE` names one
    /// piece): from its sensors alone, at least two moves it tells apart.
    /// And they look different: each played again from rest, the whole
    /// piece's way through a swing, every joint against the deck, is unlike
    /// the others' (`Quake::alike`).
    #[test]
    #[ignore]
    fn quakers_find_signatures() {
        use crate::fabric::quaker::{distinct, Quaker, Quaking};
        const WATCHED: usize = 12;
        let probe: Option<FabricName> = std::env::var("PROBE").ok().and_then(|name| name.parse().ok());
        let stations: Vec<&Station> = STATIONS.iter().filter(|station| probe.is_none_or(|probe| probe == station.name)).collect();
        let per_second = Age::iterations_per_second() as usize;
        let reports: Vec<(String, bool)> = std::thread::scope(|scope| {
            let runs: Vec<_> = stations
                .iter()
                .map(|&station| {
                    scope.spawn(move || {
                        let (standing, physics) = medium(station);
                        let mut fabric = standing.clone();
                        let sensors: Vec<Accelerometer> = station.quaker.iter().filter_map(|(alpha, omega)| Accelerometer::on(&fabric, alpha, omega)).collect();
                        let now = fabric.age.as_duration().as_secs_f32();
                        fabric.quake.as_mut().unwrap().quaking = Some(Quaking::new(Quaker::new(), sensors, now));
                        let quaker = |fabric: &Fabric| fabric.quake.as_ref().unwrap().quaking.as_ref().unwrap().quaker.clone();
                        for _ in 0..1200 * per_second {
                            if quaker(&fabric).signed() {
                                break;
                            }
                            fabric.iterate(&physics);
                        }
                        let quaker = quaker(&fabric);
                        let signature = quaker.signature();
                        let shapes: Vec<Vec<f32>> = signature
                            .iter()
                            .map(|signed| {
                                let mut fabric = standing.clone();
                                let rest: Vec<Vec3> = fabric.joints.values().map(|joint| joint.location).collect();
                                let (age, period) = (fabric.age, signed.cue.seconds());
                                fabric.quake.as_mut().unwrap().play(age, signed.cue.clone());
                                let settled = (4.0 * period).max(6.0);
                                let watched = settled + (4.0f32 / period).ceil().max(4.0) * period;
                                let mut shape = vec![0.0f32; rest.len() * WATCHED * 3];
                                let mut counts = vec![0usize; rest.len() * WATCHED];
                                for tick in 0..(watched * per_second as f32) as usize {
                                    fabric.iterate(&physics);
                                    let elapsed = tick as f32 / per_second as f32;
                                    if elapsed < settled || tick % 100 != 0 {
                                        continue;
                                    }
                                    let deck = fabric.deck().unwrap();
                                    let back = Quat::from_rotation_y(-deck.turn);
                                    let bin = ((elapsed / period).fract() * WATCHED as f32) as usize % WATCHED;
                                    for (joint, (location, rest)) in fabric.joints.values().map(|joint| joint.location).zip(&rest).enumerate() {
                                        let away = back * (location - deck.offset) - *rest;
                                        for axis in 0..3 {
                                            shape[(joint * WATCHED + bin) * 3 + axis] += away[axis];
                                        }
                                        counts[joint * WATCHED + bin] += 1;
                                    }
                                }
                                for (index, value) in shape.iter_mut().enumerate() {
                                    *value /= counts[index / 3].max(1) as f32;
                                }
                                for joint in 0..rest.len() {
                                    let mean: Vec3 = (0..WATCHED).map(|bin| Vec3::from_slice(&shape[(joint * WATCHED + bin) * 3..][..3])).sum::<Vec3>() / WATCHED as f32;
                                    for bin in 0..WATCHED {
                                        for axis in 0..3 {
                                            shape[(joint * WATCHED + bin) * 3 + axis] -= mean[axis];
                                        }
                                    }
                                }
                                shape
                            })
                            .collect();
                        let mut lines = vec![format!(
                            "{}: heard {}; tried {}, signature {}",
                            station.name,
                            quaker.swings(5).iter().map(|period| format!("{period:.2}s")).collect::<Vec<_>>().join(" "),
                            quaker.tried().len(),
                            signature.len()
                        )];
                        for (index, signed) in signature.iter().enumerate() {
                            lines.push(format!("    {} {:42} draws {:4.1} mm", (b'A' + index as u8) as char, signed.cue.describe(), signed.figure.size() * 1000.0));
                        }
                        let mut told = signature.len() >= 2;
                        for a in 0..signature.len() {
                            for b in a + 1..signature.len() {
                                let quicker = (signature[a].cue.seconds() / signature[b].cue.seconds()).max(signature[b].cue.seconds() / signature[a].cue.seconds());
                                let whole = crate::fabric::quake::Quake::alike(&shapes[a], &shapes[b]);
                                let seen = whole < crate::fabric::quake::DISTINCT;
                                told &= distinct(&signature[a], &signature[b]) && seen;
                                lines.push(format!(
                                    "    {}{}: figures {:.2} alike, whole piece {:.2}, {:.2}x quicker{}",
                                    (b'A' + a as u8) as char,
                                    (b'A' + b as u8) as char,
                                    signature[a].figure.alike(&signature[b].figure),
                                    whole,
                                    quicker,
                                    if seen { "" } else { "  NOT SEEN TO DIFFER" }
                                ));
                            }
                        }
                        (lines.join("\n"), told)
                    })
                })
                .collect();
            runs.into_iter().map(|run| run.join().unwrap()).collect()
        });
        for (report, _) in &reports {
            eprintln!("{report}");
        }
        assert!(reports.iter().all(|(_, told)| *told), "every piece has two or more signature moves, seen to differ");
    }

    #[test]
    #[ignore]
    fn diagnose_quaker_in_gallery() {
        let probe: FabricName = std::env::var("PROBE").ok().and_then(|name| name.parse().ok()).unwrap_or(FabricName::HeadlessHug);
        let station = STATIONS.iter().find(|station| station.name == probe).unwrap();
        let (mut fabric, physics) = medium(station);
        let sensors: Vec<Accelerometer> = station.quaker.iter().filter_map(|(alpha, omega)| Accelerometer::on(&fabric, alpha, omega)).collect();
        let now = fabric.age.as_duration().as_secs_f32();
        fabric.quake.as_mut().unwrap().quaking = Some(Quaking::new(Quaker::new(), sensors, now));
        let per_second = Age::iterations_per_second() as usize;
        let (mut fastest, mut drums) = (0.0f32, 0.0f32);
        let mut music: Vec<Sensor> = station.sensors.iter().filter_map(|name| Sensor::on(&fabric, name)).collect();
        let (mut turns, mut hard) = (0usize, 0.0f32);
        for tick in 0..600 * per_second {
            fabric.iterate(&physics);
            if tick % sensor::SENSING == 0 {
                let (now, dt) = (fabric.age.as_duration().as_secs_f32(), sensor::SENSING as f32 / per_second as f32);
                for felt in music.iter_mut().filter_map(|sensor| sensor.read(&fabric, now, dt)) {
                    (turns, hard) = (turns + 1, hard + felt);
                }
            }
            fastest = fastest.max(fabric.joints.values().map(|joint| joint.velocity.length()).fold(0.0, f32::max));
            drums = drums.max(fabric.quake.as_ref().unwrap().quaking.as_ref().unwrap().drums(fabric.age.as_duration().as_secs_f32()).iter().map(|d| d.abs()).fold(0.0, f32::max));
            if tick % (10 * per_second) == 0 {
                let quaker = &fabric.quake.as_ref().unwrap().quaking.as_ref().unwrap().quaker;
                eprintln!("{:4}s {:20} fastest joint {:.3} m/s, drums {:.1} mm, music {turns} turns, {:.2} hard", tick / per_second, quaker.stage(), fastest, drums * 1000.0, hard / turns.max(1) as f32);
                (fastest, drums, turns, hard) = (0.0, 0.0, 0, 0.0);
            }
        }
    }

    /// How loud each gallery piece's music is (`PROBE` names one), as its
    /// Quaker quakes it: from switching on until it has played its
    /// signature a while, the turns its music sensors felt, sounded alone
    /// and dry: through the search, and once playing its signature.
    #[test]
    #[ignore]
    fn measure_gallery_loudness() {
        const PLAYED: f32 = 120.0;
        let probe: Option<FabricName> = std::env::var("PROBE").ok().and_then(|name| name.parse().ok());
        let stations: Vec<(usize, &Station)> = STATIONS.iter().enumerate().filter(|(_, station)| probe.is_none_or(|probe| probe == station.name)).collect();
        let per_second = Age::iterations_per_second() as usize;
        let reports: Vec<String> = std::thread::scope(|scope| {
            let runs: Vec<_> = stations
                .iter()
                .map(|&(index, station)| {
                    scope.spawn(move || {
                        let (mut fabric, physics) = medium(station);
                        let sensors: Vec<Accelerometer> = station.quaker.iter().filter_map(|(alpha, omega)| Accelerometer::on(&fabric, alpha, omega)).collect();
                        let now = fabric.age.as_duration().as_secs_f32();
                        fabric.quake.as_mut().unwrap().quaking = Some(Quaking::new(Quaker::new(), sensors, now));
                        let mut music: Vec<Sensor> = station.sensors.iter().filter_map(|name| Sensor::on(&fabric, name)).collect();
                        let (mut searching, mut playing, mut signed) = (Vec::new(), Vec::new(), None);
                        for tick in 0..1500 * per_second {
                            fabric.iterate(&physics);
                            let now = fabric.age.as_duration().as_secs_f32();
                            if signed.is_none() && fabric.quake.as_ref().unwrap().quaking.as_ref().unwrap().quaker.signed() {
                                signed = Some(now);
                            }
                            if signed.is_some_and(|signed| now - signed > PLAYED) {
                                break;
                            }
                            if tick % sensor::SENSING == 0 {
                                let dt = sensor::SENSING as f32 / per_second as f32;
                                for (which, sensor) in music.iter_mut().enumerate() {
                                    if let Some(hard) = sensor.read(&fabric, now, dt) {
                                        if signed.is_some() { &mut playing } else { &mut searching }.push((which, now, hard));
                                    }
                                }
                            }
                        }
                        let tell = |felt: &[(usize, f32, f32)]| {
                            let (all, tones, drums, plain) = sound::loudness(index, felt);
                            format!("heard {all:.3} (quakes {tones:.3}, bells {drums:.3}), unweighted {plain:.3}, {} beats", felt.len())
                        };
                        format!("{:14} searching: {}\n{:14} playing:   {}", station.name.to_string(), tell(&searching), "", tell(&playing))
                    })
                })
                .collect();
            runs.into_iter().map(|run| run.join().unwrap()).collect()
        });
        for report in reports {
            eprintln!("{report}");
        }
    }

    /// A piece simulated as its worker does it (`PROBE`, Halo by Crane by
    /// default): begun, built and then standing, a frame's worth at a
    /// time, telling each minute what its music sensors felt.
    #[test]
    #[ignore]
    fn watch_a_piece_as_a_worker_runs_it() {
        let probe: FabricName = std::env::var("PROBE").ok().and_then(|name| name.parse().ok()).unwrap_or(FabricName::HaloByCrane);
        let station = STATIONS.iter().position(|station| station.name == probe).unwrap();
        let mut simulation = Simulation::begun(station);
        let per_second = Age::iterations_per_second() as usize;
        let frame = per_second / 60;
        let (mut beats, mut hard, mut minute) = (0usize, 0.0f32, 0usize);
        for _ in 0..(900 * 60) {
            simulation.advance(frame, 1.0 / 60.0);
            let seen = simulation.seen();
            beats += seen.felt.len();
            hard += seen.felt.iter().map(|(_, _, hard)| hard).sum::<f32>();
            if seen.stage.is_none() && (seen.now / 60.0) as usize > minute {
                minute = (seen.now / 60.0) as usize;
                let stage = simulation.fabric.quake.as_ref().and_then(|table| table.quaking.as_ref()).map_or("no quaker".to_string(), |quaking| quaking.quaker.stage());
                eprintln!("{:3} min {:18} {beats:5} beats, {:.2} hard", minute, stage, hard / beats.max(1) as f32);
                (beats, hard) = (0, 0.0);
            }
        }
    }

    /// Each gallery piece's Quaker keeps learning (`PROBE` names one): left
    /// playing its signature for `PLAYING` minutes once it has found it, it
    /// tries variations now and then, and its signature, changed by what
    /// it found, still holds moves it tells apart, swinging as they should.
    #[test]
    #[ignore]
    fn quakers_keep_learning() {
        use crate::fabric::quaker::{distinct, Quaker, Quaking};
        let playing: f32 = std::env::var("PLAYING").ok().and_then(|minutes| minutes.parse().ok()).unwrap_or(30.0) * 60.0;
        let probe: Option<FabricName> = std::env::var("PROBE").ok().and_then(|name| name.parse().ok());
        let stations: Vec<&Station> = STATIONS.iter().filter(|station| probe.is_none_or(|probe| probe == station.name)).collect();
        let per_second = Age::iterations_per_second() as usize;
        let reports: Vec<(String, bool)> = std::thread::scope(|scope| {
            let runs: Vec<_> = stations
                .iter()
                .map(|&station| {
                    scope.spawn(move || {
                        let (mut fabric, physics) = medium(station);
                        let sensors: Vec<Accelerometer> = station.quaker.iter().filter_map(|(alpha, omega)| Accelerometer::on(&fabric, alpha, omega)).collect();
                        let now = fabric.age.as_duration().as_secs_f32();
                        fabric.quake.as_mut().unwrap().quaking = Some(Quaking::new(Quaker::new(), sensors, now));
                        let quaker = |fabric: &Fabric| fabric.quake.as_ref().unwrap().quaking.as_ref().unwrap().quaker.clone();
                        let describe = |quaker: &Quaker| quaker.signature().iter().map(|signed| format!("{} ({:.0} mm)", signed.cue.describe(), signed.figure.size() * 1000.0)).collect::<Vec<_>>().join(", ");
                        let mut first = None;
                        for _ in 0..(1200.0 + playing) as usize * per_second {
                            fabric.iterate(&physics);
                            let now = fabric.age.as_duration().as_secs_f32();
                            match first {
                                None if quaker(&fabric).signed() => first = Some((now, describe(&quaker(&fabric)))),
                                Some((signed, _)) if now - signed > playing => break,
                                _ => {}
                            }
                        }
                        let quaker = quaker(&fabric);
                        let signature = quaker.signature();
                        let told = signature.len() >= 2 && (0..signature.len()).all(|a| (a + 1..signature.len()).all(|b| distinct(&signature[a], &signature[b])));
                        let found = first.map_or("never signed".to_string(), |(_, found)| found);
                        (format!("{}: learned {} times\n    found: {found}\n    now:   {}", station.name, quaker.learned(), describe(&quaker)), told)
                    })
                })
                .collect();
            runs.into_iter().map(|run| run.join().unwrap()).collect()
        });
        for (report, _) in &reports {
            eprintln!("{report}");
        }
        assert!(reports.iter().all(|(_, told)| *told), "every signature still two or more moves told apart");
    }

    /// Evolve cues for each gallery piece at its size (`PROBE` names one,
    /// all by default; `TRIES` how many each, 300 by default), carrying on
    /// from those in `cues/gallery/`, and keep them there. Built in, they
    /// are what the gallery plays.
    #[test]
    #[ignore]
    fn evolve_gallery_cues() {
        let probe: Option<FabricName> = std::env::var("PROBE").ok().and_then(|name| name.parse().ok());
        let tries: u32 = std::env::var("TRIES").ok().and_then(|tries| tries.parse().ok()).unwrap_or(300);
        let given = |name: &str| std::env::var(name).ok().and_then(|value| value.parse().ok());
        let scoring = Scoring {
            expressive: given("EXPRESSIVE").unwrap_or(SCORING.expressive),
            effort: given("EFFORT").unwrap_or(SCORING.effort),
            haste: given("HASTE").unwrap_or(SCORING.haste),
        };
        let folder = std::env::var("CUES").unwrap_or("cues/gallery".to_string());
        for station in STATIONS.iter().filter(|station| probe.is_none_or(|probe| probe == station.name)) {
            let (name, (mut fabric, physics)) = (station.name, medium(station));
            fabric.quake.as_mut().unwrap().score_by(scoring);
            fabric.quake.as_mut().unwrap().tune(station.resonances);
            let memory = std::path::PathBuf::from(&folder).join(quake::cues_file(&name.to_string()).file_name().unwrap());
            let (age, piece) = (fabric.age, (fabric.clone(), physics.clone()));
            fabric.quake.as_mut().unwrap().advance(age, Some(piece), Some(memory));
            let quake = fabric.quake.as_ref().unwrap();
            while quake.tries() < tries {
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            for kept in quake.kept() {
                eprintln!(
                    "{name}: {} scored {:.2}, swings {:.0} mm, {:.2}/s, most {}",
                    kept.cue.describe(),
                    kept.score,
                    kept.swing * 1000.0,
                    kept.quickness,
                    kept.most
                );
            }
        }
    }
}

#[cfg(test)]
mod fingerprint {
    use super::*;
    use strum::IntoEnumIterator;

    fn print(fabric: &Fabric) -> String {
        let mut hash: u64 = 0xcbf29ce484222325;
        for joint in fabric.joints.values() {
            for bits in joint.location.to_array().map(f32::to_bits) {
                hash = (hash ^ bits as u64).wrapping_mul(0x100000001b3);
            }
        }
        let deck = fabric.deck().map_or(0.0, |deck| deck.radius);
        format!("{:016x} joints {} intervals {} deck {deck:.4}", hash, fabric.joints.len(), fabric.intervals.len())
    }

    fn settled(plan: FabricPlan) -> Fabric {
        let mut executor = FabricPlanExecutor::new(plan);
        while !executor.is_complete() {
            let _ = executor.iterate();
        }
        executor.fabric
    }

    #[test]
    #[ignore]
    fn fingerprint() {
        let mut lines = Vec::new();
        for name in FabricName::iter() {
            for variant in [Variant::LARGE, Variant::MEDIUM] {
                let fabric = settled(fabric_library::get_fabric_plan(name).at(&variant));
                lines.push(format!("{name} {}: {}", variant.name, print(&fabric)));
            }
        }
        for station in &STATIONS {
            let (fabric, _) = medium(station);
            lines.push(format!("{} in the gallery: {}", station.name, print(&fabric)));
        }
        let text = lines.join("\n") + "\n";
        std::fs::write(std::env::var("FINGERPRINT").expect("FINGERPRINT"), &text).unwrap();
        eprint!("{text}");
    }
}
