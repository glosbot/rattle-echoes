// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cuts, joins and common parts by chance, and the rules that hold for all of them.
//!
//! `TRIALS=10000 cargo test --release -p body --test trials ten_thousand -- --ignored --nocapture` runs the long list.
//! `TRIALS_SEED` begins another one, `TRIALS_FIRST` leaves out as many at its beginning, `TRIALS_FAMILY` takes only the
//! families with these names, `TRIALS_ONLY` one trial of a run, and `TRIALS_LOG` names a file for all that failed. A trial
//! that breaks a rule or takes long is named at once, and written to the log at once; `TRIALS_TRACE` also names each
//! trial as it begins, to find one that never ends.
//!
//! The families of the second list (`beyond.rs`) are taken by their names in `TRIALS_FAMILY`, each with as many trials
//! as `TRIALS` says, or by `long_new_trials`.

mod against;
mod beyond;
mod chance;
#[path = "../../../cases/judged.rs"]
mod judged;
#[path = "../../../cases/ours.rs"]
mod ours;
mod recipe;
mod rules;
mod shrink;
mod sound;

use recipe::Trial;
use rules::Wrong;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

fn setting(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|text| !text.is_empty())
}

fn number(name: &str, otherwise: usize) -> usize {
    setting(name).map_or(otherwise, |text| text.parse().expect("a number"))
}

/// The trials of a run, as the settings say.
fn chosen(count: usize) -> Vec<Trial> {
    let seed = number("TRIALS_SEED", 1) as u64;
    if let Some(file) = setting("TRIALS_FILE") {
        return Trial::read(&std::fs::read_to_string(file).expect("the file of TRIALS_FILE"));
    }
    if let Some(only) = setting("TRIALS_ONLY") {
        let (family, i) = only.rsplit_once('_').expect("a name like touching_17");
        return vec![chance::of(family, seed, i.parse().expect("a number"))];
    }
    let families = setting("TRIALS_FAMILY");
    let is_wanted = |trial: &Trial| {
        let family = trial.name.rsplit_once('_').map_or("", |name| name.0);
        families.as_ref().is_none_or(|wanted| wanted.split(',').any(|name| name == family))
    };
    let first = number("TRIALS_FIRST", 0);
    let mut trials: Vec<Trial> = (first..first + count).map(|i| chance::trial(seed, i)).filter(is_wanted).collect();
    let second = families.iter().flat_map(|wanted| wanted.split(',')).filter(|name| beyond::NEW.contains(name));
    trials.extend(second.flat_map(|name| (first..first + count).map(move |i| chance::of(name, seed, i))));
    trials
}

/// So many trials of each family of the second list.
fn chosen_new(count: usize) -> Vec<Trial> {
    let seed = number("TRIALS_SEED", 1) as u64;
    let first = number("TRIALS_FIRST", 0);
    let families = beyond::NEW.iter().flat_map(|name| (first..first + count).map(move |i| chance::of(name, seed, i)));
    families.collect()
}

/// All trials on several threads. What they give comes back in their order.
fn each<T: Send>(trials: &[Trial], work: impl Fn(&Trial) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let found: Mutex<Vec<(usize, T)>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..number("TRIALS_THREADS", 1) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(trial) = trials.get(i) else { break };
                    let one = work(trial);
                    found.lock().expect("no thread stops while it writes").push((i, one));
                }
            });
        }
    });
    let mut found = found.into_inner().expect("no thread stops while it writes");
    found.sort_by_key(|one| one.0);
    found.into_iter().map(|one| one.1).collect()
}

/// How many trials of each family there were, and how many broke each rule.
fn list(trials: &[Trial], wrong: &[Vec<Wrong>]) -> String {
    let mut families: BTreeMap<&str, (usize, usize, BTreeMap<&str, usize>)> = BTreeMap::new();
    for (trial, wrong) in trials.iter().zip(wrong) {
        let family = trial.name.rsplit_once('_').map_or("", |name| name.0);
        let (count, bad, rules) = families.entry(family).or_default();
        *count += 1;
        *bad += usize::from(!wrong.is_empty());
        // How many broke only rules of `sound.rs`.
        let only_new = !wrong.is_empty() && wrong.iter().all(|wrong| sound::RULES.contains(&wrong.rule));
        if only_new {
            *rules.entry("(only new rules)").or_default() += 1;
        }
        let mut broken: Vec<&str> = wrong.iter().map(|wrong| wrong.rule).collect();
        broken.sort_unstable();
        broken.dedup();
        broken.iter().for_each(|rule| *rules.entry(rule).or_default() += 1);
    }
    let mut text = String::new();
    for (family, (count, bad, rules)) in families {
        let rules: Vec<String> = rules.iter().map(|(rule, count)| format!("{rule}: {count}")).collect();
        text += &format!("{family:10} {bad:4} of {count:5}   {}\n", rules.join("; "));
    }
    text
}

/// A trial as it stands in the log.
fn entry(trial: &Trial, wrong: &[Wrong]) -> String {
    let mut text = trial.text();
    for Wrong { rule, text: what } in wrong {
        text += &format!("wrong {rule} | {}\n", what.lines().next().unwrap_or(""));
    }
    text
}

fn run(trials: &[Trial]) {
    let log_file = setting("TRIALS_LOG");
    if let Some(file) = &log_file {
        std::fs::write(file, "").expect("the file of TRIALS_LOG");
    }
    let writing = Mutex::new(());
    let timed = |trial: &Trial| {
        if setting("TRIALS_TRACE").is_some() {
            println!("begins {}", trial.name);
        }
        let start = std::time::Instant::now();
        // A panic is a fault like any other, and the run goes on.
        let wrong = std::panic::catch_unwind(|| rules::broken(trial)).unwrap_or_else(|panic| {
            let text = panic.downcast_ref::<String>().map(String::as_str);
            let text = text.or_else(|| panic.downcast_ref::<&str>().copied()).unwrap_or("?").to_string();
            vec![Wrong { rule: "panic", text }]
        });
        let seconds = start.elapsed().as_secs_f64();
        if setting("TRIALS_TRACE").is_some() {
            println!("ends {} after {seconds:.1} s", trial.name);
        }
        if seconds > 10.0 {
            println!("{} took {seconds:.0} s", trial.name);
        }
        wrong.iter().for_each(|wrong| println!("{} breaks the rule {}", trial.name, wrong.rule));
        if let Some(file) = &log_file
            && !wrong.is_empty()
        {
            let _one_at_a_time = writing.lock().expect("no thread stops while it writes");
            let mut log = std::fs::OpenOptions::new().append(true).open(file).expect("the file of TRIALS_LOG");
            std::io::Write::write_all(&mut log, entry(trial, &wrong).as_bytes()).expect("the file of TRIALS_LOG");
        }
        wrong
    };
    let wrong = each(trials, timed);
    let mut log = String::new();
    for (trial, wrong) in trials.iter().zip(&wrong).filter(|(_, wrong)| !wrong.is_empty()) {
        log += &entry(trial, wrong);
    }
    if let Some(file) = &log_file {
        std::fs::write(file, &log).expect("the file of TRIALS_LOG");
    }
    let table = list(trials, &wrong);
    println!("{table}");
    let bad = wrong.iter().filter(|wrong| !wrong.is_empty()).count();
    assert!(bad == 0, "{bad} of {} trials break a rule:\n{table}\n{log}", trials.len());
}

/// A short run in every test.
#[test]
fn trials_by_chance() {
    run(&chosen(number("TRIALS", 40)));
}

/// A short run of the second list in every test.
#[test]
fn new_trials_by_chance() {
    run(&chosen_new(number("TRIALS_NEW", 5)));
}

/// 300 of each family of the second list.
#[test]
#[ignore = "takes many minutes"]
fn long_new_trials() {
    run(&chosen_new(number("TRIALS", 300)));
}

/// All that failed once and was repaired.
#[test]
fn trials_that_failed() {
    run(&Trial::read(include_str!("kept.txt")));
}

/// A ball that touches another one from inside leaves one hollow without a hole in its wall.
#[test]
fn a_thin_wall_has_no_holes() {
    let trials = Trial::read(include_str!("kept.txt"));
    let trial = trials.iter().find(|trial| trial.name == "kept_ball_touches_ball_inside").expect("the trial");
    for trial in [trial.clone(), rules::moved(trial)] {
        let (shapes, bodies) = trial.build().expect("two balls");
        let shell = body::cut(&shapes, &bodies[0], &[&bodies[1]]).expect("a shell");
        let size = body::measure(&shapes, &shell).expect("its size");
        assert!((size.area - 4.0 * std::f64::consts::PI * (9.0 + 4.0)).abs() < 1e-6, "{}", size.area);
        assert!((size.volume - 4.0 / 3.0 * std::f64::consts::PI * (27.0 - 8.0)).abs() < 1e-6, "{}", size.volume);
    }
}

/// Material that hangs together only along a line comes apart there, also where that line is a circle inside a face.
#[test]
fn a_ring_cuts_a_plate_in_two() {
    let trials = Trial::read(include_str!("kept.txt"));
    let trial = trials.iter().find(|trial| trial.name == "kept_ring_cuts_a_plate").expect("the trial");
    for trial in [trial.clone(), rules::moved(trial)] {
        let (shapes, bodies) = trial.build().expect("a plate and a ring");
        let parts = body::cut(&shapes, &bodies[0], &[&bodies[1]]).and_then(|cut| body::pieces(&cut)).expect("a cut");
        let sizes: Vec<f64> = parts.iter().map(|part| body::measure(&shapes, part).expect("its size").volume).collect();
        // Inside of the middle circle: a rod of radius 4 without the inner half of the tube.
        let pi = std::f64::consts::PI;
        let hub = 2.0 * pi * 16.0 - 2.0 * pi * (4.0 * pi / 2.0 - 2.0 / 3.0);
        assert_eq!(sizes.len(), 2);
        assert!((sizes[1] - hub).abs() < 1e-5, "{} instead of {hub}", sizes[1]);
        assert!((sizes[0] + sizes[1] - 648.0 + 8.0 * pi * pi).abs() < 1e-5);
    }
}

#[test]
#[ignore = "takes many minutes"]
fn ten_thousand() {
    run(&chosen(number("TRIALS", 10_000)));
}

/// What our kernel gives for each trial, for `cases/judges/ops/boolean-trials-many.py`: the solids, then every result
/// with its measures. The file is named by `TRIALS_OUT`.
#[test]
#[ignore = "writes a file for the judges"]
fn written() {
    let trials = chosen(number("TRIALS", 1000));
    let one = |trial: &Trial| {
        let mut text = trial.text();
        let Ok((shapes, bodies)) = trial.build() else { return text + "wrong build\n" };
        let all: Vec<&body::Body> = bodies.iter().collect();
        for work in recipe::Work::ALL {
            match work.run(&shapes, &all).and_then(|body| ours::body(&shapes, &body)) {
                Ok(ours) => {
                    text += &format!("result {}\n", work.name());
                    for (name, values) in &ours.values {
                        let values: Vec<String> = values.iter().map(|x| format!("{x:?}")).collect();
                        text += &format!("value {name} {}\n", values.join(" "));
                    }
                    ours.counts.iter().for_each(|(name, count)| text += &format!("value {name} {count}\n"));
                }
                Err(error) => text += &format!("wrong {} {error}\n", work.name()),
            }
        }
        text
    };
    let file = setting("TRIALS_OUT").expect("TRIALS_OUT names the file");
    std::fs::write(file, each(&trials, one).concat()).expect("the file of TRIALS_OUT");
}

/// Makes each trial of a log (`TRIALS_FILE`) small, for the first rule that it names, and writes it with what goes
/// wrong then to `TRIALS_OUT`.
#[test]
#[ignore = "shrinks the trials of a log"]
fn shrunk() {
    let file = setting("TRIALS_FILE").expect("TRIALS_FILE names the log");
    let log = std::fs::read_to_string(file).expect("the file of TRIALS_FILE");
    let out = setting("TRIALS_OUT").expect("TRIALS_OUT names the file");
    let mut todo: Vec<(Trial, String)> = Vec::new();
    let mut open = String::new();
    for line in log.lines() {
        if let Some(found) = line.strip_prefix("wrong ") {
            let (rule, text) = found.split_once(" | ").expect("a rule and its text");
            for trial in Trial::read(&open) {
                let wanted = shrink::kind_of(&Wrong { rule: String::leak(rule.to_string()), text: text.to_string() });
                todo.push((trial, wanted));
            }
            open.clear();
        } else if line.starts_with("trial ") || line.starts_with("solid ") {
            open += line;
            open += "\n";
        }
    }
    let done = Mutex::new(());
    let all: Vec<Trial> = todo.iter().map(|one| one.0.clone()).collect();
    each(&all, |trial| {
        let wanted = &todo.iter().find(|one| one.0.name == trial.name).expect("the trial").1;
        let small = shrink::shrink(trial, wanted);
        let found = entry(&small, &rules::broken(&small));
        let _one_at_a_time = done.lock().expect("no thread stops while it writes");
        let mut file = std::fs::OpenOptions::new().append(true).create(true).open(&out).expect("TRIALS_OUT");
        std::io::Write::write_all(&mut file, format!("# for {wanted}\n{found}").as_bytes()).expect("TRIALS_OUT");
        println!("shrunk {}", small.name);
    });
}

#[test]
#[ignore = "shows one trial"]
fn shown() {
    for trial in chosen(1).into_iter().flat_map(|trial| [rules::moved(&trial), trial]) {
        println!("{}", trial.text());
        let (shapes, bodies) = trial.build().expect("a trial that can be built");
        let all: Vec<&body::Body> = bodies.iter().collect();
        for body in &all {
            println!("solid: {} triangles, {:?}", body.mesh.triangles.len(), body::measure(&shapes, body));
        }
        for work in recipe::Work::ALL {
            let body = match work.run(&shapes, &all) {
                Ok(body) => body,
                Err(error) => {
                    println!("{}: {error}", work.name());
                    continue;
                }
            };
            println!("{}: {} triangles, {:?}", work.name(), body.mesh.triangles.len(), body::measure(&shapes, &body));
            for piece in body::pieces(&body).expect("pieces") {
                let size = body::measure(&shapes, &piece).map(|size| (size.volume, size.area));
                println!("  piece {size:?}, {} triangles", piece.mesh.triangles.len());
                if piece.mesh.triangles.len() < 40 {
                    let corner = |&i: &u32| piece.mesh.points[i as usize];
                    for (t, surface) in piece.mesh.triangles.iter().zip(&piece.mesh.surfaces) {
                        println!("    {surface} {:?}", [&t[0], &t[1], &t[2]].map(corner));
                    }
                }
            }
        }
    }
}

/// What two round bodies have in common when they hardly reach into each other, by the formulas for caps and tubes.
#[test]
fn a_thin_common_part_is_exact() {
    use recipe::Solid;
    use std::f64::consts::PI;
    let cap = |r: f64, h: f64| PI * h * h * (3.0 * r - h) / 3.0;
    let ball = |z: f64, r: f64| Solid::new("ball", &[r]).at(num::Vec3::Z * z);
    for deep in [1e-4, 1e-3, 1e-2, 0.03, 0.1, 0.3, 1.0] {
        let plate = Solid::new("box", &[12.0, 12.0, 9.0]).at(num::Vec3::new(-6.0, -6.0, 5.0 - deep));
        let rod = Solid::new("rod", &[5.0 + deep, 16.0]).at(num::Vec3::Z * -8.0);
        // The part of a tube of radius 2 beyond a line, turned around the axis of the ring.
        let half = ((2.0 - deep) / 2.0).acos();
        let part = 4.0 * (half - half.sin() * half.cos());
        let middle = 7.0 - 16.0 / 3.0 * half.sin().powi(3) / part;
        for (name, solids, volume, area) in [
            ("balls", [ball(0.0, 5.0), ball(10.0 - 2.0 * deep, 5.0)], 2.0 * cap(5.0, deep), 20.0 * PI * deep),
            (
                "ball and plate",
                [ball(0.0, 5.0), plate],
                cap(5.0, deep),
                10.0 * PI * deep + PI * (25.0 - (5.0 - deep).powi(2)),
            ),
            (
                "rod and ring",
                [rod, Solid::new("ring", &[7.0, 2.0])],
                2.0 * PI * middle * part,
                2.0 * PI * ((5.0 + deep) * 4.0 * half.sin() + 28.0 * half - 8.0 * half.sin()),
            ),
        ] {
            let trial = Trial { name: name.to_string(), solids: solids.to_vec() };
            for trial in [trial.clone(), rules::moved(&trial)] {
                let (shapes, bodies) = trial.build().expect("two solids");
                let both = body::intersect(&shapes, &bodies[0], &bodies[1]).expect("a common part");
                let size = body::measure(&shapes, &both).expect("its size");
                let [volume_off, area_off] = [size.volume / volume - 1.0, size.area / area - 1.0].map(f64::abs);
                assert!(volume_off < 1e-5 && area_off < 1e-6, "{name}, {deep} mm: {volume_off:e} and {area_off:e}");
            }
        }
    }
}

/// A rod in the hole of a ring, but for a little beside its middle: they have a crescent in common, or a band. At each
/// height it is what a circle has beyond another one, for which there is a formula.
#[test]
fn a_crescent_is_exact() {
    use recipe::Solid;
    use std::f64::consts::PI;
    let (major, minor) = (5.0, 1.0);
    // What a circle of the radius r has beyond one of the radius q, `away` from its middle.
    let beyond = |r: f64, q: f64, away: f64| {
        if away + q <= r {
            return PI * (r * r - q * q);
        }
        let one = ((away * away + r * r - q * q) / (2.0 * away * r)).clamp(-1.0, 1.0).acos();
        let two = ((away * away + q * q - r * r) / (2.0 * away * q)).clamp(-1.0, 1.0).acos();
        PI * r * r - r * r * (one - one.sin() * one.cos()) - q * q * (two - two.sin() * two.cos())
    };
    for (more, away) in [
        (0.0, 0.0007),
        (0.001, 0.0004),
        (0.0002, 0.001),
        (-0.0003, 0.001),
        (0.0, 0.00004),
        (0.0, 0.000014),
        (0.0, 0.000006),
    ] {
        let r = major - minor + more;
        let deep: f64 = more + away;
        let high = (minor * minor - (minor - deep).powi(2)).sqrt();
        let count = 20_000;
        let slice = |i: i32| {
            let (sine, cosine) = (PI * ((f64::from(i) + 0.5) / f64::from(count) - 0.5)).sin_cos();
            let q = major - (minor * minor - (high * sine).powi(2)).sqrt();
            beyond(r, q, away) * high * cosine * PI / f64::from(count)
        };
        let volume: f64 = (0..count).map(slice).sum();
        let rod = Solid::new("rod", &[r, 6.0]).at(num::Vec3::new(away, 0.0, -3.0));
        let solids = vec![Solid::new("ring", &[major, minor]), rod];
        let trial = Trial { name: "crescent".to_string(), solids };
        for trial in [trial.clone(), rules::moved(&trial)] {
            let (shapes, bodies) = trial.build().expect("two solids");
            let both = body::intersect(&shapes, &bodies[0], &bodies[1]).expect("a common part");
            let size = body::measure(&shapes, &both).expect("its size");
            let off = (size.volume - volume).abs();
            // Points may be moved by the tolerance: a skin of it on one side.
            let skin = 1e-6 * size.area / 2.0;
            assert!(off < 1e-5 * volume + skin, "{more}, {away} beside: {} instead of {volume}", size.volume);
            // Where the crescent is hundreds of tolerances deep, that counts no more.
            assert!(deep < 5e-4 || off < 1e-5 * volume, "{more}, {away} beside: off by {off:e}");
        }
    }
}
