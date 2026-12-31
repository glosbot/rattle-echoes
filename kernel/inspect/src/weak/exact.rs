// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The same check for the exact faces that a STEP file holds, before anything mends them.

use super::faces::{curve_kink, surface_kinks};
use super::mesh::{Chain, middle};
use super::width::{Rim, near_pairs, one_corner, own_nearness, widest};
use super::{Checked, Flaw, Limits, Weak};
use body::exact::{Body, Face, Loop};
use geom::Surface;
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// Places along an edge at which the distance to its faces is read.
const PLACES: usize = 17;

/// Every place where the exact faces of a body break a limit: edges off their faces and corners, loops that do not
/// follow on each other, edges used once (in a solid) or more than twice, edges walked twice the same way, short
/// edges, narrow faces, flat faces whose loops go round the wrong way for their normal, borders that nearly touch,
/// kinks inside curves and spline surfaces. Areas are not known here, so a face is narrow when no place of its longest
/// edge is as far as the limit from the other edges; a face with one edge is not judged. Faces on each other and
/// slivers need the triangles: [`super::weak_spots`].
///
/// A body whose tables do not fit together (a number without an entry) is an `Argument`.
pub fn weak_spots_exact(body: &Body, limits: &Limits) -> Result<Checked> {
    limits.check()?;
    let lengths = check_numbers(body)?;
    let mut weak = Vec::new();
    weak_curves(body, limits, &lengths, &mut weak);
    let uses = weak_loops(body, limits, &mut weak);
    for (number, faces) in (0..).zip(&uses) {
        let edge = &body.edges[number as usize];
        let place = edge.curve.curve.point(0.5 * (edge.curve.start + edge.curve.end));
        let mut add = |flaw, value, limit| {
            let mut one = Weak::at(flaw, value, limit, place);
            one.faces = faces.iter().map(|&(face, _)| face).collect();
            one.edges = vec![number];
            weak.push(one);
        };
        let count = faces.len();
        if count > 2 {
            add(Flaw::CrowdedEdge, count as f64, 2.0);
        } else if count == 1 && body.solid {
            add(Flaw::OpenBorder, lengths[number as usize], 0.0);
        } else if count == 2 && faces[0].1 == faces[1].1 {
            add(Flaw::TurnedFace, 2.0, 1.0);
        }
    }
    weak_surfaces(body, limits, &lengths, &mut weak)?;
    weak.sort_by_key(|a| a.flaw);
    Ok(Checked { weak, unmeasured: None })
}

/// The open borders of exact faces: the edges that one face uses once, joined end to end.
pub fn free_borders_exact(body: &Body) -> Result<Vec<Chain>> {
    let lengths = check_numbers(body)?;
    let mut uses = vec![0usize; body.edges.len()];
    for face in &body.faces {
        for side in sides(face) {
            uses[side.0 as usize] += 1;
        }
    }
    let mut free: Vec<u32> = (0..body.edges.len() as u32).filter(|&e| uses[e as usize] == 1).collect();
    let mut chains = Vec::new();
    while let Some(first) = free.pop() {
        let edge = &body.edges[first as usize];
        let mut points = sample(edge, 32);
        let (start, mut end, mut length) = (edge.start, edge.end, lengths[first as usize]);
        while end != start {
            let next = free.iter().position(|&e| {
                let own = &body.edges[e as usize];
                own.start == end || own.end == end
            });
            let Some(next) = next else { break };
            let number = free.swap_remove(next);
            let own = &body.edges[number as usize];
            let mut more = sample(own, 32);
            if own.start != end {
                more.reverse();
            }
            end = if own.start == end { own.end } else { own.start };
            points.extend(more.into_iter().skip(1));
            length += lengths[number as usize];
        }
        chains.push(Chain { points, length, closed: end == start });
    }
    Ok(chains)
}

fn sample(edge: &body::exact::Edge, steps: usize) -> Vec<Vec3> {
    let curve = &edge.curve;
    let at = |i| curve.curve.point(curve.start + (curve.end - curve.start) * i as f64 / steps as f64);
    (0..=steps).map(at).collect()
}

/// Whether every number points at an entry; returns the lengths of the edges.
fn check_numbers(body: &Body) -> Result<Vec<f64>> {
    let bad = || Error::argument("an exact body names a face, edge or corner that it does not have");
    let corner = |c: u32| if (c as usize) < body.corners.len() { Ok(()) } else { Err(bad()) };
    for edge in &body.edges {
        corner(edge.start)?;
        corner(edge.end)?;
    }
    for face in &body.faces {
        for own in &face.loops {
            match own {
                Loop::Corner(c) => corner(*c)?,
                Loop::Edges(sides) => {
                    if sides.iter().any(|side| side.edge as usize >= body.edges.len()) {
                        return Err(bad());
                    }
                }
            }
        }
    }
    Ok(body.edges.iter().map(|edge| edge.curve.length()).collect())
}

/// Each use of an edge by a face: the edge and whether it is walked forwards.
fn sides(face: &Face) -> impl Iterator<Item = (u32, bool)> {
    let loops = face.loops.iter().filter_map(|own| match own {
        Loop::Edges(sides) => Some(sides),
        Loop::Corner(_) => None,
    });
    loops.flatten().map(|side| (side.edge, side.forward))
}

/// Short edges, ends beside their corners, kinks and curves that come back to themselves.
fn weak_curves(body: &Body, limits: &Limits, lengths: &[f64], weak: &mut Vec<Weak>) {
    for (number, edge) in (0..).zip(&body.edges) {
        let curve = &edge.curve;
        let place = curve.curve.point(0.5 * (curve.start + curve.end));
        let mut add = |flaw, value, limit, point| {
            let mut one = Weak::at(flaw, value, limit, point);
            one.edges = vec![number];
            weak.push(one);
        };
        let length = lengths[number as usize];
        if length < limits.shortest {
            add(Flaw::ShortEdge, length, limits.shortest, place);
        }
        for (corner, end) in [(edge.start, curve.start_point()), (edge.end, curve.end_point())] {
            let far = (body.corners[corner as usize] - end).length();
            if far > limits.gap {
                add(Flaw::CornerGap, far, limits.gap, end);
            }
        }
        if let Some((bend, point)) = curve_kink(curve).filter(|k| k.0 > limits.kink) {
            add(Flaw::Kink, bend, limits.kink, point);
        }
        if let Some((far, point)) = own_nearness(curve, limits.near) {
            add(Flaw::NearItself, far, limits.near, point);
        }
    }
}

/// Loops that do not close, and who uses each edge which way.
fn weak_loops(body: &Body, limits: &Limits, weak: &mut Vec<Weak>) -> Vec<Vec<(u32, bool)>> {
    let mut uses = vec![Vec::new(); body.edges.len()];
    for (number, face) in (0..).zip(&body.faces) {
        for own in &face.loops {
            let Loop::Edges(walk) = own else { continue };
            for (i, side) in walk.iter().enumerate() {
                uses[side.edge as usize].push((number, side.forward));
                let next = walk[(i + 1) % walk.len()];
                let here = &body.edges[side.edge as usize].curve;
                let there = &body.edges[next.edge as usize].curve;
                let end = if side.forward { here.end_point() } else { here.start_point() };
                let begin = if next.forward { there.start_point() } else { there.end_point() };
                let far = (end - begin).length();
                if far > limits.gap {
                    let mut one = Weak::at(Flaw::OpenLoop, far, limits.gap, end);
                    one.faces = vec![number];
                    one.edges = vec![side.edge, next.edge];
                    weak.push(one);
                }
            }
        }
    }
    uses
}

/// The distance of edges from the surfaces of their faces, narrow faces, near borders and kinks of surfaces.
fn weak_surfaces(body: &Body, limits: &Limits, lengths: &[f64], weak: &mut Vec<Weak>) -> Result<()> {
    let short: Vec<[u32; 2]> = body
        .edges
        .iter()
        .zip(lengths)
        .filter(|(_, length)| **length < limits.near)
        .map(|(edge, _)| [edge.start, edge.end])
        .collect();
    let corner = one_corner(body.corners.len(), &short);
    let mut gaps: BTreeMap<(u32, u32), (f64, Vec3)> = BTreeMap::new();
    for (number, face) in (0..).zip(&body.faces) {
        let mut rims = Vec::new();
        for (edge, _) in sides(face) {
            let own = &body.edges[edge as usize];
            for p in sample(own, PLACES - 1) {
                let foot = face.surface.nearest(p);
                let far = (face.surface.point(foot.u, foot.v) - p).length();
                let worst = gaps.entry((edge, number)).or_insert((far, p));
                if far > worst.0 {
                    *worst = (far, p);
                }
            }
            if !rims.iter().any(|rim: &Rim| rim.edge == edge) {
                rims.push(Rim {
                    edge,
                    curve: &own.curve,
                    length: lengths[edge as usize],
                    corners: Some([own.start, own.end]),
                    outer: true,
                });
            }
        }
        let wide = widest(&rims);
        let points: Vec<Vec3> = rims.iter().map(|rim| rim.curve.start_point()).collect();
        let mut add = |flaw, value, limit, edges: Vec<u32>, point| {
            let mut one = Weak::at(flaw, value, limit, point);
            one.faces = vec![number];
            one.edges = edges;
            weak.push(one);
        };
        if let Some(wide) = wide.filter(|wide| *wide < limits.narrowest) {
            add(Flaw::NarrowFace, wide, limits.narrowest, Vec::new(), middle(&points));
        } else {
            for (a, b, far, place) in near_pairs(&rims, &corner, limits.near) {
                add(Flaw::NearItself, far, limits.near, vec![a, b], place);
            }
        }
        if let Surface::Plane { frame } = face.surface
            && let Some(area) = turn_of(body, face, if face.flipped { -frame.z } else { frame.z })
        {
            add(Flaw::TurnedFace, -area, 0.0, Vec::new(), middle(&points));
        }
        if let Surface::Spline(spline) = &face.surface {
            // A knot line counts where it runs over the face. Without triangles the box of the border stands for it.
            let (low, high) = bounds(&rims);
            let inside = |p: Vec3| {
                let room = limits.gap;
                Ok(p.x >= low.x - room
                    && p.y >= low.y - room
                    && p.z >= low.z - room
                    && p.x <= high.x + room
                    && p.y <= high.y + room
                    && p.z <= high.z + room)
            };
            for (bend, place) in surface_kinks(spline, inside)?.into_iter().filter(|k| k.0 > limits.kink) {
                add(Flaw::Kink, bend, limits.kink, Vec::new(), place);
            }
        }
    }
    for ((edge, face), (far, place)) in gaps {
        if far > limits.gap {
            let mut one = Weak::at(Flaw::Gap, far, limits.gap, place);
            one.faces = vec![face];
            one.edges = vec![edge];
            weak.push(one);
        }
    }
    Ok(())
}

/// For a flat face the area inside its largest loop, seen from the side `out`: it must go round counter-clockwise.
/// `Some` with the area, below 0, where it goes the other way.
fn turn_of(body: &Body, face: &Face, out: Vec3) -> Option<f64> {
    let mut largest: f64 = 0.0;
    for own in &face.loops {
        let Loop::Edges(walk) = own else { continue };
        let mut points = Vec::new();
        for side in walk {
            let mut way = sample(&body.edges[side.edge as usize], 32);
            if !side.forward {
                way.reverse();
            }
            points.extend(way);
        }
        let start = points.first().copied().unwrap_or(Vec3::ZERO);
        let twice = points.windows(2).map(|p| (p[0] - start).cross(p[1] - start)).fold(Vec3::ZERO, |a, b| a + b);
        let area = twice.dot(out) / 2.0;
        if area.abs() > largest.abs() {
            largest = area;
        }
    }
    (largest < 0.0).then_some(largest)
}

fn bounds(rims: &[Rim]) -> (Vec3, Vec3) {
    let mut low = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut high = -low;
    for rim in rims {
        for i in 0..=32 {
            let c = rim.curve;
            let p = c.curve.point(c.start + (c.end - c.start) * f64::from(i) / 32.0);
            low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
            high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
        }
    }
    (low, high)
}
