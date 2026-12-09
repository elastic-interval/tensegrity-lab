//! The gallery's tests and the ignored tools that look into it: what each
//! piece's Autoquake hears and finds, and how loud its drums' music is.

use super::*;

/// The piece at `station` built at Medium, as tall and as tight as it
/// says, on its table.
fn medium(station: &Station) -> (Fabric, Physics) {
    medium_made(station, station.taller, station.pretension)
}

/// The piece at `station` built at Medium, `taller` than Medium, keeping
/// `pretension` of its Medium pretension.
fn medium_made(station: &Station, taller: f32, pretension: f32) -> (Fabric, Physics) {
    let mut executor = FabricPlanExecutor::new(medium_plan(station, taller, pretension));
    while !executor.is_complete() {
        let _ = executor.iterate();
    }
    let physics = Physics { surface: executor.physics.surface, ..VIEWING };
    (executor.fabric, physics)
}

/// Each gallery piece's Autoquake, hearing only its accelerometers, kicks
/// the deck each way and listens to the piece ring down: the swings it
/// hears are the piece's own (`Station::resonances`, found by watching
/// every joint, `ring_down_gallery_pieces`), each as near one it heard as its listening can tell,
/// one cycle in all the time it listens to a kick. A swing ringing
/// fewer than `CYCLES` times in that time can't be told, and isn't
/// asked for.
#[test]
fn autoquakes_hear_their_pieces_swing() {
    use crate::fabric::autoquake::{Autoquake, Autoquaking, LISTENING};
    const CYCLES: f32 = 10.0;
    let probe: Option<FabricName> = std::env::var("PROBE").ok().and_then(|name| name.parse().ok());
    let stations: Vec<&Station> = STATIONS.iter().filter(|station| probe.is_none_or(|probe| probe == station.name)).collect();
    let heard: Vec<(&Station, Vec<f32>)> = std::thread::scope(|scope| {
        let runs: Vec<_> = stations
            .iter()
            .map(|&station| {
                scope.spawn(move || {
                    let (mut fabric, physics) = medium(station);
                    let sensors: Vec<Accelerometer> = station.accelerometers.iter().filter_map(|(alpha, omega)| Accelerometer::on(&fabric, alpha, omega)).collect();
                    assert_eq!(sensors.len(), station.accelerometers.len(), "{}: every sensor on its strut", station.name);
                    let now = fabric.age.as_duration().as_secs_f32();
                    fabric.quake.as_mut().unwrap().autoquake = Some(Autoquaking::new(Autoquake::new(), sensors, now));
                    let listening = |fabric: &Fabric| !fabric.quake.as_ref().unwrap().autoquake.as_ref().unwrap().autoquake.listened();
                    let limit = 80 * Age::iterations_per_second() as usize;
                    for _ in 0..limit {
                        if !listening(&fabric) {
                            break;
                        }
                        fabric.iterate(&physics);
                    }
                    assert!(!listening(&fabric), "{}: it listened to every kick", station.name);
                    (station, fabric.quake.as_ref().unwrap().autoquake.as_ref().unwrap().autoquake.swings(10))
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

/// Each gallery piece's own swings on its table (`PROBE` names one), for
/// `Station::resonances`: its Autoquake kicks the deck side, fore and
/// twisting, and every joint is watched against the deck while the piece
/// rings down after each; the strongest swings after any kick, slowest
/// first, those nearer than a listening can tell apart taken as one, each
/// with how strong it rang, against the strongest after its kick.
#[test]
#[ignore]
fn ring_down_gallery_pieces() {
    use crate::fabric::autoquake::{amplitude, peaks, Autoquake, Autoquaking, BINS, LOWEST, STEP};
    const READING: usize = 100;
    const MOST: usize = 5;
    let probe: Option<FabricName> = std::env::var("PROBE").ok().and_then(|name| name.parse().ok());
    let stations: Vec<&Station> = STATIONS.iter().filter(|station| probe.is_none_or(|probe| probe == station.name)).collect();
    let reports: Vec<String> = std::thread::scope(|scope| {
        let runs: Vec<_> = stations
            .iter()
            .map(|&station| {
                scope.spawn(move || {
                    let (mut fabric, physics) = medium(station);
                    let sensors: Vec<Accelerometer> = station.accelerometers.iter().filter_map(|(alpha, omega)| Accelerometer::on(&fabric, alpha, omega)).collect();
                    let rest: Vec<Vec3> = fabric.joints.values().map(|joint| joint.location).collect();
                    let now = fabric.age.as_duration().as_secs_f32();
                    fabric.quake.as_mut().unwrap().start(Autoquaking::new(Autoquake::new(), sensors, now));
                    let listening = |fabric: &Fabric| !fabric.quake.as_ref().unwrap().autoquake.as_ref().unwrap().autoquake.listened();
                    let stage = |fabric: &Fabric| fabric.quake.as_ref().unwrap().autoquake.as_ref().unwrap().autoquake.stage();
                    // Each kick's ring-down: every joint's track against the deck.
                    let mut kicks: Vec<(String, Vec<Vec<Vec3>>)> = Vec::new();
                    let mut tick = 0;
                    while listening(&fabric) {
                        fabric.iterate(&physics);
                        tick += 1;
                        let now = stage(&fabric);
                        if tick % READING != 0 || !now.starts_with("listening") {
                            continue;
                        }
                        if kicks.last().is_none_or(|(kick, _)| *kick != now) {
                            kicks.push((now, vec![vec![]; rest.len()]));
                        }
                        let deck = fabric.deck().unwrap();
                        let back = Quat::from_rotation_y(-deck.turn);
                        let motion = &mut kicks.last_mut().unwrap().1;
                        for ((track, joint), rest) in motion.iter_mut().zip(fabric.joints.values()).zip(&rest) {
                            track.push(back * (joint.location - deck.offset) - *rest);
                        }
                    }
                    let dt = READING as f32 / Age::iterations_per_second() as f32;
                    let bins: Vec<f32> = (0..BINS).map(|bin| LOWEST + bin as f32 * STEP).collect();
                    let mut periods: Vec<(f32, f32)> = Vec::new();
                    for (_, motion) in &kicks {
                        let listened = motion[0].len() as f32 * dt;
                        let power: Vec<f32> = bins.iter().map(|&hertz| motion.iter().map(|track| amplitude(track, dt, hertz).length_squared()).sum()).collect();
                        let strongest = power.iter().cloned().fold(1e-20, f32::max);
                        for bin in peaks(&power, MOST) {
                            let (period, share) = (1.0 / bins[bin], power[bin] / strongest);
                            match periods.iter_mut().find(|(known, _)| (1.0 / *known - 1.0 / period).abs() <= 1.0 / listened) {
                                Some((_, known)) => *known = known.max(share),
                                None => periods.push((period, share)),
                            }
                        }
                    }
                    periods.sort_by(|a, b| b.0.total_cmp(&a.0));
                    let periods: Vec<String> = periods.iter().map(|(period, share)| format!("{period:.2}s {:.0}%", share * 100.0)).collect();
                    format!("{}: {}", station.name, periods.join(", "))
                })
            })
            .collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    for report in reports {
        eprintln!("{report}");
    }
}

/// Each gallery piece's Autoquake finds its signature (`PROBE` names one
/// piece): from its sensors alone, at least two moves it tells apart.
#[test]
#[ignore]
fn autoquakes_find_signatures() {
    use crate::fabric::autoquake::{distinct, Autoquake, Autoquaking};
    let probe: Option<FabricName> = std::env::var("PROBE").ok().and_then(|name| name.parse().ok());
    let stations: Vec<&Station> = STATIONS.iter().filter(|station| probe.is_none_or(|probe| probe == station.name)).collect();
    let per_second = Age::iterations_per_second() as usize;
    let reports: Vec<(String, bool)> = std::thread::scope(|scope| {
        let runs: Vec<_> = stations
            .iter()
            .map(|&station| {
                scope.spawn(move || {
                    let (mut fabric, physics) = medium(station);
                    let sensors: Vec<Accelerometer> = station.accelerometers.iter().filter_map(|(alpha, omega)| Accelerometer::on(&fabric, alpha, omega)).collect();
                    let now = fabric.age.as_duration().as_secs_f32();
                    fabric.quake.as_mut().unwrap().autoquake = Some(Autoquaking::new(Autoquake::new(), sensors, now));
                    let autoquake = |fabric: &Fabric| fabric.quake.as_ref().unwrap().autoquake.as_ref().unwrap().autoquake.clone();
                    for _ in 0..1200 * per_second {
                        if autoquake(&fabric).signed() {
                            break;
                        }
                        fabric.iterate(&physics);
                    }
                    let autoquake = autoquake(&fabric);
                    let signature = autoquake.signature();
                    let mut lines = vec![format!(
                        "{}: heard {}; tried {}, signature {}",
                        station.name,
                        autoquake.swings(5).iter().map(|period| format!("{period:.2}s")).collect::<Vec<_>>().join(" "),
                        autoquake.tried().len(),
                        signature.len()
                    )];
                    for (index, signed) in signature.iter().enumerate() {
                        lines.push(format!("    {} {:42} draws {:4.1} mm", (b'A' + index as u8) as char, signed.cue.describe(), signed.figure.size() * 1000.0));
                    }
                    let mut told = signature.len() >= 2;
                    for a in 0..signature.len() {
                        for b in a + 1..signature.len() {
                            let quicker = (signature[a].cue.seconds() / signature[b].cue.seconds()).max(signature[b].cue.seconds() / signature[a].cue.seconds());
                            told &= distinct(&signature[a], &signature[b]);
                            lines.push(format!(
                                "    {}{}: figures {:.2} alike, {:.2}x quicker",
                                (b'A' + a as u8) as char,
                                (b'A' + b as u8) as char,
                                signature[a].figure.alike(&signature[b].figure),
                                quicker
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
    assert!(reports.iter().all(|(_, told)| *told), "every piece has two or more signature moves, told apart");
}

#[test]
#[ignore]
fn diagnose_autoquake_in_gallery() {
    let probe: FabricName = std::env::var("PROBE").ok().and_then(|name| name.parse().ok()).unwrap_or(FabricName::HeadlessHug);
    let station = STATIONS.iter().find(|station| station.name == probe).unwrap();
    let (mut fabric, physics) = medium(station);
    let sensors: Vec<Accelerometer> = station.accelerometers.iter().filter_map(|(alpha, omega)| Accelerometer::on(&fabric, alpha, omega)).collect();
    let now = fabric.age.as_duration().as_secs_f32();
    fabric.quake.as_mut().unwrap().autoquake = Some(Autoquaking::new(Autoquake::new(), sensors, now));
    let per_second = Age::iterations_per_second() as usize;
    let (mut fastest, mut drums) = (0.0f32, 0.0f32);
    let (mut beats, mut unread, mut felt) = ([Beat::new(), Beat::new(), Beat::new()], 0, Vec::new());
    let (mut turns, mut hard) = (0usize, 0.0f32);
    for tick in 0..600 * per_second {
        fabric.iterate(&physics);
        beat(&mut beats, &mut unread, &mut felt, &fabric);
        for (_, _, felt) in felt.drain(..) {
            (turns, hard) = (turns + 1, hard + felt);
        }
        fastest = fastest.max(fabric.joints.values().map(|joint| joint.velocity.length()).fold(0.0, f32::max));
        drums = drums.max(fabric.quake.as_ref().unwrap().autoquake.as_ref().unwrap().drums(fabric.age.as_duration().as_secs_f32()).iter().map(|d| d.abs()).fold(0.0, f32::max));
        if tick % (10 * per_second) == 0 {
            let autoquake = &fabric.quake.as_ref().unwrap().autoquake.as_ref().unwrap().autoquake;
            eprintln!("{:4}s {:20} fastest joint {:.3} m/s, drums {:.1} mm, music {turns} turns, {:.2} hard", tick / per_second, autoquake.stage(), fastest, drums * 1000.0, hard / turns.max(1) as f32);
            (fastest, drums, turns, hard) = (0.0, 0.0, 0, 0.0);
        }
    }
}

/// How loud each gallery piece's music is (`PROBE` names one), as its
/// Autoquake quakes it: from switching on until it has played its
/// signature a while, the beats its drums played, sounded alone and dry:
/// through the search, and once playing its signature.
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
                    let sensors: Vec<Accelerometer> = station.accelerometers.iter().filter_map(|(alpha, omega)| Accelerometer::on(&fabric, alpha, omega)).collect();
                    let now = fabric.age.as_duration().as_secs_f32();
                    fabric.quake.as_mut().unwrap().autoquake = Some(Autoquaking::new(Autoquake::new(), sensors, now));
                    let (mut beats, mut unread, mut felt) = ([Beat::new(), Beat::new(), Beat::new()], 0, Vec::new());
                    let (mut searching, mut playing, mut signed) = (Vec::new(), Vec::new(), None);
                    for _ in 0..1500 * per_second {
                        fabric.iterate(&physics);
                        let now = fabric.age.as_duration().as_secs_f32();
                        if signed.is_none() && fabric.quake.as_ref().unwrap().autoquake.as_ref().unwrap().autoquake.signed() {
                            signed = Some(now);
                        }
                        if signed.is_some_and(|signed| now - signed > PLAYED) {
                            break;
                        }
                        beat(&mut beats, &mut unread, &mut felt, &fabric);
                        if signed.is_some() { &mut playing } else { &mut searching }.extend(felt.drain(..));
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
/// time, telling each minute what its drums played.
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
        simulation.advance(frame);
        let seen = simulation.seen();
        beats += seen.felt.len();
        hard += seen.felt.iter().map(|(_, _, hard)| hard).sum::<f32>();
        if seen.stage.is_none() && (seen.now / 60.0) as usize > minute {
            minute = (seen.now / 60.0) as usize;
            let stage = simulation.fabric.quake.as_ref().and_then(|table| table.autoquake.as_ref()).map_or("no autoquake".to_string(), |quaking| quaking.autoquake.stage());
            eprintln!("{:3} min {:18} {beats:5} beats, {:.2} hard", minute, stage, hard / beats.max(1) as f32);
            (beats, hard) = (0, 0.0);
        }
    }
}

/// Each gallery piece's Autoquake keeps learning (`PROBE` names one): left
/// playing its signature for `PLAYING` minutes once it has found it, it
/// tries variations now and then, and its signature, changed by what
/// it found, still holds moves it tells apart, swinging as they should.
#[test]
#[ignore]
fn autoquakes_keep_learning() {
    use crate::fabric::autoquake::{distinct, Autoquake, Autoquaking};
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
                    let sensors: Vec<Accelerometer> = station.accelerometers.iter().filter_map(|(alpha, omega)| Accelerometer::on(&fabric, alpha, omega)).collect();
                    let now = fabric.age.as_duration().as_secs_f32();
                    fabric.quake.as_mut().unwrap().autoquake = Some(Autoquaking::new(Autoquake::new(), sensors, now));
                    let autoquake = |fabric: &Fabric| fabric.quake.as_ref().unwrap().autoquake.as_ref().unwrap().autoquake.clone();
                    let describe = |autoquake: &Autoquake| autoquake.signature().iter().map(|signed| format!("{} ({:.0} mm)", signed.cue.describe(), signed.figure.size() * 1000.0)).collect::<Vec<_>>().join(", ");
                    let mut first = None;
                    for _ in 0..(1200.0 + playing) as usize * per_second {
                        fabric.iterate(&physics);
                        let now = fabric.age.as_duration().as_secs_f32();
                        match first {
                            None if autoquake(&fabric).signed() => first = Some((now, describe(&autoquake(&fabric)))),
                            Some((signed, _)) if now - signed > playing => break,
                            _ => {}
                        }
                    }
                    let autoquake = autoquake(&fabric);
                    let signature = autoquake.signature();
                    let told = signature.len() >= 2 && (0..signature.len()).all(|a| (a + 1..signature.len()).all(|b| distinct(&signature[a], &signature[b])));
                    let found = first.map_or("never signed".to_string(), |(_, found)| found);
                    (format!("{}: learned {} times\n    found: {found}\n    now:   {}", station.name, autoquake.learned(), describe(&autoquake)), told)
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

/// Every table plays its prelude before its piece stands, its signature as
/// kept, or moves at its swings: its drums turn, heard, from the first
/// seconds.
#[test]
fn every_table_plays_from_the_start() {
    for (station, each) in STATIONS.iter().enumerate() {
        let kept = each.signature.lines().filter(|line| !line.starts_with('#')).count();
        assert_eq!(crate::fabric::autoquake::recalled(each.signature).len(), kept, "{}: its signature file reads back", each.name);
        let mut prelude = Prelude::new(station);
        prelude.play(5.0);
        assert!(prelude.felt.len() >= 3, "{}: {} beats in its first five seconds", each.name, prelude.felt.len());
    }
}
