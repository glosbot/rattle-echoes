// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Takes out what a STEP file cannot hold: edges without length, and faces without width.
//!
//! Where two bodies almost fit, such pieces are left behind. A program that reads the file makes another part of them:
//! for an arc that ends in the point where it starts it takes the whole circle, and for a splinter whose sides cross each
//! other all the rest of the sphere.

use super::scene::{Pieces, shells};
use crate::exact::{Edge, Face, Loop, Side};
use geom::{Curve, Segment, Surface};
use num::Vec3;
use std::collections::BTreeSet;

/// An edge this short, and a face this narrow on average, are nothing, in millimetres. It is the accuracy that
/// `write` puts into a file.
pub(super) const NOTHING: f64 = 1e-6;
/// How far the two sides of a face without width can be apart at its widest place.
const BESIDE: f64 = 1e-5;
/// The same where the edges of the face are no more exact than that: as far as they end beside their corners, but not
/// more than this.
const ROUGH: f64 = 1e-3;

/// The neighbours of what goes share its corner or its edge afterwards. An error when a face without width goes and the
/// others leave a hole there.
pub fn take_out(pieces: &mut Pieces) -> Result<(), String> {
    let has_edges = |face: &Face| face.loops.iter().any(|border| matches!(border, Loop::Edges(_)));
    let had: Vec<bool> = pieces.faces.iter().map(has_edges).collect();
    let short = shorts(pieces);
    shrink(pieces, &short);
    for number in 0..pieces.faces.len() {
        shut(pieces, number);
    }
    let mut gone = vec![false; pieces.faces.len()];
    let mut narrow: Vec<usize> = (0..pieces.faces.len()).filter(|&face| is_narrow(pieces, face)).collect();
    // Both walls of a slit are on their own once it is shut
    for shell in shells(pieces) {
        if shell.iter().all(|&face| narrow.contains(&(face as usize))) {
            for face in shell {
                gone[face as usize] = true;
                pieces.faces[face as usize].loops.clear();
            }
        }
    }
    narrow.retain(|&number| !gone[number]);
    for number in narrow {
        // Its loops can be gone already, with a neighbour that has no width either
        if !pieces.faces[number].loops.is_empty() {
            let place = middle(pieces, number);
            if !close(pieces, number) {
                return Err(format!(
                    "face {number} has no width at {:.4}, {:.4}, {:.4}, and its neighbours leave a gap without it",
                    place.x, place.y, place.z
                ));
            }
        }
        gone[number] = true;
        pieces.faces[number].loops.clear();
    }
    for number in 0..pieces.faces.len() {
        if !gone[number] && is_crossed(pieces, number) {
            let before = pieces.clone();
            if close(pieces, number) {
                gone[number] = true;
                pieces.faces[number].loops.clear();
            } else {
                *pieces = before;
            }
        }
    }
    // Where corners have become one, an edge between them can be left
    let short = shorts(pieces);
    shrink(pieces, &short);
    for (number, face) in pieces.faces.iter().enumerate() {
        let endless = matches!(face.surface, Surface::Plane { .. } | Surface::Cylinder { .. } | Surface::Cone { .. });
        gone[number] |= had[number] && !has_edges(face) && (endless || pieces.areas[number].abs() < NOTHING);
    }
    if gone.iter().all(|gone| *gone) {
        return Err("none of its faces has a width".into());
    }
    let mut stays = gone.iter().map(|gone| !gone);
    pieces.faces.retain(|_| stays.next() == Some(true));
    let mut stays = gone.iter().map(|gone| !gone);
    pieces.triangles.retain(|_| stays.next() == Some(true));
    let mut stays = gone.iter().map(|gone| !gone);
    pieces.areas.retain(|_| stays.next() == Some(true));
    // Edges end at the corners that they have now
    for Edge { curve, start, end } in &mut pieces.edges {
        let half = (curve.end - curve.start).abs() / 2.0;
        let place = |t: f64, corner: u32| {
            let p = pieces.corners[corner as usize];
            if curve.curve.point(t) == p {
                return t;
            }
            let near = curve.curve.nearest(p);
            let near = curve.curve.period().map_or(near, |turn| near + ((t - near) / turn).round() * turn);
            let moved = (curve.curve.point(near) - curve.curve.point(t)).length();
            // Not the other end of a closed curve
            if moved < 2.0 * BESIDE && (near - t).abs() < half { near } else { t }
        };
        (curve.start, curve.end) = (place(curve.start, *start), place(curve.end, *end));
    }
    Ok(())
}

/// The edges that are nothing, by their length or because their corners are in the same place.
fn shorts(pieces: &Pieces) -> Vec<bool> {
    let is_short = |edge: &Edge| {
        let length = edge.curve.length();
        let [start, end] = [edge.start, edge.end].map(|corner| pieces.corners[corner as usize]);
        length < NOTHING
            || (length < BESIDE && (end - start).length() < NOTHING)
            || (length < 2.0 * BESIDE && edge.start == edge.end)
    };
    pieces.edges.iter().map(is_short).collect()
}

/// How wide a face is on average, in millimetres. `None` without edges.
fn width(pieces: &Pieces, face: usize) -> Option<f64> {
    let length: f64 = sides(pieces, face).iter().map(|side| pieces.edges[side.edge as usize].curve.length()).sum();
    (length > 0.0).then(|| 2.0 * pieces.areas[face] / length)
}

fn is_narrow(pieces: &Pieces, face: usize) -> bool {
    width(pieces, face).is_some_and(|width| width.abs() < NOTHING)
}

/// Whether the sides of a splinter cross each other, so that nothing is to the left of its border. A reader takes all the
/// rest of the sphere for it.
fn is_crossed(pieces: &Pieces, face: usize) -> bool {
    width(pieces, face).is_some_and(|width| -ROUGH < width && width < 0.0)
}

fn sides(pieces: &Pieces, face: usize) -> Vec<Side> {
    let border = |border: &Loop| if let Loop::Edges(sides) = border { sides.clone() } else { Vec::new() };
    pieces.faces[face].loops.iter().flat_map(border).collect()
}

/// A place on the border of a face.
pub(super) fn middle(pieces: &Pieces, face: usize) -> Vec3 {
    let sides = sides(pieces, face);
    sides.first().map_or(Vec3::ZERO, |side| halfway(&pieces.edges[side.edge as usize].curve))
}

fn halfway(curve: &Segment) -> Vec3 {
    curve.curve.point((curve.start + curve.end) / 2.0)
}

/// Makes each of these edges one corner.
fn shrink(pieces: &mut Pieces, short: &[bool]) {
    let mut same: Vec<u32> = (0..pieces.corners.len() as u32).collect();
    let first = |same: &[u32], mut corner: u32| {
        while same[corner as usize] != corner {
            corner = same[corner as usize];
        }
        corner
    };
    for (edge, _) in pieces.edges.iter().zip(short).filter(|(_, short)| **short) {
        let (a, b) = (first(&same, edge.start), first(&same, edge.end));
        same[a.max(b) as usize] = a.min(b);
    }
    for edge in &mut pieces.edges {
        (edge.start, edge.end) = (first(&same, edge.start), first(&same, edge.end));
    }
    for face in &mut pieces.faces {
        for border in &mut face.loops {
            match border {
                Loop::Corner(corner) => *corner = first(&same, *corner),
                Loop::Edges(sides) => sides.retain(|side| !short[side.edge as usize]),
            }
        }
        face.loops.retain(|border| !matches!(border, Loop::Edges(sides) if sides.is_empty()));
    }
}

/// Takes out the borders of a face that go to a corner and straight back: they are slits in it, without width.
fn shut(pieces: &mut Pieces, face: usize) {
    let slit = |border: &Loop| match border {
        Loop::Edges(sides) if sides.len() == 2 && across(pieces, sides[0], sides[1], BESIDE) => {
            Some((sides[0], sides[1]))
        }
        _ => None,
    };
    let slits: Vec<(Side, Side)> = pieces.faces[face].loops.iter().filter_map(slit).collect();
    for (one, other) in slits.into_iter().filter(|(one, other)| one.edge != other.edge) {
        unite_edges(pieces, one, other);
        for face in 0..pieces.faces.len() {
            mend(pieces, face, one.edge);
            mend(pieces, face, other.edge);
        }
    }
}

/// Joins the faces on both sides of one without width. False when some of its borders have no other side.
fn close(pieces: &mut Pieces, face: usize) -> bool {
    let corners: BTreeSet<u32> = sides(pieces, face)
        .iter()
        .flat_map(|side| {
            let edge = &pieces.edges[side.edge as usize];
            [edge.start, edge.end]
        })
        .collect();
    let edges: BTreeSet<u32> = sides(pieces, face).iter().map(|side| side.edge).collect();
    let room = edges.iter().map(|edge| rough(pieces, *edge)).fold(BESIDE, f64::max).min(ROUGH);
    for edge in edges {
        divide(pieces, edge, &corners, room);
    }
    // Corners across from each other become one, and what lies between them goes
    let mut short = vec![false; pieces.edges.len()];
    let corners: Vec<u32> = corners.into_iter().collect();
    for (i, &a) in corners.iter().enumerate() {
        for &b in &corners[i + 1..] {
            if (pieces.corners[a as usize] - pieces.corners[b as usize]).length() < room {
                unite(pieces, a, b);
            }
        }
    }
    for side in sides(pieces, face) {
        let edge = &pieces.edges[side.edge as usize];
        short[side.edge as usize] = edge.start == edge.end && edge.curve.length() < 2.0 * room;
    }
    shrink(pieces, &short);
    let mut open = sides(pieces, face);
    while let Some(side) = open.pop() {
        let Some(other) = open.iter().position(|other| across(pieces, side, *other, room)) else {
            return false;
        };
        let other = open.swap_remove(other);
        if side.edge == other.edge {
            continue;
        }
        let (keep, drop) = unite_edges(pieces, side, other);
        for one in open.iter_mut().filter(|one| one.edge == drop.edge) {
            *one = Side { edge: keep.edge, forward: one.forward == (keep.forward != drop.forward) };
        }
        for other in (0..pieces.faces.len()).filter(|&other| other != face) {
            mend(pieces, other, keep.edge);
        }
    }
    true
}

/// How far the curve of an edge ends beside its corners.
fn rough(pieces: &Pieces, edge: u32) -> f64 {
    let Edge { curve, start, end } = &pieces.edges[edge as usize];
    let off = |p: Vec3, corner: u32| (pieces.corners[corner as usize] - p).length();
    off(curve.start_point(), *start).max(off(curve.end_point(), *end))
}

/// Puts one of two edges that run beside each other in the place of both. Returns that one first.
fn unite_edges(pieces: &mut Pieces, one: Side, other: Side) -> (Side, Side) {
    let rank = |side: Side| match pieces.edges[side.edge as usize].curve.curve {
        Curve::Line { .. } => 0,
        Curve::Circle { .. } => 1,
        Curve::Ellipse { .. } => 2,
        Curve::Spline(_) => 3,
    };
    let key = |side: Side| (rank(side), side.edge);
    let (keep, drop) = if key(one) < key(other) { (one, other) } else { (other, one) };
    replace(pieces, drop.edge, &[(keep.edge, keep.forward != drop.forward)]);
    (keep, drop)
}

/// Whether two sides of a border run beside each other, no farther apart than `room`, in opposite directions.
fn across(pieces: &Pieces, one: Side, other: Side, room: f64) -> bool {
    let ends = |side: Side| {
        let edge = &pieces.edges[side.edge as usize];
        if side.forward { (edge.start, edge.end) } else { (edge.end, edge.start) }
    };
    let ((a, b), (c, d)) = (ends(one), ends(other));
    if (a, b) != (d, c) || (one.edge == other.edge && one.forward == other.forward) {
        return false;
    }
    let walked = |side: Side| {
        let curve = &pieces.edges[side.edge as usize].curve;
        if side.forward { curve.clone() } else { curve.reversed() }
    };
    let (one, other) = (walked(one), walked(other));
    // Where the other one is, from 0 to 1 on its own way
    let mut met = Vec::new();
    for part in [0.25, 0.5, 0.75] {
        let p = one.curve.point(one.start + (one.end - one.start) * part);
        let t = other.nearest(p);
        if (other.curve.point(t) - p).length() > room {
            return false;
        }
        met.push((t - other.start) / (other.end - other.start));
    }
    met[0] > met[1] && met[1] > met[2]
}

/// Cuts an edge at those of the corners that lie on it, or no farther beside it than `room`.
fn divide(pieces: &mut Pieces, number: u32, corners: &BTreeSet<u32>, room: f64) {
    let Edge { curve, start, end } = pieces.edges[number as usize].clone();
    let mut cuts: Vec<(f64, u32)> = Vec::new();
    for &corner in corners {
        let p = pieces.corners[corner as usize];
        let near = |other: u32| (pieces.corners[other as usize] - p).length() < room;
        if near(start) || near(end) || cuts.iter().any(|(_, other)| near(*other)) {
            continue;
        }
        let t = curve.nearest(p);
        if (curve.curve.point(t) - p).length() < room {
            cuts.push((t, corner));
        }
    }
    let Some(&(t, corner)) = cuts.first() else {
        return;
    };
    if start_at(pieces, number, t, corner) {
        return divide(pieces, number, corners, room);
    }
    cuts.sort_by(|a, b| if curve.start < curve.end { a.0.total_cmp(&b.0) } else { b.0.total_cmp(&a.0) });
    cut(pieces, number, &cuts);
}

/// Lets a closed edge begin somewhere else. False when it is no circle, or its corner is one of other edges too.
pub(super) fn start_at(pieces: &mut Pieces, number: u32, t: f64, corner: u32) -> bool {
    let Edge { curve, start, end } = &pieces.edges[number as usize];
    let uses = pieces.edges.iter().filter(|edge| edge.start == *start || edge.end == *start).count();
    let Some(turn) = curve.curve.period().filter(|_| start == end && uses == 1) else {
        return false;
    };
    let turn = turn.copysign(curve.end - curve.start);
    let edge = &mut pieces.edges[number as usize];
    (edge.start, edge.end) = (corner, corner);
    (edge.curve.start, edge.curve.end) = (t, t + turn);
    true
}

/// Cuts an edge at these parameters, in the order from its start to its end, where these corners lie.
pub(super) fn cut(pieces: &mut Pieces, number: u32, cuts: &[(f64, u32)]) {
    let Edge { curve, start, end } = pieces.edges[number as usize].clone();
    let stops: Vec<(f64, u32)> =
        std::iter::once((curve.start, start)).chain(cuts.iter().copied()).chain([(curve.end, end)]).collect();
    let mut parts = Vec::with_capacity(cuts.len() + 1);
    for ends in stops.windows(2) {
        let curve = Segment { curve: curve.curve.clone(), start: ends[0].0, end: ends[1].0 };
        let edge = Edge { curve, start: ends[0].1, end: ends[1].1 };
        // The first part keeps the number of the whole
        if parts.is_empty() {
            pieces.edges[number as usize] = edge;
            parts.push((number, true));
        } else {
            pieces.edges.push(edge);
            parts.push((pieces.edges.len() as u32 - 1, true));
        }
    }
    replace(pieces, number, &parts);
}

/// Puts others in the place of an edge, in its order, each with "runs the same way".
fn replace(pieces: &mut Pieces, number: u32, parts: &[(u32, bool)]) {
    for border in pieces.faces.iter_mut().flat_map(|face| &mut face.loops) {
        let Loop::Edges(sides) = border else { continue };
        for i in (0..sides.len()).rev().filter(|&i| sides[i].edge == number).collect::<Vec<_>>() {
            let forward = sides[i].forward;
            let mut new: Vec<Side> =
                parts.iter().map(|&(edge, same)| Side { edge, forward: same == forward }).collect();
            if !forward {
                new.reverse();
            }
            sides.splice(i..=i, new);
        }
    }
}

fn unite(pieces: &mut Pieces, keep: u32, drop: u32) {
    let new = |corner: &mut u32| {
        if *corner == drop {
            *corner = keep;
        }
    };
    for edge in &mut pieces.edges {
        new(&mut edge.start);
        new(&mut edge.end);
    }
    for border in pieces.faces.iter_mut().flat_map(|face| &mut face.loops) {
        if let Loop::Corner(corner) = border {
            new(corner);
        }
    }
}

/// An edge with the same face on both sides is none: its border goes on without it, or falls into two.
fn mend(pieces: &mut Pieces, face: usize, edge: u32) {
    let loops = &mut pieces.faces[face].loops;
    let place = |loops: &[Loop], forward: bool| {
        loops.iter().enumerate().find_map(|(i, border)| {
            let Loop::Edges(sides) = border else { return None };
            sides.iter().position(|side| *side == Side { edge, forward }).map(|k| (i, k))
        })
    };
    while let (Some((i, k)), Some((j, l))) = (place(loops, true), place(loops, false)) {
        let after = |border: &Loop, k: usize| {
            let Loop::Edges(sides) = border else { return Vec::new() };
            let mut sides = sides.clone();
            sides.rotate_left(k);
            sides.remove(0);
            sides
        };
        let new = if i == j {
            // Behind the first of the two sides, up to the other one, and from there on
            let mut one = after(&loops[i], k);
            let at = one.iter().position(|side| *side == Side { edge, forward: false }).unwrap_or(0);
            let other = one.split_off(at + 1);
            one.truncate(at);
            vec![one, other]
        } else {
            vec![[after(&loops[i], k), after(&loops[j], l)].concat()]
        };
        loops[i] = Loop::Edges(Vec::new());
        loops[j] = Loop::Edges(Vec::new());
        loops.extend(new.into_iter().map(Loop::Edges));
        loops.retain(|border| !matches!(border, Loop::Edges(sides) if sides.is_empty()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::Frame;
    use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

    /// A quarter of a round bar with a radius of 1, along z from 0 to 10. Up to z = 5 it grows out of a cone, and above it
    /// one side goes on straight for 0.012 mm, where the cone goes on round. Between the two lies a face at z = 5 that is
    /// 1.8e-5 mm wide. The round edge ends `off` beside its corner.
    fn quarter(off: f64) -> Pieces {
        let v = Vec3::new;
        let level = |z: f64| Frame { origin: v(0.0, 0.0, z), ..Frame::WORLD };
        let angle = 0.012f64;
        let radius = |z: f64| if z == 0.0 { 6.0 } else { 1.0 };
        let mut corners = Vec::new();
        for z in [0.0, 5.0, 10.0] {
            let r = radius(z);
            // On the axis, at the start of the arc, where the straight side begins, and at its end
            corners.extend([v(0.0, 0.0, z), v(0.0, -r, z), v(r, 0.0, z)]);
            corners.push(v(r * angle.cos() - off * f64::from(u8::from(z == 5.0)), r * angle.sin(), z));
        }
        let line = |a: usize, b: usize| {
            let way = corners[b] - corners[a];
            let curve = Curve::Line { origin: corners[a], direction: way.unit().unwrap() };
            Edge { curve: Segment { curve, start: 0.0, end: way.length() }, start: a as u32, end: b as u32 }
        };
        let arc = |z: f64, a: u32, b: u32, end: f64| Edge {
            curve: Segment { curve: Curve::Circle { frame: level(z), radius: radius(z) }, start: -FRAC_PI_2, end },
            start: a,
            end: b,
        };
        let edges = vec![
            arc(0.0, 1, 3, angle), // 0
            arc(5.0, 5, 7, angle), // 1
            arc(5.0, 5, 6, 0.0),   // 2
            arc(10.0, 9, 10, 0.0), // 3
            line(6, 7),            // 4
            line(10, 11),          // 5
            line(0, 8),            // 6
            line(1, 5),            // 7
            line(5, 9),            // 8
            line(3, 7),            // 9
            line(7, 11),           // 10
            line(6, 10),           // 11
            line(0, 1),            // 12
            line(0, 3),            // 13
            line(8, 9),            // 14
            line(8, 11),           // 15
        ];
        let plane = |at: Vec3, z: Vec3| Surface::Plane { frame: Frame::around(at, z).unwrap() };
        let face = |surface: Surface, sides: &[(u32, bool)]| Face {
            name: String::new(),
            color: None,
            surface,
            flipped: false,
            loops: vec![Loop::Edges(sides.iter().map(|&(edge, forward)| Side { edge, forward }).collect())],
        };
        let cone = Surface::Cone { frame: level(5.0), radius: 1.0, half_angle: -FRAC_PI_4 };
        let wall = Surface::Cylinder { frame: Frame::WORLD, radius: 1.0 };
        let faces = vec![
            face(cone, &[(0, true), (9, true), (1, false), (7, false)]),
            face(wall, &[(2, true), (11, true), (3, false), (8, false)]),
            face(
                plane(corners[6], (corners[7] - corners[6]).cross(Vec3::Z)),
                &[(4, true), (10, true), (5, false), (11, false)],
            ),
            face(plane(corners[6], Vec3::Z), &[(1, true), (4, false), (2, false)]),
            face(plane(Vec3::ZERO, -Vec3::Z), &[(13, true), (0, false), (12, false)]),
            face(plane(corners[8], Vec3::Z), &[(14, true), (3, true), (5, true), (15, false)]),
            face(plane(Vec3::ZERO, -Vec3::X), &[(12, true), (7, true), (8, true), (14, false), (6, false)]),
            face(
                plane(Vec3::ZERO, v(-angle.sin(), angle.cos(), 0.0)),
                &[(6, true), (15, true), (10, false), (9, false), (13, false)],
            ),
        ];
        let areas = vec![100.0, 8.0, 0.06, -5.0e-9, 28.0, 0.8, 22.0, 22.0];
        Pieces { triangles: vec![Vec::new(); faces.len()], faces, areas, edges, corners }
    }

    #[test]
    fn a_face_goes_that_is_as_narrow_as_its_edges_are_exact() {
        let error = take_out(&mut quarter(0.0)).unwrap_err();
        assert!(
            error.starts_with("face 3 has no width at 0.7") && error.ends_with("leave a gap without it"),
            "{error}"
        );
        let mut pieces = quarter(2e-4);
        take_out(&mut pieces).unwrap();
        assert_eq!(pieces.faces.len(), 7);
        // Every edge has a face on both sides, and the straight side is one of the cone's borders now
        let all: Vec<Vec<Side>> = (0..7).map(|face| sides(&pieces, face)).collect();
        let used: BTreeSet<(u32, bool)> = all.iter().flatten().map(|side| (side.edge, side.forward)).collect();
        assert_eq!(used.len(), all.iter().map(Vec::len).sum::<usize>());
        assert!(used.iter().all(|&(edge, forward)| used.contains(&(edge, !forward))), "{used:?}");
        assert_eq!(all.iter().map(Vec::len).collect::<Vec<_>>(), [5, 4, 4, 3, 4, 5, 5]);
        assert!(all[0].iter().any(|side| side.edge == 4) && all[2].iter().any(|side| side.edge == 4));
    }

    #[test]
    fn a_splinter_goes_when_its_sides_cross_each_other() {
        // Wider than nothing: it stays when it has an inside, or when its neighbours do not close without it
        for (off, area, faces) in [(2e-4, -2e-5, 7), (2e-4, 2e-5, 8), (0.0, -2e-5, 8)] {
            let mut pieces = quarter(off);
            pieces.areas[3] = area;
            take_out(&mut pieces).unwrap();
            assert_eq!(pieces.faces.len(), faces, "{off} {area}");
        }
    }

    #[test]
    fn an_edge_goes_when_its_corners_are_in_the_same_place() {
        let line = |length: f64, corners: [u32; 2]| {
            let curve = Curve::Line { origin: Vec3::ZERO, direction: Vec3::X };
            Edge { curve: Segment { curve, start: 0.0, end: length }, start: corners[0], end: corners[1] }
        };
        let corners = vec![Vec3::ZERO, Vec3::X * 7e-7, Vec3::X * 2e-6];
        let edges = vec![line(1.2e-6, [0, 1]), line(2e-6, [0, 2]), line(1.5e-5, [0, 0]), line(1.0, [0, 0])];
        let pieces = Pieces { edges, corners, ..Pieces::default() };
        assert_eq!(shorts(&pieces), [true, false, true, false]);
    }
}
