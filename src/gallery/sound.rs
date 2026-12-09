//! The gallery's sound: each piece its own quakes and bell, played by its
//! table's drums as the Autoquake drives them (`beat.rs`): accompaniment
//! for the platform, not for how the piece answers it. No melodies: each
//! time the first drum turns round is an earthquake, a deep thud with a
//! rumble under it; the second's, the piece's bell struck; the third's, a
//! small bell an octave above it.
//! Each piece is heard by its own platform, from where it stands, fading
//! quickly as the visitor walks away, and loudest when looked at. Synthesised as it plays, on its own
//! thread, each beat a moment after it is felt, so that all keep their time.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};

/// How a piece sounds. Its quakes: a thud falling to `thud` hertz, and
/// under it a rumble dying away over `rumble` seconds, `quake` loud. Its
/// bell: struck at `bell` hertz, ringing `ring` seconds, `chime` loud. And
/// how loud the whole piece is, to balance the pieces (`level`).
struct Instrument {
    thud: f32,
    rumble: f32,
    quake: f32,
    bell: f32,
    ring: f32,
    chime: f32,
    level: f32,
}

/// The gallery's pieces in turn, each bell its own pitch, from a scale
/// that doesn't clash (D, E, G, A, B): Open Claw, Headless Hug the deepest
/// quakes and lowest bell, Water Strider, Halo by Crane ringing longest,
/// Swagger short rumbles and the highest bell.
const INSTRUMENTS: [Instrument; crate::gallery::PIECES] = [
    Instrument { thud: 48.0, rumble: 0.6, quake: 1.0, bell: 1318.5, ring: 0.7, chime: 0.5, level: 1.0 },
    Instrument { thud: 36.0, rumble: 0.9, quake: 1.0, bell: 1174.7, ring: 0.8, chime: 0.5, level: 1.0 },
    Instrument { thud: 56.0, rumble: 0.5, quake: 0.8, bell: 1568.0, ring: 0.6, chime: 0.5, level: 1.0 },
    Instrument { thud: 44.0, rumble: 0.7, quake: 0.8, bell: 1760.0, ring: 0.9, chime: 0.5, level: 1.0 },
    Instrument { thud: 62.0, rumble: 0.4, quake: 1.0, bell: 1975.5, ring: 0.6, chime: 0.5, level: 1.0 },
];

/// A light bell's partials: each as a ratio to its pitch, how loud, and
/// how long it rings as a share of the bell's ringing; a small struck bar,
/// none below its pitch, so it is light, not a gong.
const PARTIALS: [(f32, f32, f32); 4] = [(1.0, 1.0, 1.0), (2.76, 0.5, 0.6), (5.4, 0.25, 0.4), (8.93, 0.12, 0.25)];
/// The rumble is only what is below this, hertz.
const DEEP: f32 = 70.0;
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
const LIFT: f32 = 12.0;
/// How much of a piece goes into the reverberation beside it; the room's
/// reverberation falls off more slowly, so far pieces are heard mostly in it.
const WET: f32 = 0.3;
/// A note quieter than this is let go; and a piece sounds at most this
/// many at once.
const SILENT: f32 = 0.003;
const MOST_NOTES: usize = 16;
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

#[derive(Clone, Copy)]
enum Kind {
    Quake,
    Bell,
    Small,
}

/// A sound sounding: what it is, how long since struck, how loud, and its
/// phases: a quake's thud, or a bell's partials; and a quake's rumble's
/// two filters.
struct Note {
    kind: Kind,
    age: f32,
    loudness: f32,
    phases: [f32; 4],
    filters: [f32; 2],
    /// Its envelopes, each dying away by its rate a sample: a quake's
    /// glide, swell, rumble and thud, or a bell's partials. And a bell's
    /// partials as they turn, and how far each turns a sample, so that a
    /// sample needs no sines or exponentials.
    fades: [f32; 4],
    rates: [f32; 4],
    turning: [(f32, f32); 4],
    turns: [(f32, f32); 4],
}

impl Note {
    fn new(kind: Kind, loudness: f32) -> Note {
        Note { kind, age: 0.0, loudness, phases: [0.0; 4], filters: [0.0; 2], fades: [1.0; 4], rates: [1.0; 4], turning: [(1.0, 0.0); 4], turns: [(1.0, 0.0); 4] }
    }

    /// Its envelopes' and partials' steps for samples `dt` apart.
    fn prepare(&mut self, instrument: &Instrument, dt: f32) {
        let Instrument { rumble, bell, ring, .. } = *instrument;
        let dying = |seconds: f32| (-dt / seconds).exp();
        match self.kind {
            Kind::Quake => self.rates = [dying(0.05), dying(0.04), dying(rumble), dying(0.25)],
            Kind::Bell | Kind::Small => {
                let (pitch, ringing) = if matches!(self.kind, Kind::Small) { (2.0 * bell, ring / 2.0) } else { (bell, ring) };
                for (index, &(ratio, _, share)) in PARTIALS.iter().enumerate() {
                    self.rates[index] = dying(ringing * share);
                    let (sin, cos) = (TAU * pitch * ratio * dt).sin_cos();
                    self.turns[index] = (cos, sin);
                }
            }
        }
    }

    /// How loud it still is: its longest envelope.
    fn left(&self) -> f32 {
        self.loudness * if matches!(self.kind, Kind::Quake) { self.fades[2] } else { self.fades[0] }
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
    noise: u32,
}

/// What the main loop and the sound's own thread share.
struct Shared {
    voices: Vec<Voice>,
    seconds: f32,
    reverb: Reverb,
    /// Silenced: playing on, but not heard.
    muted: bool,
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
        let shared = Arc::new(Mutex::new(Shared { voices, seconds: 0.0, reverb: Reverb::new(rate), muted: false }));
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
        self.shared.lock().unwrap().muted = muted;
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
        for frame in data.chunks_mut(channels) {
            self.seconds += dt;
            let (mut left, mut right, mut wet) = (0.0, 0.0, 0.0);
            for voice in &mut self.voices {
                for (gain, told) in voice.gains.iter_mut().zip(voice.told) {
                    *gain += (told - *gain) * glide;
                }
                voice.strike(self.seconds);
                let sound = voice.sound(dt);
                left += sound * voice.gains[0];
                right += sound * voice.gains[1];
                wet += sound * voice.gains[2];
            }
            let (reverb_left, reverb_right) = self.reverb.process(wet);
            let master = if self.muted { 0.0 } else { MASTER };
            let out = [(left + reverb_left) * master, (right + reverb_right) * master].map(f32::tanh);
            for (channel, sample) in frame.iter_mut().enumerate() {
                *sample = out[channel.min(1)];
            }
        }
    }
}

impl Voice {
    fn new(instrument: &'static Instrument, noise: u32) -> Voice {
        Voice { instrument, offset: None, pending: Vec::new(), told: [0.0; 3], gains: [0.0; 3], notes: Vec::new(), noise }
    }

    /// Striking each beat due by `now`: the first drum's a quake, the
    /// second's its bell, the third's its small bell.
    fn strike(&mut self, now: f32) {
        if self.pending.iter().all(|&(at, ..)| at > now) {
            return;
        }
        let due: Vec<(usize, f32)> = self.pending.iter().filter(|&&(at, ..)| at <= now).map(|&(_, drum, hard)| (drum, hard)).collect();
        self.pending.retain(|&(at, ..)| at > now);
        let Instrument { quake, chime, level, .. } = *self.instrument;
        for (drum, hard) in due {
            let (kind, loudness) = match drum {
                0 => (Kind::Quake, quake),
                1 => (Kind::Bell, chime),
                _ => (Kind::Small, chime * 0.4),
            };
            self.notes.push(Note::new(kind, loudness * level * hard));
        }
    }

    /// White noise, from -1 to 1.
    fn noise(&mut self) -> f32 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        self.noise as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    /// Its sounds sounding, `dt` on, the dead ones let go.
    fn sound(&mut self, dt: f32) -> f32 {
        let instrument = self.instrument;
        let noise = self.noise();
        let deep = TAU * DEEP * dt;
        let loudest: f32 = PARTIALS.iter().map(|(_, loud, _)| loud).sum();
        let mut sum = 0.0;
        for note in &mut self.notes {
            if note.age == 0.0 {
                note.prepare(instrument, dt);
            }
            note.age += dt;
            for (fade, rate) in note.fades.iter_mut().zip(note.rates) {
                *fade *= rate;
            }
            sum += note.loudness
                * match note.kind {
                    // A thud falling in pitch, and a rumble of deep noise
                    // swelling and dying away under it.
                    Kind::Quake => {
                        let [glide, swelling, rumbling, thudding] = note.fades;
                        let pitch = instrument.thud * (1.0 + 1.5 * glide);
                        note.phases[0] = (note.phases[0] + TAU * pitch * dt) % TAU;
                        note.filters[0] += (noise - note.filters[0]) * deep;
                        note.filters[1] += (note.filters[0] - note.filters[1]) * deep;
                        let swell = (1.0 - swelling) * rumbling;
                        0.8 * note.phases[0].sin() * thudding + 12.0 * note.filters[1] * swell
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
                        (note.age / 0.001).min(1.0) * struck / loudest
                    }
                };
        }
        // Each let go once too quiet to hear, the oldest first if there are
        // too many.
        self.notes.retain(|note| note.left() > SILENT);
        let over = self.notes.len().saturating_sub(MOST_NOTES);
        self.notes.drain(..over);
        sum
    }
}

/// A plain reverberation: four damped combs and two all-passes either
/// side, of slightly different lengths, so it is wide.
struct Reverb {
    sides: [([Comb; 4], [AllPass; 2]); 2],
}

impl Reverb {
    fn new(rate: f32) -> Reverb {
        let scaled = |samples: usize| (samples as f32 * rate / 44100.0) as usize;
        let side = |spread: usize| {
            (
                [1557, 1617, 1491, 1422].map(|length| Comb::new(scaled(length + spread))),
                [556, 441].map(|length| AllPass::new(scaled(length + spread))),
            )
        };
        Reverb { sides: [side(0), side(23)] }
    }

    fn process(&mut self, input: f32) -> (f32, f32) {
        let [left, right] = self.sides.each_mut().map(|(combs, passes)| {
            let mut out: f32 = combs.iter_mut().map(|comb| comb.process(input)).sum::<f32>() * 0.25;
            for pass in passes.iter_mut() {
                out = pass.process(out);
            }
            out
        });
        (left, right)
    }
}

struct Comb {
    buffer: Vec<f32>,
    index: usize,
    damped: f32,
}

impl Comb {
    const FEEDBACK: f32 = 0.86;
    const DAMPING: f32 = 0.3;

    fn new(length: usize) -> Comb {
        Comb { buffer: vec![0.0; length.max(1)], index: 0, damped: 0.0 }
    }

    fn process(&mut self, input: f32) -> f32 {
        let out = self.buffer[self.index];
        self.damped = out * (1.0 - Self::DAMPING) + self.damped * Self::DAMPING;
        self.buffer[self.index] = input + self.damped * Self::FEEDBACK;
        self.index = (self.index + 1) % self.buffer.len();
        out
    }
}

struct AllPass {
    buffer: Vec<f32>,
    index: usize,
}

impl AllPass {
    fn new(length: usize) -> AllPass {
        AllPass { buffer: vec![0.0; length.max(1)], index: 0 }
    }

    fn process(&mut self, input: f32) -> f32 {
        let delayed = self.buffer[self.index];
        let out = delayed - input;
        self.buffer[self.index] = input + delayed * 0.5;
        self.index = (self.index + 1) % self.buffer.len();
        out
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
    let heard = |instrument: &'static Instrument| {
        let mut voice = Voice::new(instrument, 0x9E37_79B9);
        voice.pending = felt.iter().map(|&(drum, at, hard)| (at, drum, hard)).collect();
        let (first, last) = felt.iter().fold((f32::MAX, f32::MIN), |(first, last), &(_, at, _)| (first.min(at), last.max(at)));
        let (mut sum, mut plain, mut samples) = (0.0f64, 0.0f64, 0usize);
        let mut ear = Ear::new(RATE);
        let mut now = first;
        while now < last + 1.0 {
            now += 1.0 / RATE;
            voice.strike(now);
            let sample = voice.sound(1.0 / RATE);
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
