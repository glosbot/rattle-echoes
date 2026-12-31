// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Ends of roundings and bevels that a single flat face does not cut off. The volumes are integrals over the
//! cross-section: how high the tool is at a place, times how long it is there.

use crate::parts::*;
use body::{Body, Shapes};
use geom::{Frame, Surface};
use num::{Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// The area that a rounding takes from an edge of 90 degrees.
fn square(r: f64) -> f64 {
    (1.0 - PI / 4.0) * r * r
}

/// How high the tool of a square edge is at a distance from the edge.
#[derive(Clone, Copy)]
enum Tool {
    Ball(f64),
    Bevel(f64),
}

impl Tool {
    fn size(self) -> f64 {
        match self {
            Tool::Ball(size) | Tool::Bevel(size) => size,
        }
    }

    fn height(self, off: f64) -> f64 {
        match self {
            Tool::Ball(r) => r - (r * r - (r - off).powi(2)).max(0.0).sqrt(),
            Tool::Bevel(size) => size - off,
        }
    }

    /// The integral of a length over the cross-section; the length may depend on the distance from the edge.
    fn over(self, long: impl Fn(f64) -> f64) -> f64 {
        // The root at the edge of the ball needs steps that get smaller there.
        sum(0.0, 1.0, |t| {
            let off = self.size() * t * t;
            self.height(off) * long(off) * 2.0 * self.size() * t
        })
    }

    fn at(self, part: &mut Part, edges: Vec<u32>) -> num::Result<Part> {
        match self {
            Tool::Ball(r) => part.try_round(edges, r),
            Tool::Bevel(size) => part.try_bevel(edges, feature::BevelSize::Equal(size)),
        }
    }
}

const TOOLS: [Tool; 4] = [Tool::Ball(0.4), Tool::Ball(2.0), Tool::Bevel(0.4), Tool::Bevel(2.0)];

fn joined(shapes: Shapes, bodies: &[&Body]) -> Part {
    let body = body::join(&shapes, bodies).expect("one body");
    Part::new(shapes, body)
}

/// A bar along x that runs against a round post of the radius 8 around z.
fn bar_and_post() -> Part {
    let mut shapes = Shapes::default();
    let bar = polygon(&[(0.0, -5.0), (30.0, -5.0), (30.0, 5.0), (0.0, 5.0)]);
    let bar = prism(&mut shapes, &[bar], 0.0, 10.0);
    let post = prism(&mut shapes, &[circle(0.0, 0.0, 8.0)], -4.0, 18.0);
    joined(shapes, &[&bar, &post])
}

#[test]
fn an_outer_edge_runs_against_a_round_post() {
    for tool in TOOLS {
        let mut part = bar_and_post();
        let edge = part.edges(|p| near(p.z, 10.0) && near(p.y, 5.0) && p.x > 8.0);
        assert_eq!(edge.len(), 1);
        let done = tool.at(&mut part, edge).unwrap();
        let taken = tool.over(|off| 30.0 - (64.0 - (5.0 - off).powi(2)).sqrt());
        close(part.volume() - done.volume(), taken);
        assert_eq!(done.topology.faces.len(), part.topology.faces.len() + 1);
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// An angle profile whose ends were turned round: both ends of the inner edge lie on one cylinder of the radius 20.
#[test]
fn an_inner_edge_ends_in_the_open_at_a_round_wall() {
    for tool in TOOLS {
        let mut shapes = Shapes::default();
        let up = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        let angle = polygon(&[(-10.0, 0.0), (10.0, 0.0), (10.0, 4.0), (-6.0, 4.0), (-6.0, 14.0), (-10.0, 14.0)]);
        let long = placed(&mut shapes, up, &[angle], -30.0, 30.0);
        let rod = prism(&mut shapes, &[circle(0.0, 0.0, 20.0)], -5.0, 20.0);
        let body = body::intersect(&shapes, &long, &rod).unwrap();
        let mut part = Part::new(shapes, body);
        let edge = part.edges(|p| near(p.z, 4.0) && near(p.y, -6.0));
        assert_eq!(edge.len(), 1);
        let done = tool.at(&mut part, edge).unwrap();
        close(done.volume() - part.volume(), tool.over(|off| 2.0 * (400.0 - (6.0 - off).powi(2)).sqrt()));
        assert_eq!(done.topology.faces.len(), part.topology.faces.len() + 1);
    }
}

/// The inner edge at the foot of a wall that runs from a post into the open.
#[test]
fn an_inner_edge_runs_against_a_round_post() {
    for tool in TOOLS {
        let mut shapes = Shapes::default();
        let plate = prism(&mut shapes, &[rectangle(60.0, 40.0)], -5.0, 0.0);
        let wall = polygon(&[(0.0, -3.0), (25.0, -3.0), (25.0, 3.0), (0.0, 3.0)]);
        let wall = prism(&mut shapes, &[wall], 0.0, 10.0);
        let post = prism(&mut shapes, &[circle(0.0, 0.0, 8.0)], 0.0, 12.0);
        let mut part = joined(shapes, &[&plate, &wall, &post]);
        let edge = part.edges(|p| near(p.z, 0.0) && near(p.y, 3.0) && p.x > 8.0);
        assert_eq!(edge.len(), 1);
        let done = tool.at(&mut part, edge).unwrap();
        close(done.volume() - part.volume(), tool.over(|off| 25.0 - (64.0 - (3.0 + off).powi(2)).sqrt()));
    }
}

/// A body between flat faces through triples of points.
pub fn flat(points: &[Vec3], faces: &[&[usize]]) -> Part {
    let mut shapes = Shapes::default();
    let faces: Vec<Vec<Vec<Vec3>>> = faces.iter().map(|face| vec![face.iter().map(|k| points[*k]).collect()]).collect();
    let body = feature::sew(&mut shapes, &faces).expect("a closed body");
    Part::new(shapes, body)
}

/// A pyramid over a regular outline, with its tip above the middle.
fn pyramid(count: usize, radius: f64, height: f64) -> Part {
    let mut points: Vec<Vec3> = (0..count)
        .map(|k| {
            let (sin, cos) = (TAU * k as f64 / count as f64).sin_cos();
            v(radius * cos, radius * sin, 0.0)
        })
        .collect();
    points.push(v(0.0, 0.0, height));
    let base: Vec<usize> = (0..count).rev().collect();
    let sides: Vec<[usize; 3]> = (0..count).map(|k| [k, (k + 1) % count, count]).collect();
    let mut faces: Vec<&[usize]> = vec![&base];
    faces.extend(sides.iter().map(|side| &side[..]));
    flat(&points, &faces)
}

/// The integral over the cross-section of a rounding between two half planes, seen from the edge. `into` are the ways
/// into both faces, `long` the length at a place that is given from the edge.
fn section(into: [Vec3; 2], r: f64, long: impl Fn(Vec3) -> f64) -> f64 {
    let half = into[0].dot(into[1]).acos() / 2.0;
    let middle = (into[0] + into[1]).unit().unwrap();
    let centre = middle * (r / half.sin());
    let mut all = 0.0;
    for side in into {
        // From the middle of the arc to its contact on this side
        let contact = side * (r / half.tan());
        let from = (contact - centre).unit().unwrap();
        let across = (-middle - from * -middle.dot(from)).unit().unwrap();
        let turn = FRAC_PI_2 - half;
        let steps = 200;
        let line = |angle: f64| {
            let way = from * angle.cos() + across * angle.sin();
            let far = r / angle.cos();
            let step = (far - r) / 40.0;
            let part = |k: u32| {
                let at = r + step * (f64::from(k) + 0.5);
                long(centre + way * at) * at * step
            };
            (0..40).map(part).sum::<f64>()
        };
        let step = turn / f64::from(steps);
        all += (0..steps).map(|k| line(step * (f64::from(k) + 0.5)) * step).sum::<f64>();
    }
    all
}

#[test]
fn one_rounding_ends_in_the_tip_of_a_pyramid() {
    for (count, radius) in [(4, 0.5), (4, 2.0), (5, 1.0), (6, 1.0), (4, 5.0)] {
        let mut part = pyramid(count, 20.0, 25.0);
        let edges = part.edges(|p| p.z > 1.0 && p.y.abs() < 1e-6 && p.x > 0.0);
        assert_eq!(edges.len(), 1);
        let done = part.round(edges, radius);
        let (foot, tip) = (v(20.0, 0.0, 0.0), v(0.0, 0.0, 25.0));
        let along = (tip - foot).unit().unwrap();
        let beside = |way: f64| {
            let (sin, cos) = (way * TAU / count as f64).sin_cos();
            let other = v(20.0 * cos, 20.0 * sin, 0.0) - foot;
            (other - along * other.dot(along)).unit().unwrap()
        };
        // Up to the nearest of all planes through the tip, and down to the ground
        let normals: Vec<Vec3> = (1..count - 1)
            .map(|k| {
                let at = |k: usize| {
                    let (sin, cos) = (TAU * k as f64 / count as f64).sin_cos();
                    v(20.0 * cos, 20.0 * sin, 0.0)
                };
                (at(k + 1) - at(k)).cross(tip - at(k)).unit().unwrap()
            })
            .collect();
        let long = |q: Vec3| {
            let start = tip + q;
            let up = normals.iter().map(|n| (tip - start).dot(*n) / along.dot(*n)).filter(|at| at.is_finite());
            let up = up.fold(f64::MAX, f64::min);
            up + start.z / along.z
        };
        let wanted = section([beside(1.0), beside(-1.0)], radius, long);
        let got = part.volume() - done.volume();
        assert!((got - wanted).abs() < 2e-4 * wanted, "{count} sides, radius {radius}: {got}, by hand {wanted}");
        assert_eq!(done.topology.faces.len(), part.topology.faces.len() + 1);
    }
}

#[test]
fn an_edge_that_goes_on_without_a_rounding_ends_flat() {
    for tool in TOOLS {
        let mut part = Part::prism(&[rounded(20.0, 30.0, 3.0)], 0.0, 10.0);
        let straight = part.edges(|p| near(p.z, 10.0) && near(p.x, 10.0));
        let done = tool.at(&mut part, straight).unwrap();
        close(part.volume() - done.volume(), 24.0 * tool.over(|_| 1.0));
        assert_eq!(done.topology.faces.len(), part.topology.faces.len() + 3);
        // The arc alone: the cross-section goes a quarter turn around the axis of the corner.
        let arc = part.edges(|p| near(p.z, 10.0) && p.x > 7.0 && p.x < 10.0 && p.y > 0.0 && p.y < 15.0);
        assert_eq!(arc.len(), 1);
        let done = tool.at(&mut part, arc).unwrap();
        close(part.volume() - done.volume(), tool.over(|off| FRAC_PI_2 * (3.0 - off)));
    }
}

#[test]
fn different_radii_meet_in_a_flat_step() {
    let mut part = Part::prism(&[rounded(20.0, 30.0, 3.0)], 0.0, 10.0);
    let along = part.edges(|p| near(p.z, 10.0) && (near(p.x.abs(), 10.0) || near(p.y.abs(), 15.0)));
    let turns = part.edges(|p| near(p.z, 10.0) && p.x.abs() < 9.99 && p.y.abs() < 14.99 && p.x.abs() > 7.01);
    assert_eq!((along.len(), turns.len()), (4, 4));
    let (large, small) = (2.0, 1.2);
    let done = part.round_all(&[(along, large), (turns, small)]).unwrap();
    let wanted = square(large) * 2.0 * (14.0 + 24.0) + Tool::Ball(small).over(|off| TAU * (3.0 - off));
    close(part.volume() - done.volume(), wanted);
    let planes = done
        .topology
        .faces
        .iter()
        .filter(|face| matches!(done.shapes.surfaces[face.surface as usize], Surface::Plane { .. }));
    assert_eq!((planes.count(), done.topology.faces.len()), (6 + 8, 10 + 8 + 8));
}

/// A bar whose side leans from a place on: its upper edge is one line, with one face beside it before the place and
/// another one behind it.
#[test]
fn a_face_along_the_edge_ends_it_flat() {
    let points = [
        v(0.0, 0.0, 0.0),
        v(10.0, 0.0, 0.0),
        v(10.0, 20.0, 0.0),
        v(0.0, 20.0, 0.0),
        v(0.0, 0.0, 8.0),
        v(10.0, 0.0, 8.0),
        v(10.0, 20.0, 8.0),
        v(0.0, 20.0, 8.0),
        // The second half, whose side leans inwards by 45 degrees
        v(6.0, 40.0, 0.0),
        v(0.0, 40.0, 0.0),
        v(10.0, 40.0, 8.0),
        v(0.0, 40.0, 8.0),
        v(2.0, 20.0, 0.0),
        v(2.0, 40.0, 0.0),
    ];
    let faces: [&[usize]; 9] = [
        &[4, 5, 6, 10, 11, 7],
        &[0, 1, 5, 4],
        &[1, 2, 6, 5],
        &[2, 12, 6],
        &[12, 13, 10, 6],
        &[9, 11, 10, 13],
        &[0, 4, 7, 3],
        &[3, 7, 11, 9],
        &[0, 3, 9, 13, 12, 2, 1],
    ];
    let mut part = flat(&points, &faces);
    let upper =
        |part: &Part, low: f64, high: f64| part.edges(|p| near(p.x, 10.0) && near(p.z, 8.0) && p.y > low && p.y < high);
    for radius in [0.5, 2.0] {
        let first = upper(&part, 0.0, 20.0);
        let done = part.round(first.clone(), radius);
        close(part.volume() - done.volume(), 20.0 * square(radius));
        // The other half has 45 degrees in the material.
        let half = PI / 8.0;
        let sharp = radius * radius * (1.0 / half.tan() - (PI - 2.0 * half) / 2.0);
        let second = upper(&part, 20.0, 40.0);
        let done = part.round(second.clone(), radius);
        close(part.volume() - done.volume(), 20.0 * sharp);
        let both = part.round([first, second].concat(), radius);
        close(part.volume() - both.volume(), 20.0 * (square(radius) + sharp));
    }
}

#[test]
fn what_does_not_fit_at_such_ends_is_refused() {
    let mut part = bar_and_post();
    let edge = part.edges(|p| near(p.z, 10.0) && near(p.y, 5.0) && p.x > 8.0);
    for radius in [10.5, 0.0] {
        assert_eq!(part.try_round(edge.clone(), radius).err().unwrap().fault, Fault::Refused);
    }
}
