// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Random trials of the STEP reader. The files and what they should hold come from `judge/random_step.py`, which needs
//! OpenCascade; the environment variable `STEP_RANDOM` names its folder, and `STEP_ONLY` one file of it.

#[allow(dead_code)]
#[path = "../../cases/judged.rs"]
mod judged;
#[allow(dead_code)]
#[path = "../../cases/ours.rs"]
mod ours;
#[allow(dead_code)]
mod placed;

use body::{Shapes, faces, measure, topology};
use num::{Error, Result};
use std::io::Write;

/// Parts of a volume or an area that two answers may differ.
const PART: f64 = 1e-5;

/// Volume, area, solids and faces of a file.
fn sizes(path: &str) -> Result<([f64; 2], [usize; 2])> {
    let data = std::fs::read(path).map_err(|error| Error::broken(format!("{path}: {error}")))?;
    let step = io::step::read(&data)?;
    if !step.left_out.is_empty() {
        return Err(Error::broken(format!("left out: {:?}", step.left_out)));
    }
    let (mut size, mut count) = ([0.0; 2], [0usize; 2]);
    for one in placed::bodies(&step)? {
        let mut shapes = Shapes::default();
        let body = faces::body(&mut shapes, &one)?;
        let measured = measure(&shapes, &body)?;
        if body.solid {
            size[0] += measured.volume;
            count[0] += 1;
        }
        size[1] += measured.area;
        count[1] += topology(&shapes, &body)?.faces.len();
    }
    Ok((size, count))
}

/// What is wrong with a file, given the words of its line in the list.
fn wrong(path: &str, words: &[&str]) -> Vec<String> {
    let number = |i: usize| words[i].parse::<f64>().expect("a number in the list");
    let (size, count) = match std::panic::catch_unwind(|| sizes(path)) {
        Ok(Ok(found)) => found,
        Ok(Err(error)) => return vec![format!("{:?}: {error}", error.fault)],
        Err(_) => return vec!["panic".into()],
    };
    let mut said = Vec::new();
    let solid = words[1] == "solid";
    for (name, ours, theirs) in [("volume", size[0], [number(2), number(3)]), ("area", size[1], [number(4), number(5)])]
    {
        if name == "volume" && !solid {
            continue;
        }
        let near = theirs.iter().any(|one| (ours - one).abs() <= PART * one.abs() + 1e-7);
        if !near {
            said.push(format!("{name} {ours:.12} and not {:.12} or {:.12}", theirs[0], theirs[1]));
        }
    }
    if count[0] as f64 != number(6) {
        said.push(format!("solids {} and not {}", count[0], number(6)));
    }
    // A body tells faces apart by their surfaces: pieces of one surface that do not touch are one face here
    if count[1] as f64 > number(7) {
        said.push(format!("faces {} and not {}", count[1], number(7)));
    }
    said
}

#[test]
#[ignore = "needs a folder of files from judge/random_step.py, which needs OpenCascade"]
fn random_step() {
    let Ok(folder) = std::env::var("STEP_RANDOM") else {
        println!("NOT RUN: STEP_RANDOM names no folder");
        return;
    };
    let only = std::env::var("STEP_ONLY").unwrap_or_default();
    let list = std::fs::read_to_string(format!("{folder}/trials.txt")).expect("the list of the trials");
    let (mut count, mut passed) = (0, 0);
    for line in list.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.len() < 8 || !only.is_empty() && words[0] != only {
            continue;
        }
        // Named before it is read, so that one that never ends is known
        println!("BEGIN {}", words[0]);
        std::io::stdout().flush().expect("the output is closed");
        let begin = std::time::Instant::now();
        let said = wrong(&format!("{folder}/{}", words[0]), &words);
        let time = begin.elapsed().as_secs_f64();
        count += 1;
        passed += usize::from(said.is_empty());
        let result = if said.is_empty() { "pass" } else { "FAIL" };
        println!("TRIAL {} {result} {time:.3} {} :: {}", words[0], words[8..].join(" "), said.join("; "));
    }
    println!("TRIALS {count} passed {passed}");
}

/// Each face of one file, with its area: `STEP_FILE=path x test io --test random_step faces_of -- --ignored --nocapture`.
#[test]
#[ignore = "a look into one file, named by STEP_FILE"]
fn faces_of() {
    let Ok(path) = std::env::var("STEP_FILE") else { return };
    let step = io::step::read(&std::fs::read(&path).expect("the file")).expect("a STEP file");
    step.repairs.iter().for_each(|repair| println!("REPAIR {repair}"));
    for (number, one) in placed::bodies(&step).expect("places").into_iter().enumerate() {
        let mut shapes = Shapes::default();
        match faces::body(&mut shapes, &one).and_then(|body| Ok((topology(&shapes, &body)?, body))) {
            Ok((parts, _)) => {
                for face in &parts.faces {
                    let surface = &shapes.surfaces[face.surface as usize];
                    let kind = format!("{surface:?}");
                    let kind = kind.split([' ', '(', '{']).next().unwrap_or("");
                    println!("OURS body {number} {kind} area {:.10} centre {:?}", face.area, face.centre);
                }
            }
            Err(error) => println!("OURS body {number}: {error}"),
        }
        for (i, face) in one.faces.iter().enumerate() {
            let kind = format!("{:?}", face.surface);
            let kind = kind.split([' ', '(', '{']).next().unwrap_or("");
            println!("EXACT face {i} {kind} flipped {} loops {:?}", face.flipped, face.loops);
        }
    }
}
