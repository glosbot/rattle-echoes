// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Every design goes into a STEP file and comes back: read by `io::step`, made to bodies by `body::faces`, and measured
//! again.

use echoes_kernel::file::{Item, Part, Scene, exact, faces, step};
use echoes_kernel::{Shapes, measure};
use examples::{Example, Operation, Role, Values, examples};
use std::fmt::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// So much of a volume or an area may be different, of the value itself: what `judge.py` calls EQUAL.
const NEAR: f64 = 1e-5;

/// The faults of one design, and what there is to say about it. With a folder its file goes there, and `list.txt` for
/// `judge.py` gets the lines.
fn look(operation: &Operation, example: &Example, folder: Option<&PathBuf>) -> (Vec<String>, String) {
    let (id, mut faults, mut said) = (operation.id_of(example), Vec::new(), String::new());
    let stage = match example.make(&Values::new(example.settings)) {
        Ok(stage) => stage,
        Err(error) => return (vec![format!("{id}: {}", error.text)], said),
    };
    let shown: Vec<_> = stage.parts().iter().filter(|part| part.role == Role::Result).collect();
    if shown.is_empty() {
        return (faults, said);
    }
    let parts = shown.iter().map(|part| Part { name: &part.name, body: &part.body, look: None, faces: Vec::new() });
    let parts: Vec<Part> = parts.collect();
    let items = parts.iter().enumerate().map(|(part, one)| Item { name: one.name, part, place: None }).collect();
    let count = parts.len();
    let scene = Scene { name: &id, program: "examples", shapes: &stage.shapes, looks: Vec::new(), parts, items };
    let begun = Instant::now();
    let made = match step::model(&scene) {
        Ok(made) => made,
        Err(error) => return (vec![format!("{id}: not written: {error}")], said),
    };
    made.notes.iter().for_each(|note| writeln!(said, "STEP  {id} | {note}").unwrap());
    let bytes = step::write(&made.model, &step::Header::default()).unwrap();
    let written = begun.elapsed().as_secs_f64();
    if let Some(folder) = folder {
        std::fs::write(folder.join(format!("{id}.step")), &bytes).unwrap();
    }
    let read = step::read(&bytes).unwrap();
    // Alone it is the root itself, otherwise it stands behind the product around all
    let first = read.model.products.len() - count;
    for (part, product) in shown.iter().zip(&read.model.products[first..]) {
        let own = measure(&stage.shapes, &part.body).unwrap();
        let kind = if part.body.solid { "solid" } else { "surface" };
        writeln!(said, "OK    {id} | {} | result {kind}, {:.6} mm3, {:.6} mm2,", part.name, own.volume, own.area)
            .unwrap();
        let begun = Instant::now();
        let again = product.bodies.iter().map(size).collect::<Result<Vec<_>, String>>();
        let seconds = begun.elapsed().as_secs_f64();
        writeln!(said, "TIME  {id} | {} | {written:.1} s to write all, {seconds:.1} s to read", part.name).unwrap();
        let sums = match again {
            Ok(sizes) => sizes.iter().fold([0.0; 2], |sum, size| [sum[0] + size[0], sum[1] + size[1]]),
            Err(why) => {
                faults.push(format!("{id} | {} | {why}, after {seconds:.1} s", part.name));
                continue;
            }
        };
        let is_near = |a: f64, b: f64| (a - b).abs() <= NEAR * b.abs().max(1.0);
        if !is_near(sums[0], own.volume) || !is_near(sums[1], own.area) {
            faults.push(format!("{id} | {} | {sums:?} instead of {:?}", part.name, [own.volume, own.area]));
        }
    }
    (faults, said)
}

/// Volume and area of a body as the file has it.
fn size(exact: &exact::Body) -> Result<[f64; 2], String> {
    let mut shapes = Shapes::default();
    let body = faces::body(&mut shapes, exact).map_err(|error| error.text)?;
    let found = measure(&shapes, &body).map_err(|error| format!("measured: {}", error.text))?;
    Ok([found.volume, found.area])
}

/// `STEP_ONLY` is a list of words: only designs with one of them in their id. `STEP_FOLDER` keeps the files for the judge.
#[test]
#[ignore = "takes minutes: it makes every design, writes it and reads it"]
fn every_design_comes_back_from_its_file() {
    let only = std::env::var("STEP_ONLY").unwrap_or_default();
    let folder = std::env::var("STEP_FOLDER").ok().map(PathBuf::from);
    let is_asked = |id: &str| only.is_empty() || only.split([',', ' ']).any(|word| id.contains(word));
    let all: Vec<_> = examples().map(|(_, operation, example)| (operation, example)).collect();
    let all: Vec<_> = all.into_iter().filter(|(operation, example)| is_asked(&operation.id_of(example))).collect();
    let (next, found) = (AtomicUsize::new(0), Mutex::new((Vec::new(), String::new())));
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while let Some((operation, example)) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let begun = Instant::now();
                    let (faults, said) = look(operation, example, folder.as_ref());
                    let id = operation.id_of(example);
                    println!(
                        "{} {id}, {:.1} s",
                        if faults.is_empty() { "OK   " } else { "WRONG" },
                        begun.elapsed().as_secs_f64()
                    );
                    faults.iter().for_each(|fault| println!("      {fault}"));
                    let mut found = found.lock().unwrap();
                    found.0.extend(faults);
                    found.1.push_str(&said);
                    if let Some(folder) = &folder {
                        std::fs::write(folder.join("list.txt"), &found.1).unwrap();
                    }
                }
            });
        }
    });
    let (mut faults, _) = found.into_inner().unwrap();
    faults.sort();
    assert!(faults.is_empty(), "{} of {} designs:\n{}", faults.len(), all.len(), faults.join("\n"));
}
