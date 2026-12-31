// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reading STEP files of every kind of surface, against OpenCascade's reading of the same files (`cases/judged/step_shapes`).
//! The files are written by `judge/make_step_files.py`; those whose name begins with `hand_` are written by hand.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
mod placed;

use body::{Shapes, faces};

#[test]
fn step_shapes() {
    judged::compare("step_shapes", placed::made);
}

/// Files that are mended as they are read: a solid that looks inwards is turned, three faces at an edge become sheets.
#[test]
fn step_open() {
    judged::compare("step_open", placed::made);
}

/// Where OpenCascade's own sizes of a case were off, the case has another curve. Here is the curve that it got wrong: the
/// area of the face along the spline is 7 times the length of the spline, 15.152772062067 mm. OpenCascade says 104.38 for
/// 106.07 mm2. The other faces are flat: two of 14, one of 70 and two of 38.534052324875 mm2.
#[test]
fn the_wavy_spline_has_the_area_of_its_length() {
    let step = placed::read("extrusion_wavy", false).unwrap();
    let mut shapes = Shapes::default();
    let bodies = placed::bodies(&step).unwrap();
    let body = faces::body(&mut shapes, &bodies[0]).unwrap();
    let area = body::measure(&shapes, &body).unwrap().area;
    let exact = 7.0 * 15.152772062067 + 2.0 * 14.0 + 70.0 + 2.0 * 38.534052324875;
    assert!((area - exact).abs() < 1e-5 * exact, "{area}, not {exact}");
}

/// The mending leaves sound files alone, among them one with hollows, whose faces look into them, and balls.
#[test]
fn only_faulty_files_are_mended() {
    let told = |case: &judged::Case| {
        let repairs = placed::read(case.word("file"), false).unwrap().repairs;
        repairs.iter().map(|repair| repair.to_string()).collect::<Vec<_>>().join("; ")
    };
    for case in judged::cases("step_shapes") {
        let said = told(&case);
        assert!(!said.contains("looked into it") && !said.contains("surface bodies"), "{}: {said}", case.name);
    }
    for case in judged::cases("step_open") {
        let said = told(&case);
        assert!(said.contains("looked into it") || said.contains("surface bodies"), "{}: {said}", case.name);
    }
}
