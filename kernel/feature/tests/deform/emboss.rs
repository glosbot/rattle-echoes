// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::*;
use body::{cut, intersect, join};
use feature::deform::{Emboss, Stamp, emboss};
use feature::{Relief, Seat, cone, sphere};
use std::f64::consts::PI;

fn face_at(shapes: &Shapes, body: &Body, p: Vec3) -> u32 {
    let parts = topology(shapes, body).unwrap();
    let near = |face: &body::Face| {
        let on = |t: &u32| {
            let t = body.mesh.triangles[*t as usize].map(|i| body.mesh.points[i as usize]);
            (0..3).all(|i| (t[(i + 1) % 3] - t[i]).cross(p - t[i]).dot((t[1] - t[0]).cross(t[2] - t[0])) >= -1e-9)
                && ((t[1] - t[0]).cross(t[2] - t[0]).unit().unwrap().dot(p - t[0])).abs() < 0.01
        };
        face.triangles.iter().any(on)
    };
    parts.faces.iter().position(near).unwrap() as u32
}

fn stamped(
    shapes: &mut Shapes,
    body: &Body,
    (point, direction): (Vec3, Vec3),
    stamp: Stamp,
    relief: Relief,
) -> Result<feature::deform::Deformed> {
    let face = face_at(shapes, body, point);
    emboss(shapes, body, &Emboss { face, seat: Seat { point, direction }, stamp, relief }, WITHIN)
}

#[test]
fn leaning_walls_on_a_flat_face() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, v(-20.0, -20.0, 0.0), v(20.0, 20.0, 8.0));
    let areas = [polygon(&[[-6.0, -4.0], [6.0, -4.0], [6.0, 4.0], [-6.0, 4.0]])];
    let slope = 0.25f64.atan();
    let seat = (v(5.0, 0.0, 8.0), Vec3::Y);
    // 2 mm high the sides move in by 0.5 mm
    let frustum = integral(0.0, 2.0, |z| (12.0 - 0.5 * z) * (8.0 - 0.5 * z));
    let stamp = Stamp::Areas { areas: &areas, height: 2.0, slope };
    let up = stamped(&mut shapes, &plate, seat, stamp, Relief::Raised).unwrap();
    sound(&shapes, &up.body, 12800.0 + frustum, 1e-9);
    assert_eq!((up.gap, kinds(&shapes, &up.body)), (0.0, [11, 0, 0, 0, 0, 0]));
    let down = stamped(&mut shapes, &plate, seat, stamp, Relief::Cut).unwrap();
    sound(&shapes, &down.body, 12800.0 - frustum, 1e-9);
}

#[test]
fn a_ring_raised_and_sunk_around_a_cylinder() {
    let mut shapes = Shapes::default();
    let pin = rod(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 40.0), 12.0);
    let areas = [polygon(&[[-9.0, -4.0], [9.0, -4.0], [9.0, 4.0], [-9.0, 4.0]])];
    let seat = (v(0.0, -12.0, 20.0), Vec3::X);
    let stamp = Stamp::Areas { areas: &areas, height: 1.5, slope: 0.0 };
    let up = stamped(&mut shapes, &pin, seat, stamp, Relief::Raised).unwrap();
    let whole = 144.0 * PI * 40.0;
    sound(&shapes, &up.body, whole + 8.0 * 1.5 * (13.5 * 13.5 - 144.0) / 2.0, FACETS);
    let down = stamped(&mut shapes, &pin, seat, stamp, Relief::Cut).unwrap();
    sound(&shapes, &down.body, whole - 8.0 * 1.5 * (144.0 - 10.5 * 10.5) / 2.0, FACETS);
    assert_eq!(kinds(&shapes, &down.body), [6, 2, 0, 0, 0, 0]);
}

#[test]
fn a_disc_on_a_ball_with_leaning_walls() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::ZERO, 20.0).unwrap();
    let areas = [disc(0.0, 0.0, 8.0)];
    let seat = (v(0.0, 0.0, 20.0), Vec3::X);
    let slope = 0.5f64.atan();
    let volume = |from: f64, to: f64, wall: &dyn Fn(f64) -> f64| {
        integral(from, to, |z| 2.0 * PI * (1.0 - (wall(z) / 20.0).cos()) * (20.0 + z) * (20.0 + z))
    };
    let whole = 4.0 / 3.0 * PI * 8000.0;
    let stamp = Stamp::Areas { areas: &areas, height: 2.0, slope };
    let up = stamped(&mut shapes, &ball, seat, stamp, Relief::Raised).unwrap();
    sound(&shapes, &up.body, whole + volume(0.0, 2.0, &|z| 8.0 - 0.5 * z), FACETS);
    let down = stamped(&mut shapes, &ball, seat, stamp, Relief::Cut).unwrap();
    sound(&shapes, &down.body, whole - volume(-2.0, 0.0, &|z| 8.0 + 0.5 * z), FACETS);
}

#[test]
fn a_relief_is_laid_around_with_its_shape() {
    let mut shapes = Shapes::default();
    let pin = rod(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 40.0), 12.0);
    // A cap of a ball of 5 mm, 2 mm high, with its flat side in z = 0
    let ball = sphere(&mut shapes, v(0.0, 0.0, -3.0), 5.0).unwrap();
    let upper = block(&mut shapes, v(-9.0, -9.0, 0.0), v(9.0, 9.0, 9.0));
    let dome = intersect(&shapes, &ball, &upper).unwrap();
    let seat = (v(12.0, 0.0, 20.0), Vec3::Y);
    let up = stamped(&mut shapes, &pin, seat, Stamp::Solid(&dome), Relief::Raised).unwrap();
    // Volume at the height z grows by 1 + z / 12
    let more = integral(0.0, 2.0, |z| PI * (25.0 - (z + 3.0f64).powi(2)) * (1.0 + z / 12.0));
    sound(&shapes, &up.body, 144.0 * PI * 40.0 + more, FACETS);
    let lower = block(&mut shapes, v(-9.0, -9.0, -9.0), v(9.0, 9.0, 0.0));
    let ball = sphere(&mut shapes, v(0.0, 0.0, 3.0), 5.0).unwrap();
    let bowl = intersect(&shapes, &ball, &lower).unwrap();
    let down = stamped(&mut shapes, &pin, seat, Stamp::Solid(&bowl), Relief::Cut).unwrap();
    let less = integral(0.0, 2.0, |z| PI * (25.0 - (z + 3.0f64).powi(2)) * (1.0 - z / 12.0));
    sound(&shapes, &down.body, 144.0 * PI * 40.0 - less, FACETS);
}

#[test]
fn a_stamp_beside_the_face_is_refused() {
    let mut shapes = Shapes::default();
    let pin = rod(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 40.0), 12.0);
    let hole = rod(&mut shapes, v(0.0, 0.0, 20.0), v(20.0, 0.0, 20.0), 2.0);
    let drilled = cut(&shapes, &pin, &[&hole]).unwrap();
    let areas = [polygon(&[[-6.0, -4.0], [6.0, -4.0], [6.0, 4.0], [-6.0, 4.0]])];
    let stamp = Stamp::Areas { areas: &areas, height: 1.0, slope: 0.0 };
    refused(stamped(&mut shapes, &pin, (v(12.0, 0.0, 37.0), Vec3::Y), stamp, Relief::Raised), "all of its area");
    // The hole lies wholly under the stamp
    let seat = Seat { point: v(12.0, 0.0, 23.0), direction: Vec3::Y };
    let face = face_at(&shapes, &drilled, v(-12.0, 0.0, 20.0));
    let step = Emboss { face, seat, stamp, relief: Relief::Raised };
    refused(emboss(&mut shapes, &drilled, &step, WITHIN), "all of its area");
    let step = Emboss { stamp: Stamp::Areas { areas: &areas, height: 0.0, slope: 0.0 }, ..step };
    refused(emboss(&mut shapes, &drilled, &step, WITHIN), "height");
    let step = Emboss { stamp: Stamp::Areas { areas: &[], height: 1.0, slope: 0.0 }, ..step };
    refused(emboss(&mut shapes, &drilled, &step, WITHIN), "nothing");
    let above = block(&mut shapes, v(-1.0, -1.0, 1.0), v(1.0, 1.0, 2.0));
    let step = Emboss { stamp: Stamp::Solid(&above), ..step };
    refused(emboss(&mut shapes, &drilled, &step, WITHIN), "hold");
    let step = Emboss { relief: Relief::Cut, ..step };
    refused(emboss(&mut shapes, &drilled, &step, WITHIN), "below the plane");
    let _ = join(&shapes, &[&pin, &above]);
}

#[test]
fn a_relief_with_steps_and_a_hole_keeps_one_wall_down_to_its_root() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, v(-20.0, -20.0, -8.0), v(20.0, 20.0, 0.0));
    let foot = block(&mut shapes, v(-8.0, -5.0, 0.0), v(8.0, 5.0, 1.5));
    let step = block(&mut shapes, v(-8.0, -5.0, 1.0), v(-2.0, 5.0, 3.0));
    let hole = rod(&mut shapes, v(4.0, 0.0, -1.0), v(4.0, 0.0, 5.0), 2.0);
    let relief = cut(&shapes, &join(&shapes, &[&foot, &step]).unwrap(), &[&hole]).unwrap();
    let up = stamped(&mut shapes, &plate, (Vec3::ZERO, Vec3::X), Stamp::Solid(&relief), Relief::Raised).unwrap();
    sound(&shapes, &up.body, 12800.0 + 240.0 + 90.0 - 6.0 * PI, 1e-9);
    // Five new walls, two tops and the bore; the plate keeps its six faces and gets one inside the bore
    assert_eq!(kinds(&shapes, &up.body), [6 + 1 + 5 + 2, 1, 0, 0, 0, 0]);
}

/// Without a root of its own the relief ends in the face, with walls that lean. It once came out in 151 faces.
#[test]
fn walls_that_lean_down_to_the_face_leave_no_slivers() {
    let mut shapes = Shapes::default();
    let pin = rod(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 30.0), 10.0);
    let seat = (v(0.0, 10.0, 15.0), v(-1.0, 0.0, 0.0));
    let faces = |shapes: &Shapes, body: &Body| {
        let parts = topology(shapes, body).unwrap();
        [parts.faces.len(), parts.edges.len()]
    };
    for (relief, up) in [(Relief::Raised, 1.0), (Relief::Cut, -1.0)] {
        let end = |z: f64, radius: f64| End { centre: v(0.0, 0.0, z * up), radius };
        let hill = cone(&mut shapes, end(0.0, 6.0), end(2.0, 3.0)).unwrap();
        let bore = cone(&mut shapes, end(-1.0, 1.5), end(3.0, 1.5)).unwrap();
        let ring = cut(&mut shapes, &hill, &[&bore]).unwrap();
        // At the height h all lengths around the pin have grown by 1 + h / 10
        let grown = |inner: f64| {
            let area = move |h: f64| PI * ((6.0 - 1.5 * h).powi(2) - inner * inner) * (1.0 + up * h / 10.0);
            3000.0 * PI + up * integral(0.0, 2.0, area)
        };
        let new = stamped(&mut shapes, &pin, seat, Stamp::Solid(&hill), relief).unwrap();
        sound(&shapes, &new.body, grown(0.0), FACETS);
        assert_eq!(faces(&shapes, &new.body), [5, 4]);
        // Three faces of the pin, three of the ring, and the piece of the pin that is left inside of it
        let new = stamped(&mut shapes, &pin, seat, Stamp::Solid(&ring), relief).unwrap();
        sound(&shapes, &new.body, grown(1.5), FACETS);
        assert_eq!(faces(&shapes, &new.body), [7, 6]);
    }
}

/// Over the face stands a sleeve, 1 mm away: what is higher than that ends in it, and there is more to join than the rim.
#[test]
fn a_relief_that_runs_into_another_part_is_joined_with_it() {
    let mut shapes = Shapes::default();
    let pin = rod(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 30.0), 10.0);
    let outside = rod(&mut shapes, v(0.0, 0.0, 5.0), v(0.0, 0.0, 30.0), 13.0);
    let room = rod(&mut shapes, v(0.0, 0.0, 4.0), v(0.0, 0.0, 28.0), 11.0);
    let sleeve = cut(&mut shapes, &outside, &[&room]).unwrap();
    let pin = join(&mut shapes, &[&pin, &sleeve]).unwrap();
    let end = |z: f64, radius: f64| End { centre: v(0.0, 0.0, z), radius };
    let hill = cone(&mut shapes, end(0.0, 6.0), end(2.0, 3.0)).unwrap();
    let seat = (v(0.0, 10.0, 15.0), v(-1.0, 0.0, 0.0));
    let new = stamped(&mut shapes, &pin, seat, Stamp::Solid(&hill), Relief::Raised).unwrap();
    let more = integral(0.0, 1.0, |h| PI * (6.0 - 1.5 * h).powi(2) * (1.0 + h / 10.0));
    sound(&shapes, &new.body, 4242.0 * PI + more, FACETS);
}

/// The outline of a digit 5 as a font draws it, 6 mm high: points on it (true), and between them those of parabolas.
const FIVE: [(f64, f64, bool); 38] = [
    (6.1231, -20.1053, true),
    (6.0134, -23.4793, true),
    (6.4531, -23.3127, false),
    (6.8334, -23.2386, true),
    (7.2138, -23.1645, false),
    (7.5472, -23.1753, true),
    (8.1095, -23.1936, false),
    (8.424, -23.4773, true),
    (8.7384, -23.7609, false),
    (8.723, -24.2349, true),
    (8.7077, -24.7048, false),
    (8.3754, -24.9695, true),
    (8.0432, -25.2341, false),
    (7.4808, -25.2158, true),
    (7.0912, -25.2031, false),
    (6.656, -25.0482, true),
    (6.2207, -24.8933, false),
    (5.7398, -24.5962, true),
    (5.7002, -25.8133, true),
    (6.1878, -26.0302, false),
    (6.6846, -26.1449, true),
    (7.1815, -26.2595, false),
    (7.6916, -26.2761, true),
    (8.8725, -26.3145, false),
    (9.5552, -25.7859, true),
    (10.2378, -25.2572, false),
    (10.2694, -24.2852, true),
    (10.3013, -23.3051, false),
    (9.7086, -22.737, true),
    (9.1159, -22.1689, false),
    (8.0194, -22.1332, true),
    (7.8266, -22.1269, false),
    (7.647, -22.1472, true),
    (7.4674, -22.1675, false),
    (7.2891, -22.21, true),
    (7.3193, -21.2821, true),
    (9.9301, -21.3671, true),
    (9.967, -20.2303, true),
];

/// The walls of a letter lie on spline surfaces that end with them. Where the fit around the cone ended a millionth below
/// its rim, no place was on both faces, and the rim was taken for a circle 0.005 mm beside them.
#[test]
fn the_edges_of_a_letter_on_a_cone_lie_on_their_faces() {
    let mut shapes = Shapes::default();
    let end = |z: f64, radius: f64| End { centre: v(0.0, 0.0, z), radius };
    let cup = cone(&mut shapes, end(0.0, 28.0), end(90.0, 36.0)).unwrap();
    let mut sides = Vec::new();
    let mut i = 0;
    while i < FIVE.len() {
        let count = if FIVE[(i + 1) % FIVE.len()].2 { 2 } else { 3 };
        let points: Vec<Vec3> = (0..count).map(|k| FIVE[(i + k) % FIVE.len()]).map(|(x, y, _)| v(x, y, 0.0)).collect();
        let degree = count - 1;
        let knots = [vec![0.0; count], vec![1.0; count]].concat();
        let curve = geom::Spline { degree, knots, points, weights: Vec::new() };
        sides.push(Segment { curve: Curve::Spline(curve.into()), start: 0.0, end: 1.0 });
        i += degree;
    }
    let area = Area { place: Frame::WORLD, borders: vec![(0..).zip(sides).collect()], size: 0.0, centre: Vec3::ZERO };
    let stamp = Stamp::Areas { areas: &[area], height: 0.8, slope: 0.0 };
    let new = stamped(&mut shapes, &cup, (v(0.0, -32.0, 45.0), Vec3::X), stamp, Relief::Raised).unwrap().body;
    let parts = topology(&shapes, &new).unwrap();
    for face in &parts.faces {
        let surface = &shapes.surfaces[face.surface as usize];
        for (edge, _) in face.loops.iter().flat_map(|border| &border.edges) {
            let curve = &parts.edges[*edge as usize].curve;
            for i in 0..=64 {
                let p = curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(i) / 64.0);
                let off = surface.nearest(p).distance.abs();
                assert!(off < 1e-4, "{off:e} at {p:?}");
            }
        }
    }
}
