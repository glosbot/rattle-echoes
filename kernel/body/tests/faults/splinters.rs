// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies whose faces almost lie in each other, or meet in one circle, after which no face without a size stays.

use crate::make::*;
use body::{Body, Mesh, Shapes, cut, intersect, join, topology};
use geom::{Frame, Surface};
use num::Vec3;
use std::f64::consts::PI;

/// No face has less than this area in mm2, and the body has the faces, the volume and the area of the formula.
fn whole(shapes: &Shapes, body: &Body, faces: usize, volume: f64, area: f64) {
    let found = topology(shapes, body).expect("faces and edges");
    let smallest = found.faces.iter().map(|face| face.area).fold(f64::INFINITY, f64::min);
    assert!(smallest > 1e-9, "a face of {smallest:e} mm2");
    assert_eq!(found.faces.len(), faces);
    let [own_volume, own_area] = size(shapes, body);
    near("volume", own_volume, volume, 1e-4);
    near("area", own_area, area, 1e-3);
}

/// A box that stands on another one, tilted by a millionth: it reaches up to 0.000006 mm into it.
#[test]
fn a_box_that_leans_on_a_box() {
    let mut shapes = Shapes::default();
    let low = block(&mut shapes, Vec3::ZERO, v(10.0, 8.0, 5.0)).unwrap();
    let (sin, cos) = 1e-6f64.sin_cos();
    let place = Frame { origin: v(2.0, 2.0, 5.0), x: v(cos, 0.0, -sin), y: Vec3::Y, z: v(sin, 0.0, cos) };
    let high = raise(&mut shapes, place, &[rectangle(at(0.0, 0.0), at(6.0, 4.0))], 0.0, 3.0).unwrap();
    // Nothing is left of the wedge: its two planes are one, and its walls have no height.
    let rest = cut(&shapes, &low, &[&high]).unwrap();
    whole(&shapes, &rest, 6, 400.0, 340.0);
    assert_eq!(counts(&shapes, &rest), [6, 12, 8]);
    let both = join(&shapes, &[&low, &high]).unwrap();
    whole(&shapes, &both, 11, 472.0, 340.0 + 108.0 - 2.0 * 24.0);
}

/// A ball through the rim of a cone's end: their chords on that circle are not the same, and the exact end has nothing
/// left outside of the ball.
#[test]
fn a_ball_through_the_rim_of_a_cone() {
    let mut shapes = Shapes::default();
    let (wide, narrow, high): (f64, f64, f64) = (1.7053918818877758, 0.689823791463039, 3.146548831780678);
    let (middle, big): (f64, f64) = (2.182206959484955, 1.1856694775236738);
    let axis = v(0.9818449789589897, 0.16090831878767986, 0.10044376654598029).unit().unwrap();
    let from = v(-7.0, -47.0, 4.3);
    let stem = cone(&mut shapes, from, wide, from + axis * high, narrow).unwrap();
    let ball = feature::sphere(&mut shapes, from + axis * middle, big).unwrap();
    // The second circle in which the ball crosses the side, as far below its middle: the other root of the same equation
    let slope = (wide - narrow) / high;
    let at_middle = wide - slope * middle;
    let over = high - middle;
    let low = 2.0 * at_middle * slope / (1.0 + slope * slope) - over;
    let height = middle + low;
    let radius = wide - slope * height;
    let frustum = PI * height * (wide * wide + wide * radius + radius * radius) / 3.0;
    let below = |deep: f64| PI * deep * deep * (3.0 * big - deep) / 3.0;
    let volume = frustum + 4.0 / 3.0 * PI * big.powi(3) - below(big + low);
    let side = PI * (wide + radius) * height.hypot(wide - radius);
    let area = PI * wide * wide + side + 2.0 * PI * big * (big - low);
    let both = join(&shapes, &[&stem, &ball]).unwrap();
    whole(&shapes, &both, 3, volume, area);
}

/// A ball through a corner of a prism: the facets cross a little before the corner, where the exact faces have a point
/// only.
#[test]
fn a_ball_through_the_corner_of_a_prism() {
    let mut shapes = Shapes::default();
    let place = Frame { origin: v(-1.0, -1.0, 3.0), x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z };
    let outline = polygon(&[at(0.0, 0.0), at(2.0, 0.0), at(0.0, 4.0)]);
    let prism = raise(&mut shapes, place, &[outline], 0.0, 3.0).unwrap();
    let ball = feature::sphere(&mut shapes, v(-1.0, 0.0, 1.0), 3.0).unwrap();
    let both = join(&shapes, &[&prism, &ball]).unwrap();
    let found = topology(&shapes, &both).unwrap();
    let smallest = found.faces.iter().map(|face| face.area).fold(f64::INFINITY, f64::min);
    assert!(smallest > 1e-9, "a face of {smallest:e} mm2");
    let shared = intersect(&shapes, &prism, &ball).unwrap();
    near("volume", size(&shapes, &both)[0] + size(&shapes, &shared)[0], 12.0 + 36.0 * PI, 1e-5);
}

/// A rod that reaches 0.001 mm into a wall: what both have in common ends in two segments of a circle. Each has a
/// straight side, so it is a face and stays.
#[test]
fn a_segment_of_a_circle_has_a_size() {
    let mut shapes = Shapes::default();
    let (r, deep, long): (f64, f64, f64) = (5.0, 0.001, 8.0);
    let wall = block(&mut shapes, v(-10.0, -10.0, 0.0), v(10.0, 0.0, 10.0)).unwrap();
    let stick = rod(&mut shapes, v(-4.0, r - deep, 5.0), v(4.0, r - deep, 5.0), r).unwrap();
    let shared = intersect(&shapes, &wall, &stick).unwrap();
    let half = ((r - deep) / r).acos();
    let segment = r * r * (half - half.sin() * half.cos());
    let chord = 2.0 * r * half.sin();
    assert_eq!(counts(&shapes, &shared)[0], 4);
    let [volume, area] = size(&shapes, &shared);
    near("volume", volume, segment * long, 1e-6);
    near("area", area, 2.0 * segment + long * (chord + 2.0 * r * half), 1e-5);
}

/// A ball at the end of a rod of its own radius, with its poles across the rod: facets of the ball came out of the rod a
/// little beside the circle in which the two touch, and left two faces of 0.0001 mm2 and a ragged edge.
#[test]
fn a_ball_at_the_end_of_its_rod() {
    let mut shapes = Shapes::default();
    let (r, long) = (18.0, 120.0);
    let stick = rod(&mut shapes, Vec3::ZERO, Vec3::X * long, r).unwrap();
    let ball = feature::sphere(&mut shapes, Vec3::X * long, r).unwrap();
    let half = 2.0 / 3.0 * PI * r * r * r;
    for both in [[&stick, &ball], [&ball, &stick]] {
        let made = join(&shapes, &both).unwrap();
        assert_eq!(counts(&shapes, &made)[..2], [3, 2], "join");
        let [volume, area] = size(&shapes, &made);
        near("volume", volume, PI * r * r * long + half, 1e-3);
        near("area", area, PI * r * r + 2.0 * PI * r * long + 2.0 * PI * r * r, 1e-3);
        let made = intersect(&shapes, both[0], both[1]).unwrap();
        assert_eq!(counts(&shapes, &made)[..2], [2, 1], "common");
        let [volume, area] = size(&shapes, &made);
        near("volume", volume, half, 1e-3);
        near("area", area, 3.0 * PI * r * r, 1e-3);
    }
}

/// Two boxes in each other, one of them turned by less than a millionth: its top is one plane with that of the other, so
/// the wedge between them, 0.00001 mm high, is nothing. It was a body without a volume that nobody could measure.
#[test]
fn a_wedge_between_two_tops_that_are_one() {
    let mut shapes = Shapes::default();
    let sides = [rectangle(at(0.0, 0.0), at(24.0, 10.0))];
    let low = raise(&mut shapes, Frame::WORLD, &sides, 0.0, 5.0).unwrap();
    let (sin, cos) = 4.1666666e-7f64.sin_cos();
    let place = Frame { origin: Vec3::ZERO, x: v(cos, 0.0, -sin), y: Vec3::Y, z: v(sin, 0.0, cos) };
    let high = raise(&mut shapes, place, &sides, 0.0, 5.0).unwrap();
    for (a, b) in [(&low, &high), (&high, &low)] {
        let rest = cut(&shapes, a, &[b]).unwrap();
        assert!(rest.mesh.triangles.is_empty() || size(&shapes, &rest)[0] > 0.0);
        // The turned one reaches out of the other by a wedge beneath it and one at its end. There a step of 0.00001 mm is
        // left below the top: its wall and its ledge are the seventh and the eighth face
        let both = join(&shapes, &[a, b]).unwrap();
        assert_eq!(counts(&shapes, &both)[0], 8);
        let wedges = (24.0 * (24.0 * sin) / 2.0 + 5.0 * (5.0 * sin) / 2.0) * 10.0;
        // The ledge is as wide as what touches, 0.000002 mm, so a corner of the end of 50 mm2 can lie at its neighbour
        near("volume", size(&shapes, &both)[0], 1200.0 + wedges, 50.0 * 2e-6);
    }
}

/// A block with a tiny facet at a corner of its top, which leans by 0.0005 against the top, and a slope that begins in one
/// corner of the facet. The top, the facet and two walls go through one point, but the slope passes 0.0005 mm beside it:
/// the facet cannot be drawn together into that point.
#[test]
fn a_slope_that_begins_at_a_tiny_facet() {
    const WIDE: f64 = 0.0025;
    const DEEP: f64 = 9e-7;
    let points = vec![
        v(0.0, 0.0, -DEEP),
        v(0.0, WIDE, 0.0),
        v(WIDE, 0.0, 0.0),
        v(0.0, 10.0, -3.0),
        v(3.0, 10.0, 0.0),
        v(10.0, 10.0, 0.0),
        v(10.0, 0.0, 0.0),
        v(0.0, 0.0, -10.0),
        v(10.0, 0.0, -10.0),
        v(10.0, 10.0, -10.0),
        v(0.0, 10.0, -10.0),
    ];
    let faces: [&[[u32; 3]]; 8] = [
        &[[2, 6, 5], [2, 5, 4], [2, 4, 1]],
        &[[0, 2, 1]],
        &[[1, 4, 3]],
        &[[10, 7, 0], [10, 0, 1], [10, 1, 3]],
        &[[7, 8, 6], [7, 6, 2], [7, 2, 0]],
        &[[9, 10, 3], [9, 3, 4], [9, 4, 5]],
        &[[8, 9, 5], [8, 5, 6]],
        &[[7, 10, 9], [7, 9, 8]],
    ];
    let mut shapes = Shapes::default();
    let mut mesh = Mesh { points, ..Mesh::default() };
    for (number, face) in faces.iter().enumerate() {
        let [a, b, c] = face[0].map(|corner| mesh.points[corner as usize]);
        let (x, z) = ((b - a).unit().unwrap(), (b - a).cross(c - a).unit().unwrap());
        shapes.surfaces.push(Surface::Plane { frame: Frame { origin: a, x, y: z.cross(x), z } });
        mesh.triangles.extend(*face);
        mesh.surfaces.extend(face.iter().map(|_| number as u32));
    }
    let whole = Body { mesh, solid: true };
    let tool = block(&mut shapes, v(8.0, 8.0, -11.0), v(11.0, 11.0, -8.0)).unwrap();
    let rest = cut(&shapes, &whole, &[&tool]).unwrap();
    for (t, &number) in rest.mesh.triangles.iter().zip(&rest.mesh.surfaces) {
        for corner in t {
            let far = shapes.surfaces[number as usize].nearest(rest.mesh.points[*corner as usize]).distance.abs();
            assert!(far <= 2e-6, "a corner {far:e} mm beside its face {number}");
        }
    }
    near("volume", size(&shapes, &rest)[0], 1000.0 - (10.0 - WIDE) * 9.0 / 6.0 - 8.0, 1e-5);
    // The facet lies on the top and is a part of it
    assert_eq!(topology(&shapes, &rest).expect("faces and edges").faces.len(), 10);
}
