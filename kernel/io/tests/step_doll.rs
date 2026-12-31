// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The shawl of a hollow nesting doll: a slab of a body that is turned from three arcs, hollowed by a copy of itself and
//! opened by a wedge. Its faces on the ring of the neck are partly read as another part of their surface if the area that
//! `step::model` finds for them is not the one that the faces have, to 0.00001 of the body.

use body::{Body, Shapes, common, cut, topology};
use feature::{Axis, Extrude, Revolve, extrude, moved, revolve, scale};
use geom::{Curve, Frame, Segment};
use io::step;
use io::{Item, Part, Scene};
use num::Vec3;
use std::f64::consts::{FRAC_PI_2, TAU};

const BELLY: [f64; 2] = [16.0, 19.0];
const HEAD: [f64; 2] = [41.0, 13.0];
const NECK: f64 = 8.0;

fn line(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    let curve = Curve::Line { origin: from, direction: way.unit().unwrap() };
    Segment { curve, start: 0.0, end: way.length() }
}

fn arc(centre: Vec3, radius: f64, from: f64, to: f64) -> Segment {
    let frame = Frame { origin: centre, ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start: from, end: to }
}

/// The doll: three arcs that go on into each other, turned around z.
fn doll(shapes: &mut Shapes) -> Body {
    let (belly, head) = (BELLY[1], HEAD[1]);
    let (apart, one, two) = (HEAD[0] - BELLY[0], belly + NECK, head + NECK);
    let up = (one * one - two * two + apart * apart) / (2.0 * apart);
    let neck = Vec3::new((one * one - up * up).sqrt(), BELLY[0] + up, 0.0);
    let (low, high) = (Vec3::Y * BELLY[0], Vec3::Y * HEAD[0]);
    let angle = |from: Vec3, to: Vec3| (to - from).y.atan2((to - from).x);
    let turn = |a: f64| if a < 0.0 { a + TAU } else { a };
    let foot = (belly * belly - BELLY[0] * BELLY[0]).sqrt();
    let outline: Vec<(u32, Segment)> = (0..)
        .zip([
            line(Vec3::ZERO, Vec3::X * foot),
            arc(low, belly, (-BELLY[0]).atan2(foot), angle(low, neck)),
            arc(neck, NECK, turn(angle(neck, low)), turn(angle(neck, high))),
            arc(high, head, angle(high, neck), FRAC_PI_2),
            line(Vec3::Y * (HEAD[0] + head), Vec3::ZERO),
        ])
        .collect();
    let place = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let borders = std::slice::from_ref(&outline);
    revolve(shapes, &Revolve { place, borders, axis, start: 0.0, end: TAU, solid: true }).unwrap()
}

/// A flat polygon pushed up from the height `from`.
fn prism(shapes: &mut Shapes, corners: &[(f64, f64)], from: f64, height: f64) -> Body {
    let place = Frame { origin: Vec3::Z * from, ..Frame::WORLD };
    let at = |i: usize| Vec3::new(corners[i % corners.len()].0, corners[i % corners.len()].1, 0.0);
    let border: Vec<(u32, Segment)> = (0..corners.len()).map(|i| (i as u32, line(at(i), at(i + 1)))).collect();
    let borders = std::slice::from_ref(&border);
    extrude(shapes, &Extrude { place, borders, start: 0.0, end: height, taper: [0.0; 2], solid: true }).unwrap()
}

#[test]
fn the_shawl_of_the_nest() {
    let mut shapes = Shapes::default();
    let doll = doll(&mut shapes);
    let slab = prism(&mut shapes, &[(-30.0, -30.0), (30.0, -30.0), (30.0, 30.0), (-30.0, 30.0)], 29.0, 8.0);
    let shawl = common(&shapes, &[&doll, &slab]).unwrap();
    let inside = moved(&mut shapes, &doll, &scale(Vec3::Z * 27.0, 0.9).unwrap()).unwrap();
    let (side, out) = (35.0 * 50f64.to_radians().sin(), 35.0 * 50f64.to_radians().cos());
    let front = prism(&mut shapes, &[(0.0, 0.0), (-side, -out), (side, -out)], -5.0, 70.0);
    let body = cut(&shapes, &shawl, &[&inside, &front]).unwrap();
    let items = vec![Item { name: "shawl", part: 0, place: None }];
    let parts = vec![Part { name: "shawl", body: &body, look: None, faces: Vec::new() }];
    let scene = Scene { name: "shawl", program: "test", shapes: &shapes, looks: Vec::new(), parts, items };
    let made = step::model(&scene).unwrap();
    // The two faces on the rings of the neck by the formula for a zone of a ring, 260 degrees of it: they are what is
    // measured, and the sum that asks how another program reads them has to find the same
    let faces = topology(&shapes, &body).unwrap().faces;
    for area in [469.798_395_8, 365.841_259_6] {
        assert!(faces.iter().any(|face| (face.area - area).abs() < 1e-6), "no face of {area} mm2");
    }
    assert!(made.notes.is_empty(), "{:?}", made.notes);
}
