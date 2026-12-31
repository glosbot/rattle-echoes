// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where bevels end: at pins and holes, in slanted faces, in corners of many faces, and before edges without one.
//! Most cases are made in a second way: first the bevel, then what it ends at.

use crate::clean;
use crate::parts::*;
use body::{Body, Shapes, cut};
use feature::{Axis, Bevel, BevelCorner, BevelSize, Revolve, chamfer_with, pyramid, revolve};
use geom::Frame;
use num::Fault;
use std::f64::consts::TAU;

fn sound(part: &Part, faces: usize) {
    clean(part);
    assert_eq!(part.topology.faces.len(), faces);
}

#[test]
fn at_a_pin_and_at_a_hole() {
    for off in [0.0, 3.0, -3.0] {
        let mut shapes = Shapes::default();
        let plate = prism(&mut shapes, &[rectangle(40.0, 20.0)], 0.0, 10.0);
        let pin = prism(&mut shapes, &[circle(0.0, 10.0 + off, 5.0)], -1.0, 16.0);
        let mut plain = Part::new(shapes.clone(), plate.clone());
        let edge = plain.edges(|p| p.z == 10.0 && p.y == 10.0);
        let first = plain.bevel(edge, 1.0);
        for (body, second, faces) in [
            (body::join(&shapes, &[&plate, &pin]), body::join(&first.shapes, &[&first.body, &pin]), 12),
            (cut(&shapes, &plate, &[&pin]), cut(&first.shapes, &first.body, &[&pin]), 10),
        ] {
            let mut part = Part::new(shapes.clone(), body.unwrap());
            let edges = part.edges(|p| p.z == 10.0 && p.y == 10.0);
            assert_eq!(edges.len(), 2);
            let done = part.bevel(edges, 1.0);
            close(done.volume(), Part::new(first.shapes.clone(), second.unwrap()).volume());
            sound(&done, faces);
        }
    }
}

/// A disc of 10 mm from which a slanted plane takes a part: the plane runs through x = 4 at the bottom.
fn slanted(shapes: &mut Shapes, disc: &Body, lean: f64) -> Body {
    let place = Frame::new(v(4.0, 0.0, 0.0), v(1.0, 0.0, lean), v(0.0, 1.0, 0.0)).unwrap();
    let beside = placed(shapes, place, &[rectangle(90.0, 90.0)], 0.0, 40.0);
    cut(shapes, disc, &[&beside]).unwrap()
}

#[test]
fn along_an_arc_in_a_slanted_face() {
    // With the last lean and size the upper face becomes a whole circle, which the slanted face does not reach any more
    for lean in [0.5, 0.2, -0.2, 1.0, 0.05, -0.5] {
        for d in [0.7, 1.0, 2.1] {
            let mut shapes = Shapes::default();
            let disc = prism(&mut shapes, &[circle(0.0, 0.0, 10.0)], 0.0, 10.0);
            let body = slanted(&mut shapes, &disc, lean);
            let mut part = Part::new(shapes.clone(), body);
            let done = part.bevel(part.edges(|p| p.z == 10.0 && p.x < -9.9), d);
            let mut plain = Part::new(shapes, disc);
            let mut whole = plain.bevel(plain.edges(|p| p.z == 10.0), d);
            let second = slanted(&mut whole.shapes, &whole.body, lean);
            close(done.volume(), Part::new(whole.shapes, second).volume());
            sound(&done, 5);
        }
    }
}

#[test]
fn beside_a_flat_cone() {
    for degrees in [2.0f64, 5.0, 10.0] {
        let slope = degrees.to_radians();
        let mut shapes = Shapes::default();
        let border = polygon(&[(0.0, 0.0), (12.0, 0.0), (12.0, 5.0), (0.0, 5.0 + 12.0 * slope.tan())]);
        let place = Frame::new(v(0.0, 0.0, 0.0), v(0.0, -1.0, 0.0), v(1.0, 0.0, 0.0)).unwrap();
        let axis = Axis { origin: v(0.0, 0.0, 0.0), direction: v(0.0, 0.0, 1.0) };
        let step = Revolve { place, borders: &[border], axis, start: 0.0, end: TAU, solid: true };
        let body = revolve(&mut shapes, &step).unwrap();
        let mut part = Part::new(shapes, body);
        let done = part.bevel(part.edges(|p| (p.z - 5.0).abs() < 1e-6), 1.0);
        close(part.volume() - done.volume(), TAU * (12.0 - slope.cos() / 3.0) * slope.cos() / 2.0);
        sound(&done, 4);
    }
}

#[test]
fn below_a_block_that_stands_out() {
    let mut shapes = Shapes::default();
    let plate = prism(&mut shapes, &[rectangle(40.0, 20.0)], 0.0, 10.0);
    let block = prism(&mut shapes, &[rectangle(10.0, 30.0)], 10.0, 16.0);
    let body = body::join(&shapes, &[&plate, &block]).unwrap();
    let mut part = Part::new(shapes, body);
    let edges = part.edges(|p| p.z == 10.0 && p.y == 10.0 && p.x.abs() > 5.0);
    assert_eq!(edges.len(), 2);
    let done = part.bevel(edges, 1.0);
    close(part.volume() - done.volume(), 2.0 * 15.0 / 2.0);
    clean(&done);
}

/// Four, five and six bevels meet in the tip of a pyramid. Where they are only cut to each other, the planes of the bevels
/// make a flatter pyramid, and the flat face takes its tip away.
#[test]
fn in_the_tip_of_a_pyramid() {
    let (wide, height, d) = (10.0, 12.0, 1.0);
    for sides in [4, 5, 6] {
        let mut shapes = Shapes::default();
        let body = pyramid(&mut shapes, &Frame::WORLD, sides, [wide, 0.0], height).unwrap();
        let mut part = Part::new(shapes, body);
        let edges = part.edges(|p| p.z > 1.0);
        for count in 1..sides as usize {
            sound(&part.bevel(edges[..count].to_vec(), d), sides as usize + 1 + count);
        }
        let mut with = |corner| {
            let bevel = Bevel { edges: edges.clone(), size: BevelSize::Equal(d) };
            let body = chamfer_with(&mut part.shapes, &part.body, &part.topology, &[bevel], corner);
            body.map(|body| Part::new(part.shapes.clone(), body))
        };
        let (tip, mitre) = (with(BevelCorner::Tip).unwrap(), with(BevelCorner::Mitre).unwrap());
        assert_eq!(with(BevelCorner::Soft).err().unwrap().fault, Fault::Missing);
        sound(&tip, 2 * sides as usize + 2);
        sound(&mitre, 2 * sides as usize + 1);
        // Seen from the tip downwards: an edge goes t·(wide, -height); a bevel begins on a face d beside it. On the middle
        // line of the face two of them meet.
        let half = TAU / f64::from(sides) / 2.0;
        let edge = v(wide, 0.0, -height);
        let middle = v(wide * half.cos() * half.cos(), wide * half.cos() * half.sin(), -height);
        let sine = edge.cross(middle).length() / edge.length() / middle.length();
        let meet = middle.unit().unwrap() * (d / sine);
        // The plane of a bevel through this place and the one on the other side of the edge
        let rise = edge.cross(v(0.0, 1.0, 0.0)).unit().unwrap();
        let top = meet.dot(rise) / rise.z;
        // Between the flat face and the top stands a pyramid over a polygon with a corner in each such place
        let radius = meet.x.hypot(meet.y);
        let area = f64::from(sides) * radius * radius * (2.0 * half).sin() / 2.0;
        close(mitre.volume() - tip.volume(), area * (top - meet.z) / 3.0);
    }
}

#[test]
fn before_an_edge_without_a_bevel() {
    let mut part = Part::prism(&[rounded(20.0, 30.0, 4.0)], 0.0, 10.0);
    for edge in part.edges(|p| p.z == 10.0) {
        let length = part.topology.edges[edge as usize].length;
        let done = part.bevel(vec![edge], 1.0);
        let arc = TAU / 4.0 * (4.0 - 1.0 / 3.0) / 2.0;
        close(part.volume() - done.volume(), if length < 7.0 { arc } else { length / 2.0 });
        sound(&done, 13);
    }
}

/// A plate with a pin on its long edge, lines and arcs around it with different sizes.
#[test]
fn at_a_pin_and_with_steps() {
    for bottom in [-1.0, 10.0] {
        for off in [0.0, 2.5, -3.0] {
            let mut shapes = Shapes::default();
            let plate = prism(&mut shapes, &[rounded(40.0, 20.0, 4.0)], 0.0, 10.0);
            let pin = prism(&mut shapes, &[circle(0.0, 10.0 + off, 5.0)], bottom, 16.0);
            let mut plain = Part::new(shapes.clone(), plate.clone());
            let bevels = |part: &Part| {
                let top = part.edges(|p| p.z == 10.0 && (p.y.abs() > 9.9 || p.x.abs() > 16.0));
                let round =
                    |edge: &u32| matches!(part.topology.edges[*edge as usize].curve.curve, geom::Curve::Circle { .. });
                let own = |edge: &u32| !round(edge) || part.topology.edges[*edge as usize].length < 6.4;
                let kept = |edge: &u32| {
                    let curve = &part.topology.edges[*edge as usize].curve;
                    let middle = curve.curve.point((curve.start + curve.end) / 2.0);
                    middle.x.abs() > 5.0 || middle.y < 0.0 || part.topology.edges[*edge as usize].length > 20.0
                };
                let top = top.into_iter().filter(own).filter(kept);
                let (arcs, lines): (Vec<u32>, Vec<u32>) = top.partition(round);
                assert_eq!(arcs.len(), 4);
                [
                    Bevel { edges: lines, size: BevelSize::Equal(2.0) },
                    Bevel { edges: arcs, size: BevelSize::Equal(1.0) },
                ]
            };
            let steps = bevels(&plain);
            let first = feature::chamfer(&mut plain.shapes, &plain.body, &plain.topology, &steps).unwrap();
            let mut part = Part::new(shapes.clone(), body::join(&shapes, &[&plate, &pin]).unwrap());
            let steps = bevels(&part);
            let done = feature::chamfer(&mut part.shapes, &part.body, &part.topology, &steps);
            let done = Part::new(part.shapes.clone(), done.unwrap_or_else(|e| panic!("{bottom} {off} {e:?}")));
            // The plate, 5 lines, 4 arcs, 8 steps and the pin, which divides a side of the plate when it goes down there
            sound(&done, if bottom < 0.0 { 11 + 5 + 4 + 8 + 3 } else { 10 + 5 + 4 + 8 + 3 });
            if bottom < 0.0 {
                let second = body::join(&plain.shapes, &[&first, &pin]).unwrap();
                close(done.volume(), Part::new(plain.shapes.clone(), second).volume());
            }
        }
    }
}
