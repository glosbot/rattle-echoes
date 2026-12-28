// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What is not made, and what the errors say.

use crate::parts::{Part, circle, rectangle};
use crate::{face, refused, try_shell};
use body::Body;
use feature::{OwnWall, Shell, shell};
use num::Fault;

fn block() -> Part {
    Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0)
}

#[test]
fn walls_that_are_none() {
    let block = block();
    for (inside, outside) in [(0.0, 0.0), (-1.0, 0.0), (0.0, -1.0), (2.0, -1.0), (f64::NAN, 1.0), (f64::INFINITY, 0.0)]
    {
        let text = refused(&block, &[], inside, outside);
        assert!(text.contains("make no wall"), "{text}");
    }
}

#[test]
fn faces_that_are_not_there() {
    let block = block();
    assert!(refused(&block, &[6], 1.0, 0.0).contains("no face 6"));
    assert!(refused(&block, &[0, 1, 2, 3, 4, 5], 1.0, 0.0).contains("not open"));
    let others = [OwnWall { face: 2, inside: 1.0, outside: 0.0 }];
    let step = Shell { open: &[2], inside: 1.0, others: &others, ..Shell::default() };
    assert!(try_shell(&block, &step).err().expect("open and a wall").text.contains("face 2 is open"));
}

#[test]
fn a_surface_body() {
    let block = block();
    let sheet = Body { solid: false, ..block.body.clone() };
    let step = Shell { inside: 1.0, ..Shell::default() };
    let error = shell(&mut block.shapes.clone(), &sheet, &block.topology, &step).unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
}

#[test]
fn a_cylinder_that_vanishes() {
    let rod = Part::prism(&[circle(0.0, 0.0, 3.0)], 0.0, 20.0);
    let top = face(&rod, 0.0, 0.0, 20.0);
    for inside in [3.0 - 1e-7, 3.0, 3.0 + 1e-7, 4.0] {
        let text = refused(&rod, &[top], inside, 0.0);
        assert!(text.contains("a cylinder with the radius 3 mm") && text.contains("vanishes"), "{inside}: {text}");
    }
}

#[test]
fn walls_of_different_thickness_beside_a_rounding() {
    let mut block = block();
    let upright = block.edges(|p| p.x.abs() == 20.0 && p.y.abs() == 15.0);
    let block = block.round(upright, 5.0);
    let others = [OwnWall { face: face(&block, 20.0, 0.0, 10.0), inside: 3.0, outside: 0.0 }];
    let step = Shell { inside: 1.0, others: &others, ..Shell::default() };
    let text = try_shell(&block, &step).err().expect("a step in the skin").text;
    assert!(text.contains("different thickness") && text.contains("(20, 0, 10)"), "{text}");
}
