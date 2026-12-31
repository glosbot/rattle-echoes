// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces without a size, which the triangles can have where the exact surfaces have nothing.
//!
//! - A wall that is as low as the step between two planes that become one (`planes`) has no height any more.
//! - A face that is bounded by one circle alone, one way along it and back again, has no area: two bodies had different
//!   points on that circle, and only their chords are apart.
//! - A small face that has no area within its exact border, where several surfaces cross in one curve or in one point, is a
//!   line. Where no exact border is found, one that is narrower than 0.00001 mm is.
//! - A face whose corners all lie as close to each other as what touches is a point.
//! - A small face where its surface and three or more beside it all go through one point is that point: the facets
//!   cross a little before it. So is a short edge whose ends together lie on four or more such surfaces.
//!
//! A piece of a body that has nothing between its skins goes as well.
//!
//! Each such triangle goes, and the triangle beyond its longest side is divided at its third corner. So every side keeps
//! its way back, the body stays closed, and every corner stays on the surfaces that it was on.

use super::TOUCHING;
use super::beneath::sides_of;
use super::meet::Groups;
use super::part::{separate, solid_angle};
use super::patch::Soup;
use crate::Mesh;
use crate::measure::{Ground, settle};
use geom::Surface;
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

/// Added to the surface of a triangle of a face without a size. No table has so many surfaces.
const EMPTY: u32 = 1 << 31;
/// A face with less width than this, in mm, is none unless its exact border says otherwise. Facets lie 0.002 mm beside
/// their surfaces, and what is so narrow comes from the reach within which two points are one. It is a thousandth of the
/// least width that the car industry allows.
const NARROW: f64 = 1e-5;
/// Surfaces that cross at a sine above this tell where their corner is.
const ACROSS: f64 = 0.1;
/// A face that narrow and not longer than this, in mm, is none in any case. A step runs along its body.
const SHORT: f64 = 0.1;
/// Two curves that run past each other end in one corner when they are at most this far apart there, in mm: a tenth of what
/// an edge may lie beside its face.
const PAST: f64 = 1e-4;
/// So far apart, in mm, two corners can lie between facets where the exact surfaces have one.
const SPREAD: f64 = 10.0 * geom::DISTANCE;
/// So far beside a circle or a surface, in mm, a corner is still on it.
const ON: f64 = 1e-6;

type Triangles = Vec<([u32; 3], u32)>;
/// The triangles of a face, and its sides to other surfaces in their direction, each with the surface there.
type Face = (Vec<u32>, Vec<([u32; 2], u32)>);

/// Takes away the triangles that have no width since their corners have moved. Corners as close as what touches become
/// one.
pub fn closed_up(mesh: &mut Mesh, moved: &BTreeSet<u32>) {
    let is_moved = |t: &[u32; 3]| t.iter().any(|corner| moved.contains(corner));
    let points = &mesh.points;
    if !mesh.triangles.iter().any(|t| is_moved(t) && is_flat(points, t)) {
        return;
    }
    let mut same = Groups::new(points.len());
    for t in mesh.triangles.iter().filter(|t| is_moved(t)) {
        for k in (0..3).filter(|&k| side(points, t, k).length() <= TOUCHING) {
            same.join(t[k], t[(k + 1) % 3]);
        }
    }
    // A corner that has stayed gives the place
    let mut place: BTreeMap<u32, u32> = BTreeMap::new();
    for corner in (0..points.len() as u32).filter(|corner| !moved.contains(corner)) {
        place.entry(same.of(corner)).or_insert(corner);
    }
    let one: Vec<u32> = (0..points.len() as u32)
        .map(|corner| {
            let root = same.of(corner);
            *place.get(&root).unwrap_or(&root)
        })
        .collect();
    let mut triangles: Triangles = Vec::with_capacity(mesh.triangles.len());
    for (t, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        let t = t.map(|corner| one[corner as usize]);
        if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
            triangles.push((t, surface));
        }
    }
    cancel(&mut triangles);
    take_out(points, &mut triangles, |t, _| is_moved(t) && is_flat(points, t));
    rebuild(mesh, triangles);
}

/// Takes away the faces that have no size: those that are a point, and those between the arcs of one circle.
pub fn emptied(surfaces: &[Surface], mesh: &mut Mesh) {
    let count = mesh.triangles.len();
    // What is a point waits for a second round where there were faces between arcs
    let sides = sides_of(mesh);
    if without_lunes(surfaces, mesh, &sides) {
        let sides = sides_of(mesh);
        without_lunes(surfaces, mesh, &sides);
    }
    if mesh.triangles.len() != count {
        without_crumbs(mesh, |_| false);
    }
}

/// Makes one corner of every two with an edge without a length between them, see `short_edges`.
pub fn without_short_edges(surfaces: &[Surface], mesh: &mut Mesh) {
    // Where three corners are one, a second round is needed
    loop {
        let mut moved = BTreeSet::new();
        for (ends, place) in short_edges(surfaces, mesh, &sides_of(mesh)) {
            if ends.iter().all(|end| !moved.contains(end)) {
                ends.iter().for_each(|&end| mesh.points[end as usize] = place);
                moved.extend(ends);
            }
        }
        let count = mesh.triangles.len();
        if !moved.is_empty() {
            closed_up(mesh, &moved);
        }
        if mesh.triangles.len() == count {
            return;
        }
    }
}

/// Takes away the pieces of a body, or its hollows, that have nothing between their skins: with less room than what
/// touches leaves between two faces. `is_nothing` is asked about a piece that is thinner than the facets are exact.
pub fn without_crumbs(mesh: &mut Mesh, is_nothing: impl Fn(Mesh) -> bool) {
    let mut group = Groups::new(mesh.points.len());
    for t in &mesh.triangles {
        group.join(t[0], t[1]);
        group.join(t[1], t[2]);
    }
    // Six times the volume and twice the area of each
    let mut sizes: BTreeMap<u32, (f64, f64)> = BTreeMap::new();
    let roots: Vec<u32> = mesh.triangles.iter().map(|t| group.of(t[0])).collect();
    for (t, &root) in mesh.triangles.iter().zip(&roots) {
        let from = mesh.points[root as usize];
        let [a, b, c] = t.map(|corner| mesh.points[corner as usize] - from);
        let across = (b - a).cross(c - a);
        let size = sizes.entry(root).or_default();
        size.0 += a.dot(across);
        size.1 += across.length();
    }
    let part = |of: &dyn Fn(&u32) -> bool| -> Triangles {
        let all = mesh.triangles.iter().copied().zip(mesh.surfaces.iter().copied());
        all.zip(&roots).filter(|(_, root)| of(root)).map(|(t, _)| t).collect()
    };
    // Two nearly equal planes can have changed their places, and then the wedge between them is turned inside out. It looks
    // like a cavity, but no other piece is around it
    let is_within = |root: u32| {
        let p = mesh.points[root as usize];
        let others = mesh.triangles.iter().zip(&roots).filter(|(_, of)| **of != root);
        others.map(|(t, _)| solid_angle(&t.map(|corner| mesh.points[corner as usize]), p)).sum::<f64>() > TAU
    };
    let is_crumb = |root: u32| {
        // The room divided by half the area
        let (room, half) = (sizes[&root].0 / 6.0, sizes[&root].1 / 4.0);
        room.abs() <= TOUCHING * half
            || room < 0.0 && -room <= NARROW * half && !is_within(root)
            || room > 0.0 && room <= 2.0 * geom::DISTANCE * half && {
                let mut piece = Mesh { points: mesh.points.clone(), ..Mesh::default() };
                rebuild(&mut piece, part(&|of| *of == root));
                is_nothing(piece)
            }
    };
    let crumbs: BTreeSet<u32> = sizes.keys().copied().filter(|root| is_crumb(*root)).collect();
    if crumbs.is_empty() {
        return;
    }
    let kept = part(&|root| !crumbs.contains(root));
    if kept.is_empty() {
        *mesh = Mesh::default();
    } else {
        rebuild(mesh, kept);
    }
}

/// One round of `emptied`. Whether it needs another one.
fn without_lunes(surfaces: &[Surface], mesh: &mut Mesh, sides: &[(u32, u32, u32)]) -> bool {
    let count = mesh.triangles.len();
    let pairs = || sides.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)).filter(|same| same.len() == 2);
    let other = |a: u32, b: u32| mesh.surfaces[a as usize] != mesh.surfaces[b as usize];
    let mut group = Groups::new(count);
    pairs().filter(|same| !other(same[0].2, same[1].2)).for_each(|same| group.join(same[0].2, same[1].2));
    let mut faces: BTreeMap<u32, Face> = BTreeMap::new();
    for t in 0..count as u32 {
        faces.entry(group.of(t)).or_default().0.push(t);
    }
    for same in pairs().filter(|same| other(same[0].2, same[1].2)) {
        for (own, next) in [(same[0].2, same[1].2), (same[1].2, same[0].2)] {
            if let Some(face) = faces.get_mut(&group.of(own)) {
                let t = mesh.triangles[own as usize];
                let [a, b] = [same[0].0, same[0].1];
                let forward = (0..3).any(|k| t[k] == a && t[(k + 1) % 3] == b);
                face.1.push((if forward { [a, b] } else { [b, a] }, mesh.surfaces[next as usize]));
            }
        }
    }
    let (mut points, mut lunes, mut moves) = (BTreeSet::new(), Vec::new(), Vec::new());
    let corners =
        |triangles: &[u32]| -> Vec<u32> { triangles.iter().flat_map(|&t| mesh.triangles[t as usize]).collect() };
    let is_empty = |(triangles, border): &Face| {
        is_lune(surfaces, mesh, triangles, border) || is_without_room(surfaces, mesh, triangles, border)
    };
    let mut meeting = Vec::new();
    for face in faces.into_values().filter(|face| !face.1.is_empty()) {
        let own = corners(&face.0);
        let first = mesh.points[own[0] as usize];
        if own.iter().all(|&corner| (mesh.points[corner as usize] - first).length() <= TOUCHING) {
            points.extend(own);
        } else if let Some(place) = one_point(surfaces, mesh, &face.0, &face.1) {
            meeting.push((face, place));
        } else if is_empty(&face) {
            lunes.extend(face.0);
        }
    }
    // Other faces can touch such a face in a corner alone, and have to go through the point as well
    let around = around(mesh, meeting.iter().flat_map(|(face, _)| corners(&face.0)).collect());
    for (face, place) in meeting {
        let own = corners(&face.0);
        if own.iter().all(|corner| stays(surfaces, &around[corner], mesh.points[*corner as usize], place)) {
            moves.extend(own.iter().map(|&corner| (corner, place)));
            points.extend(own);
        } else if is_empty(&face) {
            lunes.extend(face.0);
        }
    }
    for (ends, place) in short_edges(surfaces, mesh, sides) {
        if ends.iter().all(|end| !points.contains(end)) {
            moves.extend(ends.iter().map(|&end| (end, place)));
            points.extend(ends);
        }
    }
    moves.into_iter().for_each(|(corner, place)| mesh.points[corner as usize] = place);
    if !lunes.is_empty() {
        let mut triangles: Triangles = mesh.triangles.iter().copied().zip(mesh.surfaces.iter().copied()).collect();
        lunes.iter().for_each(|&t| triangles[t as usize].1 |= EMPTY);
        // A piece with no other faces has none that could take their place
        let mut group = Groups::new(mesh.points.len());
        for (t, _) in &triangles {
            group.join(t[0], t[1]);
            group.join(t[1], t[2]);
        }
        let roots: Vec<u32> = triangles.iter().map(|(t, _)| group.of(t[0])).collect();
        let full: BTreeSet<u32> = triangles
            .iter()
            .zip(&roots)
            .filter(|((_, surface), _)| surface & EMPTY == 0)
            .map(|(_, root)| *root)
            .collect();
        let mut root = roots.iter();
        triangles.retain(|_| root.next().is_none_or(|root| full.contains(root)));
        take_out(&mesh.points, &mut triangles, |_, surface| surface & EMPTY != 0);
        // One that could not be taken out stays what it was
        triangles.iter_mut().for_each(|t| t.1 &= !EMPTY);
        rebuild(mesh, triangles);
        // `rebuild` numbers the points anew, so the points come in a second round
        return !points.is_empty();
    }
    if !points.is_empty() {
        closed_up(mesh, &points);
    }
    false
}

/// The edges without a length, each as its points in their order and its place: two corners whose surfaces, four or more,
/// all go through one point. Between the facets of four bars that leave one corner the two are up to 0.02 mm apart, and
/// points of the edge can lie between them.
fn short_edges(surfaces: &[Surface], mesh: &Mesh, sides: &[(u32, u32, u32)]) -> Vec<(Vec<u32>, Vec3)> {
    let apart = |a: u32, b: u32| (mesh.points[a as usize] - mesh.points[b as usize]).length();
    // From each point the short sides on an edge, with the two surfaces there
    let mut next: BTreeMap<u32, Vec<(u32, BTreeSet<u32>)>> = BTreeMap::new();
    for same in sides.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)).filter(|same| same.len() == 2) {
        let (a, b) = (same[0].0, same[0].1);
        let pair: BTreeSet<u32> = same.iter().map(|side| mesh.surfaces[side.2 as usize]).collect();
        if pair.len() == 2 && apart(a, b) <= SPREAD {
            next.entry(a).or_default().push((b, pair.clone()));
            next.entry(b).or_default().push((a, pair));
        }
    }
    if next.is_empty() {
        return Vec::new();
    }
    let around = around(mesh, next.keys().copied().collect());
    let is_corner = |point: u32| around[&point].len() > 2;
    // Along the edge to the next corner, unless that is farther away
    let along = |start: u32, (first, pair): &(u32, BTreeSet<u32>)| {
        let mut chain = vec![start, *first];
        let mut long = apart(start, *first);
        while let [.., before, at] = chain[..]
            && !is_corner(at)
        {
            let (on, _) = next[&at].iter().find(|(on, other)| *on != before && other == pair)?;
            long += apart(at, *on);
            if long > SPREAD {
                return None;
            }
            chain.push(*on);
        }
        // Each edge once, and none that comes back to its start
        chain.last().is_some_and(|end| start < *end).then_some(chain)
    };
    let place = |chain: &[u32]| {
        let [a, .., b] = *chain else { return None };
        let (one, two) = (&around[&a], &around[&b]);
        if one.union(two).count() < 4 {
            return None;
        }
        let crossed = |own: &BTreeSet<u32>, corner: u32| {
            let grounds: Vec<Ground> =
                own.iter().map(|&n| surfaces.get(n as usize).map(Ground::new)).collect::<Option<_>>()?;
            let found = settle(&grounds.iter().collect::<Vec<_>>(), mesh.points[corner as usize], SPREAD)?;
            // Round faces that touch each other are all near one point, but do not say where it is
            (found.sine > ACROSS).then_some(found.point)
        };
        let (first, second) = (crossed(one, a)?, crossed(two, b)?);
        let near = |corner: &u32| (mesh.points[*corner as usize] - first).length() <= SPREAD;
        ((first - second).length() <= ON && chain.iter().all(near)).then_some(first)
    };
    let corners = next.iter().filter(|(start, _)| is_corner(**start));
    let chains = corners.flat_map(|(&start, ways)| ways.iter().map(move |way| (start, way)));
    chains
        .filter_map(|(start, way)| along(start, way))
        .filter_map(|chain| place(&chain).map(|place| (chain, place)))
        .collect()
}

/// The surfaces of all triangles around some corners.
fn around(mesh: &Mesh, corners: BTreeSet<u32>) -> BTreeMap<u32, BTreeSet<u32>> {
    let mut around: BTreeMap<u32, BTreeSet<u32>> =
        corners.into_iter().map(|corner| (corner, BTreeSet::new())).collect();
    if around.is_empty() {
        return around;
    }
    for (t, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        for corner in t {
            if let Some(all) = around.get_mut(corner) {
                all.insert(surface);
            }
        }
    }
    around
}

/// Whether a corner with these surfaces around it is on all of them in its new place, or as near as it was.
fn stays(surfaces: &[Surface], around: &BTreeSet<u32>, corner: Vec3, place: Vec3) -> bool {
    let off = |surface: &Surface, p: Vec3| surface.nearest(p).distance.abs();
    let mut all = around.iter().filter_map(|&n| surfaces.get(n as usize));
    all.all(|surface| off(surface, place) <= ON.max(off(surface, corner)))
}

/// The point in which the surface of a small face and those beside it all meet, when there are three or more of these.
fn one_point(surfaces: &[Surface], mesh: &Mesh, triangles: &[u32], border: &[([u32; 2], u32)]) -> Option<Vec3> {
    let corners = || triangles.iter().flat_map(|&t| mesh.triangles[t as usize]).map(|i| mesh.points[i as usize]);
    let first = corners().next()?;
    // Facets lie so far beside their surfaces, on both sides
    let near = |p: Vec3, from: Vec3| (p - from).length() <= 2.0 * geom::DISTANCE;
    if !corners().all(|p| near(p, first)) {
        return None;
    }
    let own = mesh.surfaces[triangles[0] as usize];
    let beside: BTreeSet<u32> = border.iter().map(|side| side.1).collect();
    if beside.len() < 3 {
        return None;
    }
    let all: Option<Vec<&Surface>> = beside.iter().chain([&own]).map(|&n| surfaces.get(n as usize)).collect();
    let grounds: Vec<Ground> = all.as_ref()?.iter().map(|surface| Ground::new(surface)).collect();
    let place = settle(&grounds.iter().collect::<Vec<_>>(), first, 2.0 * geom::DISTANCE)?.point;
    let is_on_all = all?.iter().all(|surface| surface.nearest(place).distance.abs() <= ON);
    (is_on_all && corners().all(|p| near(p, place))).then_some(place)
}

/// The sum of the areas of some triangles.
fn area(mesh: &Mesh, triangles: &[u32]) -> f64 {
    let size = |t: &u32| {
        let [a, b, c] = mesh.triangles[*t as usize].map(|corner| mesh.points[corner as usize]);
        (b - a).cross(c - a).length() / 2.0
    };
    triangles.iter().map(size).sum()
}

/// Whether a face has next to no width along its whole length: less than `width` in mm.
fn is_narrow(mesh: &Mesh, triangles: &[u32], border: &[([u32; 2], u32)], width: f64) -> bool {
    let at = |corner: u32| mesh.points[corner as usize];
    let first = at(border[0].0[0]);
    // At least half of the way between the two places that are farthest apart
    let long = border.iter().map(|(ends, _)| (at(ends[0]) - first).length()).fold(0.0, f64::max);
    area(mesh, triangles) < width * long
}

/// Whether a small face has no room. Its exact border tells it, when that is known: a step between two planes can be as low
/// as 0.000003 mm and is one all the same.
fn is_without_room(surfaces: &[Surface], mesh: &Mesh, triangles: &[u32], border: &[([u32; 2], u32)]) -> bool {
    let length: f64 =
        border.iter().map(|(ends, _)| (mesh.points[ends[1] as usize] - mesh.points[ends[0] as usize]).length()).sum();
    if area(mesh, triangles) > geom::DISTANCE * length {
        return false;
    }
    is_narrow(mesh, triangles, border, TOUCHING)
        || match room(surfaces, mesh, triangles, border) {
            // Where many bars meet at small angles the corners of a short face are not known that well
            Some(room) => room <= length * if length <= 2.0 * SHORT { NARROW } else { TOUCHING },
            None => is_narrow(mesh, triangles, border, NARROW),
        }
}

/// Twice the area of a small face within its exact border: each corner lies where its surface and those beside it there
/// meet, and each side on the curve in which two of them cross. The curves can be one and the same, or all go through
/// one point, and then only the triangles beside them have a width. `None` where there are no such places.
fn room(surfaces: &[Surface], mesh: &Mesh, triangles: &[u32], border: &[([u32; 2], u32)]) -> Option<f64> {
    let at = |corner: u32| mesh.points[corner as usize];
    let mut around: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for (ends, beside) in border {
        ends.iter().for_each(|&end| {
            around.entry(end).or_default().insert(*beside);
        });
    }
    let own = mesh.surfaces[triangles[0] as usize];
    let place = |beside: &BTreeSet<u32>, p: Vec3, reach: f64| {
        let all = std::iter::once(&own).chain(beside).map(|&n| surfaces.get(n as usize).map(Ground::new));
        let all = all.collect::<Option<Vec<_>>>()?;
        Some(settle(&all.iter().collect::<Vec<_>>(), p, reach)?.point)
    };
    let corners: BTreeMap<u32, Option<Vec3>> =
        around.iter().map(|(&corner, beside)| (corner, place(beside, at(corner), 0.0))).collect();
    // Curves that run past each other may have no point in common there
    let mut apart: BTreeMap<u32, Vec3> = BTreeMap::new();
    let first = at(border[0].0[0]);
    // Around a rod the sides of a face add up to nothing. There each part counts along the normal at its place
    let ground = Ground::new(surfaces.get(own as usize)?);
    let turns = !matches!(ground.surface, Surface::Plane { .. }) && {
        let across = |t: &u32| {
            let [a, b, c] = mesh.triangles[*t as usize].map(at);
            (b - a).cross(c - a)
        };
        let all = triangles.iter().map(across).fold(Vec3::ZERO, |sum, across| sum + across);
        all.length() < triangles.iter().map(|t| across(t).length()).sum::<f64>() / 2.0
    };
    let out = |p: Vec3| ground.normal(&ground.nearest(p));
    // Twice the area, and how much of it the arcs are not known to
    let (mut within, mut along, mut unknown) = (Vec3::ZERO, 0.0, 0.0);
    for (ends, beside) in border {
        let [start, end] = ends.map(|end| {
            corners[&end].or_else(|| {
                let own = place(&BTreeSet::from([*beside]), at(end), 0.0)?;
                let other = *apart.entry(end).or_insert(own);
                ((own - other).length() <= PAST).then_some(own)
            })
        });
        let (start, end) = (start?, end?);
        // The way from the end of one curve to that of the next belongs to the border
        let [from, to] = ends.map(|end| apart.get(&end));
        within = from.map_or(within, |from| within + (*from - first).cross(start - first));
        within = to.map_or(within, |to| within + (end - first).cross(*to - first));
        let reach = (end - start).length() / 4.0;
        let middle = place(&BTreeSet::from([*beside]), (start + end) / 2.0, reach)?;
        // An arc has a third more beneath it than the triangle to its middle
        let arc = (middle - start).cross(end - start) * (4.0 / 3.0);
        within = within + (start - first).cross(end - first) + arc;
        if turns {
            along += out(middle)?.dot(arc);
        }
        // That is exact for a parabola. For a circle 3 h³ / 4 c² of the height h and the chord c are missing; other curves
        // can have more
        let chord = end - start;
        let steep = (middle - start).cross(chord).length() / chord.dot(chord).max(f64::MIN_POSITIVE);
        unknown += (2.0 * steep * steep + 1e-4) * arc.length();
    }
    if turns {
        for t in triangles {
            let corner = |corner: u32| corners.get(&corner).copied().unwrap_or(Some(at(corner)));
            let [a, b, c] = mesh.triangles[*t as usize].map(corner);
            let (a, b, c) = (a?, b?, c?);
            along += out((a + b + c) / 3.0)?.dot((b - a).cross(c - a));
        }
        return Some(along.abs() - unknown);
    }
    Some(within.length() - unknown)
}

/// Whether the border of a face lies on one circle and on the surfaces beside it, and goes back as far as it goes there.
fn is_lune(surfaces: &[Surface], mesh: &Mesh, triangles: &[u32], border: &[([u32; 2], u32)]) -> bool {
    let at = |corner: u32| mesh.points[corner as usize];
    let longest = border.iter().map(|(ends, _)| (at(ends[1]) - at(ends[0])).length()).fold(0.0, f64::max);
    // Wider than the chords lie beside their arcs, it is a face
    if border.len() < 3 || area(mesh, triangles) > 2.0 * geom::DISTANCE * longest * triangles.len() as f64 {
        return false;
    }
    // A circle through three corners far from each other
    let a = at(border[0].0[0]);
    let far = |from: &dyn Fn(Vec3) -> f64| {
        let mut all = border.iter().map(|(ends, _)| at(ends[0]));
        let first = all.next().unwrap_or(a);
        all.fold(first, |best, p| if from(p) > from(best) { p } else { best })
    };
    let b = far(&|p| (p - a).length());
    let c = far(&|p| (p - a).cross(b - a).length());
    let (u, v) = (b - a, c - a);
    let normal = u.cross(v);
    if normal.length() <= ON * u.length() {
        return false;
    }
    let centre = a + (v.cross(normal) * u.dot(u) + normal.cross(u) * v.dot(v)) / (2.0 * normal.dot(normal));
    let radius = (a - centre).length();
    let z = normal / normal.length();
    let on = |p: Vec3, surface: u32| {
        ((p - centre).length() - radius).abs() <= ON
            && z.dot(p - centre).abs() <= ON
            && surfaces.get(surface as usize).is_some_and(|surface| surface.nearest(p).distance.abs() <= ON)
    };
    // Between two corners the arc has to be on the surface as well: a wall that cuts a thin piece off a rod goes through
    // the same corners as its round side, but along the chord
    let middle = |ends: [u32; 2]| {
        let out = (at(ends[0]) + at(ends[1])) / 2.0 - centre;
        centre + out * (radius / out.length().max(f64::MIN_POSITIVE))
    };
    let is_on = |ends: [u32; 2], beside: u32| ends.iter().all(|&end| on(at(end), beside)) && on(middle(ends), beside);
    if !border.iter().all(|&(ends, beside)| is_on(ends, beside)) {
        return false;
    }
    let turned: f64 = border
        .iter()
        .map(|(ends, _)| {
            let [p, q] = ends.map(|end| at(end) - centre);
            z.dot(p.cross(q)).atan2(p.dot(q))
        })
        .sum();
    turned.abs() < 1.0
}

fn side(points: &[Vec3], t: &[u32; 3], k: usize) -> Vec3 {
    points[t[(k + 1) % 3] as usize] - points[t[k] as usize]
}

fn longest(points: &[Vec3], t: &[u32; 3]) -> usize {
    let length = |k: &usize| side(points, t, *k).length();
    (0..3).max_by(|a, b| length(a).total_cmp(&length(b))).unwrap_or(0)
}

/// Whether the corner across a side comes to lie in it, or beyond its end by no more than what touches, with hardly any
/// height over it.
fn is_beside(points: &[Vec3], t: &[u32; 3], k: usize) -> bool {
    let (way, to) = (side(points, t, k), points[t[(k + 2) % 3] as usize] - points[t[k] as usize]);
    let (length, along) = (way.length(), way.dot(to) / way.length().max(f64::MIN_POSITIVE));
    let height = way.cross(to).length() / length.max(f64::MIN_POSITIVE);
    height <= 2.0 * NARROW && along >= -TOUCHING && along <= length + TOUCHING && length > 100.0 * NARROW
}

/// No wider than what touches.
fn is_flat(points: &[Vec3], t: &[u32; 3]) -> bool {
    let across = side(points, t, 0).cross(side(points, t, 1)).length();
    across <= TOUCHING * side(points, t, longest(points, t)).length()
}

/// Takes out the empty triangles one by one: the triangle beyond the longest side is divided at the third corner.
fn take_out(points: &[Vec3], triangles: &mut Triangles, empty: impl Fn(&[u32; 3], u32) -> bool) {
    let is_empty = |(t, surface): &([u32; 3], u32)| empty(t, *surface);
    let mut waiting: Vec<usize> = (0..triangles.len()).filter(|&i| is_empty(&triangles[i])).collect();
    if waiting.is_empty() {
        return;
    }
    // The triangles on the left of each side; more than one only until two that look against each other are gone
    let mut beside: BTreeMap<(u32, u32), Vec<usize>> = BTreeMap::new();
    let sides = |t: [u32; 3]| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])];
    for (i, (t, _)) in triangles.iter().enumerate() {
        sides(*t).into_iter().for_each(|side| beside.entry(side).or_default().push(i));
    }
    let mut gone = vec![false; triangles.len()];
    // Each step takes one away or turns an edge between two of them; the limit is for those that would go on turning
    let mut left = 8 * waiting.len() + 8;
    // Those that have only empty ones beside them wait until something changes there
    let mut stuck: BTreeSet<usize> = BTreeSet::new();
    while left > 0 {
        // Only when all are stuck, the edge between two that are both empty turns
        let (i, into_empty) = match waiting.pop() {
            Some(i) => (i, false),
            None => match stuck.pop_first() {
                Some(i) => (i, true),
                None => break,
            },
        };
        if gone[i] || !is_empty(&triangles[i]) {
            continue;
        }
        let (t, _) = triangles[i];
        // The way over a side: its ends, the corner that comes into it, the triangle beyond and its third corner
        let over = |k: usize| {
            let [a, b, middle] = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]];
            let j = beside.get(&(b, a))?.iter().copied().find(|&j| j != i)?;
            let tip = triangles[j].0.into_iter().find(|&corner| corner != a && corner != b)?;
            (into_empty || !is_empty(&triangles[j])).then_some(([a, b, middle], j, tip))
        };
        let most = longest(points, &t);
        // A needle has two long sides, and beyond the longer one there can be another empty triangle
        let step = over(most).or_else(|| (0..3).filter(|&k| k != most && is_beside(points, &t, k)).find_map(over));
        let Some(([a, b, middle], j, tip)) = step else {
            // One without any triangle beyond its sides can never go
            if !into_empty {
                stuck.insert(i);
            }
            continue;
        };
        left -= 1;
        let surface = triangles[j].1;
        for (n, new) in [(j, [b, middle, tip]), (i, [middle, a, tip])] {
            for side in sides(triangles[n].0) {
                beside.entry(side).or_default().retain(|&other| other != n);
            }
            triangles[n] = (new, surface);
            sides(new).into_iter().for_each(|side| beside.entry(side).or_default().push(n));
        }
        for n in [i, j] {
            if gone[n] {
                continue;
            }
            let [p, q, r] = triangles[n].0;
            // One with the same corners looks against it: both are nothing
            let twin = beside.get(&(q, p)).into_iter().flatten().copied();
            let twin = twin.filter(|&m| m != n && triangles[m].0.contains(&r)).min();
            let flat = p == q || q == r || r == p;
            let both: Vec<usize> = if flat { vec![n] } else { twin.into_iter().chain(twin.map(|_| n)).collect() };
            for &m in &both {
                gone[m] = true;
                for side in sides(triangles[m].0) {
                    beside.entry(side).or_default().retain(|&other| other != m);
                }
            }
            if both.is_empty() {
                waiting.push(n);
            }
            // What lies beside a change can go on
            for (p, q) in sides([p, q, r]) {
                for m in beside.get(&(q, p)).into_iter().chain(beside.get(&(p, q))).flatten() {
                    if stuck.remove(m) {
                        waiting.push(*m);
                    }
                }
            }
        }
    }
    let mut kept = gone.iter().map(|&gone| !gone);
    triangles.retain(|_| kept.next().unwrap_or(true));
}

/// Drops two triangles with the same corners that look against each other, and what has lost a side.
fn cancel(triangles: &mut Triangles) {
    triangles.retain(|(t, _)| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]);
    // The corners from the smallest on, and whether the other two are the other way around
    let key = |t: [u32; 3]| {
        let mut sorted = t;
        sorted.sort_unstable();
        let first = (0..3).find(|&k| t[k] == sorted[0]).unwrap_or(0);
        (sorted, t[(first + 1) % 3] != sorted[1])
    };
    let mut open: BTreeMap<([u32; 3], bool), Vec<usize>> = BTreeMap::new();
    let mut gone = vec![false; triangles.len()];
    for (i, &(t, _)) in triangles.iter().enumerate() {
        let (corners, turned) = key(t);
        match open.get_mut(&(corners, !turned)).and_then(Vec::pop) {
            Some(j) => (gone[i], gone[j]) = (true, true),
            None => open.entry((corners, turned)).or_default().push(i),
        }
    }
    let mut kept = gone.iter().map(|&gone| !gone);
    triangles.retain(|_| kept.next().unwrap_or(true));
}

/// Gives every point its ring again. Every step above keeps each side with its way back, so the mesh stays closed.
fn rebuild(mesh: &mut Mesh, triangles: Triangles) {
    let soup = Soup {
        points: mesh.points.clone(),
        triangles: triangles.iter().map(|t| t.0).collect(),
        surfaces: triangles.iter().map(|t| t.1).collect(),
        changed: vec![true; mesh.points.len()],
    };
    if let Ok(made) = separate(soup, None) {
        *mesh = made;
    }
}
