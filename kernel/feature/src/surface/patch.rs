// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A patch closes a border: a flat one, one of three or four sides that lie in no plane, or one that goes on from its
//! neighbours without a bend.

use super::parts::{Part, part, walks};
use super::stitch::{joined, place};
use super::trim::CLOSE;
use crate::checks::{finite, known, missing};
use body::{Body, Shapes, Topology};
use geom::crossing::curve_and_curve;
use geom::{Curve, Ends, Frame, Segment, SplineSurface, Surface, Way};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// How far a border may lie beside a plane, and a spline surface beside what it stands for, in millimetres.
const FIT: f64 = 1e-6;
/// Into so many parts a curve is divided where its places are looked at.
const LOOKS: usize = 48;

/// How a patch meets the faces around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meets {
    /// It only touches them.
    Edge,
    /// It goes on from them without a bend.
    Tangent,
}

/// Closes a border with a surface. `outline` and each of `holes` are closed chains of curves in any order and direction,
/// whose ends lie no more than 1e-4 mm apart. A border in one plane gives a flat face; its front looks to where the
/// outline is seen counter-clockwise when its first curve is walked as given.
///
/// An outline of three or four curves in no plane gives the surface of Coons: the lines between opposite sides, added,
/// less the saddle between the corners (S. Coons, Surfaces for computer-aided design of space forms, 1967). Of three sides
/// the corner between the first and the last one counts as the fourth side.
///
/// Refused: a chain that is open or crosses itself or another one, a hole outside of the outline or in another hole. Not
/// noticed: a single curve that crosses itself.
/// Missing: a border in no plane with more than four sides, with fewer than three, or with holes.
pub fn patch(shapes: &mut Shapes, outline: &[Segment], holes: &[Vec<Segment>]) -> Result<Body> {
    let part = filled(outline, holes)?;
    joined(shapes, &[part], CLOSE, false)?.bodies.pop().ok_or(Error::broken("patch: no face"))
}

/// Closes a free border of a surface body: the one to which an edge belongs. The front of the patch goes on from that of
/// the body, so both can be sewn together.
///
/// With `Meets::Tangent` the patch has the surface that goes on from all neighbours: a plane when they end in the plane of
/// the border, a ball when the border is a circle that they all reach under one angle. Other ones are missing.
///
/// Refused: a solid, an edge between two faces, neighbours that lead away from the inside of the border.
pub fn patch_border(shapes: &mut Shapes, body: &Body, topology: &Topology, edge: u32, meets: Meets) -> Result<Body> {
    known(shapes, Some(body), Some(topology))?;
    if body.solid {
        return Err(Error::refused("patch: a solid has no free border"));
    }
    let Some(first) = topology.edges.get(edge as usize) else {
        let count = topology.edges.len();
        return Err(Error::refused(format!("patch: there is no edge {edge}, the body has {count}")));
    };
    if first.faces.len() != 1 {
        return Err(Error::refused(format!("patch: edge {edge} lies between two faces")));
    }
    let rims = border(shapes, body, topology, edge)?;
    let outline: Vec<Segment> = rims.iter().map(|rim| rim.curve.clone()).collect();
    let mut part = match meets {
        Meets::Edge => filled(&outline, &[])?,
        Meets::Tangent => tangent(&rims)?,
    };
    // Seen from its front the body lies on the left of its border, so the patch lies on the right
    let rim = &rims[0];
    let middle = rim.curve.start + 0.5 * (rim.curve.end - rim.curve.start);
    let p = rim.curve.curve.point(middle);
    let along = way(&rim.curve, middle);
    let with = part.borders.iter().flatten().find_map(|side| {
        let t = side.nearest(p);
        ((side.curve.point(t) - p).length() < CLOSE).then(|| way(side, t).dot(along) > 0.0)
    });
    // The borders of a part have it on their left, seen against the normal of the surface
    part.flipped = with.ok_or(Error::broken("patch: it does not reach its border"))?;
    joined(shapes, &[part], CLOSE, false)?.bodies.pop().ok_or(Error::broken("patch: no face"))
}

/// The way in which a curve is walked.
fn way(curve: &Segment, t: f64) -> Vec3 {
    let along = curve.curve.tangent(t).unwrap_or(Vec3::ZERO);
    if curve.end < curve.start { -along } else { along }
}

/// A free edge and the face at it. The curve has the face on its left, seen from its front.
struct Rim {
    curve: Segment,
    surface: Surface,
    flipped: bool,
}

/// The closed chain of free edges to which one belongs, in walking order.
fn border(shapes: &Shapes, body: &Body, topology: &Topology, edge: u32) -> Result<Vec<Rim>> {
    let mut all: Vec<(u32, Rim)> = Vec::new();
    for (number, face) in topology.faces.iter().enumerate() {
        let own = part(shapes, body, topology, number);
        for (walk, curves) in walks(topology, face).iter().zip(&own.borders) {
            for ((edge, _), curve) in walk.iter().zip(curves) {
                if topology.edges[*edge as usize].faces.len() == 1 {
                    let curve = if own.flipped { curve.reversed() } else { curve.clone() };
                    all.push((*edge, Rim { curve, surface: own.surface.clone(), flipped: own.flipped }));
                }
            }
        }
    }
    let at = all.iter().position(|(own, _)| *own == edge).ok_or(Error::broken("patch: an edge without a face"))?;
    let mut chain = vec![all.swap_remove(at).1];
    let begin = chain[0].curve.start_point();
    loop {
        let end = chain[chain.len() - 1].curve.end_point();
        if (end - begin).length() < CLOSE {
            return Ok(chain);
        }
        let mut next = (0..all.len()).filter(|i| (all[*i].1.curve.start_point() - end).length() < CLOSE);
        match (next.next(), next.next()) {
            (Some(i), None) => chain.push(all.swap_remove(i).1),
            (Some(_), Some(_)) => {
                return Err(Error::refused(format!("patch: two borders of the body touch at {}", place(end))));
            }
            _ => return Err(Error::refused(format!("patch: the border ends at {}", place(end)))),
        }
    }
}

/// The curves in walking order, beginning with the first one as it is given.
fn chained(curves: &[Segment], what: &str) -> Result<Vec<Segment>> {
    let Some(first) = curves.first() else {
        return Err(Error::refused(format!("patch: {what} has no curves")));
    };
    for curve in curves {
        let numbers = curve.start.is_finite() && curve.end.is_finite();
        if !numbers || !finite(curve.start_point()) || !finite(curve.end_point()) || curve.start == curve.end {
            return Err(Error::argument(format!("patch: a curve of {what} is not finite or has no length")));
        }
    }
    let mut rest: Vec<&Segment> = curves[1..].iter().collect();
    let mut chain = vec![first.clone()];
    while !rest.is_empty() {
        let end = chain[chain.len() - 1].end_point();
        let near = |p: Vec3| (p - end).length() < CLOSE;
        let next = rest.iter().position(|curve| near(curve.start_point()) || near(curve.end_point()));
        let Some(next) = next else {
            return Err(Error::refused(format!("patch: {what} is open at {}", place(end))));
        };
        let next = rest.swap_remove(next);
        chain.push(if near(next.start_point()) { next.clone() } else { next.reversed() });
    }
    let end = chain[chain.len() - 1].end_point();
    if (end - first.start_point()).length() >= CLOSE {
        return Err(Error::refused(format!("patch: {what} is open at {}", place(end))));
    }
    Ok(chain)
}

fn places(chain: &[Segment]) -> Vec<Vec3> {
    let at = |curve: &Segment, i: usize| {
        curve.curve.point(curve.start + (curve.end - curve.start) * i as f64 / LOOKS as f64)
    };
    chain.iter().flat_map(|curve| (0..LOOKS).map(move |i| at(curve, i))).collect()
}

/// Twice the area that a closed row of places goes around, as a vector.
fn turned(places: &[Vec3]) -> Vec3 {
    let first = places[0];
    let mut sum = Vec3::ZERO;
    for pair in places.windows(2) {
        sum = sum + (pair[0] - first).cross(pair[1] - first);
    }
    sum
}

fn filled(outline: &[Segment], holes: &[Vec<Segment>]) -> Result<Part> {
    let outline = chained(outline, "the outline")?;
    let holes = holes.iter().map(|hole| chained(hole, "a hole")).collect::<Result<Vec<_>>>()?;
    let around = places(&outline);
    let size = around.iter().map(|p| (*p - around[0]).length()).fold(0.0, f64::max);
    let area = turned(&around);
    if area.length() < 1e-12 * size * size {
        return Err(Error::refused("patch: the outline encloses nothing"));
    }
    let normal = area.unit().ok_or(Error::refused("patch: the outline encloses nothing"))?;
    let origin = around.iter().fold(Vec3::ZERO, |sum, p| sum + (*p - around[0]) / around.len() as f64) + around[0];
    // Far away from the origin of space no place is known better than this
    let blur = FIT.max(1e-15 * (origin.x.abs() + origin.y.abs() + origin.z.abs()) * 8.0);
    let level = |places: &[Vec3]| places.iter().all(|p| (*p - origin).dot(normal).abs() <= blur);
    if !level(&around) || !holes.iter().all(|hole| level(&places(hole))) {
        if !holes.is_empty() {
            return Err(missing("a patch with holes that lies in no plane"));
        }
        return coons(&outline);
    }
    let frame = Frame::around(origin, normal).ok_or(Error::broken("patch: no plane"))?;
    let mut borders = vec![outline];
    for hole in holes {
        // A hole runs clockwise
        let left = turned(&places(&hole)).dot(normal) > 0.0;
        borders.push(if left { hole.iter().rev().map(Segment::reversed).collect() } else { hole });
    }
    apart(&borders)?;
    let flat: Vec<Vec<[f64; 2]>> = borders
        .iter()
        .map(|border| places(border).iter().map(|p| [(*p - origin).dot(frame.x), (*p - origin).dot(frame.y)]).collect())
        .collect();
    for (i, hole) in flat.iter().enumerate().skip(1) {
        let place = || place(borders[i][0].start_point());
        if !holds(&flat[0], hole[0]) {
            return Err(Error::refused(format!("patch: a hole lies outside of the outline, at {}", place())));
        }
        if (1..flat.len()).any(|j| j != i && holds(&flat[j], hole[0])) {
            return Err(Error::refused(format!("patch: a hole lies in another one, at {}", place())));
        }
    }
    Ok(Part { surface: Surface::Plane { frame }, flipped: false, borders, tip: None })
}

/// Whether a place lies inside of a closed row of places.
fn holds(around: &[[f64; 2]], [x, y]: [f64; 2]) -> bool {
    let mut inside = false;
    for (i, &[ax, ay]) in around.iter().enumerate() {
        let [bx, by] = around[(i + 1) % around.len()];
        if (ay > y) != (by > y) && x < ax + (y - ay) / (by - ay) * (bx - ax) {
            inside = !inside;
        }
    }
    inside
}

/// Refuses borders that meet anywhere but where one curve ends and the next one begins.
fn apart(borders: &[Vec<Segment>]) -> Result<()> {
    let all: Vec<(usize, usize, &Segment)> = borders
        .iter()
        .enumerate()
        .flat_map(|(i, border)| border.iter().enumerate().map(move |(j, curve)| (i, j, curve)))
        .collect();
    for (at, (i, j, one)) in all.iter().enumerate() {
        for (k, l, two) in &all[at + 1..] {
            let found = curve_and_curve(one, two).map_err(Error::refused)?;
            let count = borders[*i].len();
            let joint = |p: Vec3| {
                let next = |a: &usize, b: &usize| (a + 1) % count == *b;
                let near = |q: Vec3| (p - q).length() < 2.0 * CLOSE;
                i == k && (next(j, l) && near(one.end_point()) || next(l, j) && near(one.start_point()))
            };
            let crossing = found.places.iter().map(|place| place.point).find(|p| !joint(*p));
            let along = found.along.first().map(|(from, to)| one.curve.point((from + to) / 2.0));
            if let Some(p) = crossing.or(along) {
                return Err(Error::refused(format!("patch: the border crosses or touches itself at {}", place(p))));
            }
        }
    }
    Ok(())
}

/// The surface of Coons across three or four sides.
fn coons(sides: &[Segment]) -> Result<Part> {
    if !(3..=4).contains(&sides.len()) {
        return Err(missing("a patch across a border in no plane that has not three or four sides"));
    }
    apart(&[sides.to_vec()])?;
    let at = |side: &Segment, share: f64| side.curve.point(side.start + (side.end - side.start) * share);
    let corners: Vec<Vec3> = sides.iter().map(|side| side.start_point()).collect();
    let (a, b, c) = (corners[0], corners[1], corners[2]);
    let d = corners.get(3).copied().unwrap_or(a);
    // u runs along the first side, v along the second one
    let surface_at = |u: f64, v: f64| {
        let (below, right, above) = (at(&sides[0], u), at(&sides[1], v), at(&sides[2], 1.0 - u));
        let left = sides.get(3).map_or(a, |side| at(side, 1.0 - v));
        let across = below * (1.0 - v) + above * v;
        let along = left * (1.0 - u) + right * u;
        across + along - (a * (1.0 - u) + b * u) * (1.0 - v) - (c * u + d * (1.0 - u)) * v
    };
    let surface = fitted(&surface_at)?;
    let rim = |spline: geom::Spline| {
        let (start, end) = spline.domain();
        Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
    };
    let mut border = vec![
        rim(surface.line_at_v(0.0)),
        rim(surface.line_at_u(1.0)),
        rim(surface.line_at_v(1.0)).reversed(),
        rim(surface.line_at_u(0.0)).reversed(),
    ];
    border.truncate(sides.len());
    // Straight sides stay lines
    for (own, side) in border.iter_mut().zip(sides) {
        if matches!(side.curve, Curve::Line { .. }) {
            *own = side.clone();
        }
    }
    // A surface that turns over itself has normals to opposite sides
    let mut last: Option<Vec3> = None;
    for i in 1..LOOKS {
        for k in 1..LOOKS {
            let k = if i % 2 == 0 { LOOKS - k } else { k };
            let (u, v) = (i as f64 / LOOKS as f64, k as f64 / LOOKS as f64);
            let normal = surface.normal(u, v);
            let folded = normal.is_none() || last.zip(normal).is_some_and(|(a, b)| a.dot(b) <= 0.0);
            if folded {
                let p = surface.point(u, v);
                return Err(Error::refused(format!("patch: the surface folds over itself at {}", place(p))));
            }
            last = normal;
        }
    }
    Ok(Part { surface: Surface::Spline(Arc::new(surface)), flipped: false, borders: vec![border], tip: None })
}

/// A spline surface over the square from 0 to 1 that lies within `FIT` of a function.
fn fitted(at: &dyn Fn(f64, f64) -> Vec3) -> Result<SplineSurface> {
    // Along one direction the function can be simple and along the other one not
    let mut steps = [4, 4];
    while steps[0].max(steps[1]) <= 256 {
        let ways = steps.map(|steps| Way::even(steps + 1, 0.0, 1.0, Ends::Open));
        let points: Vec<Vec3> = ways[0].places.iter().flat_map(|u| ways[1].places.iter().map(|v| at(*u, *v))).collect();
        let surface = SplineSurface::through_grid(&points, &ways[0], &ways[1]).map_err(Error::refused)?;
        let off = |shift: [f64; 2]| {
            let mut off: f64 = 0.0;
            for i in 0..steps[0] {
                for k in 0..steps[1] {
                    let (u, v) = ((i as f64 + shift[0]) / steps[0] as f64, (k as f64 + shift[1]) / steps[1] as f64);
                    off = off.max((surface.point(u, v) - at(u, v)).length());
                }
            }
            off
        };
        let (along, across) = (off([0.5, 0.0]), off([0.0, 0.5]));
        if off([0.5, 0.5]).max(along).max(across) < FIT {
            return Ok(surface);
        }
        if along >= FIT / 2.0 || across < FIT / 2.0 {
            steps[0] *= 2
        }
        if across >= FIT / 2.0 || along < FIT / 2.0 {
            steps[1] *= 2
        }
    }
    Err(Error::refused(format!("patch: no smooth surface comes closer than {FIT} mm to the one between these sides")))
}

/// The surface that goes on from all neighbours of a border.
fn tangent(rims: &[Rim]) -> Result<Part> {
    // For each place on the border the way in which the neighbour leaves it, square to the border
    let mut leaves: Vec<(Vec3, Vec3)> = Vec::new();
    for rim in rims {
        for i in 0..LOOKS {
            let t = rim.curve.start + (rim.curve.end - rim.curve.start) * (i as f64 + 0.5) / LOOKS as f64;
            let p = rim.curve.curve.point(t);
            let foot = rim.surface.nearest(p);
            let normal = rim.surface.normal(foot.u, foot.v);
            let normal = normal.ok_or_else(|| Error::refused(format!("patch: no normal at {}", place(p))))?;
            let front = if rim.flipped { -normal } else { normal };
            let out = way(&rim.curve, t).cross(front).unit();
            leaves.push((p, out.ok_or_else(|| Error::refused(format!("patch: no way on at {}", place(p))))?));
        }
    }
    let outline: Vec<Segment> = rims.iter().map(|rim| rim.curve.clone()).collect();
    let around: Vec<Vec3> = leaves.iter().map(|(p, _)| *p).collect();
    let up = turned(&around).unit().ok_or(Error::refused("patch: the border encloses nothing"))?;
    let level = around.iter().all(|p| (*p - around[0]).dot(up).abs() <= FIT);
    let away = "patch: the neighbours lead away from the inside of the border";
    if level && leaves.iter().all(|(_, way)| way.dot(up).abs() < 1e-7) {
        // The inside lies on the left of the outline, seen against `up`
        let curves = rims.iter().flat_map(|rim| {
            let middle = (rim.curve.start + rim.curve.end) / 2.0;
            std::iter::once(up.cross(way(&rim.curve, middle)))
        });
        let mut own = leaves.iter().skip(LOOKS / 2).step_by(LOOKS);
        if curves.into_iter().any(|left| own.next().is_some_and(|(_, way)| way.dot(left) < 0.0)) {
            return Err(Error::refused(away));
        }
        return filled(&outline, &[]);
    }
    let Curve::Circle { frame, radius } = &rims[0].curve.curve else {
        return Err(missing("a patch that goes on from its neighbours across a border that is no circle"));
    };
    let one = |rim: &Rim| match &rim.curve.curve {
        Curve::Circle { frame: own, radius: r } => {
            (own.origin - frame.origin).length() < FIT
                && (r - radius).abs() < FIT
                && own.z.cross(frame.z).length() < 1e-9
        }
        _ => false,
    };
    if !rims.iter().all(one) {
        return Err(missing("a patch that goes on from its neighbours across a border that is no circle"));
    }
    let shares = |(p, way): &(Vec3, Vec3)| {
        let out = (*p - frame.origin) / *radius;
        [way.dot(out), way.dot(frame.z)]
    };
    let [out, high] = shares(&leaves[0]);
    if leaves.iter().map(shares).any(|[a, b]| (a - out).abs().max((b - high).abs()) > 1e-6) {
        return Err(missing("a patch that goes on from neighbours that reach the border under different angles"));
    }
    if high.abs() < 1e-7 {
        return Err(Error::refused(away));
    }
    // The centre of the ball lies on the axis, square to the way on
    let above = radius * out / high;
    let ball = radius.hypot(above);
    let z = if high > 0.0 { frame.z } else { -frame.z };
    let origin = frame.origin + frame.z * above;
    let surface = Surface::Sphere {
        frame: Frame::new(origin, z, frame.x).ok_or(Error::broken("patch: a ball without a frame"))?,
        radius: ball,
    };
    // Seen from outside the cap lies on the left of a border that turns around the way up
    let (start, end) = (rims[0].curve.start, rims[0].curve.end);
    let with = (end > start) == (high > 0.0);
    let border = if with { outline } else { outline.iter().rev().map(Segment::reversed).collect() };
    debug_assert!(border.len() > 1 || (end - start).abs() > TAU - 1e-6);
    Ok(Part { surface, flipped: false, borders: vec![border], tip: None })
}
