// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Wide roundings made in two ways: over a hole or a pin beside the edge, and first without it.

use crate::parts::*;
use body::{Body, Shapes};
use num::Fault;

const LONG: f64 = 40.0;
const HIGH: f64 = 20.0;

fn cuboid(shapes: &mut Shapes, size: [f64; 3], [x, y, z]: [f64; 3]) -> Body {
    let [a, b, c] = size;
    prism(shapes, &[polygon(&[(x, y), (x + a, y), (x + a, y + b), (x, y + b)])], z, z + c)
}

/// Rounds the body that the tool has changed, and changes the rounded one. Both have to be the same.
#[track_caller]
fn both_ways(
    shapes: &Shapes,
    plain: &Body,
    radius: f64,
    along: impl Fn(num::Vec3) -> bool + Copy,
    tool: &Body,
    joins: bool,
) {
    let make = |shapes: &Shapes, body: &Body| {
        let made = if joins { body::join(shapes, &[body, tool]) } else { body::cut(shapes, body, &[tool]) };
        made.expect("a body")
    };
    let mut part = Part::new(shapes.clone(), make(shapes, plain));
    let edges = part.edges(along);
    let done = part.round(edges, radius);
    let mut first = Part::new(shapes.clone(), plain.clone());
    let edges = first.edges(along);
    let rounded = first.round(edges, radius);
    let second = Part::new(rounded.shapes.clone(), make(&rounded.shapes, &rounded.body));
    let (one, other) = (done.volume(), second.volume());
    assert!((one - other).abs() < 1e-4, "radius {radius}: {one} and {other}");
    assert_eq!(done.topology.faces.len(), second.topology.faces.len(), "radius {radius}");
}

fn upper(p: num::Vec3) -> bool {
    p.y.abs() < 1e-9 && p.z == HIGH && (p.x - 20.0).abs() > 0.1 || (p.x == 20.0 && p.y == 0.0 && p.z == HIGH)
}

#[test]
fn a_hole_and_a_pin_beside_the_edge() {
    let mut shapes = Shapes::default();
    let block = cuboid(&mut shapes, [LONG, 30.0, HIGH], [0.0; 3]);
    // Beside the edge, and across it
    for beside in [3.0, 0.5] {
        let hole = prism(&mut shapes, &[circle(20.0, beside, 1.5)], -1.0, 25.0);
        let pin = prism(&mut shapes, &[circle(20.0, beside, 1.5)], 5.0, 30.0);
        for radius in [1.0, 2.0, 4.0, 6.0] {
            both_ways(&shapes, &block, radius, upper, &hole, false);
            if beside > 1.0 {
                both_ways(&shapes, &block, radius, upper, &pin, true);
            }
        }
    }
}

/// The ball runs into a wall behind the edge, and at an inner edge out over the end of the floor.
#[test]
fn a_wall_and_the_end_of_a_ledge() {
    let mut shapes = Shapes::default();
    let block = cuboid(&mut shapes, [LONG, 30.0, HIGH], [0.0; 3]);
    let wall = cuboid(&mut shapes, [LONG, 27.0, 25.0], [0.0, 3.0, 5.0]);
    for radius in [2.0, 4.0, 6.0] {
        both_ways(&shapes, &block, radius, upper, &wall, true);
    }
    let floor = cuboid(&mut shapes, [LONG, 30.0, 5.0], [0.0; 3]);
    let back = cuboid(&mut shapes, [LONG, 5.0, HIGH], [0.0; 3]);
    let corner = body::join(&shapes, &[&floor, &back]).expect("a corner");
    let away = cuboid(&mut shapes, [LONG + 2.0, 30.0, 30.0], [-1.0, 8.0, -1.0]);
    for radius in [2.0, 4.0, 6.0] {
        both_ways(&shapes, &corner, radius, |p| p.y == 5.0 && p.z == 5.0, &away, false);
    }
}

/// A bevel, and a small step, are gone when a large ball has rolled over them.
#[test]
fn a_bevel_and_a_step_that_the_ball_covers() {
    let mut shapes = Shapes::default();
    let block = cuboid(&mut shapes, [LONG, 30.0, HIGH], [0.0; 3]);
    let mut plain = Part::new(shapes.clone(), block.clone());
    let edges = plain.edges(upper);
    let mut bevelled = plain.bevel(edges.clone(), 2.0);
    let step = cuboid(&mut shapes, [LONG + 2.0, 2.0, 2.0], [-1.0, -1.0, 19.0]);
    let mut stepped = Part::new(shapes.clone(), body::cut(&shapes, &block, &[&step]).expect("a step"));
    for radius in [5.0, 8.0] {
        let wanted = plain.round(edges.clone(), radius).volume();
        for (part, bevel) in [(&mut bevelled, true), (&mut stepped, false)] {
            for both in [true, false] {
                // Along one edge alone a ball of 5 finds room on the bevel
                if bevel && !both && radius < 6.8 {
                    continue;
                }
                let edge = part.edges(|p| {
                    p.z == HIGH && (0.5..2.5).contains(&p.y) || both && p.y == 0.0 && p.z > 17.0 && p.x == 20.0
                });
                assert_eq!(edge.len(), if both { 2 } else { 1 });
                let done = part.round(edge, radius);
                assert!((done.volume() - wanted).abs() < 1e-4, "{} and {wanted}", done.volume());
                assert_eq!(done.topology.faces.len(), 7);
            }
        }
    }
}

#[test]
fn no_room_under_the_ball() {
    let mut shapes = Shapes::default();
    let plate = cuboid(&mut shapes, [LONG, 30.0, 5.0], [0.0; 3]);
    let mut part = Part::new(shapes, plate);
    let edge = part.edges(|p| p.y == 0.0 && p.z == 5.0);
    for radius in [0.0, -1.0, 6.0, 8.0, f64::NAN] {
        let error = part.try_round(edge.clone(), radius).err().expect("refused");
        assert_eq!(error.fault, Fault::Refused, "{error}");
    }
}
