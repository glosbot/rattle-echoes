// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Random bodies with fixed seeds: every family, as made, turned in space, and 5 m away. A body is made alone by its
//! name: STEP_ONLY=cut-3-far.

mod dice;
mod moving;
mod simple;
mod steps;

use crate::seen::{self, File};
use body::{Body, Shapes};
use dice::Dice;
use num::Result;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How one family makes a body from its dice.
pub type Make = fn(&mut Dice, &mut Shapes) -> Result<Body>;

/// Every family with its name.
fn families() -> Vec<(&'static str, Make)> {
    [simple::all(), steps::all(), moving::all()].concat()
}

/// The factor of the sizes of the quick test; their names end in `-small`.
const SMALL: f64 = 0.25;

/// Where the body is: as made, turned about the origin, or turned and 5 m away.
const PLACES: [&str; 3] = ["", "-turned", "-far"];

/// What became of the bodies of one family.
#[derive(Default)]
struct Count {
    made: usize,
    refused: usize,
    good: usize,
    wrong: usize,
}

enum End {
    Refused(String),
    Good,
    Wrong(String),
}

fn made(shapes: &mut Shapes, one: &One) -> Result<Body> {
    let One { make, seed, family, place, scale, .. } = *one;
    let mut dice = Dice::new(seed * 1000 + family as u64, scale);
    let body = make(&mut dice, shapes)?;
    if place == 0 {
        return Ok(body);
    }
    // The rotation and the way are drawn from dice of their own, so they do not depend on what the family drew
    let mut dice = Dice::new(seed * 1000 + family as u64 + 500, 1.0);
    let mut matrix = dice.rotation();
    if place == 2 {
        matrix.origin = dice.direction() * 5000.0;
    }
    feature::moved(shapes, &body, &matrix)
}

/// The faults of a written file, apart from what OpenCascade finds.
fn faults(body: &Body, file: &File) -> Vec<String> {
    let mut faults = Vec::new();
    let (gap, p) = file.gap();
    if gap > 1e-3 && file.notes.is_empty() {
        faults.push(format!("gap {gap:.2e} mm at {:.4}, {:.4}, {:.4} without a note", p.x, p.y, p.z));
    }
    let misread = ["wrong", "other programs", "flat facets"];
    if file.notes.iter().any(|note| misread.iter().any(|word| note.contains(word))) {
        faults.push(format!("misread: {:?}", file.notes));
    }
    if body.solid {
        match body::pieces(body) {
            Ok(pieces) if pieces.len() == file.bodies().len() => {}
            Ok(pieces) => {
                faults.push(format!("{} bodies in the file instead of {}", file.bodies().len(), pieces.len()))
            }
            Err(error) => faults.push(format!("no pieces: {}", error.text)),
        }
    }
    if let Err(why) = file.comes_back() {
        faults.push(format!("read again: {why}"));
    }
    faults
}

/// One body to be tried.
#[derive(Clone)]
struct One {
    name: String,
    word: &'static str,
    make: Make,
    seed: u64,
    family: usize,
    place: usize,
    scale: f64,
}

fn run(one: &One, folder: Option<&Path>) -> End {
    let name = &one.name;
    let mut shapes = Shapes::default();
    let mut clock = std::time::Instant::now();
    let mut lap = move || {
        let seconds = clock.elapsed().as_secs_f64();
        clock = std::time::Instant::now();
        seconds
    };
    let body = match made(&mut shapes, one) {
        Ok(body) if body.mesh.triangles.is_empty() => return End::Refused("empty".into()),
        Ok(body) => body,
        Err(error) => return End::Refused(error.text),
    };
    let making = lap();
    let file = match seen::written(&shapes, &body) {
        Ok(file) => file,
        Err(why) => return End::Wrong(format!("not written: {why}")),
    };
    let writing = lap();
    if let Some(folder) = folder {
        file.keep(folder, name);
        // A fourth number for the judge: the faces that the file has
        let faces: usize = file.bodies().iter().map(|body| body.faces.len()).sum();
        let path = folder.join(format!("{name}.txt"));
        let line = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, format!("{} {faces}\n", line.trim_end())).unwrap();
    }
    let faults = faults(&body, &file);
    let checking = lap();
    if making + writing + checking > 5.0 {
        let (triangles, size) = (body.mesh.triangles.len(), file.bytes.len() / 1000);
        println!(
            "{name}: SLOW, made {making:.1} s, written {writing:.1} s, checked {checking:.1} s, \
             {triangles} triangles, {size} kB"
        );
    }
    if faults.is_empty() { End::Good } else { End::Wrong(faults.join(" | ")) }
}

fn trials(count: usize, scale: f64, folder: Option<&Path>) {
    let families = families();
    let only = std::env::var("STEP_ONLY").unwrap_or_default();
    let small = if scale == 1.0 { "" } else { "-small" };
    let mut all = Vec::new();
    // One seed after the other through all families and places, until there are enough
    for seed in 1.. {
        for (family, &(word, make)) in families.iter().enumerate() {
            for (place, ending) in PLACES.iter().enumerate() {
                let name = format!("{word}-{seed}{ending}{small}");
                all.push(One { name, word, make, seed, family, place, scale });
            }
        }
        if all.len() >= count && (only.is_empty() || seed >= 200) {
            break;
        }
    }
    // A full name picks one body, a part of a name all that have it
    let is_whole = all.iter().any(|one| one.name == only);
    if only.is_empty() {
        all.truncate(count);
    } else {
        all.retain(|one| if is_whole { one.name == only } else { one.name.contains(&only) });
    }
    let mut counts: BTreeMap<&str, Count> = BTreeMap::new();
    let mut wrong = Vec::new();
    let begun = std::time::Instant::now();
    let next = AtomicUsize::new(0);
    let ends = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(one) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if std::env::var("STEP_TRACE").is_ok() {
                        println!("{} begins", one.name);
                    }
                    let end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(one, folder)))
                        .unwrap_or_else(|_| End::Wrong("it panics".into()));
                    match &end {
                        End::Refused(why) => println!("{}: refused: {why}", one.name),
                        End::Wrong(why) => println!("{}: WRONG, {why}", one.name),
                        End::Good => {}
                    }
                    ends.lock().unwrap().push((one.word, one.name.clone(), end));
                }
            });
        }
    });
    let mut ends = ends.into_inner().unwrap();
    ends.sort_by(|a, b| a.1.cmp(&b.1));
    for (word, name, end) in ends {
        let count = counts.entry(word).or_default();
        match end {
            End::Refused(_) => count.refused += 1,
            End::Good => {
                count.made += 1;
                count.good += 1;
            }
            End::Wrong(_) => {
                count.made += 1;
                count.wrong += 1;
                wrong.push(name);
            }
        }
    }
    println!("family: made, refused, good, wrong");
    for (word, c) in &counts {
        println!("{word}: {}, {}, {}, {}", c.made, c.refused, c.good, c.wrong);
    }
    let sum = |f: fn(&Count) -> usize| counts.values().map(f).sum::<usize>();
    let (made, refused) = (sum(|c| c.made), sum(|c| c.refused));
    let good = sum(|c| c.good);
    println!("all: {made} made, {refused} refused, {good} good, in {:.0} s", begun.elapsed().as_secs_f64());
    assert!(wrong.is_empty(), "{} wrong: {wrong:?}", wrong.len());
}

#[test]
fn random_bodies_are_written_right() {
    trials(150, SMALL, None);
}

/// STEP_COUNT bodies, 1,000 when it is not given, kept in STEP_FOLDER for `judge.py`.
#[test]
#[ignore = "needs a folder in STEP_FOLDER"]
fn random_bodies_for_the_judge() {
    let folder = PathBuf::from(std::env::var("STEP_FOLDER").unwrap());
    let count = std::env::var("STEP_COUNT").ok().and_then(|word| word.parse().ok()).unwrap_or(1000);
    trials(count, 1.0, Some(&folder));
}
