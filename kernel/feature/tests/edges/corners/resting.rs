// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners in which a ball comes to rest beside round faces, beside four and more faces, and in very sharp or wide
//! ones. With all edges round, a body is what a ball fills that moves in the inset body: the volume of that is known by
//! the formula of Steiner, V + S r + M r² + 4/3 π r³, where M is half the sum of the length of each edge times the angle by
//! which the outside turns there.

use super::ends::flat;
use crate::parts::*;
use body::Shapes;
use num::Vec3;
use std::f64::consts::{FRAC_PI_2, PI};

fn ball(volume: f64, area: f64, bend: f64, r: f64) -> f64 {
    volume + area * r + bend * r * r + 4.0 / 3.0 * PI * r.powi(3)
}

/// A prism whose inset outline has this area and this length around, and which is `high` before it is moved inwards.
fn prism_volume(area: f64, around: f64, high: f64, r: f64) -> f64 {
    let high = high - 2.0 * r;
    ball(area * high, 2.0 * area + around * high, PI * high + FRAC_PI_2 * around, r)
}

/// The part of a circle on one side of a line at a distance from the centre: its area, its arc and its chord.
fn segment(radius: f64, off: f64) -> [f64; 3] {
    let half = (off / radius).acos();
    [radius * radius * (half - half.sin() * half.cos()), 2.0 * radius * half, 2.0 * radius * half.sin()]
}

#[track_caller]
fn all_round(part: &mut Part, r: f64, wanted: f64, faces: usize) {
    let all = part.edges(|_| true);
    let done = part.round(all.clone(), r);
    close(done.volume(), wanted);
    let corners = part.topology.corners.len();
    assert_eq!(done.topology.faces.len(), part.topology.faces.len() + all.len() + corners);
    assert_eq!(part.topology.faces.len(), faces);
}

#[test]
fn all_edges_of_half_a_cylinder() {
    let mut part = Part::prism(&[half(10.0)], 0.0, 12.0);
    for r in [0.3, 1.0, 2.5, 4.0] {
        let [area, arc, chord] = segment(10.0 - r, r);
        all_round(&mut part, r, prism_volume(area, arc + chord, 12.0, r), 4);
    }
}

/// The wall of the bite bends away from the ball.
#[test]
fn all_edges_of_a_block_with_a_bite() {
    let border = outline(vec![
        line(v(-15.0, 0.0, 0.0), v(15.0, 0.0, 0.0)),
        line(v(15.0, 0.0, 0.0), v(15.0, 20.0, 0.0)),
        line(v(15.0, 20.0, 0.0), v(6.0, 20.0, 0.0)),
        arc(0.0, 20.0, 6.0, PI, 2.0 * PI).reversed(),
        line(v(-6.0, 20.0, 0.0), v(-15.0, 20.0, 0.0)),
        line(v(-15.0, 20.0, 0.0), v(-15.0, 0.0, 0.0)),
    ]);
    let mut part = Part::prism(&[border], 0.0, 12.0);
    for r in [0.5, 2.0, 3.5] {
        let [bite, arc, chord] = segment(6.0 + r, r);
        let (x, y) = (30.0 - 2.0 * r, 20.0 - 2.0 * r);
        all_round(&mut part, r, prism_volume(x * y - bite, 2.0 * (x + y) - chord + arc, 12.0, r), 8);
    }
}

/// A piece of a round cheese: two sharp corners at its tip, and four beside the round wall. Around the lowest point of a
/// ball in a sharp corner its facets lie on the flat face, and a speck of them was a face of its own.
#[test]
fn all_edges_of_a_piece_of_a_cheese() {
    const ROUND: f64 = 80.0;
    for degrees in [15.0f64, 20.0, 28.0, 41.0, 50.0] {
        let angle = degrees.to_radians();
        let end = v(ROUND * angle.cos(), ROUND * angle.sin(), 0.0);
        let border = outline(vec![
            line(Vec3::ZERO, v(ROUND, 0.0, 0.0)),
            arc(0.0, 0.0, ROUND, 0.0, angle),
            line(end, Vec3::ZERO),
        ]);
        let mut part = Part::prism(&[border], 0.0, 34.0);
        for r in [1.5, 3.7, 5.0, 6.0] {
            // The outline moved inwards: two straight sides and an arc around the old tip
            let back = ROUND - r;
            let side = (back * back - r * r).sqrt() - r / (angle / 2.0).tan();
            let open = angle - 2.0 * (r / back).asin();
            let area = back * back * open / 2.0 - side * r;
            all_round(&mut part, r, prism_volume(area, 2.0 * side + back * open, 34.0, r), 5);
        }
    }
}

/// Angles down to 10 degrees between the walls.
#[test]
fn all_edges_of_a_prism_with_a_sharp_corner() {
    for degrees in [10.0f64, 25.0, 60.0] {
        let half = degrees.to_radians() / 2.0;
        let (long, wide) = (40.0, 40.0 * half.tan());
        let mut part = Part::prism(&[polygon(&[(0.0, 0.0), (long, -wide), (long, wide)])], 0.0, 9.0);
        let side = (long * long + wide * wide).sqrt();
        let (area, around) = (long * wide, 2.0 * wide + 2.0 * side);
        let inner = 2.0 * area / around;
        for r in [0.2, 0.8 * inner.min(4.5)] {
            let share = 1.0 - r / inner;
            all_round(&mut part, r, prism_volume(area * share * share, around * share, 9.0, r), 5);
        }
    }
}

/// The angle by which the outside turns at an edge.
fn turn(one: Vec3, other: Vec3) -> f64 {
    one.cross(other).length().atan2(one.dot(other))
}

/// A pyramid with a regular foot: at its tip as many edges meet as the foot has sides.
#[test]
fn all_edges_of_pyramids() {
    for (count, high) in [(3, 12.0), (4, 9.0), (4, 30.0), (6, 15.0)] {
        let wide = 10.0;
        let at = |k: usize| {
            let angle = 2.0 * PI * k as f64 / count as f64;
            v(wide * angle.cos(), wide * angle.sin(), 0.0)
        };
        let mut points: Vec<Vec3> = (0..count).map(at).collect();
        points.push(v(0.0, 0.0, high));
        let sides: Vec<Vec<usize>> = (0..count).map(|k| vec![k, (k + 1) % count, count]).collect();
        let foot: Vec<usize> = (0..count).rev().collect();
        let mut faces: Vec<&[usize]> = sides.iter().map(|side| &side[..]).collect();
        faces.push(&foot);
        let mut part = flat(&points, &faces);
        let normal = |k: usize| (at(k + 1) - at(k)).cross(points[count] - at(k)).unit().unwrap();
        let foot_edge = (at(1) - at(0)).length();
        let slant = (points[count] - at(0)).length();
        let area =
            count as f64 * ((at(1) - at(0)).cross(points[count] - at(0)).length() + at(0).cross(at(1)).length()) / 2.0;
        let volume = high * count as f64 * at(0).cross(at(1)).length() / 6.0;
        let bend = count as f64 / 2.0 * (foot_edge * turn(normal(0), -Vec3::Z) + slant * turn(normal(0), normal(1)));
        let inner = 3.0 * volume / area;
        for r in [0.1 * inner, 0.6 * inner] {
            let share = 1.0 - r / inner;
            let wanted = ball(volume * share.powi(3), area * share * share, bend * share, r);
            all_round(&mut part, r, wanted, count + 1);
        }
    }
}

/// A crooked block: its corners are wide on one side and narrow on another. In some the ball rests beyond the end of an
/// edge.
#[test]
fn all_edges_of_a_crooked_block() {
    for [a, b, c] in [
        [v(20.0, 0.0, 0.0), v(8.0, 18.0, 0.0), v(9.0, 6.0, 15.0)],
        [v(20.0, 0.0, 0.0), v(-12.0, 14.0, 0.0), v(-7.0, -4.0, 14.0)],
        [v(20.0, 0.0, 0.0), v(14.0, 12.0, 0.0), v(14.0, 3.0, 12.0)],
    ] {
        let points: Vec<Vec3> = [Vec3::ZERO, a, a + b, b].iter().flat_map(|p| [*p, *p + c]).collect();
        let faces: [&[usize]; 6] =
            [&[0, 6, 4, 2], &[1, 3, 5, 7], &[0, 2, 3, 1], &[2, 4, 5, 3], &[4, 6, 7, 5], &[6, 0, 1, 7]];
        let mut part = flat(&points, &faces);
        let whole = a.dot(b.cross(c)).abs();
        let squares = [b.cross(c), c.cross(a), a.cross(b)];
        let normals = squares.map(|n| n.unit().unwrap());
        for r in [0.4, 2.0] {
            // Each edge loses as much of its length at both ends together as its share of the distance between the faces.
            let shares = squares.map(|n| 1.0 - 2.0 * r / (whole / n.length()));
            let volume = whole * shares.iter().product::<f64>();
            let area: f64 = (0..3).map(|k| 2.0 * squares[k].length() * shares[(k + 1) % 3] * shares[(k + 2) % 3]).sum();
            // Around each direction the outside turns once.
            let bend: f64 = [a, b, c].iter().zip(shares).map(|(edge, share)| PI * edge.length() * share).sum();
            let _ = normals;
            all_round(&mut part, r, ball(volume, area, bend, r), 6);
        }
    }
}

/// A pocket with the outline of half a circle: all of its inner edges are filled in as if it were the upper half of a
/// body twice as deep. The ball of the largest radius rests above the middle of the upright edges.
#[test]
fn the_floor_of_a_round_pocket() {
    let mut shapes = Shapes::default();
    let plate = prism(&mut shapes, &[rectangle(40.0, 40.0)], -10.0, 5.0);
    let pocket = prism(&mut shapes, &[half(10.0)], 0.0, 6.0);
    let body = body::cut(&shapes, &plate, &[&pocket]).unwrap();
    let mut part = Part::new(shapes, body);
    let inner = part.edges(|p| p.x.hypot(p.y) < 11.0 && p.z < 4.0);
    assert_eq!(inner.len(), 4);
    for r in [0.5, 2.0, 4.0, 4.9] {
        let [area, arc, chord] = segment(10.0 - r, r);
        let left = prism_volume(area, arc + chord, 10.0, r) / 2.0;
        let done = part.round(inner.clone(), r);
        close(done.volume() - part.volume(), PI * 50.0 * 5.0 - left);
        assert_eq!(done.topology.faces.len(), part.topology.faces.len() + 6);
    }
}
