// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Brings the parts of the base into the document as bodies without history.
//!
//! The files are those that were made to be printed, so each part lies as it is printed. Where it belongs in the pendant
//! stands beside its hash in `base_import.json`.

use crate::contract::Entry;
use crate::flat::{Ray, Xyz};
use crate::solids::{Bench, height, volume};
use cad::*;
use num::functions::sin_cos;

/// The parts of the base. They are frozen: each is taken only with the hash that stands in the contract.
const FOLDER: &str = "data/base_parts";
/// How far the top and the bottom of a part may be from where the contract has them.
const HEIGHT_OFF: f64 = 0.02;

/// The hash of a file as Fusion wrote it, with CR LF at the end of each line. Rust includes such a file in a program
/// letter by letter, Rattle with LF alone.
fn sha256(text: &[u8]) -> String {
    let mut lines = Vec::with_capacity(text.len());
    for &letter in text {
        if letter == b'\n' && lines.last() != Some(&b'\r') {
            lines.push(b'\r');
        }
        lines.push(letter);
    }
    io::sha256(&lines)
}

/// Imports a file, checks it against what is known of it, and gives its body where it belongs in the pendant.
pub fn part(
    app: &Application,
    root: &Component,
    file: &str,
    known: Entry,
    volumes: Entry,
    outside: &dyn Outside,
) -> Result<BRepBody> {
    let bench = Bench::new(root.thing());
    let path = format!("{FOLDER}/{file}");
    let (found, expected) = (sha256(&outside.read(&path)?), known.text("sha256")?);
    if found != expected {
        let path = outside.path(&path);
        return Err(refused(format!("sha256 mismatch for {path}: got {found}, expected {expected}")));
    }
    let body = import(app, root, &bench, file, &outside.path(&path))?;
    bench.place(&body, &place_in_pendant(known.at("pose")?)?)?;

    let ([low, high], size) = (height(&body)?, volume(&body)?);
    let [bottom, top] = known.span("evidence.expected_z_mm")?;
    let expected = volumes.named(file).and_then(|volume| volume.json().as_number());
    let is_there = (low - bottom).abs() < HEIGHT_OFF && (high - top).abs() < HEIGHT_OFF;
    let is_whole = expected.is_none_or(|expected| (size - expected).abs() <= f64::max(1e-3, 3e-5 * expected));
    if is_there && is_whole {
        return Ok(body);
    }
    let expected = expected.map_or("None".to_string(), cad::python::text);
    Err(Stop::runtime(format!(
        "IceFinder_v0 import {file}: placed bbox Z {low:.4}..{high:.4} (want [{}, {}]) volume {size:.4} (want {expected})",
        cad::python::text(bottom),
        cad::python::text(top)
    )))
}

/// The one body of a file, copied out of the component that the import makes. That component goes again.
fn import(app: &Application, root: &Component, bench: &Bench, file: &str, path: &str) -> Result<BRepBody> {
    let importer = app.import_manager()?;
    let options = importer.create_step_import_options(path)?;
    let count = root.occurrences()?.count()?;
    let before = (0..count).map(|i| root.occurrences()?.item(i)?.entity_token()).collect::<Result<Vec<_>>>()?;
    if importer.import_to_target2(&options, root)?.count()? == 0 {
        return Err(refused(format!("{file}: STEP import (importToTarget2) returned nothing for {path}")));
    }
    let mut new = Vec::new();
    for i in 0..root.occurrences()?.count()? {
        if !before.contains(&root.occurrences()?.item(i)?.entity_token()?) {
            new.push(root.occurrences()?.item(i)?);
        }
    }
    let [occurrence] = &new[..] else {
        let text = format!("{file}: expected 1 new occurrence after the STEP import, got {}", new.len());
        return Err(refused(text));
    };
    let body = copy_of(occurrence, bench, file);
    occurrence.delete_me()?;
    body
}

fn copy_of(occurrence: &Occurrence, bench: &Bench, file: &str) -> Result<BRepBody> {
    let mut bodies = Vec::new();
    let mut deeper = Vec::new();
    collect(occurrence, 0, &mut bodies, &mut deeper)?;
    let [body] = &bodies[..] else {
        let names: Vec<String> = bodies.iter().map(|body| body.name()).collect::<Result<_>>()?;
        let text = format!("{file}: the STEP holds {} bodies ({names:?}), expected exactly 1", bodies.len());
        return Err(refused(text));
    };
    for inner in &deeper {
        if !inner.transform2()?.is_equal_to(&unmoved()?)? {
            return Err(refused(format!("{file}: the body sits in a nested occurrence with a non-identity transform")));
        }
    }
    if !body.is_solid()? {
        return Err(refused(format!("{file}: the imported body is not solid")));
    }
    // The body as its component has it. What the occurrence does to it is done to the copy, so nothing is taken for
    // granted.
    let copy = bench.copy_native(body)?;
    occurrence.transform2()?;
    let moved = occurrence.transform2()?;
    // The original writes these into its record of the build.
    occurrence.name()?;
    occurrence.component()?.name()?;
    body.name()?;
    body.faces()?.count()?;
    body.volume()?;
    if !moved.is_equal_to(&unmoved()?)? {
        bench.place(&copy, &moved)?;
    }
    Ok(copy)
}

/// All bodies in an occurrence and in those below it. An occurrence below that holds a body goes into `deeper`.
fn collect(
    occurrence: &Occurrence,
    depth: usize,
    bodies: &mut Vec<BRepBody>,
    deeper: &mut Vec<Occurrence>,
) -> Result<()> {
    let component = occurrence.component()?;
    for i in 0..component.b_rep_bodies()?.count()? {
        bodies.push(component.b_rep_bodies()?.item(i)?);
        if depth > 0 {
            deeper.push(occurrence.clone());
        }
    }
    for i in 0..occurrence.child_occurrences()?.count()? {
        collect(&occurrence.child_occurrences()?.item(i)?, depth + 1, bodies, deeper)?;
    }
    Ok(())
}

/// How the part gets from the bed of the printer to its place: some are turned over first. The bolt of the latch was
/// printed as it stands when it is locked, and is turned back to where it rests.
fn place_in_pendant(pose: Entry) -> Result<Matrix3D> {
    let shift = triple(pose, "translation_mm")?;
    let over = if pose.at("flipped_about_x")?.truth() == Some(true) { -1.0 } else { 1.0 };
    let mut columns = [[1.0, 0.0, 0.0], [0.0, over, 0.0], [0.0, 0.0, over], shift];
    if let Some(rest) = pose.find("rest_from_locked") {
        let (sin, cos) = sin_cos(rest.number("rz_rad")?);
        let turn = Ray { along: [cos, sin], left: [-sin, cos] };
        let back = triple(rest, "translate_mm")?;
        for (i, column) in columns.iter_mut().enumerate() {
            *column = turn.lift(column[0], column[1], column[2]);
            if i == 3 {
                *column = [column[0] + back[0], column[1] + back[1], column[2] + back[2]];
            }
        }
    }
    let mut cells = [0.0; 16];
    for (j, column) in columns.iter().enumerate() {
        for (i, number) in column.iter().enumerate() {
            cells[4 * i + j] = if j == 3 { mm(*number) } else { *number };
        }
    }
    cells[15] = 1.0;
    let matrix = unmoved()?;
    if !matrix.set_with_array(&cells)? {
        return Err(refused(format!("Matrix3D.setWithArray refused {cells:?}")));
    }
    Ok(matrix)
}

fn triple(place: Entry, path: &str) -> Result<Xyz> {
    <[f64; 3]>::try_from(place.numbers(path)?)
        .map_err(|_| Stop::new("IndexError", format!("{path} has to hold three numbers")))
}

#[track_caller]
fn refused(text: impl Into<String>) -> Stop {
    Stop::new("ImportError_", text)
}

#[test]
fn a_file_has_one_hash_with_both_line_ends() {
    assert_eq!(sha256(b"a\nb\n"), io::sha256(b"a\r\nb\r\n"));
    assert_eq!(sha256(b"a\r\nb\r\n"), io::sha256(b"a\r\nb\r\n"));
}
