// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The smooth surface of a cage in cubic pieces.
//!
//! A face whose surroundings are even is one cubic piece, exactly. Any other face is divided in four, again and again: the
//! parts away from its special point are even after one step. What is left, a small face in the special point, becomes a
//! *cap*: one cubic piece that meets its neighbours of the same face with the same slopes, and those beyond the edges in
//! the same curve and, in the special point, with the same tangent plane. How far the caps lie from the surface is measured
//! at places that further steps of refinement give, and the steps go on until it is little enough.

use crate::Limits;
use crate::bezier::{Bezier, Look, looks, regular};
use crate::cage::Cage;
use crate::limit;
use crate::net::{Net, Rule, Tag};
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// The most steps of refinement. A cap then has a side of a millionth of its face in its parameters.
const DEEPEST: u32 = 24;
/// Further steps that give places of the true surface on a cap: 5 by 5 of them.
const LOOKS: u32 = 2;
/// A point that stays sharp between smooth edges is the tip of a cone, which no piece with a normal can have. An inner
/// point with two faces has no normal either: a step of refinement makes the ways to both of its neighbours a quarter as
/// long, but turns the sum of the two around. The kinks of the caps in such points end within this many times the largest
/// distance that is allowed.
const TIP: f64 = 10.0;
/// So many faces on one side of a sharp line leave no tangent plane at its point: with k faces the ways across the line
/// shrink by (5 + c + sqrt((c + 9) (c + 1))) / 16 in a step, c = cos(j pi / k), j = 1, 2, ..., and from k = 4 on two of
/// them shrink no faster than the way along the line, which halves (Biermann, Levin, Zorin 2000). See `TIP`.
const FAN: usize = 4;
/// Faces after the first step that are too many to work with.
const MANY: usize = 200_000;

/// Which piece of a face: the step at which it was found, and its place among 2^step by 2^step.
pub(crate) type Key = (u32, u32, u32);

pub(crate) struct Pieces {
    /// Faces with four corners only. The numbers of the faces are those of `of`.
    pub net: Net,
    /// The pieces of every face.
    pub of: Vec<BTreeMap<Key, Bezier>>,
    /// The corners of the faces where a special point lies, by face.
    pub special: Vec<[bool; 4]>,
    /// The step at which the caps lie, 0 without caps.
    pub depth: u32,
    /// The largest distance of a cap from the surface that was found, in millimetres.
    pub gap: f64,
    /// The largest angle between the normals of two caps beside their common edge, in radians.
    pub kink: f64,
}

/// A cap with the face at its place.
struct Cap {
    face: u32,
    corner: usize,
    piece: Bezier,
}

pub(crate) fn pieces(cage: &Cage, limits: &Limits) -> Result<Pieces> {
    cage.check()?;
    let four = cage.faces.iter().all(|face| face.len() == 4);
    let first = Net::new(cage);
    let mut net = if four { first } else { first.refined() };
    if net.count() as usize > MANY {
        return Err(Error::limit(format!("a cage with more than {MANY} faces with four corners")));
    }
    for (root, tag) in net.tags.iter_mut().enumerate() {
        *tag = Tag { root: root as u32, at: [0; 2] };
    }
    let corners = |face: u32| net.four(face).unwrap_or_default();
    let special = (0..net.count()).map(|face| corners(face).map(|point| ends_special(&net, face, point))).collect();
    let mut found = Pieces {
        of: vec![BTreeMap::new(); net.count() as usize],
        special,
        depth: 0,
        gap: 0.0,
        kink: 0.0,
        net: net.clone(),
    };
    let mut rest: Vec<u32> = Vec::new();
    let mut size = 0.0;
    for face in 0..net.count() {
        match regular(&net, face) {
            Some(piece) => drop(found.of[face as usize].insert((0, 0, 0), piece)),
            None => rest.push(face),
        }
    }
    let mut now = net;
    for depth in 1..=DEEPEST {
        if rest.is_empty() {
            return Ok(found);
        }
        // Only what the open faces need goes on
        let part = now.part(&rest);
        let mut open: Vec<[u32; 3]> = rest.iter().map(|face| key(&now.tags[*face as usize])).collect();
        open.sort_unstable();
        now = part.refined();
        rest.clear();
        let mut later = false;
        for face in 0..now.count() {
            let Tag { root, at: [i, j] } = now.tags[face as usize];
            if open.binary_search(&[root, i / 2, j / 2]).is_err() {
                continue;
            }
            match regular(&now, face) {
                Some(piece) => drop(found.of[root as usize].insert((depth, i, j), piece)),
                None => {
                    let corners = now.four(face).unwrap_or_default();
                    later |= corners.iter().any(|point| looks(&now, face, *point) == Look::Later);
                    rest.push(face);
                }
            }
        }
        // Two special points of one face have even pieces between them from the second step on
        if later || rest.is_empty() || depth < 2 {
            continue;
        }
        let deep = now.part(&rest).refined();
        let normals = normals(&now, &deep, &rest);
        let caps = rest.iter().map(|face| cap(&now, *face, depth, &found, &normals));
        let caps = caps.collect::<Result<Vec<Cap>>>()?;
        let gap = gap(&now, deep, &caps);
        let (kink, tip) = kink(&now, &caps);
        if gap <= limits.distance && kink <= limits.angle && tip <= limits.distance * TIP {
            (found.depth, found.gap, found.kink) = (depth, gap, kink);
            for cap in caps {
                let Tag { root, at: [i, j] } = now.tags[cap.face as usize];
                found.of[root as usize].insert((depth, i, j), cap.piece);
            }
            return Ok(found);
        }
        (found.gap, found.kink, size) = (gap, kink, tip);
    }
    Err(Error::limit(format!(
        "after {DEEPEST} steps of refinement the pieces at the special points of the cage are still {} mm beside the \
         surface, with a kink of {} degrees, and {} mm long at points without a normal; {} mm, {} degrees and {} mm \
         were asked for",
        found.gap,
        found.kink.to_degrees(),
        size,
        limits.distance,
        limits.angle.to_degrees(),
        limits.distance * TIP
    )))
}

fn key(tag: &Tag) -> [u32; 3] {
    [tag.root, tag.at[0], tag.at[1]]
}

/// Whether a corner of a face stays special for ever: what is sharp for some steps only counts as smooth.
fn ends_special(net: &Net, face: u32, point: u32) -> bool {
    let for_ever = |sharp: f64| sharp == f64::INFINITY;
    let sharp: Vec<u32> =
        net.edges_at(point).iter().copied().filter(|e| for_ever(net.edges[*e as usize].sharp)).collect();
    let around = net.faces_at(point).len();
    let is_corner = for_ever(net.nodes[point as usize].sharp);
    if sharp.len() < 2 {
        return is_corner || !sharp.is_empty() || around != 4;
    }
    // From the face both ways to the next edge that stays sharp
    let mut faces = 1;
    for forward in [true, false] {
        let mut now = face;
        for _ in 0..around {
            let corners = net.face(now);
            let at = corners.iter().position(|p| *p == point).unwrap_or(0);
            let side = net.sides(now)[if forward { at } else { (at + corners.len() - 1) % corners.len() }];
            match net.across(side, now).filter(|_| !sharp.contains(&side)) {
                Some(next) => (now, faces) = (next, faces + 1),
                None => break,
            }
        }
    }
    let is_corner = is_corner || sharp.len() > 2;
    faces != if is_corner { 1 } else { 2 }
}

/// The cap of a face that has a special point. Its three neighbours in the same face give all of it but the four Bezier
/// points beside the special point.
fn cap(net: &Net, face: u32, depth: u32, found: &Pieces, normals: &BTreeMap<u32, Vec3>) -> Result<Cap> {
    let broken = || Error::broken("a cap of a smooth surface has no neighbours");
    let corners = net.four(face).ok_or_else(broken)?;
    let special = |k: &usize| looks(net, face, corners[*k]) != Look::Even;
    let corner = (0..4).find(special).ok_or_else(broken)?;
    if (corner + 1..4).any(|k| special(&k)) {
        return Err(Error::broken("a small face of a smooth surface has two special points"));
    }
    let Tag { root, at: [i, j] } = net.tags[face as usize];
    // Seen from the special point, u goes along the side that leaves it and v along the one that comes to it
    let own = &found.of[root as usize];
    let beside = |along: usize| {
        let (di, dj) = [(1i64, 0i64), (0, 1), (-1, 0), (0, -1)][(corner + along) % 4];
        let at = |i: u32, d: i64| u32::try_from(i64::from(i) + d).ok();
        let piece = own.get(&(depth, at(i, di)?, at(j, dj)?))?;
        Some(piece.turned(corner).0)
    };
    let (next_u, next_v) = (beside(0).ok_or_else(broken)?, beside(1).ok_or_else(broken)?);
    let mut b = [Vec3::ZERO; 16];
    for t in 0..4 {
        b[12 + t] = next_u[t];
        b[4 * t + 3] = next_v[4 * t];
    }
    for t in 0..4 {
        // Both neighbours give the same point in the corner that they share
        b[8 + t] = next_u[t] * 2.0 - next_u[4 + t];
    }
    for t in 0..2 {
        b[4 * t + 2] = next_v[4 * t] * 2.0 - next_v[4 * t + 1];
    }
    let point = corners[corner];
    let rule = net.rule(point, 0.0);
    let start = limit::place(net, point);
    let normal = limit::normal(net, point, face);
    let sides = [net.sides(face)[corner], net.sides(face)[(corner + 3) % 4]];
    let out = |side: u32, second: Vec3| {
        if net.edges[side as usize].sharp > 0.0 && rule != Rule::Smooth {
            // The curve along a sharp edge is an even spline up to its end
            return (net.place(point) * 2.0 + net.place(net.other_end(side, point))) / 3.0;
        }
        let way = (second - start) * 0.5;
        start + way - normal.map_or(Vec3::ZERO, |n| n * way.dot(n))
    };
    b[0] = start;
    b[4] = out(sides[0], b[8]);
    b[1] = out(sides[1], b[2]);
    let one = b[4] + ((b[1] - b[0]) + (b[9] - b[8])) * 0.5;
    let two = b[1] + ((b[4] - b[0]) + (b[6] - b[2])) * 0.5;
    b[5] = (one + two) * 0.5;
    // The last point turns the cap at the middles of both sides as the surface stands there
    if let Some(up) = normal {
        let mut sum = 0.0;
        let mut count = 0.0;
        for (k, side) in sides.into_iter().enumerate() {
            let Some(across) = normals.get(&side) else { continue };
            // The slope across the side is the mean of the steps from the side to the row beside it, with these shares
            let steps = [0, 1, 2, 3].map(|t| if k == 0 { b[4 * t + 1] - b[4 * t] } else { b[4 + t] - b[t] });
            let off =
                [1.0, 3.0, 3.0, 1.0].iter().zip(steps).map(|(share, step)| step.dot(*across) * share).sum::<f64>();
            let lean = up.dot(*across);
            if lean > 0.5 {
                sum -= off / (3.0 * lean);
                count += 1.0;
            }
        }
        if count > 0.0 {
            b[5] = b[5] + up * (sum / count);
        }
    }
    // Back to the directions of the face
    Ok(Cap { face, corner, piece: Bezier(b).turned((4 - corner) % 4) })
}

/// The normals of the true surface in the middles of the sides of some faces that are not sharp, by the side. `next` is the
/// net around them after one more step.
fn normals(net: &Net, next: &Net, faces: &[u32]) -> BTreeMap<u32, Vec3> {
    let mut sides = BTreeMap::new();
    for face in faces {
        for side in net.sides(*face) {
            sides.insert(*side, ());
        }
    }
    let known: BTreeMap<[u32; 3], u32> = (0..next.count()).map(|face| (key(&next.tags[face as usize]), face)).collect();
    let mut result = BTreeMap::new();
    for face in faces {
        let Tag { root, at: [i, j] } = net.tags[*face as usize];
        for (k, side) in net.sides(*face).iter().enumerate() {
            if net.edges[*side as usize].sharp > 0.0 || sides.remove(side).is_none() {
                continue;
            }
            // The quarter in corner k has the middle of side k in the corner after k
            let quarter = [root, 2 * i + u32::from(k == 1 || k == 2), 2 * j + u32::from(k >= 2)];
            let Some(&quarter) = known.get(&quarter) else { continue };
            if let Some(normal) = limit::normal(next, next.face(quarter)[(k + 1) % 4], quarter) {
                result.insert(*side, normal);
            }
        }
    }
    result
}

/// The largest distance of a true place from its cap. `next` is the part of the net around the caps after one more step.
fn gap(net: &Net, next: Net, caps: &[Cap]) -> f64 {
    let mut deep = next;
    (1..LOOKS).for_each(|_| deep = deep.refined());
    let known: BTreeMap<[u32; 3], &Cap> = caps.iter().map(|cap| (key(&net.tags[cap.face as usize]), cap)).collect();
    let parts = 1u32 << LOOKS;
    let mut most: f64 = 0.0;
    for face in 0..deep.count() {
        let Tag { root, at: [i, j] } = deep.tags[face as usize];
        let Some(cap) = known.get(&[root, i / parts, j / parts]) else { continue };
        for (point, (di, dj)) in deep.face(face).iter().zip([(0, 0), (1, 0), (1, 1), (0, 1)]) {
            let share = |t: u32, d: u32| f64::from(t % parts + d) / f64::from(parts);
            let (_, _, off) = cap.piece.foot(limit::place(&deep, *point), (share(i, di), share(j, dj)));
            most = most.max(off.length());
        }
    }
    most
}

/// The largest angle between the normals of two caps on both sides of an edge that is not sharp, and the longest such edge
/// that leaves a point without a normal, see `TIP`. There the angle is not looked at.
fn kink(net: &Net, caps: &[Cap]) -> (f64, f64) {
    let mut sides: BTreeMap<u32, [Option<Vec3>; 9]> = BTreeMap::new();
    let (mut most, mut tip): (f64, f64) = (0.0, 0.0);
    for cap in caps {
        let own = cap.piece.turned(cap.corner);
        let around = net.sides(cap.face);
        let point = net.four(cap.face).map_or(crate::net::NONE, |corners| corners[cap.corner]);
        let is_tip = point != crate::net::NONE
            && match net.rule(point, 0.0) {
                Rule::Corner => true,
                Rule::Smooth => net.edges_at(point).len() == 2,
                Rule::Crease(_) => net.sector(point, cap.face).faces.len() >= FAN,
            };
        for (side, along_u) in [(around[cap.corner], true), (around[(cap.corner + 3) % 4], false)] {
            if net.edges[side as usize].sharp > 0.0 {
                continue;
            }
            if is_tip {
                let [start, end] =
                    [own.point(0.0, 0.0), if along_u { own.point(1.0, 0.0) } else { own.point(0.0, 1.0) }];
                tip = tip.max((end - start).length());
                continue;
            }
            let normals = [0, 1, 2, 3, 4, 5, 6, 7, 8].map(|k| {
                let t = f64::from(k) / 8.0;
                if along_u { own.normal(t, 0.0) } else { own.normal(0.0, t) }
            });
            if let Some(others) = sides.insert(side, normals) {
                for pair in normals.iter().zip(others) {
                    if let (Some(a), Some(b)) = pair {
                        most = most.max(a.cross(b).length().atan2(a.dot(b)));
                    }
                }
            }
        }
    }
    (most, tip)
}
