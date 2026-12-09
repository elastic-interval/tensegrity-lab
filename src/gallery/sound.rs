//! The gallery's sound: each piece's platform heard moving, as its table's
//! drums drive it (`beat.rs`), to make the movement felt. Each drum's turns
//! are taken as the ends of its swings, so the deck is heard swaying: a
//! rumble at the platform swelling half way through each swing and falling
//! at its turns, louder and brighter the harder it swings, silent when it
//! is still. A jolt, a turn much harder than the piece's lately or the
//! first after stillness, is an earthquake: a crack and the ground
//! snapping, crackling on a moment, a deep thud, and a rumble rolling under
//! them, dying away over seconds, low but high enough for small speakers.
//! A turn of the second drum is perhaps the piece's bell; of the third,
//! perhaps a small bell an octave above it or a cymbal brushed, as often as
//! the room allows (`Gate`), each played as by hand, a little late, out of
//! tune or soft. Under them all the room's earth, humming quietly and
//! rumbling the more the harder all the drums turn. Every pitch is a note
//! of the room's one scale (`Room`). The light notes ring on in one shared
//! room (`Reverb`), briefly, darkening, and duck under the quakes, sway and
//! earth, a big quake clearing the air of them a moment. The room breathes
//! (`Breathing`): its light notes swell and fade, then rest a few seconds;
//! it is faded in when heard again.
//! Each piece is heard by its own platform, from where it stands, fading
//! quickly as the visitor walks away, and loudest when looked at. Synthesised as it plays, on its own
//! thread, each beat a moment after it is felt, so that all keep their time.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};

/// The room's one tuning: every pitch heard is a note of its scale, the
/// pentatonic D, E, G, A, B, from `root` (D1) up through the octaves, so
/// that whatever sounds together is in harmony.
struct Room {
    root: f32,
}

/// D1, hertz.
const D1: f32 = 36.708;
/// The scale's notes in an octave, semitones above its root.
const SCALE: [i32; 5] = [0, 2, 5, 7, 9];

impl Room {
    fn new() -> Room {
        Room { root: D1 }
    }

    /// The scale's `degree`th note, hertz: 0 the root, 5 an octave above.
    fn pitch(&self, degree: usize) -> f32 {
        let semitones = 12 * (degree / SCALE.len()) as i32 + SCALE[degree % SCALE.len()];
        self.root * 2f32.powf(semitones as f32 / 12.0)
    }
}

/// How a piece sounds. Its quakes: a thud falling to the room's `thud`th
/// note, and under it a rumble dying away over `rumble` seconds, `quake`
/// loud. Its bell: struck at the room's `bell`th note, ringing `ring`
/// seconds, `chime` loud. And how loud the whole piece is, to balance the
/// pieces (`level`).
struct Instrument {
    thud: usize,
    rumble: f32,
    quake: f32,
    bell: usize,
    ring: f32,
    chime: f32,
    level: f32,
}

/// The gallery's pieces in turn, each thud and bell its own note of the
/// room's scale: Open Claw (G1, E6), Headless Hug the deepest quakes and
/// lowest bell (D1, D6), Water Strider (A1, G6), Halo by Crane ringing
/// longest (E1, A6), Swagger short rumbles and the highest bell (B1, B6).
const INSTRUMENTS: [Instrument; crate::gallery::PIECES] = [
    Instrument { thud: 2, rumble: 0.6, quake: 1.0, bell: 26, ring: 0.7, chime: 0.3, level: 1.0 },
    Instrument { thud: 0, rumble: 0.9, quake: 1.0, bell: 25, ring: 0.8, chime: 0.3, level: 1.0 },
    Instrument { thud: 3, rumble: 0.5, quake: 0.8, bell: 27, ring: 0.6, chime: 0.3, level: 1.0 },
    Instrument { thud: 1, rumble: 0.7, quake: 0.8, bell: 28, ring: 0.9, chime: 0.3, level: 1.0 },
    Instrument { thud: 4, rumble: 0.4, quake: 1.0, bell: 29, ring: 0.6, chime: 0.3, level: 1.0 },
];

/// A light bell's partials: each as a ratio to its pitch, how loud, and
/// how long it rings as a share of the bell's ringing; nearly harmonic, so
/// that what is heard is the note, glassy rather than clanging.
const PARTIALS: [(f32, f32, f32); 4] = [(1.0, 1.0, 1.0), (2.002, 0.3, 0.55), (3.005, 0.12, 0.35), (4.01, 0.05, 0.25)];
/// A quake: a crack, sharp noise between these, hertz, dying over
/// `CRACK` seconds, crackling again now and then for `CRACKLING` seconds
/// (`CRACKLES` times on the whole), the ground snapping at two notes three
/// octaves above its thud, dying over `SNAP` seconds; under them a thud;
/// and a rumble of noise between these, hertz, low but high enough for
/// small speakers to play, swelling over about `SWELL`, rolling as it
/// does, and dying away over `ROLLING` times the instrument's rumble,
/// from and to.
const CRACKED: (f32, f32) = (1500.0, 5000.0);
const CRACK: f32 = 0.02;
const CRACKLING: f32 = 0.5;
const CRACKLES: f32 = 3.0;
const SNAP: f32 = 0.08;
const SNAPS: [usize; 2] = [15, 18];
const RUMBLED: (f32, f32) = (45.0, 250.0);
const SWELL: (f32, f32) = (0.08, 0.2);
const ROLLING: (f32, f32) = (2.5, 4.0);
/// How fast the rumble rolls, hertz, and how deep.
const ROLL: f32 = 6.0;
const ROLL_DEPTH: f32 = 0.7;
/// How loud each part of a quake is: crack, snap, thud and rumble.
const CRACK_LOUD: f32 = 4.0;
const SNAP_LOUD: f32 = 0.25;
const THUD_LOUD: f32 = 0.6;
const RUMBLE_LOUD: f32 = 16.0;
/// A piece is heard loudest by its platform: at this distance from its
/// middle, half as loud as beside it, a ninth at twice as far, so that the
/// piece the visitor stands at is heard over all the others.
const NEAR: f32 = 3.0;
/// How loud a piece is heard behind the visitor, as part of how loud it is
/// straight ahead, and a quarter turn aside about a quarter: what they look
/// at is heard most.
const BEHIND: f32 = 0.15;
/// Standing this far from a piece, looking at it, metres, it is heard as
/// loud as any is: further from all of them, the one heard most is brought
/// up to that, by at most `LIFT`.
const AT: f32 = 2.5;
const LIFT: f32 = 2.0;
/// How much of a piece goes into the reverberation beside it; the room's
/// reverberation falls off more slowly, so far pieces are heard mostly in it.
const WET: f32 = 0.3;
/// A note quieter than this is let go; and a piece sounds at most this
/// many at once.
const SILENT: f32 = 0.003;
const MOST_NOTES: usize = 8;
/// A note let go before it was quiet fades away over this long, seconds,
/// so it doesn't click.
const STEAL: f32 = 0.05;
/// A turn of a table's second or third drum, as hard as a full beat,
/// sounds a light note this often, while the room is quiet; the more light
/// notes it has heard in the last `CROWD_MEMORY` seconds, the less often,
/// half as often for every `CROWD`. A piece then rests a while (`REST`,
/// from and to, seconds) before its next, and at most `MOST_HIGHS` sound
/// in the room at once, a note sounding for `HIGH_HOLD` seconds.
const HIGH_CHANCE: f32 = 0.15;
const CROWD: f32 = 3.0;
const CROWD_MEMORY: f32 = 4.0;
const REST: (f32, f32) = (1.5, 4.0);
const MOST_HIGHS: usize = 3;
const HIGH_HOLD: f32 = 2.0;
/// A jolt is a quake: a turn of any drum at least `JOLT` times as hard as
/// the piece's turns have lately been (over about `JOLT_MEMORY` seconds),
/// and at least `JOLTING` hard; then no other for `QUIET` seconds.
const JOLT: f32 = 1.6;
const JOLT_MEMORY: f32 = 8.0;
const JOLTING: f32 = 0.3;
const QUIET: (f32, f32) = (3.0, 8.0);
/// The deck's sway, heard: each drum taken to swing from one turn to the
/// next, fastest half way, and still if no turn comes; their speeds
/// together, followed over `SWAY_GLIDE` seconds, raise a rumble of noise
/// from `SWAYED.0` hertz up to between `SWAYED.1` and `SWAYED.2`, the
/// brighter the harder it swings, `SWAY_LOUD` loud at a full beat.
const SWAY_GLIDE: f32 = 0.05;
const SWAYED: (f32, f32, f32) = (45.0, 120.0, 450.0);
const SWAY_LOUD: f32 = 3.0;
/// A drum's turns are taken to be at least and at most this far apart,
/// seconds.
const SWINGING: (f32, f32) = (0.12, 3.0);
/// After a big quake, from a turn at least `BIG` hard, no light note starts
/// for this long, seconds, the air cleared for it.
const BIG: f32 = 1.0;
const CLEARED: f32 = 2.0;
/// The low notes and the earth, followed (rising over `DUCK_RISE`, falling
/// over `DUCK_FALL` seconds), quieten the light notes and the reverberation,
/// by `DUCK` at most, when as loud as `DUCKED`.
const DUCK_RISE: f32 = 0.01;
const DUCK_FALL: f32 = 0.6;
const DUCK: f32 = 0.5;
const DUCKED: f32 = 0.8;
/// The room breathes: playing, swelling and fading, then resting with only
/// the earth and the reverberation's last ringing, a whole breath from and
/// to `BREATH` seconds, its rest from and to `REST_BREATH`.
const BREATH: (f32, f32) = (40.0, 70.0);
const REST_BREATH: (f32, f32) = (4.0, 10.0);
/// Heard again, it is faded in over this long, seconds.
const FADE_IN: f32 = 8.0;
/// Played by hand: each note up to this late, seconds, its pitch this many
/// cents either way, struck this much more softly at most, and its attack
/// from and to, seconds.
const LATE: f32 = 0.04;
const CENTS: f32 = 5.0;
const SOFTER: f32 = 0.4;
const ATTACK: (f32, f32) = (0.01, 0.04);
/// A cymbal brushed: noise between these, hertz, swelling over `SWELLING`
/// and dying away over `FADING` seconds, from and to.
const BRUSHED: (f32, f32) = (6000.0, 10000.0);
const SWELLING: (f32, f32) = (0.5, 1.5);
const FADING: (f32, f32) = (2.0, 3.0);
/// The whole, before it is softly limited.
const MASTER: f32 = 0.35;
/// How quickly gains follow what they are told, seconds.
const GLIDE: f32 = 0.05;
/// How long after it is felt a beat sounds, seconds: long enough for every
/// beat felt between two frames to sound in its own time.
const LATENCY: f32 = 0.06;
/// How the piece's time is kept to the music's: followed this much at a
/// time, and taken afresh when it is off by more than `RESYNC` seconds.
const FOLLOW: f32 = 0.05;
const RESYNC: f32 = 0.25;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Quake,
    Bell,
    Small,
    Swell,
}

/// A number from 0 to 1, as if at random, the `seed` taken on.
fn random(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed as f32 / u32::MAX as f32
}

/// A number from `from` to `to`, as if at random.
fn between(seed: &mut u32, (from, to): (f32, f32)) -> f32 {
    from + (to - from) * random(seed)
}

/// A sound sounding: what it is, how long until it sounds and since, how
/// loud, how far out of tune (as a share of its pitch), how long it takes
/// to swell and to die away, and whether it is being let go (`gone`, from
/// one to nothing). Its phases: a quake's thud; and a quake's rumble's or
/// a cymbal's filters.
struct Note {
    kind: Kind,
    wait: f32,
    age: f32,
    loudness: f32,
    tuning: f32,
    attack: f32,
    fading: f32,
    gone: Option<f32>,
    /// A quake's thud's pitch, hertz.
    pitch: f32,
    phases: [f32; 4],
    filters: [f32; 7],
    seed: u32,
    /// Its envelopes, each dying away by its rate a sample once it has
    /// swelled: a quake's glide, swell, rumble, thud, crack and snap, a
    /// bell's partials, or a cymbal's swell. And a bell's partials as they turn, and how far
    /// each turns a sample, so that a sample needs no sines or exponentials.
    fades: [f32; 6],
    rates: [f32; 6],
    turning: [(f32, f32); 4],
    turns: [(f32, f32); 4],
}

impl Note {
    /// One of `kind`, `loudness` loud, as played by hand.
    fn new(kind: Kind, loudness: f32, seed: &mut u32) -> Note {
        Note {
            kind,
            wait: LATE * random(seed),
            age: 0.0,
            loudness: loudness * (1.0 - SOFTER * random(seed)),
            tuning: 2f32.powf(between(seed, (-CENTS, CENTS)) / 1200.0),
            attack: match kind {
                Kind::Quake => 0.0,
                Kind::Swell => between(seed, SWELLING),
                _ => between(seed, ATTACK),
            },
            fading: match kind {
                Kind::Quake => between(seed, ROLLING),
                _ => between(seed, FADING),
            },
            gone: None,
            pitch: 0.0,
            phases: [0.0; 4],
            filters: [0.0; 7],
            seed: (random(seed) * u32::MAX as f32) as u32 | 1,
            fades: [1.0; 6],
            rates: [1.0; 6],
            turning: [(1.0, 0.0); 4],
            turns: [(1.0, 0.0); 4],
        }
    }

    /// Its pitch, and its envelopes' and partials' steps for samples `dt`
    /// apart, in the `room`'s tuning; a partial too high for the samples to
    /// carry left out.
    fn prepare(&mut self, instrument: &Instrument, room: &Room, dt: f32) {
        let Instrument { thud, rumble, bell, ring, .. } = *instrument;
        let dying = |seconds: f32| (-dt / seconds).exp();
        match self.kind {
            Kind::Quake => {
                self.pitch = room.pitch(thud) * self.tuning;
                let swell = between(&mut self.seed, SWELL);
                self.rates = [dying(0.05), dying(swell), dying(rumble * self.fading), dying(0.25), dying(CRACK), dying(SNAP)];
                for (turn, degree) in self.turns.iter_mut().zip(SNAPS) {
                    let (sin, cos) = (TAU * room.pitch(thud + degree) * self.tuning * dt).sin_cos();
                    *turn = (cos, sin);
                }
            }
            Kind::Bell | Kind::Small => {
                let bell = room.pitch(bell) * self.tuning;
                let (pitch, ringing) = if self.kind == Kind::Small { (2.0 * bell, ring / 2.0) } else { (bell, ring) };
                for (index, &(ratio, _, share)) in PARTIALS.iter().enumerate() {
                    self.rates[index] = dying(ringing * share);
                    if pitch * ratio * dt > 0.45 {
                        self.fades[index] = 0.0;
                    }
                    let (sin, cos) = (TAU * pitch * ratio * dt).sin_cos();
                    self.turns[index] = (cos, sin);
                }
            }
            Kind::Swell => self.rates[0] = dying(self.fading),
        }
    }

    /// How loud it still is: its longest envelope.
    fn left(&self) -> f32 {
        self.loudness * self.gone.unwrap_or(1.0) * if self.kind == Kind::Quake { self.fades[2] } else { self.fades[0] }
    }

    /// A light note, not a quake.
    fn light(&self) -> bool {
        self.kind != Kind::Quake
    }
}

/// What the room allows: how many light notes it heard lately and how many
/// sound now, until when it is cleared for a quake, and how much it is
/// playing as it breathes, from nothing to one.
struct Gate {
    lately: f32,
    sounding: usize,
    cleared: f32,
    breath: f32,
}

impl Gate {
    fn new() -> Gate {
        Gate { lately: 0.0, sounding: 0, cleared: 0.0, breath: 1.0 }
    }
}

/// The room's breathing: when this breath began, how long it plays and
/// then rests, seconds.
struct Breathing {
    began: f32,
    playing: f32,
    resting: f32,
    seed: u32,
}

impl Breathing {
    /// Begun a quarter of the way into its first breath, playing.
    fn new(seed: u32) -> Breathing {
        let mut breathing = Breathing { began: 0.0, playing: 0.0, resting: 0.0, seed };
        breathing.breathe(0.0);
        breathing.began = -breathing.playing / 4.0;
        breathing
    }

    fn breathe(&mut self, now: f32) {
        let whole = between(&mut self.seed, BREATH);
        self.resting = between(&mut self.seed, REST_BREATH);
        (self.began, self.playing) = (now, whole - self.resting);
    }

    /// How much the room plays at `now`: swelling and fading as it plays,
    /// nothing as it rests.
    fn breath(&mut self, now: f32) -> f32 {
        if now - self.began > self.playing + self.resting {
            self.breathe(now);
        }
        let into = (now - self.began) / self.playing;
        if into < 1.0 { (std::f32::consts::PI * into).sin().max(0.0).sqrt() } else { 0.0 }
    }
}

/// A piece as the music knows it.
struct Voice {
    instrument: &'static Instrument,
    /// The music's time less the piece's, and the beats felt, still to
    /// sound: when, in the music's time, which drum, and how hard.
    offset: Option<f32>,
    pending: Vec<(f32, usize, f32)>,
    /// To the left and right, and into the reverberation: as told, and as
    /// heard now, gliding there.
    told: [f32; 3],
    gains: [f32; 3],
    notes: Vec<Note>,
    /// When it may next sound a light note, and a quake.
    resting: f32,
    quiet: f32,
    /// The music's time, as last struck; each drum's swing (when it last
    /// turned, how long since the turn before, and how hard); how hard
    /// its turns have lately been; how fast it sways, all drums together;
    /// and its sway's filters.
    now: f32,
    swings: [(f32, f32, f32); 3],
    lately: f32,
    swaying: f32,
    swayed: [f32; 3],
    noise: u32,
}

/// What the main loop and the sound's own thread share.
struct Shared {
    voices: Vec<Voice>,
    seconds: f32,
    room: Room,
    earth: Earth,
    gate: Gate,
    breathing: Breathing,
    reverb: Reverb,
    /// The low notes and earth followed, to duck the rest under them.
    ducking: f32,
    /// Silenced: playing on, but not heard; and how far faded in since
    /// heard again, from nothing to one.
    muted: bool,
    faded: f32,
}

pub struct Sound {
    shared: Arc<Mutex<Shared>>,
    _stream: cpal::Stream,
}

impl Sound {
    /// The music, playing through the default output, silent until told
    /// where the pieces are; none if there is no output to play on.
    pub fn new() -> Option<Sound> {
        let device = cpal::default_host().default_output_device()?;
        let config = device.default_output_config().ok()?;
        if config.sample_format() != cpal::SampleFormat::F32 {
            eprintln!("No sound: the output doesn't take floating point samples");
            return None;
        }
        let rate = config.sample_rate().0 as f32;
        let channels = config.channels() as usize;
        let voices = INSTRUMENTS.iter().enumerate().map(|(index, instrument)| Voice::new(instrument, 0x9E37_79B9 ^ (index as u32 + 1))).collect();
        let shared = Arc::new(Mutex::new(Shared { voices, seconds: 0.0, room: Room::new(), earth: Earth::new(0x2545_F491), gate: Gate::new(), breathing: Breathing::new(0x6C07_8965), reverb: Reverb::new(rate), ducking: 0.0, muted: false, faded: 0.0 }));
        let playing = Arc::clone(&shared);
        let stream = device
            .build_output_stream(
                &config.into(),
                move |data: &mut [f32], _| playing.lock().unwrap().fill(data, channels, rate),
                |error| eprintln!("Sound: {error}"),
                None,
            )
            .ok()?;
        stream.play().ok()?;
        Some(Sound { shared, _stream: stream })
    }

    /// Silenced, or heard again.
    pub fn mute(&self, muted: bool) {
        let mut shared = self.shared.lock().unwrap();
        if shared.muted && !muted {
            shared.faded = 0.0;
        }
        shared.muted = muted;
    }

    /// The piece at `station`, its own time `now`, seconds: the turns its
    /// drums `felt` since last told (which drum, when, how hard).
    pub fn tell(&self, station: usize, now: f32, felt: &[(usize, f32, f32)]) {
        let mut shared = self.shared.lock().unwrap();
        let offset = shared.seconds - now;
        let voice = &mut shared.voices[station];
        let offset = match voice.offset {
            Some(kept) if (kept - offset).abs() < RESYNC => kept + (offset - kept) * FOLLOW,
            _ => offset,
        };
        voice.offset = Some(offset);
        voice.pending.extend(felt.iter().map(|&(drum, at, hard)| (at + offset + LATENCY, drum, hard)));
    }

    /// Where each piece is from the visitor: how far away, and how far
    /// ahead of and to the right of where they look, each from -1 to 1.
    /// The piece heard most is brought up to how it is heard standing at
    /// it, the others as much, so that wherever the visitor is, what they
    /// are at or looking at is heard, over the rest.
    pub fn place(&self, places: &[(f32, f32, f32)]) {
        let heard = |&(distance, ahead, _): &(f32, f32, f32)| {
            let facing = BEHIND + (1.0 - BEHIND) * ((1.0 + ahead.clamp(-1.0, 1.0)) / 2.0).powi(4);
            facing / (1.0 + (distance / NEAR).powi(3))
        };
        let at = heard(&(AT, 1.0, 0.0));
        let most = places.iter().map(heard).fold(0.0, f32::max);
        let lift = (at / most.max(f32::EPSILON)).clamp(1.0, LIFT);
        let mut shared = self.shared.lock().unwrap();
        for (voice, place) in shared.voices.iter_mut().zip(places) {
            let (distance, _, right) = *place;
            let near = heard(place) * lift;
            let roomy = 1.0 / (1.0 + (distance / NEAR).powi(2));
            let angle = (right.clamp(-1.0, 1.0) + 1.0) * TAU / 8.0;
            voice.told = [near * angle.cos(), near * angle.sin(), WET * roomy];
        }
    }
}

impl Shared {
    /// The next samples, `channels` to a frame, the first two left and
    /// right.
    fn fill(&mut self, data: &mut [f32], channels: usize, rate: f32) {
        let dt = 1.0 / rate;
        let glide = dt / GLIDE;
        let (rise, fall) = (dt / DUCK_RISE, dt / DUCK_FALL);
        for frame in data.chunks_mut(channels) {
            self.seconds += dt;
            self.gate.lately -= self.gate.lately * dt / CROWD_MEMORY;
            self.gate.sounding = self.voices.iter().map(Voice::sounding).sum();
            self.gate.breath = self.breathing.breath(self.seconds);
            let (mut low, mut high, mut cracks, mut wet) = ([0.0; 2], [0.0; 2], [0.0; 2], 0.0);
            for voice in &mut self.voices {
                for (gain, told) in voice.gains.iter_mut().zip(voice.told) {
                    *gain += (told - *gain) * glide;
                }
                self.earth.shaken += voice.strike(self.seconds, &mut self.gate);
                let (deep, light, crack) = voice.sound(&self.room, dt);
                for side in 0..2 {
                    low[side] += deep * voice.gains[side];
                    high[side] += light * voice.gains[side];
                    cracks[side] += crack * voice.gains[side];
                }
                wet += (light + crack) * voice.gains[2];
            }
            let (reverb_left, reverb_right) = self.reverb.process(wet);
            // The earth is the room's, heard alike everywhere, and kept out
            // of the reverberation.
            let earth = self.earth.sound(&self.room, dt);
            let lows = (earth + (low[0] + low[1]) / 2.0).abs();
            self.ducking += (lows - self.ducking) * if lows > self.ducking { rise } else { fall };
            let ducked = 1.0 - DUCK * (self.ducking / DUCKED).min(1.0);
            self.faded = (self.faded + dt / FADE_IN).min(1.0);
            let master = if self.muted { 0.0 } else { MASTER * self.faded * self.faded * (3.0 - 2.0 * self.faded) };
            // A quake's crack is heard over its own rumble, not ducked.
            let out = [
                (low[0] + cracks[0] + earth + (high[0] + reverb_left) * ducked) * master,
                (low[1] + cracks[1] + earth + (high[1] + reverb_right) * ducked) * master,
            ]
            .map(f32::tanh);
            for (channel, sample) in frame.iter_mut().enumerate() {
                *sample = out[channel.min(1)];
            }
        }
    }
}

impl Voice {
    fn new(instrument: &'static Instrument, noise: u32) -> Voice {
        Voice {
            instrument,
            offset: None,
            pending: Vec::new(),
            told: [0.0; 3],
            gains: [0.0; 3],
            notes: Vec::new(),
            resting: 0.0,
            quiet: 0.0,
            now: 0.0,
            swings: [(f32::MIN, 1.0, 0.0); 3],
            lately: 0.0,
            swaying: 0.0,
            swayed: [0.0; 3],
            noise,
        }
    }

    /// The beats due by `now`, each a turn of its drum's swing, and perhaps
    /// a note: a jolt a quake; the second drum's turn its bell, the
    /// third's its small bell or a brushed cymbal, as often as the room,
    /// its `gate`, allows. How hard they were, all told, played or not.
    fn strike(&mut self, now: f32, gate: &mut Gate) -> f32 {
        self.now = now;
        if self.pending.iter().all(|&(at, ..)| at > now) {
            return 0.0;
        }
        let due: Vec<(usize, f32)> = self.pending.iter().filter(|&&(at, ..)| at <= now).map(|&(_, drum, hard)| (drum, hard)).collect();
        self.pending.retain(|&(at, ..)| at > now);
        let Instrument { quake, chime, level, .. } = *self.instrument;
        let shaken = due.iter().map(|&(_, hard)| hard).sum();
        for (drum, hard) in due {
            let seed = &mut self.noise;
            let (turned, _, _) = self.swings[drum.min(2)];
            let since = (now - turned).clamp(SWINGING.0, SWINGING.1);
            self.swings[drum.min(2)] = (now, since, hard);
            let jolt = hard >= JOLTING && hard >= JOLT * self.lately;
            self.lately += (hard - self.lately) * (since / JOLT_MEMORY).min(1.0);
            let (kind, loudness) = if jolt && now >= self.quiet {
                self.quiet = now + between(seed, QUIET);
                if hard >= BIG {
                    gate.cleared = now + CLEARED;
                }
                (Kind::Quake, quake)
            } else if drum == 0 {
                continue;
            } else {
                let chance = HIGH_CHANCE * gate.breath * hard / (1.0 + gate.lately / CROWD);
                if now < self.resting || now < gate.cleared || gate.sounding >= MOST_HIGHS || random(seed) > chance {
                    continue;
                }
                self.resting = now + between(seed, REST);
                gate.lately += 1.0;
                gate.sounding += 1;
                match drum {
                    1 => (Kind::Bell, chime),
                    _ if random(seed) < 0.5 => (Kind::Small, chime * 0.4),
                    _ => (Kind::Swell, chime * 0.5),
                }
            };
            self.notes.push(Note::new(kind, loudness * level * hard, seed));
        }
        shaken
    }

    /// How many of its light notes are still sounding.
    fn sounding(&self) -> usize {
        self.notes.iter().filter(|note| note.light() && note.gone.is_none() && note.age < HIGH_HOLD).count()
    }

    /// White noise, from -1 to 1.
    fn noise(&mut self) -> f32 {
        random(&mut self.noise) * 2.0 - 1.0
    }

    /// Its sounds sounding, `dt` on, the dead ones let go: its quakes' low
    /// sounds, its light notes, and its quakes' cracks.
    fn sound(&mut self, room: &Room, dt: f32) -> (f32, f32, f32) {
        let instrument = self.instrument;
        let noise = self.noise();
        let along = |hertz: f32| (TAU * hertz * dt).min(1.0);
        let (cracked, rumbled, rolled) = ((along(CRACKED.0), along(CRACKED.1)), (along(RUMBLED.0), along(RUMBLED.1)), along(ROLL));
        let (brushed_low, brushed_high) = ((TAU * BRUSHED.0 * dt).min(1.0), (TAU * BRUSHED.1 * dt).min(1.0));
        let loudest: f32 = PARTIALS.iter().map(|(_, loud, _)| loud).sum();
        let (mut low, mut high, mut cracks) = (0.0, 0.0, 0.0);
        // The deck swaying: each drum fastest half way between its turns.
        let swinging: f32 = self
            .swings
            .iter()
            .map(|&(turned, since, hard)| {
                let into = (self.now - turned) / since;
                if (0.0..1.0).contains(&into) { (hard * (std::f32::consts::PI * into).sin()).powi(2) } else { 0.0 }
            })
            .sum::<f32>()
            .sqrt();
        self.swaying += (swinging - self.swaying) * dt / SWAY_GLIDE;
        let swaying = self.swaying.min(1.5);
        let (lowest, highest) = (along(SWAYED.0), along(SWAYED.1 + (SWAYED.2 - SWAYED.1) * swaying.min(1.0)));
        let swayed = &mut self.swayed;
        swayed[0] += (noise - swayed[0]) * highest;
        swayed[1] += (swayed[0] - swayed[1]) * highest;
        swayed[2] += (swayed[1] - swayed[2]) * lowest;
        low += SWAY_LOUD * swaying * swaying.sqrt() * (swayed[1] - swayed[2]);
        for note in &mut self.notes {
            if note.wait > 0.0 {
                note.wait -= dt;
                continue;
            }
            if note.age == 0.0 {
                note.prepare(instrument, room, dt);
            }
            note.age += dt;
            let swelled = (note.age / note.attack.max(dt)).min(1.0);
            if swelled >= 1.0 {
                for (fade, rate) in note.fades.iter_mut().zip(note.rates) {
                    *fade *= rate;
                }
            }
            if let Some(gone) = &mut note.gone {
                *gone *= 1.0 - dt / STEAL;
            }
            let swell = swelled * swelled * (3.0 - 2.0 * swelled);
            let loud = note.loudness * note.gone.unwrap_or(1.0);
            let light = match note.kind {
                    // A crack and the ground snapping, crackling on a while;
                    // a thud falling in pitch, its overtones driven out of
                    // it; and a rumble of low noise swelling, rolling and
                    // dying away under them.
                    Kind::Quake => {
                        if note.age < CRACKLING && random(&mut note.seed) < CRACKLES / CRACKLING * dt {
                            note.fades[4] = note.fades[4].max(between(&mut note.seed, (0.2, 0.6)));
                        }
                        let [glide, swelling, rumbling, thudding, cracking, snapping] = note.fades;
                        let pitch = note.pitch * (1.0 + 1.5 * glide);
                        note.phases[0] = (note.phases[0] + TAU * pitch * dt) % TAU;
                        let filters = &mut note.filters;
                        filters[0] += (noise - filters[0]) * rumbled.1;
                        filters[1] += (filters[0] - filters[1]) * rumbled.1;
                        filters[2] += (filters[1] - filters[2]) * rumbled.0;
                        filters[3] += (noise - filters[3]) * rolled;
                        filters[4] += (filters[3] - filters[4]) * rolled;
                        filters[5] += (noise - filters[5]) * cracked.1;
                        filters[6] += (filters[5] - filters[6]) * cracked.0;
                        let rolling = (1.0 + ROLL_DEPTH * (40.0 * filters[4]).clamp(-1.0, 1.0)).max(0.0);
                        let rumble = RUMBLE_LOUD * (filters[1] - filters[2]) * (1.0 - swelling) * rumbling * rolling;
                        let thud = (2.0 * note.phases[0].sin()).tanh() * THUD_LOUD * thudding;
                        let mut snap = 0.0;
                        for (index, (turning, (cos, sin))) in note.turning.iter_mut().zip(note.turns).take(SNAPS.len()).enumerate() {
                            let (re, im) = *turning;
                            *turning = (re * cos - im * sin, re * sin + im * cos);
                            snap += turning.1 / (1.0 + index as f32);
                        }
                        let crack = CRACK_LOUD * (filters[5] - filters[6]) * cracking + SNAP_LOUD * snap * snapping;
                        low += loud * (rumble + thud);
                        cracks += loud * crack;
                        0.0
                    }
                    // Its partials, struck together, the higher dying sooner;
                    // the small bell an octave up, ringing half as long.
                    Kind::Bell | Kind::Small => {
                        let mut struck = 0.0;
                        for (((turning, (cos, sin)), fade), &(_, loud, _)) in note.turning.iter_mut().zip(note.turns).zip(note.fades).zip(&PARTIALS) {
                            let (re, im) = *turning;
                            *turning = (re * cos - im * sin, re * sin + im * cos);
                            struck += loud * turning.1 * fade;
                        }
                        swell * struck / loudest
                    }
                    // Noise high in the air, swelling and dying away.
                    Kind::Swell => {
                        note.filters[0] += (noise - note.filters[0]) * brushed_high;
                        note.filters[1] += (note.filters[0] - note.filters[1]) * brushed_low;
                        swell * note.fades[0] * (note.filters[0] - note.filters[1])
                    }
                };
            high += loud * light;
        }
        // Each let go once too quiet to hear; if there are too many, the
        // oldest fade away.
        self.notes.retain(|note| note.wait > 0.0 || note.left() > SILENT);
        let mut over = self.notes.iter().filter(|note| note.gone.is_none()).count().saturating_sub(MOST_NOTES);
        for note in &mut self.notes {
            if over > 0 && note.gone.is_none() {
                note.gone = Some(1.0);
                over -= 1;
            }
        }
        (low, high, cracks)
    }
}

/// How long the earth remembers the drums' turns, seconds, and how quickly
/// it follows them, seconds.
const EARTH_MEMORY: f32 = 6.0;
const EARTH_GLIDE: f32 = 2.0;
/// The drums turning this hard a second, all told, in the whole room (all
/// five playing turn about 18), and
/// the earth is fully awake; with none, it still hums at `EARTH_FLOOR`.
const EARTH_BUSY: f32 = 25.0;
const EARTH_FLOOR: f32 = 0.25;
/// How loud the earth is, fully awake, and how hard it is driven into its
/// saturation, which gives it overtones that small speakers can play.
const EARTH: f32 = 0.35;
const EARTH_DRIVE: f32 = 1.5;
/// Its hum: D1 and A1, each with a twin a little off, so that they beat
/// slowly; hertz above or below the note, and how loud.
const HUM: [(usize, f32, f32); 4] = [(0, 0.0, 0.25), (0, 0.2, 0.25), (3, 0.0, 0.15), (3, -0.15, 0.15)];
/// Its rumble: noise between these, hertz, deep but not so deep that
/// nothing could play it; and how much it is raised to be heard.
const RUMBLE: (f32, f32) = (25.0, 70.0);
const RUMBLING: f32 = 6.0;

/// The room's earth, always there: a hum on its root and fifth, beating
/// slowly, and a deep rumble of noise; quiet while the tables are still,
/// waking and rumbling more the harder their drums turn, all of them.
struct Earth {
    /// How hard the drums turned since the last sample, and over the last
    /// `EARTH_MEMORY` seconds.
    shaken: f32,
    remembered: f32,
    awake: f32,
    hum: [(f32, f32); 4],
    turns: Option<[(f32, f32); 4]>,
    filters: [f32; 3],
    noise: u32,
}

impl Earth {
    fn new(noise: u32) -> Earth {
        Earth { shaken: 0.0, remembered: 0.0, awake: EARTH_FLOOR, hum: [(1.0, 0.0); 4], turns: None, filters: [0.0; 3], noise }
    }

    fn sound(&mut self, room: &Room, dt: f32) -> f32 {
        let turns = *self.turns.get_or_insert_with(|| {
            HUM.map(|(degree, off, _)| {
                let (sin, cos) = (TAU * (room.pitch(degree) + off) * dt).sin_cos();
                (cos, sin)
            })
        });
        self.remembered += self.shaken - self.remembered * dt / EARTH_MEMORY;
        self.shaken = 0.0;
        let waking = EARTH_FLOOR + (1.0 - EARTH_FLOOR) * (self.remembered / EARTH_MEMORY / EARTH_BUSY).min(1.0);
        self.awake += (waking - self.awake) * dt / EARTH_GLIDE;
        let mut hum = 0.0;
        for ((turning, (cos, sin)), &(_, _, loud)) in self.hum.iter_mut().zip(turns).zip(&HUM) {
            let (re, im) = *turning;
            let (re, im) = (re * cos - im * sin, re * sin + im * cos);
            // Kept on the circle, so it neither grows nor dies.
            let keep = 1.5 - 0.5 * (re * re + im * im);
            *turning = (re * keep, im * keep);
            hum += loud * turning.1;
        }
        let white = random(&mut self.noise) * 2.0 - 1.0;
        let (lowest, deepest) = (TAU * RUMBLE.0 * dt, TAU * RUMBLE.1 * dt);
        self.filters[0] += (white - self.filters[0]) * deepest;
        self.filters[1] += (self.filters[0] - self.filters[1]) * deepest;
        self.filters[2] += (self.filters[1] - self.filters[2]) * lowest;
        // The rumble grows faster than the hum as the earth wakes.
        let rumble = (self.filters[1] - self.filters[2]) * RUMBLING * self.awake;
        (EARTH_DRIVE * self.awake * (hum + rumble)).tanh() / EARTH_DRIVE * EARTH
    }
}

/// The room's reverberation: how long it rings, seconds, until a
/// thousandth as loud; how long before the first of it, seconds; and below
/// what it is not sent, hertz, so the deep notes stay clear.
const RINGING: f32 = 1.8;
const PRE_DELAY: f32 = 0.025;
const SENT_ABOVE: f32 = 150.0;
/// Its eight paths round the room, seconds, none a multiple of another.
const PATHS: [f32; 8] = [0.0297, 0.0371, 0.0411, 0.0437, 0.0533, 0.0599, 0.0677, 0.0793];
/// How much of the highs each pass round the room takes, so that they die
/// within a second while the middle rings on, darkening.
const DAMPING: f32 = 0.2;
/// How loud it is.
const REVERBERANT: f32 = 0.3;

/// One shared room: eight paths of sound, mixed into each other at every
/// pass (a feedback delay network), each losing as much a second, so the
/// whole rings `RINGING` seconds; heard after `PRE_DELAY`, the highs dying
/// sooner, left and right each a different mixture of the paths.
struct Reverb {
    waiting: Vec<f32>,
    waited: usize,
    paths: [Vec<f32>; 8],
    at: [usize; 8],
    losses: [f32; 8],
    damped: [f32; 8],
    sending: f32,
    below: f32,
}

impl Reverb {
    fn new(rate: f32) -> Reverb {
        Reverb {
            waiting: vec![0.0; (PRE_DELAY * rate) as usize],
            waited: 0,
            paths: PATHS.map(|seconds| vec![0.0; (seconds * rate) as usize]),
            at: [0; 8],
            losses: PATHS.map(|seconds| 10f32.powf(-3.0 * seconds / RINGING)),
            damped: [0.0; 8],
            sending: 0.0,
            below: (-TAU * SENT_ABOVE / rate).exp(),
        }
    }

    fn process(&mut self, input: f32) -> (f32, f32) {
        // Only what is above `SENT_ABOVE` goes in, `PRE_DELAY` later.
        self.sending = self.sending * self.below + input * (1.0 - self.below);
        let sent = std::mem::replace(&mut self.waiting[self.waited], input - self.sending);
        self.waited = (self.waited + 1) % self.waiting.len();
        let mut out = [0.0; 8];
        for (index, path) in self.paths.iter().enumerate() {
            let heard = path[self.at[index]];
            self.damped[index] = heard * (1.0 - DAMPING) + self.damped[index] * DAMPING;
            out[index] = self.damped[index] * self.losses[index];
        }
        let (left, right) = (
            out[0] - out[1] + out[2] - out[3] + out[4] - out[5] + out[6] - out[7],
            out[0] + out[1] - out[2] - out[3] + out[4] + out[5] - out[6] - out[7],
        );
        // Mixed into each other by a Hadamard matrix, losing nothing.
        let mut mixed = out;
        let mut width = 1;
        while width < 8 {
            for start in (0..8).step_by(2 * width) {
                for index in start..start + width {
                    let (a, b) = (mixed[index], mixed[index + width]);
                    (mixed[index], mixed[index + width]) = (a + b, a - b);
                }
            }
            width *= 2;
        }
        let scale = 1.0 / 8f32.sqrt();
        for (index, path) in self.paths.iter_mut().enumerate() {
            let sign = if index % 2 == 0 { 1.0 } else { -1.0 };
            path[self.at[index]] = mixed[index] * scale + sent * sign;
            self.at[index] = (self.at[index] + 1) % path.len();
        }
        (left * REVERBERANT, right * REVERBERANT)
    }
}

/// How loud the piece at `station` sounds playing the beats its drums
/// `felt` (which drum, when, seconds, how hard), heard alone and dry, as
/// the ear hears it (A-weighted): the root mean square of all of it, of its
/// quakes alone, and of its bells alone, and of all of it unweighted.
#[cfg(test)]
pub fn loudness(station: usize, felt: &[(usize, f32, f32)]) -> (f32, f32, f32, f32) {
    const RATE: f32 = 44100.0;
    let instrument = &INSTRUMENTS[station];
    let leaked = |quakes: f32, bells: f32| -> &'static Instrument {
        Box::leak(Box::new(Instrument { quake: instrument.quake * quakes, chime: instrument.chime * bells, ..*instrument }))
    };
    let room = Room::new();
    let heard = |instrument: &'static Instrument| {
        let mut voice = Voice::new(instrument, 0x9E37_79B9);
        voice.pending = felt.iter().map(|&(drum, at, hard)| (at, drum, hard)).collect();
        let (first, last) = felt.iter().fold((f32::MAX, f32::MIN), |(first, last), &(_, at, _)| (first.min(at), last.max(at)));
        let (mut sum, mut plain, mut samples) = (0.0f64, 0.0f64, 0usize);
        let mut ear = Ear::new(RATE);
        let (mut now, mut gate) = (first, Gate::new());
        while now < last + 1.0 {
            now += 1.0 / RATE;
            gate.lately -= gate.lately / RATE / CROWD_MEMORY;
            gate.sounding = voice.sounding();
            voice.strike(now, &mut gate);
            let (low, high, cracks) = voice.sound(&room, 1.0 / RATE);
            let sample = low + high + cracks;
            let heard = ear.hear(sample);
            (sum, plain, samples) = (sum + (heard * heard) as f64, plain + (sample * sample) as f64, samples + 1);
        }
        let rms = |sum: f64| (sum / samples.max(1) as f64).sqrt() as f32;
        (rms(sum), rms(plain))
    };
    let (all, plain) = heard(leaked(1.0, 1.0));
    (all, heard(leaked(1.0, 0.0)).0, heard(leaked(0.0, 1.0)).0, plain)
}

/// The ear's weighting of loudness by pitch (A-weighting): much less for
/// the lowest notes and drums, a little less for the very highest, one at
/// a thousand hertz; as six one-pole filters.
#[cfg(test)]
struct Ear {
    rate: f32,
    stages: Vec<(bool, f32, f32, f32)>,
    gain: f32,
}

#[cfg(test)]
impl Ear {
    fn new(rate: f32) -> Ear {
        let stage = |high: bool, hertz: f32| (high, hertz, 0.0, 0.0);
        let stages = vec![stage(true, 20.6), stage(true, 20.6), stage(true, 107.7), stage(true, 737.9), stage(false, 12194.0), stage(false, 12194.0)];
        let mut ear = Ear { rate, stages, gain: 1.0 };
        let samples = rate as usize;
        let tone: Vec<f32> = (0..samples).map(|i| (TAU * 1000.0 * i as f32 / rate).sin()).collect();
        let heard: f32 = tone.iter().map(|&sample| ear.hear(sample)).skip(samples / 2).map(|sample| sample * sample).sum();
        let sent: f32 = tone.iter().skip(samples / 2).map(|sample| sample * sample).sum();
        ear = Ear { gain: (sent / heard).sqrt(), ..Ear::new_plain(rate) };
        ear
    }

    fn new_plain(rate: f32) -> Ear {
        let stage = |high: bool, hertz: f32| (high, hertz, 0.0, 0.0);
        Ear { rate, stages: vec![stage(true, 20.6), stage(true, 20.6), stage(true, 107.7), stage(true, 737.9), stage(false, 12194.0), stage(false, 12194.0)], gain: 1.0 }
    }

    fn hear(&mut self, sample: f32) -> f32 {
        let dt = 1.0 / self.rate;
        let mut signal = sample;
        for (high, hertz, last_in, last_out) in &mut self.stages {
            let rc = 1.0 / (TAU * *hertz);
            let out = if *high { rc / (rc + dt) * (*last_out + signal - *last_in) } else { *last_out + dt / (rc + dt) * (signal - *last_out) };
            (*last_in, *last_out) = (signal, out);
            signal = out;
        }
        signal * self.gain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The earth's loudness, root mean square, over `seconds` at 48 kHz,
    /// the drums turning `busy` hard a second.
    fn earth(busy: f32, seconds: f32) -> f32 {
        let (rate, mut earth, room) = (48000.0, Earth::new(0x2545_F491), Room::new());
        let samples = (seconds * rate) as usize;
        let mut sum = 0.0f64;
        for sample in 0..samples {
            if sample % (rate as usize / 10) == 0 {
                earth.shaken += busy / 10.0;
            }
            let heard = earth.sound(&room, 1.0 / rate);
            if sample > samples / 2 {
                sum += (heard * heard) as f64;
            }
        }
        (sum / (samples / 2) as f64).sqrt() as f32
    }

    /// The earth hums quietly with the tables still, and wakes, rumbling,
    /// as their drums turn, never past full.
    #[test]
    fn the_earth_wakes_with_the_drums() {
        let (still, awake) = (earth(0.0, 20.0), earth(EARTH_BUSY * 2.0, 20.0));
        eprintln!("earth still {still:.4}, awake {awake:.4}");
        assert!(still > 0.01 && awake > 2.5 * still && awake < EARTH, "{still} {awake}");
    }

    /// All five tables playing their preludes for two minutes, heard as
    /// the room hears them: the light notes are few and the quakes fewer,
    /// never more than `MOST_HIGHS` light notes at once, and the room
    /// resting twice, as it breathes.
    #[test]
    fn the_room_plays_sparsely() {
        const SECONDS: f32 = 120.0;
        let rate = 48000.0;
        let mut room = Shared {
            voices: INSTRUMENTS.iter().enumerate().map(|(index, instrument)| Voice::new(instrument, 0x9E37_79B9 ^ (index as u32 + 1))).collect(),
            seconds: 0.0,
            room: Room::new(),
            earth: Earth::new(0x2545_F491),
            gate: Gate::new(),
            breathing: Breathing::new(0x6C07_8965),
            reverb: Reverb::new(rate),
            ducking: 0.0,
            muted: false,
            faded: 0.0,
        };
        for (station, voice) in room.voices.iter_mut().enumerate() {
            let mut prelude = crate::gallery::Prelude::new(station);
            prelude.play(SECONDS);
            voice.pending = prelude.felt.iter().map(|&(drum, at, hard)| (at, drum, hard)).collect();
        }
        let (mut struck, mut most, mut rested) = ([[0usize; 4]; 5], 0, 0.0);
        let dt = 1.0 / rate;
        let started = std::time::Instant::now();
        while room.seconds < SECONDS {
            room.seconds += dt;
            room.gate.lately -= room.gate.lately * dt / CROWD_MEMORY;
            room.gate.sounding = room.voices.iter().map(Voice::sounding).sum();
            room.gate.breath = room.breathing.breath(room.seconds);
            if room.gate.breath == 0.0 {
                rested += dt;
            }
            most = most.max(room.gate.sounding);
            for (index, voice) in room.voices.iter_mut().enumerate() {
                let before = voice.notes.len();
                voice.strike(room.seconds, &mut room.gate);
                for note in &voice.notes[before..] {
                    struck[index][note.kind as usize] += 1;
                }
                voice.sound(&room.room, dt);
            }
        }
        let took = started.elapsed().as_secs_f32();
        for (index, counts) in struck.iter().enumerate() {
            eprintln!("piece {index}: quakes {} bells {} small {} swells {}", counts[0], counts[1], counts[2], counts[3]);
        }
        let lights: usize = struck.iter().map(|counts| counts[1] + counts[2] + counts[3]).sum();
        let quakes: usize = struck.iter().map(|counts| counts[0]).sum();
        eprintln!("{lights} light notes, {quakes} quakes in {SECONDS} s, at most {most} at once, resting {rested:.1} s; {took:.2} s to synthesise");
        assert!(most <= MOST_HIGHS);
        assert!(rested >= 2.0 * REST_BREATH.0, "rested {rested} s");
        assert!((20..=150).contains(&lights), "{lights} light notes in two minutes");
        assert!(quakes <= lights, "{quakes} quakes");
    }

    /// The room's reverberation, fed noise for a second and then nothing:
    /// how loud it is fed steadily, and how long it rings, from how quickly
    /// it dies from a tenth of a second after the noise stops to two
    /// seconds after.
    #[test]
    fn the_room_rings_briefly() {
        let rate = 48000.0;
        let (mut reverb, mut seed) = (Reverb::new(rate), 7u32);
        let level = |reverb: &mut Reverb, seconds: f32, fed: bool, seed: &mut u32| {
            let (mut fed_sum, mut heard) = (0.0f64, 0.0f64);
            for _ in 0..(seconds * rate) as usize {
                let input = if fed { random(seed) * 2.0 - 1.0 } else { 0.0 };
                let (left, right) = reverb.process(input);
                fed_sum += (input * input) as f64;
                heard += ((left * left + right * right) / 2.0) as f64;
            }
            (fed_sum, heard)
        };
        let _ = level(&mut reverb, 6.0, true, &mut seed);
        let (fed, heard) = level(&mut reverb, 2.0, true, &mut seed);
        let gain = (heard / fed).sqrt();
        let _ = level(&mut reverb, 0.1, false, &mut seed);
        let early = level(&mut reverb, 0.2, false, &mut seed).1;
        let _ = level(&mut reverb, 1.7, false, &mut seed);
        let late = level(&mut reverb, 0.2, false, &mut seed).1;
        let decibels_a_second = 10.0 * (early / late).log10() as f32 / 1.9;
        let ringing = 60.0 / decibels_a_second;
        eprintln!("reverberation: steady gain {gain:.3}, rings {ringing:.2} s");
        assert!((1.0..=2.0).contains(&ringing), "{ringing}");
    }

    /// Every note of the room is in its scale: D1, A1, D6 and B6.
    #[test]
    fn the_room_is_in_tune() {
        let room = Room::new();
        for (degree, hertz) in [(0, 36.71), (3, 55.0), (25, 1174.66), (29, 1975.53)] {
            assert!((room.pitch(degree) - hertz).abs() < 0.05 * hertz / 100.0 + 0.01, "{degree}: {}", room.pitch(degree));
        }
    }
}
