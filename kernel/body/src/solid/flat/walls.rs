// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Mends a mesh whose points have come to lie on their surfaces.

use super::net::{Net, Turn};
use super::{APART, SNAP};
use geom::DISTANCE;
use num::Vec3;
use std::collections::BTreeSet;

/// Points of a wall that are closer to each other, in mm, become one.
const ONE: f64 = 1e-6;
/// Facets whose angle to their surface has a larger cosine are good enough.
const ALONG: f64 = 0.95;

/// Makes one point of a corner at a wall and the points that lie as close to it as facets lie beside their surface: in
/// which order those on a border follow each other there the facets cannot tell. Other corners stay.
pub fn gather(net: &mut Net, wall: &mut BTreeSet<usize>, corner: u32) {
    let place = net.mesh.points[corner as usize];
    loop {
        let mut gone = Vec::new();
        for point in net.beside(corner) {
            let away = (net.mesh.points[point as usize] - place).length();
            let around = net.around(point);
            let faces: BTreeSet<u32> =
                around.iter().filter(|t| !wall.contains(t)).map(|&t| net.mesh.surfaces[t]).collect();
            if away < ONE || away < APART && faces.len() < 3 {
                gone.extend(net.join(corner, point));
            }
        }
        if gone.is_empty() {
            return;
        }
        gone.iter().for_each(|t| {
            wall.remove(t);
        });
    }
}

/// Takes away the triangles of a wall whose corners all lie on one curve. Gives back those that have to stay.
///
/// Such a triangle has no area: one of its corners lies on the side between the two others. So this side goes from there
/// to the far corner of the triangle behind it instead, and both halves belong to the face behind it.
pub fn remove(net: &mut Net, mut wall: BTreeSet<usize>) -> BTreeSet<usize> {
    while !wall.is_empty() {
        let before = wall.len();
        for t in wall.iter().copied().collect::<Vec<_>>() {
            if wall.contains(&t) {
                take(net, &mut wall, t);
            }
        }
        if wall.len() == before {
            break;
        }
    }
    wall
}

/// Takes one triangle of a wall away, if it can be done now.
fn take(net: &mut Net, wall: &mut BTreeSet<usize>, t: usize) {
    let corners = net.mesh.triangles[t];
    let at = |corner: u32| net.mesh.points[corner as usize];
    let length = |k: usize| (at(corners[(k + 1) % 3]) - at(corners[k])).length();
    let by_length = |a: &usize, b: &usize| length(*a).total_cmp(&length(*b));
    let (Some(short), Some(long)) = ((0..3).min_by(by_length), (0..3).max_by(by_length)) else { return };
    if length(short) < ONE {
        for gone in net.join(corners[short], corners[(short + 1) % 3]) {
            wall.remove(&gone);
        }
    } else if let Some(turn) = net.turn(t, long).filter(|(behind, _)| !wall.contains(behind)) {
        net.apply(t, turn);
        wall.remove(&t);
    }
}

/// How a triangle looks beside its surface.
#[derive(Clone, Copy)]
struct Look {
    /// The cosine of the angle between both.
    along: f64,
    /// The smallest height of the triangle in mm, below zero when it is turned over.
    high: f64,
}

/// Turns edges of triangles that look another way than their surface.
///
/// Three points of a bent surface that lie almost on one line say nothing about its direction: the triangle between them
/// can look anywhere. The edge along such a needle goes across to the triangle behind it instead, unless that turns over a
/// larger triangle.
///
/// `off` tells how far a point lies beside a surface and the direction of the surface there, to the outside.
pub fn straighten(net: &mut Net, open: Vec<usize>, off: impl Fn(u32, Vec3, u32) -> Option<(f64, Vec3)>) {
    let look = |net: &Net, surface: u32, corners: [u32; 3]| {
        let [a, b, c] = corners.map(|corner| net.mesh.points[corner as usize]);
        let across = (b - a).cross(c - a);
        let way = off(surface, (a + b + c) / 3.0, corners[0])?.1;
        let longest = (b - a).length().max((c - b).length()).max((a - c).length());
        Some(Look { along: across.unit()?.dot(way), high: across.dot(way) / longest })
    };
    // Without a direction it is a line
    let known = |net: &Net, t: usize| {
        look(net, net.mesh.surfaces[t], net.mesh.triangles[t]).unwrap_or(Look { along: -1.0, high: 0.0 })
    };
    let mut open = open;
    while let Some(t) = open.pop() {
        if net.is_gone(t) {
            continue;
        }
        let surface = net.mesh.surfaces[t];
        let own = known(net, t);
        if own.along > ALONG {
            continue;
        }
        let mut best: Option<(f64, Turn)> = None;
        for turn in (0..3).filter_map(|k| net.turn(t, k)).filter(|turn| net.mesh.surfaces[turn.0] == surface) {
            let (behind, parts) = turn;
            let before = known(net, behind);
            let [Some(one), Some(two)] = parts.map(|part| look(net, surface, part)) else { continue };
            let after = one.along.min(two.along);
            let is_over = one.high.min(two.high) < own.high.min(before.high).min(-SNAP);
            let [a, b] = [parts[0][1], parts[0][2]].map(|corner| net.mesh.points[corner as usize]);
            let is_close = off(surface, (a + b) * 0.5, parts[0][1]).is_some_and(|(off, _)| off.abs() <= DISTANCE);
            let is_better = after > own.along.min(before.along) + 1e-6 && !is_over;
            if is_better && is_close && best.is_none_or(|best| after > best.0) {
                best = Some((after, turn));
            }
        }
        if let Some((_, turn)) = best {
            net.apply(t, turn);
            open.extend([t, turn.0]);
        } else if let Some([stays, goes]) = short(net, t) {
            let is_over = net.around(goes).into_iter().any(|t| {
                let corners = net.mesh.triangles[t];
                let after = corners.map(|corner| if corner == goes { stays } else { corner });
                let after = if corners.contains(&stays) { None } else { look(net, net.mesh.surfaces[t], after) };
                after.is_some_and(|after| after.high < known(net, t).high.min(-SNAP))
            });
            if !is_over && !net.join(stays, goes).is_empty() {
                open.extend(net.around(stays));
            }
        }
    }
}

/// The ends of the shortest side of a triangle, if they are as close as facets lie beside their surface and can become the
/// first of them without that a corner or a border goes.
fn short(net: &Net, t: usize) -> Option<[u32; 2]> {
    let corners = net.mesh.triangles[t];
    let at = |corner: u32| net.mesh.points[corner as usize];
    let sides = [0, 1, 2].map(|k| [corners[k], corners[(k + 1) % 3]]);
    let length = |side: &[u32; 2]| (at(side[1]) - at(side[0])).length();
    let side = sides.into_iter().min_by(|a, b| length(a).total_cmp(&length(b))).filter(|side| length(side) < APART)?;
    let faces =
        side.map(|point| net.around(point).into_iter().map(|t| net.mesh.surfaces[t]).collect::<BTreeSet<u32>>());
    let [stays, goes] = if faces[0].len() < faces[1].len() { [1, 0] } else { [0, 1] };
    let is_free = faces[goes].len() == 1 || faces[goes].len() == 2 && faces[goes] == faces[stays];
    is_free.then_some([side[stays], side[goes]])
}
