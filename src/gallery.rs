//! The gallery (`--gallery`): Medium pieces on their wobble tables, each
//! quaked by its own Autoquake (`fabric/autoquake.rs`): once it stands, listening,
//! trying moves, and then playing the signature moves it found, from its
//! strut sensors alone, its drums playing the music as they go
//! (`gallery/beat.rs`), in a room walked through with
//! the trackpad or the arrow keys: a two-finger swipe walks and turns, a
//! pinch rises and sinks, dragging looks round and up; smoothly, as on a
//! gimbal. Nothing on the screen but the room and
//! what stands in it; Esc leaves.

use crate::build::dsl::fabric_library::{self, FabricName};
use crate::build::dsl::fabric_plan::FabricPlan;
use crate::build::dsl::fabric_plan_executor::{ExecutorStage, FabricPlanExecutor};
use crate::camera::OPENGL_TO_WGPU_MATRIX;
use crate::fabric::dimensions::{MEDIUM_HEIGHT, MEDIUM_PRETENSION};
use crate::fabric::variant::{Table, Variant};
use crate::fabric::physics::presets::VIEWING;
use crate::fabric::physics::Physics;
use crate::fabric::quake::{Deck, DECK_HEIGHT};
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

mod beat;
use beat::Beat;
use crate::fabric::autoquake::{self, Accelerometer, Autoquake, Autoquaking};
use crate::fabric::cue::{Cue, DMX_RATE, PER_VALUE, TOP_SPEED};
use crate::wgpu::cylinder_renderer::{CylinderInstance, CylinderRenderer};
#[cfg(target_arch = "wasm32")]
pub mod worker;
mod sound;

/// A piece in the gallery: where its table stands on the floor, x across
/// (to the left seen from the start) and z deep; how far it is turned,
/// degrees; how much taller than Medium it is made; how much of its
/// Medium pretension it keeps, less to sway more slowly and further.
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
    /// The struts its Autoquake's accelerometers are mounted on, at their
    /// middles, by their ends (by `place_accelerometers`).
    accelerometers: &'static [(&'static str, &'static str)],
    /// Its own swings on its table, periods, found by watching every joint
    /// as the deck is kicked each way (`ring_down_gallery_pieces`): what its
    /// Autoquake should hear, and is told, to try moves at from the start.
    resonances: &'static [f32],
    /// The signature its Autoquake last found, kept in
    /// `src/gallery/signatures/` (`signature_file`) as a native gallery
    /// plays, and built in: played from the start when there is one.
    signature: &'static str,
}

/// Every table the same, for making them: this far from the middle to a
/// corner, metres.
const TABLE: f32 = 1.4;
/// How long a Autoquake's sensor is, along its strut.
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
        accelerometers: &[("Z1", "Z2"), ("C19", "C20")],
        resonances: &[1.52, 1.22, 0.60],
        signature: include_str!("gallery/signatures/open-claw.txt"),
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
        accelerometers: &[("L61", "L62"), ("R61", "R62")],
        resonances: &[1.72, 1.35, 0.96, 0.69, 0.62, 0.40],
        signature: include_str!("gallery/signatures/headless-hug.txt"),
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
        accelerometers: &[("L2", "R2")],
        resonances: &[3.85, 2.50, 1.52, 0.93, 0.71],
        signature: include_str!("gallery/signatures/water-strider.txt"),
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
        accelerometers: &[("A13.5", "A13.6")],
        resonances: &[1.09, 0.83, 0.67],
        signature: include_str!("gallery/signatures/halo-by-crane.txt"),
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
        accelerometers: &[("A09.1", "A09.2")],
        resonances: &[1.61, 0.70, 0.52],
        signature: include_str!("gallery/signatures/swagger.txt"),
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
    "Click a piece to go to it  ·  drag to look  ·  arrows or two-finger swipe to walk and turn  ·  pinch to rise and sink  ·  Shift-P for velvet skirts";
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
/// Autoquake's sensor sleeves where it stands itself, its own time, seconds,
/// and the beats its drums played since the room last heard: which drum,
/// when, and how hard.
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
/// quaked by its Autoquake on its table, and the beats its drums play.
pub struct Simulation {
    station: usize,
    fabric: Fabric,
    physics: Physics,
    /// Its drums followed for the music, the ticks since they were last
    /// read, and the beats they played since the music last heard: which
    /// drum, when, seconds of the piece's own time, and how hard.
    beats: [Beat; 3],
    /// Its Autoquake's accelerometers, on their struts.
    accelerometers: Vec<Accelerometer>,
    unread: usize,
    felt: Vec<(usize, f32, f32)>,
    /// Being built where it will stand, until it does.
    building: Option<FabricPlanExecutor>,
}

impl Simulation {
    /// The piece at `station` begun on its table.
    pub fn begun(station: usize) -> Simulation {
        let Station { taller, pretension, .. } = STATIONS[station];
        let executor = FabricPlanExecutor::new(medium_plan(&STATIONS[station], taller, pretension));
        Simulation {
            station,
            fabric: executor.fabric.clone(),
            physics: executor.physics.clone(),
            beats: [Beat::new(), Beat::new(), Beat::new()],
            accelerometers: Vec::new(),
            unread: 0,
            felt: Vec::new(),
            building: Some(executor),
        }
    }

    /// `ticks` further: built, while it is being built, or else standing.
    pub fn advance(&mut self, ticks: usize) {
        if self.building.is_some() {
            self.build(ticks);
        } else {
            self.stand(ticks);
        }
    }

    /// Built `ticks` further, if it is still being built: once it stands
    /// its Autoquake is switched on, on the struts chosen for it.
    fn build(&mut self, ticks: usize) {
        let Simulation { fabric, building, .. } = self;
        let Some(executor) = building else {
            return;
        };
        std::mem::swap(fabric, &mut executor.fabric);
        for _ in 0..ticks {
            if executor.is_complete() {
                break;
            }
            let _ = executor.iterate();
        }
        std::mem::swap(fabric, &mut executor.fabric);
        if executor.is_complete() {
            self.physics = Physics { surface: executor.physics.surface, ..VIEWING };
            self.building = None;
            let struts = STATIONS[self.station].accelerometers;
            self.accelerometers = struts.iter().filter_map(|(alpha, omega)| Accelerometer::on(&self.fabric, alpha, omega)).collect();
            let now = self.fabric.age.as_duration().as_secs_f32();
            if let Some(table) = &mut self.fabric.quake {
                let autoquaking = Autoquaking::new(Autoquake::remembering(known_moves(self.station)), self.accelerometers.clone(), now);
                #[cfg(not(any(target_arch = "wasm32", test)))]
                let autoquaking = autoquaking.kept_in(signature_file(self.station));
                table.start(autoquaking);
            }
        }
    }

    /// Standing, `ticks` on, quaked by its Autoquake, its drums beating.
    fn stand(&mut self, ticks: usize) {
        for _ in 0..ticks {
            self.fabric.iterate(&self.physics);
            beat(&mut self.beats, &mut self.unread, &mut self.felt, &self.fabric);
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

/// A tick of `fabric`'s table, its drums followed by `beats`, read every
/// so many (`unread` since the last): each turn of a drum is `felt`.
fn beat(beats: &mut [Beat; 3], unread: &mut usize, felt: &mut Vec<(usize, f32, f32)>, fabric: &Fabric) {
    *unread += 1;
    if *unread < beat::SENSING {
        return;
    }
    *unread = 0;
    let Some(table) = &fabric.quake else {
        return;
    };
    let now = fabric.age.as_duration().as_secs_f32();
    let dt = beat::SENSING as f32 * Age::iteration_duration().f32();
    for (drum, (beat, speed)) in beats.iter_mut().zip(table.drum_speeds()).enumerate() {
        if let Some(hard) = beat.feel(speed, now, dt) {
            felt.push((drum, now, hard));
        }
    }
}

/// The moves the piece at `station` is known for: its signature as last
/// found, or else moves at its own swings.
fn known_moves(station: usize) -> Vec<Cue> {
    let signature = autoquake::recalled(STATIONS[station].signature);
    if signature.is_empty() {
        autoquake::moves_at(STATIONS[station].resonances)
    } else {
        signature
    }
}

/// Where a native gallery keeps the signature of the piece at `station`,
/// in the source, to be built in.
#[cfg(not(any(target_arch = "wasm32", test)))]
fn signature_file(station: usize) -> std::path::PathBuf {
    let name = STATIONS[station].name.to_string().to_lowercase().replace(' ', "-");
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/gallery/signatures").join(format!("{name}.txt"))
}

/// How long a table's prelude plays each move, seconds.
const PRELUDE_SHOWING: f32 = 15.0;

/// A table's drums before its piece stands on it: its piece's moves played
/// in turn, in real time, heard from the start but moving nothing, the
/// deck kept still for the piece to land on. Once it stands its Autoquake
/// plays them on the deck.
struct Prelude {
    moves: Vec<Cue>,
    now: f32,
    beats: [Beat; 3],
    felt: Vec<(usize, f32, f32)>,
}

impl Prelude {
    fn new(station: usize) -> Prelude {
        Prelude { moves: known_moves(station), now: 0.0, beats: [Beat::new(), Beat::new(), Beat::new()], felt: Vec::new() }
    }

    /// `seconds` on: each drum's speed as it would follow the frames, a
    /// thousandth of a second at a time, each turn felt.
    fn play(&mut self, seconds: f32) {
        if self.moves.is_empty() {
            return;
        }
        let dt = beat::SENSING as f32 * Age::iteration_duration().f32();
        let until = self.now + seconds;
        while self.now + dt <= until {
            self.now += dt;
            let cue = &self.moves[(self.now / PRELUDE_SHOWING) as usize % self.moves.len()];
            let frame = (self.now % PRELUDE_SHOWING * DMX_RATE) as usize;
            let (from, to) = (cue.frames[(frame + cue.frames.len() - 1) % cue.frames.len()], cue.frames[frame % cue.frames.len()]);
            for (drum, beat) in self.beats.iter_mut().enumerate() {
                let speed = ((to[drum] as f32 - from[drum] as f32) * PER_VALUE * DMX_RATE).clamp(-TOP_SPEED, TOP_SPEED);
                if let Some(hard) = beat.feel(speed, self.now, dt) {
                    self.felt.push((drum, self.now, hard));
                }
            }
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

    /// `ticks` further, building or standing; seen anew if it can be.
    fn advance(&mut self, ticks: usize) {
        let seen = match &mut self.runner {
            Runner::Here(simulation) => {
                simulation.advance(ticks);
                Some(simulation.seen())
            }
            #[cfg(target_arch = "wasm32")]
            Runner::Away(away) => {
                away.advance(ticks);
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
    /// The tables' decks seen through and their skirts off, to show the
    /// machinery under them; or velvet-skirted, hiding it (Shift-P).
    pub machinery: bool,
    /// Each table's drums heard before its piece stands on it.
    preludes: [Prelude; PIECES],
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
            machinery: true,
            #[cfg(target_arch = "wasm32")]
            sound: None,
            muted: false,
            preludes: std::array::from_fn(Prelude::new),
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
            // Heard again on whatever plays sound now, which may not be what
            // did when it was silenced.
            None => {
                self.sound = sound::Sound::new();
                self.muted = false;
            }
            Some(_) if self.muted => {
                self.sound = sound::Sound::new().or(self.sound.take());
                self.muted = false;
                if let Some(sound) = &self.sound {
                    sound.mute(false);
                }
            }
            Some(sound) => {
                self.muted = true;
                sound.mute(true);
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
    fn build_on(&mut self, iterations: usize, until: instant::Instant) {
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
                    piece.advance(ticks);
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

    /// Each piece's Autoquake sensors, where they are in the room: a sleeve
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
        self.build_on(iterations, until);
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
            piece.advance(iterations);
        }
        if self.entered {
            for (station, prelude) in self.preludes.iter_mut().enumerate() {
                if !self.pieces.iter().any(|piece| piece.station == station && !piece.building()) {
                    prelude.play(seconds);
                }
            }
        }
        self.listen();
    }

    /// Tell the music what each piece's drums played, and where each is
    /// from the visitor.
    fn listen(&mut self) {
        let Some(sound) = &self.sound else {
            return;
        };
        let right = Vec3::new(-self.walker.look.x.cos(), 0.0, self.walker.look.x.sin());
        let looking = ahead(self.walker.look.x);
        let mut places = [(f32::MAX, 0.0, 0.0); PIECES];
        for station in 0..PIECES {
            let toward = (floor_at(station) - self.walker.at).with_y(0.0);
            let (ahead, side) = toward.try_normalize().map_or((1.0, 0.0), |toward| (toward.dot(looking), toward.dot(right)));
            places[station] = (toward.length(), ahead, side);
        }
        sound.place(&places);
        // Until its piece stands, a table is heard playing its prelude.
        for (station, prelude) in self.preludes.iter_mut().enumerate() {
            match self.pieces.iter_mut().find(|piece| piece.station == station && !piece.building()) {
                Some(piece) => sound.tell(station, piece.seen.now, &piece.seen.felt),
                None => sound.tell(station, prelude.now, &prelude.felt),
            }
            prelude.felt.clear();
        }
        for piece in &mut self.pieces {
            piece.seen.felt.clear();
        }
    }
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

#[cfg(test)]
mod tests;
