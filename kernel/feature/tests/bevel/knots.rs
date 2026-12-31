// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bevels along ellipses that meet others: at an angle, in corners of three, and with other sizes.

use crate::clean;
use crate::parts::*;
use body::Shapes;
use feature::{Bevel, BevelCorner, BevelSize, chamfer_with};
use geom::{Curve, Frame, Segment, Spline};
use num::{Fault, Result};
use sketch::Border;
use std::f64::consts::PI;
use std::sync::Arc;

const LONG: f64 = 12.0;
const SHORT: f64 = 8.0;
const TOP: f64 = 10.0;

/// A piece of an ellipse from one angle to its mirror image, and the line between its ends.
fn piece(start: f64) -> Border {
    let curve = Curve::Ellipse { frame: Frame::WORLD, major: LONG, minor: SHORT };
    let [x, y] = [LONG * start.cos(), SHORT * start.sin()];
    outline(vec![Segment { curve, start, end: PI - start }, line(v(-x, y, 0.0), v(x, y, 0.0))])
}

/// The area that is left of this piece when all of its border moves in by `s`. Beyond its end the ellipse goes straight
/// on, as the bevel does.
fn left(start: f64, s: f64) -> f64 {
    let low = SHORT * start.sin() + s;
    // The point at an angle, s inside of the ellipse, and how fast it moves
    let at = |t: f64| {
        let (sin, cos) = t.sin_cos();
        let speed = (LONG * sin).hypot(SHORT * cos);
        let bend = LONG * SHORT / speed.powi(3);
        let way = 1.0 - s * bend;
        (SHORT * sin - s * LONG * sin / speed, LONG * cos - s * SHORT * cos / speed, -LONG * sin * way)
    };
    let (over, slope) = (at(start).0 - low, -LONG * start.sin() / (SHORT * start.cos()));
    let (mut from, mut to) = (start, PI / 2.0);
    let straight = if over > 0.0 {
        // Beyond the end x changes by -slope for each mm down
        -over * over * slope / 2.0
    } else {
        for _ in 0..80 {
            let middle = (from + to) / 2.0;
            if at(middle).0 < low { from = middle } else { to = middle }
        }
        0.0
    };
    2.0 * (sum(from, PI / 2.0, |t| (at(t).0 - low) * -at(t).2) + straight)
}

fn with(part: &mut Part, bevels: &[Bevel], corner: BevelCorner) -> Result<Part> {
    let body = chamfer_with(&mut part.shapes, &part.body, &part.topology, bevels, corner)?;
    Ok(Part::new(Shapes::clone(&part.shapes), body))
}

fn equal(edges: Vec<u32>, distance: f64) -> Bevel {
    Bevel { edges, size: BevelSize::Equal(distance) }
}

fn upper(part: &Part) -> Vec<u32> {
    part.edges(|p| (p.z - TOP).abs() < 1e-6 && p.x.abs() < 25.0 && p.y.abs() < 15.0)
}

#[test]
fn an_ellipse_meets_a_line_at_any_angle() {
    for start in [0.6, 0.0, -0.3, -0.6] {
        let mut part = Part::prism(&[piece(start)], 0.0, TOP);
        let top = upper(&part);
        let done = with(&mut part, &[equal(top, 1.0)], BevelCorner::Tip).unwrap();
        // The upper millimetre, layer by layer
        close(part.volume() - done.volume(), left(start, 0.0) - sum(0.0, 1.0, |s| left(start, s)));
        clean(&done);
        assert_eq!(done.topology.faces.len(), 6);
        let all: Vec<u32> = (0..6).collect();
        let mitre = with(&mut part, &[equal(all.clone(), 1.0)], BevelCorner::Mitre).unwrap();
        let tip = with(&mut part, &[equal(all.clone(), 1.0)], BevelCorner::Tip).unwrap();
        assert_eq!((mitre.topology.faces.len(), tip.topology.faces.len()), (10, 14));
        // Each flat tip takes a small pyramid off a mitre
        let each = (mitre.volume() - tip.volume()) / 4.0;
        assert!(each > 0.0 && each < 0.2, "{each}");
        clean(&mitre);
        clean(&tip);
        let soft = with(&mut part, &[equal(all, 1.0)], BevelCorner::Soft).err().unwrap();
        assert_eq!(soft.fault, Fault::Missing);
    }
}

/// Two lines of 20 mm with half an ellipse at each end, which goes on from them smoothly.
fn slot() -> Border {
    let end = |x: f64, start: f64| Segment {
        curve: Curve::Ellipse { frame: Frame { origin: v(x, 0.0, 0.0), ..Frame::WORLD }, major: 9.0, minor: 6.0 },
        start,
        end: start + PI,
    };
    outline(vec![
        line(v(-10.0, -6.0, 0.0), v(10.0, -6.0, 0.0)),
        end(10.0, -PI / 2.0),
        line(v(10.0, 6.0, 0.0), v(-10.0, 6.0, 0.0)),
        end(-10.0, PI / 2.0),
    ])
}

#[test]
fn lines_and_ellipses_of_different_sizes() {
    // Around both ends together, and what a bevel of 1 mm takes there
    let around = sum(0.0, 2.0 * PI, |t| (9.0 * t.sin()).hypot(6.0 * t.cos()));
    for (inside, sign) in [(false, -1.0), (true, 1.0)] {
        let borders = if inside { vec![rectangle(60.0, 40.0), hole(slot())] } else { vec![slot()] };
        let mut part = Part::prism(&borders, 0.0, TOP);
        let ends = around / 2.0 + sign * PI / 3.0;
        let is_line = |edge: &u32| matches!(part.topology.edges[*edge as usize].curve.curve, Curve::Line { .. });
        let (lines, round): (Vec<u32>, Vec<u32>) = upper(&part).into_iter().partition(is_line);
        assert_eq!((lines.len(), round.len()), (2, 2));
        for (bevels, taken) in [
            (vec![equal(lines.clone(), 2.0), equal(round.clone(), 1.0)], 80.0 + ends),
            (vec![equal(round.clone(), 1.0)], ends),
            (vec![equal(vec![lines[0], round[0]], 1.0)], 10.0 + ends / 2.0),
        ] {
            let done = with(&mut part, &bevels, BevelCorner::Tip).unwrap();
            close(part.volume() - done.volume(), taken);
            clean(&done);
        }
    }
}

#[test]
fn a_bevel_wider_than_the_piece_is_refused() {
    let mut part = Part::prism(&[piece(0.6)], 0.0, TOP);
    let top = upper(&part);
    let error = with(&mut part, &[equal(top, 4.0)], BevelCorner::Tip).err().unwrap();
    assert_eq!(error.fault, Fault::Refused, "{error:?}");
}

/// From the crown of an arch to its foot the way turns by a right angle.
#[test]
fn the_whole_arch_is_bevelled() {
    for h in [11.0, 12.0, 14.0, 16.0, 18.0, 64.0 / 3.0, 24.0] {
        let points = vec![v(16.0, 0.0, 0.0), v(16.0, h, 0.0), v(-16.0, h, 0.0), v(-16.0, 0.0, 0.0)];
        let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
        let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
        let speed = |t: f64| {
            let [_, first, second] = spline.derivatives(t);
            (first.length(), first.cross(second).length() / first.length().powi(3))
        };
        // A bevel of 1 mm takes 1/2 mm² for each millimetre, and less where the edge bends: its middle lies 1/3 inside
        let taken = sum(0.0, 1.0, |t| speed(t).0 * (1.0 - speed(t).1 / 3.0) / 2.0);
        let curve = Curve::Spline(Arc::new(spline.clone()));
        let border =
            outline(vec![Segment { curve, start: 0.0, end: 1.0 }, line(v(-16.0, 0.0, 0.0), v(16.0, 0.0, 0.0))]);
        let mut part = Part::prism(&[border], 0.0, TOP);
        let bent = |edge: &u32| matches!(part.topology.edges[*edge as usize].curve.curve, Curve::Spline(_));
        let edge = part.edges(|p| (p.z - TOP).abs() < 1e-6).into_iter().filter(bent).collect();
        let done = with(&mut part, &[equal(edge, 1.0)], BevelCorner::Tip).unwrap();
        close(part.volume() - done.volume(), taken);
        clean(&done);
    }
}

/// What a bevel of the distance `d` takes around a piece, or adds there. The area grows by the length of the borders, by the turn of
/// the ellipse, and by the two pointed corners where both ways go on until they meet.
fn around(start: f64, d: f64) -> f64 {
    let (sin, cos) = start.sin_cos();
    let length = sum(start, PI - start, |t| (LONG * t.sin()).hypot(SHORT * t.cos())) + 2.0 * LONG * cos;
    let inside = (SHORT * cos).atan2(LONG * sin);
    length * d * d / 2.0 + (inside + 2.0 / (inside / 2.0).tan()) * d.powi(3) / 3.0
}

/// At the rim of a pocket, and at the foot of a block, two bevels meet over an edge of the other kind.
#[test]
fn an_ellipse_meets_a_line_in_a_pocket_and_at_a_foot() {
    for start in [0.6, 0.0, -0.6] {
        let mut part = Part::prism(&[rectangle(60.0, 40.0), hole(piece(start))], 0.0, TOP);
        let top = upper(&part);
        for corner in [BevelCorner::Tip, BevelCorner::Mitre] {
            let done = with(&mut part, &[equal(top.clone(), 1.0)], corner).unwrap();
            close(part.volume() - done.volume(), around(start, 1.0));
            clean(&done);
            assert_eq!(done.topology.faces.len(), 10);
        }
        let mut shapes = Shapes::default();
        let plate = prism(&mut shapes, &[rectangle(60.0, 40.0)], -5.0, 0.0);
        let block = prism(&mut shapes, &[piece(start)], 0.0, TOP);
        let mut part = Part::new(shapes.clone(), body::join(&shapes, &[&plate, &block]).unwrap());
        let foot = part.edges(|p| p.z.abs() < 1e-6 && p.x.abs() < 25.0 && p.y.abs() < 15.0);
        assert_eq!(foot.len(), 2);
        let done = with(&mut part, &[equal(foot, 1.0)], BevelCorner::Tip).unwrap();
        close(done.volume() - part.volume(), around(start, 1.0));
        clean(&done);
    }
}

/// The straight side of this pocket is far longer than its bevel is wide.
#[test]
fn a_long_side_of_a_pocket() {
    let mut part = Part::prism(&[rectangle(60.0, 40.0), hole(piece(0.0))], 0.0, TOP);
    let top = upper(&part);
    let done = with(&mut part, &[equal(top, 0.3)], BevelCorner::Tip).unwrap();
    close(part.volume() - done.volume(), around(0.0, 0.3));
    assert_eq!(done.topology.faces.len(), 10);
    clean(&done);
}

/// All edges of a piece whose corners are pointed, square or blunt: 38 to 125 degrees.
#[test]
fn flat_corners_at_any_angle() {
    for start in [0.7, 0.2, -0.17, -0.8] {
        for d in [0.2, 0.8, 1.23] {
            let mut part = Part::prism(&[piece(start)], 0.0, TOP);
            let all = [equal((0..6).collect(), d)];
            let tip = with(&mut part, &all, BevelCorner::Tip).unwrap();
            let mitre = with(&mut part, &all, BevelCorner::Mitre).unwrap();
            assert_eq!((tip.topology.faces.len(), tip.topology.edges.len()), (14, 24), "{start} {d}");
            assert_eq!((mitre.topology.faces.len(), mitre.topology.edges.len()), (10, 24), "{start} {d}");
            clean(&tip);
            clean(&mitre);
            assert!(tip.volume() < mitre.volume());
        }
    }
}
