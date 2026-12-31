// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Three edges that meet in a corner, one or more of them neither a line nor a circle, and edges beside faces that turn
//! away. Compared with the formula of Steiner: what a ball leaves of a body without hollows is the body moved inwards by
//! its radius and out again.

use crate::parts::*;
use crate::rounds::takes;
use body::{Body, Shapes};
use feature::{Loft, Section, loft};
use geom::{Curve, Frame, Segment};
use num::Vec3;
use sketch::Border;
use std::f64::consts::{PI, TAU};

const LONG: f64 = 15.0;
const SHORT: f64 = 10.0;
const HIGH: f64 = 12.0;

fn half_ellipse() -> Border {
    let line =
        Segment { curve: Curve::Line { origin: v(-LONG, 0.0, 0.0), direction: Vec3::X }, start: 0.0, end: 2.0 * LONG };
    let arc = Segment { curve: Curve::Ellipse { frame: Frame::WORLD, major: LONG, minor: SHORT }, start: 0.0, end: PI };
    vec![(0, line), (1, arc)]
}

/// The area and the length around of the half ellipse moved inwards, summed over many short pieces.
fn moved(radius: f64) -> (f64, f64) {
    const STEPS: u32 = 400_000;
    let at = |k: u32| {
        let (sin, cos) = (PI * f64::from(k) / f64::from(STEPS)).sin_cos();
        let (x, y) = (cos / LONG, sin / SHORT);
        let long = x.hypot(y);
        (LONG * cos - radius * x / long, SHORT * sin - radius * y / long)
    };
    let (mut area, mut length, mut ends) = (0.0, 0.0, Vec::new());
    for k in 0..STEPS {
        let (mut p, mut q) = (at(k), at(k + 1));
        if p.1 < radius && q.1 < radius {
            continue;
        }
        let level = (p.0 + (q.0 - p.0) * (radius - p.1) / (q.1 - p.1), radius);
        if p.1 < radius {
            p = level;
            ends.push(level.0);
        } else if q.1 < radius {
            q = level;
            ends.push(level.0);
        }
        area += (p.0 - q.0) * (p.1 + q.1 - 2.0 * radius) / 2.0;
        length += (q.0 - p.0).hypot(q.1 - p.1);
    }
    (area, length + ends[0] - ends[1])
}

/// The volume of the half ellipse as a prism, with all of its edges rounded or without those at its foot.
fn rounded(radius: f64, all: bool) -> f64 {
    let (area, length) = moved(radius);
    let around = |high: f64| {
        area * high
            + radius * (2.0 * area + length * high)
            + radius * radius * PI * (high + length / 2.0)
            + 4.0 / 3.0 * PI * radius.powi(3)
    };
    if all {
        around(HIGH - 2.0 * radius)
    } else {
        around(0.0) / 2.0 + (area + length * radius + PI * radius * radius) * (HIGH - radius)
    }
}

#[test]
fn all_edges_of_half_an_ellipse() {
    let mut part = Part::prism(&[half_ellipse()], 0.0, HIGH);
    let sharp = PI * LONG * SHORT * HIGH / 2.0;
    for radius in [1.0, 4.0] {
        for (all, faces) in [(true, 6 + 4), (false, 4 + 2)] {
            let edges = part.edges(|p| all || p.z > 0.0);
            let done = part.round(edges, radius);
            takes(&part, &done, sharp - rounded(radius, all));
            assert_eq!(done.topology.faces.len(), part.topology.faces.len() + faces);
        }
    }
}

/// The same as a pocket. The corners are filled as much as they are taken away from the solid one.
#[test]
fn all_edges_at_the_floor_of_a_pocket() {
    let sharp = PI * LONG * SHORT * HIGH / 2.0;
    for radius in [2.0] {
        let mut shapes = Shapes::default();
        let block = prism(&mut shapes, &[rectangle(50.0, 40.0)], -5.0, HIGH);
        let hollow = prism(&mut shapes, &[half_ellipse()], 0.0, HIGH + 1.0);
        let pocket = body::cut(&shapes, &block, &[&hollow]).expect("a pocket");
        let mut part = Part::new(shapes, pocket);
        let edges = part.edges(|p| p.z >= 0.0 && p.z < HIGH - 0.1 && p.x.abs() < 15.1 && (-0.1..10.1).contains(&p.y));
        assert_eq!(edges.len(), 4);
        let done = part.round(edges, radius);
        takes(&part, &done, rounded(radius, false) - sharp);
    }
}

/// A body that is turned from a border beside the axis.
fn turned(shapes: &mut Shapes, border: Border, end: f64) -> Body {
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = feature::Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let step = feature::Revolve { place, borders: &[border], axis, start: 0.0, end, solid: true };
    feature::revolve(shapes, &step).expect("a turned body")
}

/// The face of the ball turns away from the flat one all along the edge.
#[test]
fn the_rim_of_half_a_ball() {
    const BALL: f64 = 10.0;
    for radius in [1.0, 4.0] {
        let line = Segment {
            curve: Curve::Line { origin: v(0.0, BALL, 0.0), direction: v(0.0, -1.0, 0.0) },
            start: 0.0,
            end: BALL,
        };
        let floor = Segment { curve: Curve::Line { origin: Vec3::ZERO, direction: Vec3::X }, start: 0.0, end: BALL };
        let arc = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: BALL }, start: 0.0, end: PI / 2.0 };
        let mut shapes = Shapes::default();
        let half = turned(&mut shapes, vec![(0, line), (1, floor), (2, arc)], TAU);
        let mut part = Part::new(shapes, half);
        let edges = part.edges(|_| true);
        assert_eq!(edges.len(), 1);
        let done = part.round(edges, radius);
        // Moved inwards it is a cap of a smaller ball
        let ball = BALL - radius;
        let high = ball - radius;
        let rim = (ball * ball - radius * radius).sqrt();
        let volume = PI * high * high * (3.0 * ball - high) / 3.0;
        let area = TAU * ball * high + PI * rim * rim;
        let bend = TAU * high + PI * rim * (-radius / ball).acos();
        let left = volume + area * radius + bend * radius.powi(2) + 4.0 / 3.0 * PI * radius.powi(3);
        takes(&part, &done, TAU / 3.0 * BALL.powi(3) - left);
        assert_eq!(done.topology.faces.len(), 3);
    }
}

/// Along the upright edges of half a cone its face turns, seen from the flat one, and at the top it ends in corners.
#[test]
fn all_edges_of_half_a_cone() {
    for radius in [0.5, 2.0] {
        let mut shapes = Shapes::default();
        let half = turned(&mut shapes, polygon(&[(0.0, 0.0), (12.0, 0.0), (6.0, 15.0), (0.0, 15.0)]), PI);
        let mut part = Part::new(shapes, half);
        let edges = part.edges(|_| true);
        let done = part.round(edges, radius);
        // Six edges and four corners
        assert_eq!(done.topology.faces.len(), part.topology.faces.len() + 10);
        // Moved inwards: at the height z the wall is nearer to the axis by the radius / cos of its slope, and the
        // section is a part of a circle
        let slope = (6.0f64 / 15.0).atan();
        let wall = |z: f64| 12.0 - 0.4 * z - radius / slope.cos();
        let few = |height: &dyn Fn(f64) -> f64| {
            let (from, to, steps) = (radius, 15.0 - radius, 2000);
            let step = (to - from) / f64::from(steps);
            (0..steps)
                .map(|k| {
                    let z = from + step * f64::from(k);
                    (height(z) + 4.0 * height(z + step / 2.0) + height(z + step)) * step / 6.0
                })
                .sum::<f64>()
        };
        let half_angle = |z: f64| (radius / wall(z)).acos();
        let section = |z: f64| wall(z).powi(2) * half_angle(z) - radius * (wall(z).powi(2) - radius * radius).sqrt();
        let chord = |z: f64| 2.0 * (wall(z).powi(2) - radius * radius).sqrt();
        let around = |z: f64| 2.0 * wall(z) * half_angle(z);
        let volume = few(&section);
        let area = few(&chord) + few(&|z| around(z) / slope.cos()) + section(radius) + section(15.0 - radius);
        // Half of the length of each edge times the angle by which the faces turn there
        let flat_ends = |z: f64| chord(z) * PI / 2.0;
        // The normal of the wall is (cos a cos s, sin a cos s, sin s), and the one of the flat side is -y
        let upright = |z: f64| {
            let sine = radius / wall(z);
            let turn = (-sine * slope.cos()).acos();
            // How long the edge is for each mm of height: it is a hyperbola
            let along = 0.4 * wall(z) / (wall(z).powi(2) - radius * radius).sqrt();
            2.0 * (1.0 + along * along).sqrt() * turn
        };
        let edges = flat_ends(radius)
            + flat_ends(15.0 - radius)
            + around(radius) * (PI / 2.0 + slope)
            + around(15.0 - radius) * (PI / 2.0 - slope)
            + few(&upright);
        // The wall bends by 1 / its distance from the axis, seen along its normal
        let bend = edges / 2.0 + few(&|z| around(z) / wall(z) / 2.0);
        let left = volume + area * radius + bend * radius.powi(2) + 4.0 / 3.0 * PI * radius.powi(3);
        takes(&part, &done, PI * 15.0 * (144.0 + 72.0 + 36.0) / 6.0 - left);
    }
}

/// In a corner beside a cone two of the three edges are rounded and one stays sharp.
#[test]
fn two_of_three_edges_beside_a_cone_are_missing() {
    let mut shapes = Shapes::default();
    let half = turned(&mut shapes, polygon(&[(0.0, 0.0), (12.0, 0.0), (6.0, 15.0), (0.0, 15.0)]), PI);
    let mut part = Part::new(shapes, half);
    let mut edges = part.edges(|p| (p.z - 7.5).abs() < 1e-5 && p.x > 0.0);
    edges.extend(part.edges(|p| (p.y - 6.0).abs() < 1e-5 && (p.z - 15.0).abs() < 1e-5));
    assert_eq!(edges.len(), 2);
    assert_eq!(part.try_round(edges, 0.5).err().expect("this is not written yet").fault, num::Fault::Missing);
}

/// The front wall of a block leans inwards at one end and outwards at the other. The ball leaves the wall beyond its ends;
/// there the wall goes on, and the rounding once turned back into it. The ball touches the top in the place under which
/// it stands: at both ends of the edge that is known from the exact wall.
#[test]
fn a_wall_that_turns_along_the_edge() {
    for (lean, radius, ends) in
        [(1.0f64, 1.0, [1.1572788757572596, 0.843087467817953]), (10.0, 3.0, [4.287058917998394, 1.8168115101458835])]
    {
        let way = 10.0 * lean.to_radians().tan();
        let mut shapes = Shapes::default();
        let low = [polygon(&[(0.0, 0.0), (40.0, 0.0), (40.0, 20.0), (0.0, 20.0)])];
        let high = [polygon(&[(0.0, way), (40.0, -way), (40.0, 20.0), (0.0, 20.0)])];
        let above = Frame { origin: v(0.0, 0.0, 10.0), ..Frame::WORLD };
        let sections = [Section { place: Frame::WORLD, borders: &low }, Section { place: above, borders: &high }];
        let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
        let block = loft(&mut shapes, &step).expect("a block");
        let mut part = Part::new(shapes, block);
        let edge = part.edges(|p| (p - v(20.0, 0.0, 10.0)).length() < 1e-6);
        let done = part.round(edge, radius);
        for (x, y) in [0.0, 40.0].into_iter().zip(ends) {
            let near = |p: &Vec3| (*p - v(x, y, 10.0)).length() < 1e-6;
            assert!(done.topology.corners.iter().any(near), "no corner at x {x}, y {y}");
        }
        assert_eq!(done.topology.faces.len(), 7);
    }
}
