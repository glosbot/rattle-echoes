// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings whose volumes and faces are worked out by hand.

use crate::parts::*;
use body::{Body, Mesh, Shapes};
use geom::{DISTANCE, Frame, Surface};
use num::Vec3;
use std::f64::consts::PI;

const TOP: f64 = 10.0;

fn on_top(p: Vec3) -> bool {
    p.z == TOP
}

/// What a ball leaves out in a corner of 90 degrees.
pub fn corner(radius: f64) -> f64 {
    (1.0 - PI / 4.0) * radius * radius
}

/// How far a rounding stands inside of the wall, this far below the face above it.
fn inside(radius: f64, depth: f64) -> f64 {
    radius - (radius * radius - (radius - depth).powi(2)).sqrt()
}

/// The volume above and below an outline whose size depends on the inset, for a rounding along all of it. The inset
/// runs steeply near the top, so the sum runs over the angle on the arc.
pub fn lost(radius: f64, size: impl Fn(f64) -> f64) -> f64 {
    sum(0.0, PI / 2.0, |angle| {
        let depth = radius * (1.0 - angle.cos());
        (size(0.0) - size(inside(radius, depth))) * radius * angle.sin()
    })
}

/// What a step took away, or added when it is negative. Compared with the whole body, a small rounding would not count.
///
/// The exact volume is worked out from the facets, which leaves up to 4e-7 mm³ for each mm of a rounding, whatever its
/// radius: that is the square of the 0.002 mm at which facets may lie. The longest one here has 132 mm.
#[track_caller]
pub fn takes(before: &Part, after: &Part, wanted: f64) {
    near(before, after, wanted, 5e-5);
}

#[track_caller]
pub fn near(before: &Part, after: &Part, wanted: f64, spare: f64) {
    let got = before.volume() - after.volume();
    assert!((got - wanted).abs() <= 2e-5 * wanted.abs() + spare, "takes {got}, by hand {wanted}");
}

/// A rounding beside a wall that bends begins on a facet of the wall. For each mm of that border the square of 0.002 mm
/// is left.
fn beside_walls(borders: u32) -> f64 {
    f64::from(borders) * TOP * DISTANCE * DISTANCE
}

/// Every border between two faces that touch is a line or a circle, and none is ragged.
#[track_caller]
fn clean(part: &Part, edges: usize) {
    use geom::Curve::{Circle, Ellipse, Line};
    let plain = |curve: &geom::Curve| matches!(curve, Line { .. } | Circle { .. } | Ellipse { .. });
    let odd: Vec<_> = part.topology.edges.iter().filter(|edge| !plain(&edge.curve.curve)).collect();
    assert!(odd.is_empty(), "{odd:?}");
    assert_eq!(part.topology.edges.len(), edges);
}

#[test]
fn one_edge_of_a_box() {
    for radius in [0.05, 0.4, 2.0, 10.0] {
        let mut part = Part::prism(&[rectangle(20.0, 30.0)], 0.0, TOP);
        let edge = part.edges(|p| on_top(p) && p.x == 10.0);
        let done = part.round(edge, radius);
        takes(&part, &done, 30.0 * corner(radius));
        // A rounding as large as the side of the box takes all of it.
        let planes = if radius == TOP { 5 } else { 6 };
        assert_eq!(done.round_faces(), [planes, 1, 0, 0]);
        clean(&done, if radius == TOP { 12 } else { 15 });
    }
}

#[test]
fn the_upright_edges_of_a_box_become_a_rounded_plate() {
    let (radius, mut part) = (3.0, Part::prism(&[rectangle(20.0, 30.0)], 0.0, TOP));
    let edges = part.edges(|p| p.x.abs() == 10.0 && p.y.abs() == 15.0);
    let done = part.round(edges, radius);
    let drawn = Part::prism(&[rounded(20.0, 30.0, radius)], 0.0, TOP);
    close(done.volume(), drawn.volume());
    takes(&part, &done, 4.0 * TOP * corner(radius));
    assert_eq!(done.round_faces(), [6, 4, 0, 0]);
    clean(&done, 24);
}

#[test]
fn an_inner_edge_gets_material() {
    let corners = [(0.0, 0.0), (20.0, 0.0), (20.0, 5.0), (8.0, 5.0), (8.0, 18.0), (0.0, 18.0)];
    let mut part = Part::prism(&[polygon(&corners)], 0.0, TOP);
    let edge = part.edges(|p| p.x == 8.0 && p.y == 5.0);
    let done = part.round(edge, 2.5);
    takes(&part, &done, -TOP * corner(2.5));
    assert_eq!(done.round_faces(), [8, 1, 0, 0]);
    clean(&done, 21);
}

#[test]
fn edges_that_do_not_stand_at_a_right_angle() {
    // At a corner with the inner angle a, the kite between the corner and the centre less the slice of the ball.
    let corners = [(0.0, 0.0), (20.0, 0.0), (26.0, 14.0), (3.0, 9.0)];
    let mut part = Part::prism(&[polygon(&corners)], 0.0, TOP);
    let radius = 1.7;
    let left_out: f64 = (0..4)
        .map(|i| {
            let [a, b, c] = [i + 3, i, i + 1].map(|k: usize| corners[k % 4]);
            let (p, q) = ((a.0 - b.0, a.1 - b.1), (c.0 - b.0, c.1 - b.1));
            let angle = (p.0 * q.1 - p.1 * q.0).abs().atan2(p.0 * q.0 + p.1 * q.1);
            radius * radius * (1.0 / (angle / 2.0).tan() - (PI - angle) / 2.0)
        })
        .sum();
    let edges = part.edges(|p| p.z == TOP / 2.0);
    let done = part.round(edges, radius);
    takes(&part, &done, TOP * left_out);
    assert_eq!(done.round_faces(), [6, 4, 0, 0]);
}

#[test]
fn around_the_top_of_a_box_the_roundings_meet_in_mitres() {
    let mut part = Part::prism(&[rectangle(20.0, 30.0)], 0.0, TOP);
    let edges = part.edges(on_top);
    let done = part.round(edges, 2.0);
    takes(&part, &done, lost(2.0, |s| (20.0 - 2.0 * s) * (30.0 - 2.0 * s)));
    assert_eq!(done.round_faces(), [6, 4, 0, 0]);
    clean(&done, 20);
}

#[test]
fn around_a_square_hole() {
    let mut part = Part::prism(&[rectangle(20.0, 30.0), hole(rectangle(6.0, 4.0))], 0.0, TOP);
    let edges = part.edges(|p| on_top(p) && p.x.abs() < 5.0 && p.y.abs() < 5.0);
    let done = part.round(edges, 1.5);
    takes(&part, &done, -lost(1.5, |s| (6.0 + 2.0 * s) * (4.0 + 2.0 * s)));
    assert_eq!(done.round_faces(), [10, 4, 0, 0]);
    clean(&done, 32);
}

#[test]
fn rim_of_a_disc_and_of_a_hole() {
    let (outer, inner) = (15.0, 6.0);
    for radius in [0.05, 1.2, 4.0] {
        let mut part = Part::prism(&[circle(1.0, 2.0, outer), hole(circle(1.0, 2.0, inner))], 0.0, TOP);
        let edges = part.edges(on_top);
        assert_eq!(edges.len(), 2);
        let done = part.round(edges, radius);
        let disc = lost(radius, |s| PI * (outer - s).powi(2));
        let around_hole = -lost(radius, |s| PI * (inner + s).powi(2));
        takes(&part, &done, disc + around_hole);
        assert_eq!(done.round_faces(), [2, 2, 0, 2]);
        clean(&done, 6);
    }
}

#[test]
fn a_disc_becomes_a_dome() {
    // The tube of the torus is wider than its ring at 4 mm; at 5 mm the torus has become a ball.
    for (radius, faces) in [(4.0, [2, 1, 0, 1]), (5.0, [1, 1, 1, 0])] {
        let mut part = Part::prism(&[circle(1.0, 2.0, 5.0)], 0.0, TOP);
        let edges = part.edges(on_top);
        let done = part.round(edges, radius);
        takes(&part, &done, lost(radius, |s| PI * (5.0 - s).powi(2)));
        assert_eq!(done.round_faces(), faces);
    }
}

#[test]
fn a_rounded_plate_with_roundings_below_and_at_its_corner_radius() {
    for (corners, radius, faces) in [(3.0, 1.0, [6, 8, 0, 4]), (0.4, 0.4, [6, 8, 4, 0]), (2.0, 2.0, [6, 8, 4, 0])] {
        let mut part = Part::prism(&[rounded(20.0, 30.0, corners)], 0.0, TOP);
        let edges = part.edges(on_top);
        assert_eq!(edges.len(), 8);
        let done = part.round(edges, radius);
        let size = |s: f64| (20.0 - 2.0 * s) * (30.0 - 2.0 * s) - (4.0 - PI) * (corners - s).powi(2);
        takes(&part, &done, lost(radius, size));
        assert_eq!(done.round_faces(), faces, "corners {corners}, rounding {radius}");
    }
}

#[test]
fn the_foot_of_a_pin_and_the_floor_of_a_hole() {
    let radius = 1.5;
    let mut shapes = Shapes::default();
    let plate = prism(&mut shapes, &[rectangle(40.0, 30.0)], 0.0, 4.0);
    let pin = prism(&mut shapes, &[circle(8.0, 0.0, 5.0)], 4.0, TOP);
    let pocket = prism(&mut shapes, &[circle(-9.0, 1.0, 4.0)], 1.0, 4.0);
    let body = body::join(&shapes, &[&plate, &pin]).unwrap();
    let body = body::cut(&shapes, &body, &[&pocket]).unwrap();
    let mut part = Part::new(shapes, body);
    let whole = 4800.0 + PI * 25.0 * 6.0 - PI * 16.0 * 3.0;
    close(part.volume(), whole);
    let edges = part.edges(|p| p.z == 4.0 && (p.x - 8.0).hypot(p.y) < 5.1 || p.z == 1.0);
    assert_eq!(edges.len(), 2);
    let done = part.round(edges, radius);
    let foot = -lost(radius, |s| PI * (5.0 + s).powi(2));
    let floor = lost(radius, |s| PI * (4.0 - s).powi(2));
    takes(&part, &done, -foot - floor);
    assert_eq!(done.round_faces(), [8, 2, 0, 2]);
}

/// Left and right turns with several radii. The area of a smooth outline moved inwards by s is that of the outline less
/// its length times s plus pi s², whatever its shape is.
const BENDS: [(f64, f64, f64); 7] = [
    (0.0, 0.0, 2.0),
    (30.0, 0.0, 6.0),
    (30.0, 12.0, 2.5),
    (17.0, 9.0, 3.0),
    (12.0, 24.0, 4.0),
    (5.0, 20.0, 5.0),
    (0.0, 22.0, 2.0),
];

#[test]
fn a_chain_of_left_and_right_turns() {
    let (border, area, length) = soft(&BENDS);
    for (radius, spheres) in [(0.3, 0), (1.0, 0), (2.0, 2)] {
        let mut part = Part::prism(&[border.clone()], 0.0, TOP);
        close(part.volume(), area * TOP);
        let edges = part.edges(on_top);
        assert_eq!(edges.len(), 14);
        let done = part.round(edges, radius);
        takes(&part, &done, lost(radius, |s| area - length * s + PI * s * s));
        assert_eq!(done.round_faces(), [9, 14, spheres, 7 - spheres], "rounding {radius}");
        // A ball touches the upper side in one point only, so that there is no edge between them.
        clean(&done, 5 * 14 - spheres);
    }
}

#[test]
fn a_chain_at_the_foot_of_a_boss_and_on_the_floor_of_a_pocket() {
    let (border, area, length) = soft(&BENDS);
    for (radius, spheres) in [(0.5, 0), (2.0, 2)] {
        let mut shapes = Shapes::default();
        let plate = prism(&mut shapes, &[rectangle(120.0, 80.0)], 0.0, 4.0);
        let boss = prism(&mut shapes, &[border.clone()], 4.0, TOP);
        let mut part = Part::new(shapes.clone(), body::join(&shapes, &[&plate, &boss]).unwrap());
        let edges = part.edges(|p| p.z == 4.0 && p.x > -1.0 && p.x < 31.0 && p.y > -1.0 && p.y < 25.0);
        assert_eq!(edges.len(), 14);
        let done = part.round(edges, radius);
        // Around a right turn of the outline the ball touches the wall from inside: there its radius counts.
        takes(&part, &done, lost(radius, |s| area + length * s + PI * s * s));
        assert_eq!(done.round_faces()[1..], [18 - 4, 0, 7], "foot {radius}");

        let pocket = prism(&mut shapes, &[border.clone()], 1.0, 4.0);
        let mut part = Part::new(shapes.clone(), body::cut(&shapes, &plate, &[&pocket]).unwrap());
        let edges = part.edges(|p| p.z == 1.0);
        let done = part.round(edges, radius);
        takes(&part, &done, -lost(radius, |s| area - length * s + PI * s * s));
        assert_eq!(done.round_faces(), [14, 14, spheres, 7 - spheres], "floor {radius}");
    }
}

#[test]
fn an_edge_that_ends_in_a_slanted_face() {
    // The wall at the end moves back by 0.6 mm for each mm away from the edge.
    let corners = [(0.0, 0.0), (20.0, 0.0), (14.0, 10.0), (0.0, 10.0)];
    let mut part = Part::prism(&[polygon(&corners)], 0.0, TOP);
    let edge = part.edges(|p| on_top(p) && p.y == 0.0);
    let radius: f64 = 3.0;
    let done = part.round(edge, radius);
    // The square less the quarter of the disc, each times how far its middle is from the edge.
    let moment = radius.powi(3) * (0.5 - (PI / 4.0 - 1.0 / 3.0));
    takes(&part, &done, 20.0 * corner(radius) - 0.6 * moment);
    assert_eq!(done.round_faces(), [6, 1, 0, 0]);
    clean(&done, 15);
}

#[test]
fn both_long_edges_of_a_bar_become_half_a_cylinder() {
    let mut part = Part::prism(&[rectangle(4.0, 30.0)], 0.0, TOP);
    let edges = part.edges(|p| on_top(p) && p.x.abs() == 2.0);
    let done = part.round(edges, 2.0);
    takes(&part, &done, 60.0 * corner(2.0));
    // Both lie on one cylinder and are one face.
    assert_eq!(done.round_faces(), [5, 1, 0, 0]);
    clean(&done, 12);
}

#[test]
fn two_radii_meet_in_a_mitre() {
    let mut part = Part::prism(&[rectangle(20.0, 30.0)], 0.0, TOP);
    let one = part.edges(|p| on_top(p) && p.x == 10.0);
    let other = part.edges(|p| on_top(p) && p.y == 15.0);
    let done = part.round_all(&[(one, 2.0), (other, 3.0)]).unwrap();
    // What both leave out in common: at each depth the rectangle between the two insets.
    let common = sum(0.0, PI / 2.0, |angle| {
        let depth = 2.0 * (1.0 - angle.cos());
        inside(2.0, depth) * inside(3.0, depth) * 2.0 * angle.sin()
    });
    takes(&part, &done, 30.0 * corner(2.0) + 20.0 * corner(3.0) - common);
    assert_eq!(done.round_faces(), [6, 2, 0, 0]);
}

#[test]
fn everything_tilted_and_twice_the_same() {
    let place = Frame::new(v(100.0, -50.0, 20.0), v(1.0, 2.0, 3.0), v(1.0, 1.0, -1.0)).unwrap();
    let run = || {
        let mut shapes = Shapes::default();
        let body = placed(&mut shapes, place, &[rounded(20.0, 30.0, 3.0), hole(circle(0.0, 0.0, 4.0))], 0.0, TOP);
        let mut part = Part::new(shapes, body);
        let edges = part.edges(|p| (place.local(p).z - TOP).abs() < 1e-6);
        assert_eq!(edges.len(), 9);
        let done = part.round(edges, 1.0);
        let plate = lost(1.0, |s| (20.0 - 2.0 * s) * (30.0 - 2.0 * s) - (4.0 - PI) * (3.0 - s).powi(2));
        takes(&part, &done, plate - lost(1.0, |s| PI * (4.0 + s).powi(2)));
        assert_eq!(done.round_faces(), [6, 9, 0, 5]);
        done.body
    };
    assert_eq!(run(), run());
}

/// The area that a ball leaves between a circle around 0 and a line through 0, with its centre outside of the circle.
fn beside_a_pin(circle: f64, ball: f64) -> f64 {
    let along = ((circle + ball).powi(2) - ball * ball).sqrt();
    let angle = ball.atan2(along);
    (along * ball - circle * circle * angle - ball * ball * (PI / 2.0 - angle)) / 2.0
}

/// The same with the centre inside of the circle.
fn in_a_bore(circle: f64, ball: f64) -> f64 {
    let along = ((circle - ball).powi(2) - ball * ball).sqrt();
    let angle = ball.atan2(along);
    (circle * circle * angle - along * ball - ball * ball * (PI / 2.0 + angle)) / 2.0
}

/// Of the walls that bend.
const RADIUS: f64 = 8.0;

#[test]
fn between_a_flat_wall_and_one_that_bends() {
    let edges = |part: &Part| part.edges(|p| p.x.abs() == RADIUS && p.y == 0.0);
    // A plate below y = 0 on which half a circle stands, or from which it is taken.
    let around = |half: geom::Segment| {
        let corners = [(-RADIUS, 0.0), (-20.0, 0.0), (-20.0, -15.0), (20.0, -15.0), (20.0, 0.0), (RADIUS, 0.0)];
        let corners = corners.map(|(x, y)| Vec3::new(x, y, 0.0));
        let mut pieces: Vec<_> = corners.windows(2).map(|ends| line(ends[0], ends[1])).collect();
        pieces.push(half);
        outline(pieces)
    };
    let boss = Part::prism(&[around(arc(0.0, 0.0, RADIUS, 0.0, PI))], 0.0, TOP);
    let notch = Part::prism(&[around(arc(0.0, 0.0, RADIUS, 0.0, -PI))], 0.0, TOP);
    let plate = Part::prism(&[half(RADIUS)], 0.0, TOP);
    let window = Part::prism(&[rectangle(40.0, 40.0), hole(half(RADIUS))], 0.0, TOP);
    let kinds: [(Part, fn(f64, f64) -> f64, f64, usize); 4] = [
        (boss, beside_a_pin, -1.0, 7),
        (notch, beside_a_pin, 1.0, 7),
        (plate, in_a_bore, 1.0, 3),
        (window, in_a_bore, -1.0, 7),
    ];
    for (number, (mut part, area, sign, planes)) in kinds.into_iter().enumerate() {
        for radius in [0.1, 0.7, 2.5, 3.9] {
            let edges = edges(&part);
            assert_eq!(edges.len(), 2, "body {number}");
            let done = part.round(edges, radius);
            near(&part, &done, 2.0 * TOP * sign * area(RADIUS, radius), beside_walls(2));
            assert_eq!(done.round_faces(), [planes, 3, 0, 0]);
            clean(&done, 3 * (planes + 1));
        }
    }
}

/// The facets of a body from a file have points everywhere on a wall.
#[test]
fn beside_a_wall_whose_facets_are_cut_across() {
    let mut part = Part::prism(&[half(RADIUS)], 0.0, TOP);
    let edges = |part: &Part| part.edges(|p| p.x.abs() == RADIUS && p.y == 0.0);
    let even = {
        let edges = edges(&part);
        part.round(edges, 1.5)
    };
    let mut mesh = Mesh { points: part.body.mesh.points.clone(), ..Mesh::default() };
    for (t, surface) in part.body.mesh.triangles.iter().zip(&part.body.mesh.surfaces) {
        let exact = &part.shapes.surfaces[*surface as usize];
        if matches!(exact, Surface::Plane { .. }) {
            mesh.triangles.push(*t);
            mesh.surfaces.push(*surface);
            continue;
        }
        let [a, b, c] = t.map(|point| part.body.mesh.points[point as usize]);
        let middle = mesh.points.len() as u32;
        let foot = exact.nearest((a + b + c) / 3.0);
        mesh.points.push(exact.point(foot.u, foot.v));
        for k in 0..3 {
            mesh.triangles.push([t[k], t[(k + 1) % 3], middle]);
            mesh.surfaces.push(*surface);
        }
    }
    let mut part = Part::new(part.shapes, Body { mesh, solid: true });
    let edges = edges(&part);
    let done = part.round(edges, 1.5);
    close(done.volume(), even.volume());
    assert_eq!(done.round_faces(), [3, 3, 0, 0]);
}

/// Two pins that run into each other.
#[test]
fn between_two_walls_that_bend() {
    const RADIUS: f64 = 10.0;
    const APART: f64 = 6.0;
    let mut shapes = Shapes::default();
    let pins = [-APART, APART].map(|x| prism(&mut shapes, &[circle(x, 0.0, RADIUS)], 0.0, TOP));
    let joined = body::join(&shapes, &[&pins[0], &pins[1]]).unwrap();
    let common = body::intersect(&shapes, &pins[0], &pins[1]).unwrap();
    // The centre of the ball stands on the line between the pins, `high` above 0.
    let half = |far: f64| ((far * far - APART * APART).sqrt(), (APART / far).asin());
    let sector = |radius: f64, angle: f64| radius * radius * angle / 2.0;
    let (edge, start) = half(RADIUS);
    for radius in [0.5, 3.0, 12.0] {
        let (high, end) = half(RADIUS + radius);
        let area = APART * (high - edge) - 2.0 * sector(RADIUS, start - end) - 2.0 * sector(radius, end);
        let mut part = Part::new(shapes.clone(), joined.clone());
        let edges = part.edges(|p| p.x.abs() < 1e-6 && p.z == TOP / 2.0);
        assert_eq!(edges.len(), 2);
        let done = part.round(edges, radius);
        near(&part, &done, -2.0 * TOP * area, beside_walls(4));
        assert_eq!(done.round_faces(), [2, 4, 0, 0]);
        clean(&done, 12);
    }
    for radius in [0.5, 3.0] {
        let (high, end) = half(RADIUS - radius);
        let area = 2.0 * sector(RADIUS, end - start) - APART * (high - edge).abs() - 2.0 * sector(radius, end);
        let mut part = Part::new(shapes.clone(), common.clone());
        let edges = part.edges(|p| p.x.abs() < 1e-6 && p.z == TOP / 2.0);
        assert_eq!(edges.len(), 2);
        let done = part.round(edges, radius);
        near(&part, &done, 2.0 * TOP * area, beside_walls(4));
        assert_eq!(done.round_faces(), [2, 4, 0, 0]);
        clean(&done, 12);
    }
}

/// A hill with the outline of a parabola, which is stored as a spline.
#[test]
fn at_the_foot_of_a_wall_that_is_a_spline() {
    use geom::{Curve, Segment, Spline};
    // From (8, 0) over (0, 4) to (-8, 0).
    let points = [8.0, 0.0, -8.0].map(|x: f64| Vec3::new(x, 8.0 - x.abs(), 0.0)).to_vec();
    let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    let hill = Curve::Spline(Spline { degree: 2, knots, points, weights: Vec::new() }.into());
    let corners = [(-8.0, 0.0), (-20.0, 0.0), (-20.0, -15.0), (20.0, -15.0), (20.0, 0.0), (8.0, 0.0)];
    let corners = corners.map(|(x, y)| Vec3::new(x, y, 0.0));
    let mut pieces: Vec<_> = corners.windows(2).map(|ends| line(ends[0], ends[1])).collect();
    pieces.push(Segment { curve: hill, start: 0.0, end: 1.0 });
    let mut part = Part::prism(&[outline(pieces)], 0.0, TOP);
    let height = |x: f64| 4.0 - x * x / 16.0;
    let edges = part.edges(|p| p.x.abs() == 8.0 && p.y == 0.0);
    assert_eq!(edges.len(), 2);
    for radius in [0.3, 2.0, 7.0] {
        // Where the ball touches the hill its centre is as high as the radius.
        let up = |x: f64| 1.0 / (1.0 + x * x / 64.0).sqrt();
        let (mut low, mut high) = (0.0, 8.0);
        for _ in 0..60 {
            let middle = (low + high) / 2.0;
            if height(middle) + radius * up(middle) > radius { low = middle } else { high = middle }
        }
        let centre = low + radius * up(low) * low / 8.0;
        let below = |x: f64| radius - (radius * radius - (x - centre).powi(2)).max(0.0).sqrt();
        let area = sum(low, centre, below) - sum(low, 8.0, height);
        let done = part.round(edges.clone(), radius);
        near(&part, &done, -2.0 * TOP * area, beside_walls(2));
        let count = |kind: fn(&Surface) -> bool| {
            done.topology.faces.iter().filter(|face| kind(&done.shapes.surfaces[face.surface as usize])).count()
        };
        assert_eq!(count(|surface| matches!(surface, Surface::Cylinder { .. })), 2);
        assert_eq!((count(|surface| matches!(surface, Surface::Spline(_))), done.topology.faces.len()), (1, 10));
    }
}

/// Rounding an upright edge of a prism where the outline turns by so little, or with so small a radius, that the
/// rounding is not much wider than the tolerance: it works, or it is refused.
#[test]
fn a_rounding_can_be_narrower_than_the_tolerance() {
    let turned = |degrees: f64| {
        let (sin, cos) = degrees.to_radians().sin_cos();
        vec![(20.0, 0.0), (20.0 + 20.0 * cos, 20.0 * sin), (0.0, 30.0), (0.0, 0.0)]
    };
    let five = vec![(-10.0, -11.0), (9.0, -17.0), (17.0, -1.0), (-1.0, 22.0), (-5.0, 8.0)];
    for (corners, count, radius) in [(turned(1.0), 1, 0.02), (turned(5.0), 1, 0.001), (five, 5, 0.011429689996951799)] {
        let mut part = Part::prism(&[polygon(&corners)], 0.0, 8.957775620949144);
        let edges = part.edges(|p| p.z > 1.0 && p.z < 8.0 && corners[..count].contains(&(p.x, p.y)));
        assert_eq!(edges.len(), count);
        // By hand each corner loses what is between the two tangents and the arc
        let n = corners.len();
        let lost = |i: usize| {
            let at = |i: usize| Vec3::new(corners[i % n].0, corners[i % n].1, 0.0);
            let (a, b) = (at(i) - at(i + n - 1), at(i + 1) - at(i));
            let half = a.cross(b).z.atan2(a.dot(b)) / 2.0;
            radius * radius * (half.tan() - half) * 8.957775620949144
        };
        match part.try_round(edges, radius) {
            Ok(made) => takes(&part, &made, (0..count).map(lost).sum()),
            Err(error) => assert_eq!(error.fault, num::Fault::Refused, "{error}"),
        }
    }
}
