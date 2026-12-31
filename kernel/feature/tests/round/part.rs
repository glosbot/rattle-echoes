// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings of a part of a chain: they end flat where the edge goes on.

use crate::parts::{Part, circle, close, rectangle, rounded, sum, v};
use body::cut;
use feature::{Radius, Rounding, fillet, tangent_chain};
use num::{Result, Vec3};
use std::f64::consts::PI;

fn round(part: &mut Part, edges: Vec<u32>, radius: f64) -> Result<Part> {
    let rounding = Rounding { edges, radius: Radius::Constant(radius), smooth: false };
    let body = fillet(&mut part.shapes, &part.body, &part.topology, &[rounding], true)?;
    let made = Part::new(part.shapes.clone(), body);
    crate::full::lies_on_its_surfaces(&made);
    Ok(made)
}

fn taken(r: f64) -> f64 {
    (1.0 - PI / 4.0) * r * r
}

/// What a rounding takes off the rim of a quarter of a pin.
fn quarter(big: f64, r: f64) -> f64 {
    PI / 2.0 * (big - 0.223_366_f64 * r) * taken(r)
}

fn plate() -> Part {
    Part::prism(&[rounded(40.0, 30.0, 8.0)], 0.0, 10.0)
}

#[test]
fn one_side_of_a_plate_with_round_corners() {
    let mut part = plate();
    let edges = part.edges(|p| p.z > 9.0 && p.y < -14.9);
    assert_eq!(edges.len(), 1);
    assert_eq!(tangent_chain(&part.shapes, &part.topology, &edges).expect("a chain").len(), 8);
    let made = round(&mut part, edges, 3.0).expect("a rounding of one side");
    close(part.volume() - made.volume(), taken(3.0) * 24.0);
    // Ten faces, the rounding and its two flat ends
    assert_eq!(made.topology.faces.len(), 13);
}

#[test]
fn one_corner_and_a_corner_with_a_side() {
    let mut part = plate();
    let corner = part.edges(|p| p.z > 9.0 && p.y < -9.0 && p.x > 13.0 && p.x < 19.5);
    assert_eq!(corner.len(), 1);
    let made = round(&mut part, corner.clone(), 3.0).expect("a rounding of one corner");
    assert!((part.volume() - made.volume() - quarter(8.0, 3.0)).abs() < 1e-3);
    let mut both = corner;
    both.extend(part.edges(|p| p.z > 9.0 && p.y < -14.9));
    let made = round(&mut part, both, 3.0).expect("a rounding of a corner and a side");
    assert!((part.volume() - made.volume() - quarter(8.0, 3.0) - taken(3.0) * 24.0).abs() < 1e-3);
    assert_eq!(made.topology.faces.len(), 14);
}

#[test]
fn inner_edges_end_flat_as_well() {
    // The floor of a pocket with round corners
    let mut shapes = body::Shapes::default();
    let block = crate::parts::prism(&mut shapes, &[rectangle(60.0, 50.0)], 0.0, 20.0);
    let pocket = crate::parts::prism(&mut shapes, &[rounded(40.0, 30.0, 8.0)], 10.0, 30.0);
    let body = cut(&shapes, &block, &[&pocket]).expect("a pocket");
    let mut part = Part::new(shapes, body);
    let edges = part.edges(|p| (p.z - 10.0).abs() < 1e-6 && (p.x - 20.0).abs() < 0.1);
    assert_eq!(edges.len(), 1);
    let made = round(&mut part, edges, 3.0).expect("a rounding");
    close(made.volume() - part.volume(), taken(3.0) * 14.0);
}

/// A slanted cut through a rounded plate: its rim is made of lines and ovals.
fn slanted() -> Part {
    let mut shapes = body::Shapes::default();
    let plate = crate::parts::prism(&mut shapes, &[rounded(40.0, 30.0, 10.0)], 0.0, 40.0);
    let up = v(0.3, 0.1, 1.0).unit().expect("a way");
    let place = geom::Frame::around(v(0.0, 0.0, 15.0), up).expect("a frame");
    let block = crate::parts::placed(&mut shapes, place, &[rectangle(90.0, 90.0)], 0.0, 60.0);
    let body = cut(&shapes, &plate, &[&block]).expect("a slanted plate");
    Part::new(shapes, body)
}

#[test]
fn a_part_of_a_slanted_rim() {
    // The parts of the rim take off together what the whole takes off
    let mut part = slanted();
    let rim = part.edges(|p| p.z > 5.0 && (p - v(0.0, 0.0, 15.0)).dot(v(0.3, 0.1, 1.0)).abs() < 1e-6);
    assert_eq!(rim.len(), 8);
    let whole = part.volume() - round(&mut part, rim.clone(), 2.0).expect("the whole rim").volume();
    let mut sum = 0.0;
    for edge in &rim {
        let made = round(&mut part, vec![*edge], 2.0).expect("one edge of the rim");
        // Beside a slanted rim the ball leaves the flat wall a little before or behind the end of the edge
        let more = made.topology.faces.len() - part.topology.faces.len();
        assert!((3..=5).contains(&more), "{more} more faces");
        assert!(made.topology.faces.iter().all(|face| face.area > 0.3), "a crumb");
        made.lies_on_its_surfaces();
        sum += part.volume() - made.volume();
    }
    assert!((sum - whole).abs() < 2e-3, "{sum} and {whole}");
}

#[test]
fn a_full_circle_has_no_ends() {
    let mut part = Part::prism(&[circle(0.0, 0.0, 10.0)], 0.0, 10.0);
    let rim = part.edges(|p: Vec3| p.z > 9.0);
    assert_eq!(round(&mut part, rim, 2.0).expect("a rim").topology.faces.len(), 4);
}

/// Around a corner whose radius is smaller than its own a rounding reaches to the axis of the corner. Alone it ends in
/// the two planes through that axis.
#[test]
fn a_corner_alone_with_a_larger_rounding() {
    for (c, r) in [(3.0, 5.0), (3.0, 4.0), (6.0, 6.5)] {
        let mut part = Part::prism(&[rounded(40.0, 30.0, c)], 0.0, 10.0);
        let (x, y) = (20.0 - c * 0.35, 15.0 - c * 0.35);
        let corner = part.edges(|p| p.z == 10.0 && p.x > x && p.y > y);
        assert_eq!(corner.len(), 1);
        let made = round(&mut part, corner, r).expect("a rounding of one corner");
        // The cross-section between the wall, the ball and the axis, turned by a right angle. At h from the wall the ball
        // lies r - sqrt(r² - (r - h)²) below the top. Even in the angle, because it leaves the wall upright
        let last = ((r - c) / r).acos();
        let slice = |turn: f64| {
            let h = r * (1.0 - turn.cos());
            (r - r * turn.sin()) * (c - h) * r * turn.sin()
        };
        let taken = PI / 2.0 * sum(0.0, last, slice);
        close(made.volume(), part.volume() - taken);
    }
}
