// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::*;
use body::cut;
use feature::deform::wrap;
use feature::{Axis, Loft, Seat, Section, loft, sphere, torus};
use std::f64::consts::PI;

fn at(point: Vec3, direction: Vec3) -> Seat {
    Seat { point, direction }
}

/// The number of the first face on a round or free surface.
fn round(shapes: &Shapes, body: &Body) -> u32 {
    let parts = topology(shapes, body).unwrap();
    let round = |face: &body::Face| !matches!(shapes.surfaces[face.surface as usize], Surface::Plane { .. });
    parts.faces.iter().position(round).unwrap() as u32
}

#[test]
fn a_block_around_a_cylinder_is_exact() {
    let mut shapes = Shapes::default();
    let pin = rod(&mut shapes, v(0.0, 0.0, 0.0), v(0.0, 0.0, 40.0), 10.0);
    let bar = block(&mut shapes, v(-12.0, -3.0, 0.0), v(8.0, 5.0, 2.0));
    let face = round(&shapes, &pin);
    let new = wrap(&mut shapes, &bar, &pin, face, &at(v(10.0, 0.0, 20.0), Vec3::Y), WITHIN).unwrap();
    assert_eq!((new.gap, kinds(&shapes, &new.body)), (0.0, [4, 2, 0, 0, 0, 0]));
    // A piece of a ring: 20 / 10 radians wide, 8 mm high
    sound(&shapes, &new.body, 8.0 * 2.0 * (144.0 - 100.0) / 2.0, 1e-9);
    // On the inner side of a tube the heights lead to the axis
    let outer = rod(&mut shapes, v(0.0, 0.0, 0.0), v(0.0, 0.0, 40.0), 14.0);
    let tube = cut(&shapes, &outer, &[&pin]).unwrap();
    let parts = topology(&shapes, &tube).unwrap();
    let hole = |f: &body::Face| matches!(shapes.surfaces[f.surface as usize], Surface::Cylinder { radius, .. } if radius < 11.0);
    let face = parts.faces.iter().position(hole).unwrap() as u32;
    let new = wrap(&mut shapes, &bar, &tube, face, &at(v(10.0, 0.0, 20.0), Vec3::Z), WITHIN).unwrap();
    sound(&shapes, &new.body, 20.0 * 0.8 * (100.0 - 64.0) / 2.0, 1e-9);
}

#[test]
fn a_disc_on_a_ball_is_a_cap() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, v(1.0, 2.0, 3.0), 10.0).unwrap();
    let coin = rod(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 1.5), 7.0);
    let way = v(2.0, 1.0, 2.0) / 3.0;
    let new = wrap(&mut shapes, &coin, &ball, 0, &at(v(1.0, 2.0, 3.0) + way * 10.0, Vec3::X), WITHIN).unwrap();
    // The rim lies 0.7 radians from the seat
    let volume = 2.0 * PI * (1.0 - 0.7f64.cos()) * (11.5f64.powi(3) - 1000.0) / 3.0;
    sound(&shapes, &new.body, volume, FACETS);
    assert_eq!(kinds(&shapes, &new.body)[3], 2);
}

#[test]
fn around_a_cone_nothing_is_stretched() {
    let mut shapes = Shapes::default();
    let low = End { centre: Vec3::ZERO, radius: 20.0 };
    let high = End { centre: v(0.0, 0.0, 30.0), radius: 5.0 };
    let body = cone(&mut shapes, low, high).unwrap();
    let bar = block(&mut shapes, v(-6.0, -4.0, 0.0), v(9.0, 8.0, 1.0));
    let face = round(&shapes, &body);
    let new = wrap(&mut shapes, &bar, &body, face, &at(v(0.0, 12.5, 15.0), -Vec3::X), WITHIN).unwrap();
    // Rolled up, a piece of area at the distance s from the tip along the wall lies r = s sin(a) from the axis. At the
    // height h its girth has grown by h cos(a) / r, so the volume is that of the block and the integral of
    // cot(a) / (2 s) over its area
    let half = 0.5f64.atan();
    let along = 12.5 / half.sin();
    let row = |y: f64| integral(-6.0, 9.0, |x| 1.0 / (along - y).hypot(x));
    let more = integral(-4.0, 8.0, row) * 0.5 / half.tan();
    sound(&shapes, &new.body, 15.0 * 12.0 + more, FACETS);
}

#[test]
fn on_a_ring_the_straightest_lines_are_followed() {
    let mut shapes = Shapes::default();
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let ring = torus(&mut shapes, &axis, 30.0, 10.0).unwrap();
    // Around the outer equator and the tube: both are straightest lines, so a narrow bar keeps its length there
    let bar = block(&mut shapes, v(-15.0, -0.05, 0.0), v(15.0, 0.05, 2.0));
    let new = wrap(&mut shapes, &bar, &ring, 0, &at(v(40.0, 0.0, 0.0), Vec3::Y), WITHIN).unwrap();
    let parts = topology(&shapes, &new.body).unwrap();
    let there = |x: f64, y: f64, radius: f64| {
        // To first order in y: a line that leaves the seat at the slope y / x bends back to the equator, because the ring is
        // curved like a ball of 20 mm there (its radii are 40 and 10), and arrives y sin(x / 20) / (x / 20) above it
        let (sin, cos) = (x / 40.0).sin_cos();
        let up = (y / 10.0) * (x / 20.0).sin() / (x / 20.0);
        let (s, c) = up.sin_cos();
        v((30.0 + radius * c) * cos, (30.0 + radius * c) * sin, radius * s)
    };
    let corner = there(15.0, 0.05, 12.0);
    let off = parts.corners.iter().map(|p| (*p - corner).length()).fold(f64::INFINITY, f64::min);
    // The next terms are of the second order in y
    assert!(off < 1e-4, "{off}");
    assert_eq!(kinds(&shapes, &new.body)[4], 2);
}

#[test]
fn what_does_not_fit_around_is_refused() {
    let mut shapes = Shapes::default();
    let pin = rod(&mut shapes, v(0.0, 0.0, 0.0), v(0.0, 0.0, 40.0), 10.0);
    let bar = |shapes: &mut Shapes, half: f64, high: f64| block(shapes, v(-half, -3.0, 0.0), v(half, 3.0, high));
    let seat = at(v(10.0, 0.0, 20.0), Vec3::Y);
    let face = round(&shapes, &pin);
    let long = bar(&mut shapes, 32.0, 1.0);
    refused(wrap(&mut shapes, &long, &pin, face, &seat, WITHIN), "once around");
    let deep = block(&mut shapes, v(-3.0, -3.0, -10.5), v(3.0, 3.0, 1.0));
    refused(wrap(&mut shapes, &deep, &pin, face, &seat, WITHIN), "folds or crushes");
    let small = bar(&mut shapes, 3.0, 1.0);
    refused(wrap(&mut shapes, &small, &pin, face, &at(v(10.1, 0.0, 20.0), Vec3::Y), WITHIN), "does not lie on");
    refused(wrap(&mut shapes, &small, &pin, face, &at(v(10.0, 0.0, 20.0), Vec3::X), WITHIN), "along the face");
    refused(wrap(&mut shapes, &small, &pin, 9, &seat, WITHIN), "no face");
    let low = End { centre: Vec3::ZERO, radius: 20.0 };
    let tip = End { centre: v(0.0, 0.0, 30.0), radius: 0.0 };
    let hat = cone(&mut shapes, low, tip).unwrap();
    let face = round(&shapes, &hat);
    let seat = at(v(2.0, 0.0, 27.0), Vec3::Y);
    let wide = block(&mut shapes, v(-5.0, -5.0, 0.0), v(5.0, 5.0, 1.0));
    assert!(wrap(&mut shapes, &wide, &hat, face, &seat, WITHIN).is_err());
}

#[test]
fn a_free_face_of_pieces_is_followed_over_its_knots() {
    let mut shapes = Shapes::default();
    // A wall whose outline is only twice differentiable: it can be unrolled, so nothing is stretched on it
    let points = [[-40.0, 0.0], [-22.0, 9.0], [-4.0, 5.0], [15.0, 12.0], [40.0, 0.0]].map(|[x, y]| v(x, y, 0.0));
    let curve = geom::Spline::through_with(&points, false, &[None; 5]).unwrap();
    let (start, end) = curve.domain();
    let top = Segment { curve: Curve::Spline(curve.into()), start, end };
    let floor = [v(40.0, 30.0, 0.0), v(-40.0, 30.0, 0.0)];
    let line = |a: Vec3, b: Vec3| {
        let curve = Curve::Line { origin: a, direction: (b - a).unit().unwrap() };
        Segment { curve, start: 0.0, end: (b - a).length() }
    };
    let sides = [top.clone(), line(points[4], floor[0]), line(floor[0], floor[1]), line(floor[1], points[0])];
    let borders = [(0..).zip(sides).collect()];
    let step = feature::Extrude {
        place: Frame::WORLD,
        borders: &borders,
        start: -20.0,
        end: 20.0,
        taper: [0.0; 2],
        solid: true,
    };
    let body = feature::extrude(&mut shapes, &step).unwrap();
    let face = round(&shapes, &body);
    let middle = 0.5 * (start + end);
    let point = top.curve.point(middle);
    let seat = at(point, top.curve.derivatives(middle)[1].unit().unwrap());
    for (seat, turned) in [(seat, false), (at(point, seat.direction + Vec3::Z * 0.7), true)] {
        let bar = block(&mut shapes, v(-12.0, -6.0, 0.0), v(12.0, 6.0, 0.8));
        let new = wrap(&mut shapes, &bar, &body, face, &seat, WITHIN).unwrap();
        assert!(new.gap <= WITHIN, "{}", new.gap);
        new.body.mesh.check().unwrap();
        // The bend of the wall adds or takes h² / 2 times the angle by which it turns, which is small here
        let volume = measure(&shapes, &new.body).unwrap().volume;
        assert!((volume / (24.0 * 12.0 * 0.8) - 1.0).abs() < 0.02, "{volume}");
        // A seat on a knot, with a bar along it: where the line goes, only the last digits say
        let knot = points[2];
        let foot = top.curve.nearest(knot);
        let along = at(knot, top.curve.derivatives(foot)[1].unit().unwrap());
        for seat in [along, at(knot, Vec3::Z)] {
            let new = wrap(&mut shapes, &bar, &body, face, &seat, WITHIN).unwrap();
            let volume = measure(&shapes, &new.body).unwrap().volume;
            assert!((volume / (24.0 * 12.0 * 0.8) - 1.0).abs() < 0.02, "{volume}");
        }
        if !turned {
            // Both ends of the bar lie 12 mm along the outline from the seat
            let way = |t: f64| Segment { curve: top.curve.clone(), start: middle, end: t }.length();
            let parts = topology(&shapes, &new.body).unwrap();
            for sign in [-1.0, 1.0] {
                let (mut low, mut high) = (0.0, end - middle);
                for _ in 0..60 {
                    let half = 0.5 * (low + high);
                    if way(middle + sign * half) < 12.0 { low = half } else { high = half }
                }
                let foot = top.curve.point(middle + sign * low) + Vec3::Z * 6.0;
                let off = parts.corners.iter().map(|p| (*p - foot).length()).fold(f64::INFINITY, f64::min);
                assert!(off < 1e-6, "{off:e}");
            }
        }
    }
}

/// The back of a body that is the same on both sides: a line along its ridge runs on a knot, and the ground on both sides
/// leads it back there.
#[test]
fn a_line_along_the_ridge_of_a_loft_comes_to_its_end() {
    let mut shapes = Shapes::default();
    let sections =
        [[-56.0, 19.0, 17.0], [-34.0, 30.0, 33.0], [-6.0, 31.0, 37.0], [26.0, 28.0, 27.0], [56.0, 21.0, 12.0]];
    let places = sections.map(|[x, w, h]| {
        let points = [[w, 0.0], [0.86 * w, 0.66 * h], [0.0, h], [-0.86 * w, 0.66 * h], [-w, 0.0]];
        let curve = geom::Spline::through_with(&points.map(|[x, y]| v(x, y, 0.0)), false, &[None; 5]).unwrap();
        let (start, end) = curve.domain();
        let top = Segment { curve: Curve::Spline(curve.into()), start, end };
        let floor = Curve::Line { origin: v(-w, 0.0, 0.0), direction: Vec3::X };
        let floor = Segment { curve: floor, start: 0.0, end: 2.0 * w };
        (Frame::new(v(x, 0.0, 0.0), Vec3::X, Vec3::Y).unwrap(), vec![vec![(0, top), (1, floor)]])
    });
    let sections: Vec<Section> = places.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
    let mouse = loft(&mut shapes, &step).unwrap();
    let face = round(&shapes, &mouse);
    let number = topology(&shapes, &mouse).unwrap().faces[face as usize].surface as usize;
    // On the ridge at x = 30
    let surface = shapes.surfaces[number].clone();
    let mut point = v(30.0, 0.0, 25.0);
    for _ in 0..60 {
        let foot = surface.nearest(point);
        point = v(30.0, 0.0, surface.point_and_normal(foot.u, foot.v).0.z);
    }
    let bar = block(&mut shapes, v(-20.0, -0.7, 0.0), v(20.0, 0.7, 0.8));
    let new = wrap(&mut shapes, &bar, &mouse, face, &at(point, Vec3::X), WITHIN).unwrap();
    let middle = measure(&shapes, &new.body).unwrap();
    // Like the back, the bar is the same on both sides
    assert!(middle.centre.y.abs() < 1e-6, "{:?}", middle.centre);
    assert!((middle.volume / (40.0 * 1.4 * 0.8) - 1.0).abs() < 0.05, "{}", middle.volume);
}
