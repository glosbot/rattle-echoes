// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges chosen by a rule.

use crate::parts::{Part, circle, hole, rectangle, v};
use feature::{Rule, edges_by_rule};
use num::Fault;

fn list(part: &Part, rule: &Rule) -> Vec<u32> {
    edges_by_rule(&part.shapes, &part.topology, rule).expect("edges")
}

/// The face whose middle is there.
pub fn face(part: &Part, x: f64, y: f64, z: f64) -> u32 {
    let far = |face: &body::Face| (face.centre - v(x, y, z)).length();
    let all = part.topology.faces.iter().enumerate();
    all.min_by(|a, b| far(a.1).total_cmp(&far(b.1))).expect("a face").0 as u32
}

/// A plate of 40 x 30 x 10 with a hole of 10 and a pin of 12 that stands on it and is 8 high.
fn plate() -> Part {
    let mut shapes = body::Shapes::default();
    let plate = crate::parts::prism(&mut shapes, &[rectangle(40.0, 30.0), hole(circle(-10.0, 0.0, 5.0))], 0.0, 10.0);
    let pin = crate::parts::prism(&mut shapes, &[circle(8.0, 0.0, 6.0)], 5.0, 18.0);
    let body = body::join(&shapes, &[&plate, &pin]).expect("one body");
    Part::new(shapes, body)
}

#[test]
fn of_a_plate_with_a_hole_and_a_pin() {
    let part = plate();
    let top = face(&part, 0.0, 0.0, 10.0);
    assert_eq!(list(&part, &Rule::Face(top)).len(), 6, "four sides, the hole and the foot of the pin");
    let inner = list(&part, &Rule::Inner);
    assert_eq!(inner.len(), 1, "the foot of the pin");
    // Twelve of the block, two of the hole, one of the pin
    let outer = list(&part, &Rule::Outer);
    assert_eq!(outer.len(), 15);
    let all = list(&part, &Rule::All);
    assert_eq!(all.len(), 16);
    let mut both = [inner, outer].concat();
    both.sort_unstable();
    assert_eq!(all, both);
    let sides = [face(&part, 0.0, 15.0, 5.0), face(&part, 0.0, -15.0, 5.0)];
    let between = list(&part, &Rule::Between(&sides, &[top]));
    assert_eq!(between, part.edges(|p| (p.y.abs() - 15.0).abs() < 1e-9 && (p.z - 10.0).abs() < 1e-9));
    assert!(list(&part, &Rule::Between(&sides[..1], &sides[1..])).is_empty(), "opposite sides have no edge");
}

/// The seams beside a rounding have nothing to round.
#[test]
fn smooth_edges_are_left_out() {
    let mut part = Part::prism(&[rectangle(40.0, 30.0)], 0.0, 10.0);
    let edges = part.edges(|p| p.z == 10.0 && p.y == 15.0);
    let round = part.round(edges, 3.0);
    assert_eq!(round.topology.edges.len(), 15);
    assert_eq!(list(&round, &Rule::All).len(), 13);
    assert!(list(&round, &Rule::Inner).is_empty());
}

#[test]
fn names_that_are_wrong() {
    let part = plate();
    let fault = |rule: &Rule| edges_by_rule(&part.shapes, &part.topology, rule).expect_err("refused").fault;
    assert_eq!(fault(&Rule::Face(99)), Fault::Argument);
    assert_eq!(fault(&Rule::Between(&[], &[1])), Fault::Argument);
    assert_eq!(fault(&Rule::Between(&[1, 2], &[2])), Fault::Argument);
}
