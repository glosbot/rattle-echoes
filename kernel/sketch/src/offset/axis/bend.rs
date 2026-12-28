// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The curve on which the centres of the balls between two sides lie.
//!
//! Between lines, arcs and corners it is a line, a parabola, an ellipse or a hyperbola, and a rational spline of degree 2
//! is exactly that. Beside an ellipse or a spline it is none of them, and is followed by such pieces.

use super::site::{Shape, Site, ball};
use super::trace::Roll;
use geom::{Curve, Segment, Spline};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// How far a piece may lie from the true curve, in millimetres.
const LIMIT: f64 = 1e-7;
/// Places that are this close to a line lie on it.
const STRAIGHT: f64 = 1e-9;
/// Shorter pieces, in millimetres, are not divided any more.
const SHORT: f64 = 1e-4;
/// So often a piece can be halved.
const HALVINGS: u32 = 40;

/// A piece of a conic: from the first point to the last one, pulled by the middle one with this weight.
#[derive(Clone, Copy)]
struct Bend {
    points: [Vec3; 3],
    weight: f64,
}

/// A place on the axis, and the direction of the axis there or the opposite one.
#[derive(Clone, Copy)]
struct Place {
    at: Vec3,
    way: Vec3,
}

/// The curve along which the ball rolls between both sites, link after link, from one node to the other.
pub(super) fn curve(sites: &[Site], links: &[[Roll; 2]], ends: [Vec3; 2], most: f64) -> Result<Segment> {
    let mut bends: Vec<Bend> = Vec::new();
    let mut from = ends[0];
    for (i, views) in links.iter().enumerate() {
        let to = if i + 1 == links.len() { ends[1] } else { centre(sites, views[0], views[0].to, most) };
        let is_line =
            |site: usize| matches!(&sites[site].shape, Shape::Piece(Segment { curve: Curve::Line { .. }, .. }));
        let is_corner = |site: usize| matches!(sites[site].shape, Shape::Corner { .. });
        let [one, other] = [views[0].site, views[1].site];
        if (is_line(one) && is_line(other)) || (is_corner(one) && is_corner(other)) {
            bends.push(Bend { points: [from, (from + to) / 2.0, to], weight: 1.0 });
        } else {
            let roll = steadier(sites, views, most);
            let first = Place { at: from, way: way(sites, roll, roll.from, from) };
            let last = Place { at: to, way: way(sites, roll, roll.to, to) };
            follow(sites, roll, [first, last], most, HALVINGS, &mut bends)?;
        }
        from = to;
    }
    Ok(joined(&bends))
}

fn centre(sites: &[Site], roll: Roll, u: f64, most: f64) -> Vec3 {
    ball(sites, roll.site, u, most).centre
}

/// The view in which the centre moves more evenly: along an arc around it, it stands still.
fn steadier(sites: &[Site], views: &[Roll; 2], most: f64) -> Roll {
    let evenness = |roll: &Roll| {
        let at = |part: f64| centre(sites, *roll, roll.from + (roll.to - roll.from) * part, most);
        let [a, b, c] = [at(0.0), at(0.5), at(1.0)];
        let (one, other) = ((b - a).length(), (c - b).length());
        one.min(other) / one.max(other).max(f64::MIN_POSITIVE)
    };
    if evenness(&views[1]) > evenness(&views[0]) { views[1] } else { views[0] }
}

/// The axis runs in the middle between the directions to both sides.
fn way(sites: &[Site], roll: Roll, u: f64, centre: Vec3) -> Vec3 {
    let (_, one) = sites[roll.site].at(u);
    let partner = &sites[roll.partner];
    let (foot, place) = partner.nearest(centre);
    let other = match &partner.shape {
        Shape::Piece(_) => partner.at(place).1,
        Shape::Corner { .. } => (centre - foot).unit().unwrap_or(one),
    };
    let across = one - other;
    // At the end of the axis where a side bends most both are the same.
    if across.length() > 1e-6 { Vec3::new(-across.y, across.x, 0.0).unit().unwrap_or(one) } else { one }
}

/// Adds pieces from one place to another, as many as it takes.
fn follow(
    sites: &[Site],
    roll: Roll,
    [first, last]: [Place; 2],
    most: f64,
    halvings: u32,
    found: &mut Vec<Bend>,
) -> Result<()> {
    let at = |part: f64| roll.from + (roll.to - roll.from) * part;
    let middle = centre(sites, roll, at(0.5), most);
    // Where the axis turns from one side to the other it is nearly straight, and no conic keeps to both directions.
    let nearly = Bend { points: [first.at, middle * 2.0 - (first.at + last.at) / 2.0, last.at], weight: 1.0 };
    for bend in Bend::through(first, middle, last).into_iter().chain([nearly]) {
        let piece = joined(&[bend]);
        let is_close = |part: f64| {
            let place = centre(sites, roll, at(part), most);
            (piece.curve.point(piece.nearest(place)) - place).length() <= LIMIT
        };
        if [0.125, 0.25, 0.375, 0.625, 0.75, 0.875].into_iter().all(is_close) {
            found.push(bend);
            return Ok(());
        }
    }
    // The axis has no corners within a line, so a piece this short is straight within the limit.
    if (first.at - middle).length() + (middle - last.at).length() <= SHORT {
        found.push(Bend { points: [first.at, middle, last.at], weight: 1.0 });
        return Ok(());
    }
    if halvings == 0 {
        return Err(Error::broken("a middle line of an area cannot be followed"));
    }
    let half = Place { at: middle, way: way(sites, roll, at(0.5), middle) };
    follow(sites, Roll { to: at(0.5), ..roll }, [first, half], most, halvings - 1, found)?;
    follow(sites, Roll { from: at(0.5), ..roll }, [half, last], most, halvings - 1, found)
}

impl Bend {
    /// The conic with these ends and directions that passes through a place between them.
    fn through(first: Place, middle: Vec3, last: Place) -> Option<Bend> {
        let chord = last.at - first.at;
        let along = chord.unit()?;
        let off = |v: Vec3| along.cross(v).z;
        if off(middle - first.at).abs() <= STRAIGHT && off(first.way).abs() < 1e-7 && off(last.way).abs() < 1e-7 {
            return Some(Bend { points: [first.at, (first.at + last.at) / 2.0, last.at], weight: 1.0 });
        }
        let across = first.way.cross(last.way).z;
        if across.abs() < 1e-12 {
            return None;
        }
        // Where the tangents meet, which has to be before both ends.
        let tip = first.at + first.way * (chord.cross(last.way).z / across);
        let size = |a: Vec3, b: Vec3, c: Vec3| (b - a).cross(c - a).z;
        let whole = size(first.at, tip, last.at);
        let one = size(middle, tip, last.at) / whole;
        let two = size(first.at, middle, last.at) / whole;
        let three = size(first.at, tip, middle) / whole;
        if !(one > 0.0 && two > 0.0 && three > 0.0) {
            return None;
        }
        let weight = two / (2.0 * (one * three).sqrt());
        (weight > 0.1 && weight < 10.0).then_some(Bend { points: [first.at, tip, last.at], weight })
    }
}

/// One curve from pieces that follow each other. A straight one is a line.
fn joined(bends: &[Bend]) -> Segment {
    let (start, end) = (bends[0].points[0], bends[bends.len() - 1].points[2]);
    if let Some(direction) = (end - start).unit() {
        let mut far = 0.0;
        let is_on = |p: &Vec3| {
            let along = (*p - start).dot(direction);
            let on = direction.cross(*p - start).length() <= STRAIGHT && along >= far - STRAIGHT;
            far = along;
            on
        };
        if bends.iter().flat_map(|bend| &bend.points).all(is_on) {
            let curve = Curve::Line { origin: start, direction };
            return Segment { curve, start: 0.0, end: (end - start).length() };
        }
    }
    let mut spline = Spline { degree: 2, knots: vec![0.0; 3], points: vec![start], weights: vec![1.0] };
    let mut t = 0.0;
    for bend in bends {
        t += (bend.points[2] - bend.points[0]).length();
        spline.knots.extend([t, t]);
        spline.points.extend(&bend.points[1..]);
        spline.weights.extend([bend.weight, 1.0]);
    }
    spline.knots.push(t);
    if spline.weights.iter().all(|&weight| weight == 1.0) {
        spline.weights.clear();
    }
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: t }
}
