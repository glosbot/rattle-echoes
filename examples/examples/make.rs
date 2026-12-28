// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Makes examples, checks every body and draws them:
//! `cargo run --release -p examples --example make FOLDER [WORD]...`
//!
//! A word is a part of an id, of a group or of an operation; without one it makes all. Each example is made with the values
//! at the start, and then once more for both ends of every setting. For the values at the start it writes a picture and a
//! STEP file, and `list.txt` gets a line for every part: OK or WRONG, the id, the part, and its sizes.

#[path = "common/colours.rs"]
mod colours;

use echoes_kernel::{
    Error, Result, Shapes, Vec3, examine,
    file::{self, Item, Part, Scene, step},
};
use examples::{Example, Group, Look, Operation, Role, Stage, Values, examples};
use show::{Painted, drawing};
use std::fmt::Write;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

/// The size of a picture, in dots.
const SIZE: (usize, usize) = (960, 720);
/// How many designs are made at the same time.
const AT_ONCE: usize = 4;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut words = std::env::args().skip(1);
    let folder = words.next().ok_or("the folder for the results is missing")?;
    let (folder, words) = (Path::new(&folder), words.collect::<Vec<_>>());
    std::fs::create_dir_all(folder)?;
    let asked = |group: &Group, operation: &Operation, id: &str| {
        words.is_empty() || words.iter().any(|w| id.contains(w) || group.folder == w || operation.id == w)
    };
    let all = examples().map(|(group, operation, example)| (group, operation, example, operation.id_of(example)));
    let all: Vec<_> = all.filter(|(group, operation, _, id)| asked(group, operation, id)).collect();
    // What each design had to say, and its faults; none while it is not made yet
    let said: Mutex<Vec<Option<(String, usize)>>> = Mutex::new(vec![None; all.len()]);
    let next = AtomicUsize::new(0);
    let work = || {
        while let Some((_, operation, example, id)) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
            let mut list = String::new();
            let faults = one(folder, operation, example, &mut list).unwrap_or_else(|error| {
                let _ = writeln!(list, "WRONG {id} | {}", error.text);
                1
            });
            println!("{} {id}", if faults == 0 { "OK   " } else { "WRONG" });
            let mut said = said.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(place) = all.iter().position(|other| other.3 == *id) {
                said[place] = Some((list, faults));
            }
            let lines: String = said.iter().flatten().map(|(lines, _)| lines.as_str()).collect();
            if let Err(error) = std::fs::write(folder.join("list.txt"), lines) {
                println!("WRONG list.txt: {error}");
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE.min(all.len()) {
            scope.spawn(work);
        }
    });
    let said = said.into_inner().unwrap_or_else(PoisonError::into_inner);
    // One that broke off has said nothing, and counts as a fault
    let wrong: usize = said.iter().map(|said| said.as_ref().map_or(1, |(_, faults)| *faults)).sum();
    println!("{} examples made, {wrong} faults; see {}", all.len(), folder.join("list.txt").display());
    if wrong > 0 || all.is_empty() { Err("not all of them are sound".into()) } else { Ok(()) }
}

/// Makes one with all its trials and returns how many faults it has.
fn one(folder: &Path, operation: &Operation, example: &Example, list: &mut String) -> Result<usize> {
    let id = operation.id_of(example);
    let start = Instant::now();
    let values = Values::new(example.settings);
    let stage = example.make(&values)?;
    let seconds = start.elapsed().as_secs_f64();
    let mut faults = check(&id, "", &stage, list)?;
    line(list, format!("TIME  {id} | {seconds:.2} s, {} steps, {} parts", stage.steps().len(), stage.parts().len()))?;
    for note in stage.notes() {
        let expected = note.expected.map(|value| format!(", expected {value:.6}")).unwrap_or_default();
        line(list, format!("NOTE  {id} | {} {:.6} {}{expected}", note.name, note.value, note.unit))?;
    }
    write(folder, &format!("{id}.png"), &picture(&stage)?)?;
    write(folder, &format!("{id}.step"), &step(&id, &stage, list)?)?;
    for setting in example.settings {
        for value in setting.trials() {
            let mut values = Values::new(example.settings);
            values.set(setting.key, value)?;
            let with = format!(" with {} = {value}", setting.key);
            faults += match example.make(&values) {
                Ok(stage) => check(&id, &with, &stage, list)?,
                Err(error) => {
                    line(list, format!("WRONG {id}{with} | {}", error.text))?;
                    1
                }
            };
        }
    }
    Ok(faults)
}

/// Looks at every part and every proof.
fn check(id: &str, with: &str, stage: &Stage, list: &mut String) -> Result<usize> {
    let mut faults = 0;
    for part in stage.parts() {
        let said = match sizes(&stage.shapes, part) {
            Ok(sizes) => format!("OK    {id}{with} | {} | {sizes}", part.name),
            Err(error) => {
                faults += 1;
                format!("WRONG {id}{with} | {} | {}", part.name, error.text)
            }
        };
        line(list, said)?;
    }
    for note in stage.notes() {
        let Some(expected) = note.expected else { continue };
        if (note.value - expected).abs() > expected.abs().max(1.0) * 1e-6 {
            faults += 1;
            line(list, format!("WRONG {id}{with} | {} is {}, expected {expected}", note.name, note.value))?;
        }
    }
    Ok(faults)
}

fn sizes(shapes: &Shapes, part: &examples::Part) -> Result<String> {
    if part.body.mesh.triangles.is_empty() {
        return Err(Error::broken("an empty body"));
    }
    if part.body.solid {
        part.body.mesh.check().map_err(Error::broken)?;
    }
    let (topology, measure) = examine(shapes, &part.body)?;
    let measure = measure?;
    if part.body.solid && measure.volume <= 0.0 {
        return Err(Error::broken(format!("a solid with the volume {}", measure.volume)));
    }
    let kind = if part.body.solid { "solid" } else { "surface" };
    let role = format!("{:?}", part.role).to_lowercase();
    let (volume, area, faces) = (measure.volume, measure.area, topology.faces.len());
    Ok(format!("{role} {kind}, {volume:.6} mm3, {area:.6} mm2, {faces} faces, {} edges", topology.edges.len()))
}

/// What one sees at first.
fn picture(stage: &Stage) -> Result<Vec<u8>> {
    let seen = stage.parts().iter().filter(|part| part.role.is_visible());
    let painted = seen.map(|part| Painted {
        body: &part.body,
        colour: colours::colour(part.look),
        opacity: if part.look == Look::Clear { 0.35 } else { 1.0 },
    });
    drawing(&stage.shapes, &painted.collect::<Vec<_>>(), Vec3::new(0.7, -1.6, 1.0), SIZE)
}

/// The solids of the result, for the judge. What the file cannot hold exactly is written into the list.
fn step(id: &str, stage: &Stage, list: &mut String) -> Result<Vec<u8>> {
    let refused = |error: file::Error| Error::refused(format!("the STEP file: {error}"));
    let solids = stage.parts().iter().filter(|part| part.role == Role::Result && part.body.solid);
    let parts = solids.map(|part| Part { name: &part.name, body: &part.body, look: None, faces: Vec::new() });
    let parts: Vec<Part> = parts.collect();
    let items = parts.iter().enumerate().map(|(part, one)| Item { name: one.name, part, place: None }).collect();
    let scene = Scene { name: id, program: "examples", shapes: &stage.shapes, looks: Vec::new(), parts, items };
    let made = step::model(&scene).map_err(refused)?;
    for note in &made.notes {
        line(list, format!("STEP  {id} | {note}"))?;
    }
    step::write(&made.model, &step::Header::default()).map_err(refused)
}

fn line(list: &mut String, text: String) -> Result<()> {
    writeln!(list, "{text}").map_err(|_| Error::broken("a line of text"))
}

fn write(folder: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    std::fs::write(folder.join(name), bytes).map_err(|error| Error::refused(format!("{name}: {error}")))
}
