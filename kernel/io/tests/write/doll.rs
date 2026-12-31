// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A turned body with a wedge cut out, divided at two heights.

use crate::bodies::v;
use crate::step::alone;
use body::{Body, Shapes, common, cut, topology};
use feature::{Axis, Extrude, Revolve, cuboid, extrude, moved, revolve, scale};
use geom::{Curve, Frame, Segment, Surface};
use io::step;
use num::Vec3;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn line(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    Segment { curve: Curve::Line { origin: from, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

fn arc(x: f64, y: f64, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame { origin: v(x, y, 0.0), ..Frame::WORLD }, radius }, start, end }
}

fn doll(shapes: &mut Shapes) -> Body {
    // A belly and a head whose middles lie on the axis, and a hollow neck that touches both
    let (belly, head, neck) = ([16.0, 19.0], [41.0, 13.0], 8.0f64);
    let (apart, one, two) = (head[0] - belly[0], belly[1] + neck, head[1] + neck);
    let up: f64 = (one * one - two * two + apart * apart) / (2.0 * apart);
    let out = (one * one - up * up).sqrt();
    let height = belly[0] + up;
    let foot = f64::sqrt(belly[1] * belly[1] - belly[0] * belly[0]);
    let (low, high) = ((height - belly[0]).atan2(out), (height - head[0]).atan2(out));
    let pieces = [
        line(Vec3::ZERO, v(foot, 0.0, 0.0)),
        arc(0.0, belly[0], belly[1], (-belly[0]).atan2(foot), low),
        arc(out, height, neck, low + PI, high + PI),
        arc(0.0, head[0], head[1], high, FRAC_PI_2),
        line(v(0.0, 54.0, 0.0), Vec3::ZERO),
    ];
    let border = [(0..).zip(pieces).collect()];
    let place = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    revolve(shapes, &Revolve { place, borders: &border, axis, start: 0.0, end: TAU, solid: true }).unwrap()
}

/// The neck between the heights 29 and 37 without a wedge of 100 degrees. Where the hollow face
/// goes on into the head its border is a spline with short pieces at its ends. The writer summed over them in steps that
/// were too long, found 0.016 mm² less than the face has, and took that for another part of the ring.
#[test]
fn the_neck_of_a_doll_is_read_as_it_is() {
    let mut shapes = Shapes::default();
    let whole = doll(&mut shapes);
    let (side, out) = (35.0 * 50f64.to_radians().sin(), -35.0 * 50f64.to_radians().cos());
    let corners = [Vec3::ZERO, v(-side, out, 0.0), v(side, out, 0.0)];
    let border = [(0..).zip((0..3).map(|i| line(corners[i], corners[(i + 1) % 3]))).collect()];
    let place = Frame::WORLD;
    let step = Extrude { place, borders: &border, start: -5.0, end: 65.0, taper: [0.0; 2], solid: true };
    let front = extrude(&mut shapes, &step).unwrap();
    let slab = cuboid(&mut shapes, &Frame { origin: Vec3::Z * 33.0, ..place }, v(80.0, 80.0, 8.0)).unwrap();
    let inside = moved(&mut shapes, &whole, &scale(Vec3::Z * 27.0, 0.9).unwrap()).unwrap();
    let neck = cut(&shapes, &common(&shapes, &[&whole, &slab]).unwrap(), &[&front]).unwrap();
    for body in [cut(&shapes, &neck, &[&inside]).unwrap(), neck] {
        let written = step::model(&alone(&shapes, "neck", &body)).unwrap();
        assert!(written.notes.is_empty(), "{:?}", written.notes);
        let faces = topology(&shapes, &body).unwrap().faces;
        let ring = |face: &&body::Face| matches!(shapes.surfaces[face.surface as usize], Surface::Torus { minor, .. } if minor == 8.0);
        // 260 degrees around the axis, from z = 29 to where the arcs of neck and head touch
        assert!((faces.iter().find(ring).unwrap().area - 469.798_395_84).abs() < 1e-5);
    }
}
