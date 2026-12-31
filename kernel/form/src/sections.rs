// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cages from outlines: pulled along a direction, turned around an axis, lofted and swept.
//!
//! An outline is a chain of points of the cage, open or `closed` (the last one joined to the first). Where the outline runs
//! from point `i` to `i + 1` and the sweep on from station `k` to `k + 1`, a face has the corners (i,k), (i+1,k),
//! (i+1,k+1), (i,k+1). A closed result looks outwards whatever way the outline runs; an open one looks along the direction
//! of the outline crossed with that of the sweep.
//!
//! A lid of a closed outline with an even number of points that is convex is a ladder of quads between points `i` and
//! `j` (the one of the rotations with the shortest rungs); every other lid is one face with all the points.
//!
//! Lids are smooth like all other edges: crease their rims for real edges. Whether the result crosses itself is not looked at.

use crate::cage::{Cage, near_enough};
use crate::start::{cap, count, frame_is_right, outwards};
use geom::Frame;
use num::{Error, Result, Vec2, Vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

/// Two points are one when they are closer than this part of the size of the whole.
const SAME: f64 = 1e-9;
/// A turn of the path or an outline that goes back closer than this (in radians) folds onto itself.
const FOLD: f64 = 0.05;

/// The scale and the twist of the outline at one station of a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    /// The factor by which the outline is scaled here, above 0.
    pub scale: f64,
    /// The angle in radians by which it is turned here around the path, on top of the frame that is carried along.
    pub twist: f64,
}

impl Default for Station {
    fn default() -> Station {
        Station { scale: 1.0, twist: 0.0 }
    }
}

/// The size of a set of points: the diagonal of the box around them.
fn size(points: &[Vec3]) -> f64 {
    let low = |f: fn(Vec3) -> f64| points.iter().map(|p| f(*p)).fold(f64::INFINITY, f64::min);
    let high = |f: fn(Vec3) -> f64| points.iter().map(|p| f(*p)).fold(f64::NEG_INFINITY, f64::max);
    Vec3::new(high(|p| p.x) - low(|p| p.x), high(|p| p.y) - low(|p| p.y), high(|p| p.z) - low(|p| p.z)).length()
}

/// Refuses a chain with too few or too many points, with points that are not finite or with two neighbours in one place.
fn chain(points: &[Vec3], closed: bool, what: &str) -> Result<()> {
    let least = if closed { 3 } else { 2 };
    count(u32::try_from(points.len()).unwrap_or(u32::MAX), least, &format!("the number of points of {what}"))?;
    if points.iter().any(|p| !p.is_finite()) {
        return Err(Error::refused(format!("{what} has a point that is not finite")));
    }
    if points.iter().any(|p| !near_enough(*p)) {
        return Err(Error::refused(format!("{what} has a point too far from the origin: more than 1e9 mm")));
    }
    let n = points.len();
    let near = SAME * size(points);
    for i in 0..n - usize::from(!closed) {
        if (points[(i + 1) % n] - points[i]).length() <= near {
            return Err(Error::refused(format!("{what} has two points in one place, number {i} and the next")));
        }
    }
    Ok(())
}

/// The area vector of a closed chain (Newell), twice its area long.
fn area(points: &[Vec3]) -> Vec3 {
    let base = points[0];
    (0..points.len()).fold(Vec3::ZERO, |sum, i| sum + (points[i] - base).cross(points[(i + 1) % points.len()] - base))
}

/// Whether a closed chain goes once around a convex shape, seen along its area vector.
fn is_convex(points: &[Vec3], normal: Vec3) -> bool {
    let n = points.len();
    let mut total = 0.0;
    for i in 0..n {
        let a = points[i] - points[(i + n - 1) % n];
        let b = points[(i + 1) % n] - points[i];
        let turn = a.cross(b).dot(normal).atan2(a.dot(b));
        if turn < -1e-9 {
            return false;
        }
        total += turn;
    }
    (total - TAU).abs() < 1e-6
}

/// The faces of a lid, see the module. `rim` holds the points of the cage in the order in which the lid walks them, and
/// `held` says which pairs may not get a rung, because another face would get the same one.
fn lid(points: &[Vec3], rim: &[u32], held: &dyn Fn(u32, u32) -> bool) -> Vec<Vec<u32>> {
    let n = rim.len();
    let at: Vec<Vec3> = rim.iter().map(|i| points[*i as usize]).collect();
    let single = vec![rim.to_vec()];
    let Some(normal) = area(&at).unit() else { return single };
    if n < 6 || !n.is_multiple_of(2) || !is_convex(&at, normal) {
        return single;
    }
    let mut best: Option<(f64, usize)> = None;
    for turn in 0..n / 2 {
        let i = |k: usize| (turn + k) % n;
        let quad = |k: usize| [i(k), i(k + 1), i(n - 2 - k), i(n - 1 - k)];
        let mut length = 0.0;
        let fits = (0..n / 2 - 1).all(|k| {
            let q = quad(k);
            if k > 0 {
                length += (at[q[0]] - at[q[3]]).length();
                if held(rim[q[0]], rim[q[3]]) {
                    return false;
                }
            }
            let small = 1e-9 * size(&at) * size(&at);
            let turns = |j: usize| {
                let (a, b, c) = (at[q[(j + 3) % 4]], at[q[j]], at[q[(j + 1) % 4]]);
                (b - a).cross(c - b).dot(normal)
            };
            (0..4).all(|j| turns(j) > -small) && (0..4).map(turns).sum::<f64>() > small
        });
        // Rungs that are equally long but for rounding: the first one stays
        if fits && best.is_none_or(|(least, _)| length < least * (1.0 - 1e-9)) {
            best = Some((length, turn));
        }
    }
    let Some((_, turn)) = best else { return single };
    let i = |k: usize| rim[(turn + k) % n];
    (0..n / 2 - 1).map(|k| vec![i(k), i(k + 1), i(n - 2 - k), i(n - 1 - k)]).collect()
}

/// Removes points that no face uses and renumbers the rest.
fn compact(mut cage: Cage) -> Cage {
    let used: BTreeSet<u32> = cage.faces.iter().flatten().copied().collect();
    if used.len() == cage.points.len() {
        return cage;
    }
    let new: BTreeMap<u32, u32> = used.iter().enumerate().map(|(to, from)| (*from, to as u32)).collect();
    cage.points = used.iter().map(|i| cage.points[*i as usize]).collect();
    cage.faces.iter_mut().flatten().for_each(|i| *i = new[i]);
    cage
}

fn finish(cage: Cage) -> Result<Cage> {
    let cage = compact(cage);
    cage.check()?;
    outwards(cage)
}

/// The side faces between stations of `n` points each, ring `k` beginning at `k * n`.
fn sides(cage: &mut Cage, n: usize, closed: bool, stations: usize, loops: bool) {
    let spans = if loops { stations } else { stations - 1 };
    for k in 0..spans {
        for i in 0..n - usize::from(!closed) {
            let at = |i: usize, k: usize| ((k % stations) * n + i % n) as u32;
            cage.faces.push(vec![at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)]);
        }
    }
}

/// The lids on the first and the last station of a sweep with closed outline.
fn end_lids(cage: &mut Cage, n: usize, stations: usize) {
    let first: Vec<u32> = (0..n as u32).rev().collect();
    let last: Vec<u32> = (0..n as u32).map(|i| ((stations - 1) * n) as u32 + i).collect();
    for rim in [first, last] {
        let faces = lid(&cage.points, &rim, &|_, _| false);
        cage.faces.extend(faces);
    }
}

/// An outline pulled along `way` (mm), in `divide` steps (1 to 1000). With `lids` a closed outline gets a face at both
/// ends; an open outline refuses them. Point `i` of station `k` is point `k * n + i` of the cage; the lids come last.
///
/// Refused: a closed outline whose area is not crossed by `way` (the way lies in its plane), `way` of length 0.
pub fn extruded(outline: &[Vec3], closed: bool, way: Vec3, divide: u32, lids: bool) -> Result<Cage> {
    chain(outline, closed, "the outline")?;
    let m = count(divide, 1, "the number of steps")?;
    if !(way.is_finite() && way.length() > 0.0) {
        return Err(Error::refused("the way of an extrusion has to have a length and be finite"));
    }
    if lids && !closed {
        return Err(Error::refused("an open outline cannot have lids"));
    }
    if closed {
        let across = area(outline);
        if !(across.dot(way).abs() > 1e-9 * across.length() * way.length()) {
            return Err(Error::refused("the outline has no area across the way of the extrusion"));
        }
    }
    let n = outline.len();
    let mut cage = Cage::default();
    for k in 0..=m {
        let step = way * (k as f64 / m as f64);
        cage.points.extend(outline.iter().map(|p| *p + step));
    }
    sides(&mut cage, n, closed, m + 1, false);
    if lids {
        end_lids(&mut cage, n, m + 1);
    }
    finish(cage)
}

/// An outline turned around the z axis of `axis` by `angle` (radians, above 0 up to 2π), in `around` steps (1 to 1000,
/// a whole turn at least 3), counter-clockwise as seen from the tip of the axis.
///
/// Points of the outline on the axis become one point of the cage each. A segment along the axis gives no side face. At a
/// point on the axis, the faces of a whole turn with an even number of at least 6 steps are quads over two steps, else
/// triangles. `lids` closes what is open: at the ends of a part turn of a closed outline, and in a whole turn of an open
/// outline a disc at each end of the outline that is not on the axis.
///
/// Refused: an outline that crosses the axis, an open outline in a part turn with `lids`.
pub fn turned(outline: &[Vec3], closed: bool, axis: &Frame, angle: f64, around: u32, lids: bool) -> Result<Cage> {
    chain(outline, closed, "the outline")?;
    frame_is_right(axis)?;
    if !(angle > 0.0 && angle <= TAU + 1e-12) {
        return Err(Error::refused(format!("the angle of a turn is {angle}, it has to be above 0 and at most 2π")));
    }
    let whole = angle > TAU - 1e-12;
    let m = count(around, if whole { 3 } else { 1 }, "the number of steps around")?;
    if lids && !whole && !closed {
        return Err(Error::refused("an open outline turned by a part of a turn cannot have lids"));
    }
    let n = outline.len();
    let from_axis: Vec<(f64, Vec3)> = outline
        .iter()
        .map(|p| {
            let at = axis.local(*p);
            (at.z, axis.vector(Vec3::new(at.x, at.y, 0.0)))
        })
        .collect();
    let near = SAME * size(outline).max(from_axis.iter().map(|w| w.1.length()).fold(0.0, f64::max));
    let pole: Vec<bool> = from_axis.iter().map(|w| w.1.length() <= near).collect();
    crosses(&from_axis, &pole, closed, near)?;

    let stations = if whole { m } else { m + 1 };
    let mut cage = Cage::default();
    let mut ids = vec![vec![0u32; n]; stations];
    for k in 0..stations {
        let turn = if whole { TAU * k as f64 / m as f64 } else { angle * k as f64 / m as f64 };
        for i in 0..n {
            if pole[i] && k > 0 {
                ids[k][i] = ids[0][i];
                continue;
            }
            let (height, out) = from_axis[i];
            let place = if pole[i] || k == 0 {
                outline[i]
            } else {
                axis.origin + axis.z * height + out * turn.cos() + axis.z.cross(out) * turn.sin()
            };
            ids[k][i] = cage.points.len() as u32;
            cage.points.push(place);
        }
    }
    // The points of the outline whose ring carries a lid already: a second one on the same ring takes the other points
    let mut capped = BTreeSet::new();
    let ring = |i: usize, backwards: bool| -> Vec<u32> {
        (0..m).map(|k| ids[if backwards { (m - k) % m } else { k }][i]).collect()
    };
    let at = |i: usize, k: usize| ids[k % stations][i % n];
    let spans = n - usize::from(!closed);
    for i in 0..spans {
        let j = (i + 1) % n;
        match (pole[i], pole[j]) {
            (true, true) => {}
            (true, false) if whole => {
                let phase = usize::from(!capped.insert(j));
                cage.faces.extend(cap(&ring(j, false), Some(at(i, 0)), phase));
            }
            (false, true) if whole => {
                let phase = usize::from(!capped.insert(i));
                cage.faces.extend(cap(&ring(i, true), Some(at(j, 0)), phase));
            }
            _ => {
                for k in 0..m {
                    let mut face = vec![at(i, k), at(j, k), at(j, k + 1), at(i, k + 1)];
                    face.dedup();
                    if face.first() == face.last() {
                        face.pop();
                    }
                    cage.faces.push(face);
                }
            }
        }
    }
    if lids && whole && !closed {
        for (i, backwards) in [(0, false), (n - 1, true)] {
            if pole[i] {
                continue;
            }
            let rim = ring(i, backwards);
            let middle = (m > 4).then(|| {
                cage.points.push(axis.origin + axis.z * from_axis[i].0);
                cage.points.len() as u32 - 1
            });
            let phase = usize::from(!capped.insert(i));
            cage.faces.extend(cap(&rim, middle, phase));
        }
    }
    if lids && !whole {
        let first: Vec<u32> = (0..n).rev().map(|i| at(i, 0)).collect();
        let last: Vec<u32> = (0..n).map(|i| at(i, m)).collect();
        // A rung between two points on the axis would be in both lids
        let on_axis: BTreeSet<u32> = (0..n).filter(|i| pole[*i]).map(|i| at(i, 0)).collect();
        for rim in [first, last] {
            let faces = lid(&cage.points, &rim, &|a, b| on_axis.contains(&a) && on_axis.contains(&b));
            cage.faces.extend(faces);
        }
    }
    finish(cage)
}

/// Refuses an outline that goes through the axis to the other side: a segment through it, or a run of points on it whose
/// two neighbours lie opposite each other.
fn crosses(from_axis: &[(f64, Vec3)], pole: &[bool], closed: bool, near: f64) -> Result<()> {
    let n = pole.len();
    let error = || Error::refused("the outline crosses the axis of the turn");
    for i in 0..n - usize::from(!closed) {
        let j = (i + 1) % n;
        if pole[i] || pole[j] {
            continue;
        }
        let (a, b) = (from_axis[i].1, from_axis[j].1);
        let along = b - a;
        let t = -a.dot(along) / along.dot(along);
        if t > 0.0 && t < 1.0 && (a + along * t).length() <= near {
            return Err(error());
        }
    }
    for i in 0..n {
        if pole[i] || !pole[(i + 1) % n] || (!closed && i + 1 == n) {
            continue;
        }
        let mut j = (i + 1) % n;
        while pole[j] && (closed || j + 1 < n) {
            j = (j + 1) % n;
        }
        let (Some(a), Some(b)) = (from_axis[i].1.unit(), from_axis[j].1.unit()) else { continue };
        if !pole[j] && i != j && a.dot(b) < -1.0 + 1e-9 {
            return Err(error());
        }
    }
    if pole.iter().all(|p| *p) {
        return Err(Error::refused("the whole outline lies on the axis of the turn"));
    }
    Ok(())
}

/// A skin over sections: point `i` of one section is joined to point `i` of the next. All have the same number of points.
/// `closed` closes every outline, `around_too` joins the last section to the first (then at least 3 sections). With `lids`
/// the first and last section of closed outlines get a face each; refused for open outlines.
/// Point `i` of section `k` is point `k * n + i` of the cage.
///
/// Refused also: corresponding points of neighbouring sections in one place.
pub fn lofted(sections: &[Vec<Vec3>], closed: bool, around_too: bool, lids: bool) -> Result<Cage> {
    let m = sections.len();
    let least = if around_too { 3 } else { 2 };
    count(u32::try_from(m).unwrap_or(u32::MAX), least, "the number of sections")?;
    let n = sections[0].len();
    if sections.iter().any(|s| s.len() != n) {
        return Err(Error::refused("all sections of a loft need the same number of points"));
    }
    for section in sections {
        chain(section, closed, "a section")?;
    }
    if lids && !closed {
        return Err(Error::refused("open sections cannot have lids"));
    }
    let points: Vec<Vec3> = sections.iter().flatten().copied().collect();
    let near = SAME * size(&points);
    for k in 0..m - usize::from(!around_too) {
        if let Some(i) = (0..n).find(|i| (sections[(k + 1) % m][*i] - sections[k][*i]).length() <= near) {
            return Err(Error::refused(format!("point {i} of section {k} and of the next one are in one place")));
        }
    }
    let mut cage = Cage { points, ..Cage::default() };
    sides(&mut cage, n, closed, m, around_too);
    if lids && !around_too {
        end_lids(&mut cage, n, m);
    }
    finish(cage)
}

/// The direction of the path in each of its points: between the directions of the two segments beside it.
fn tangents(path: &[Vec3], closed: bool) -> Result<Vec<Vec3>> {
    let n = path.len();
    let way = |i: usize| (path[(i + 1) % n] - path[i]).unit();
    let mut all = Vec::with_capacity(n);
    for i in 0..n {
        let before = if i > 0 || closed { way((i + n - 1) % n) } else { None };
        let after = if i + 1 < n || closed { way(i) } else { None };
        let t = match (before, after) {
            (Some(a), Some(b)) => {
                if a.dot(b) < -1.0 + FOLD * FOLD / 2.0 {
                    return Err(Error::refused(format!("the path folds back onto itself at point {i}")));
                }
                (a + b).unit()
            }
            (a, b) => a.or(b),
        };
        all.push(t.ok_or_else(|| Error::refused("the path has a segment without a length"))?);
    }
    Ok(all)
}

/// Carries a direction at right angles to the path from one point to the next without twisting it: the double reflection
/// method of W. Wang, B. Jüttler, D. Zheng and Y. Liu, "Computation of rotation minimizing frames", 2008.
fn carry(r: Vec3, from: (Vec3, Vec3), to: (Vec3, Vec3)) -> Vec3 {
    let v1 = to.0 - from.0;
    let c1 = v1.dot(v1);
    let r_l = r - v1 * (2.0 / c1 * v1.dot(r));
    let t_l = from.1 - v1 * (2.0 / c1 * v1.dot(from.1));
    let v2 = to.1 - t_l;
    let c2 = v2.dot(v2);
    let r = if c2 > 1e-24 { r_l - v2 * (2.0 / c2 * v2.dot(r_l)) } else { r_l };
    // Against the drift of rounding
    (r - to.1 * r.dot(to.1)).unit().unwrap_or(r)
}

/// An outline swept along a path: at each point of the path a section at right angles to it, in the mean direction of the
/// two segments there. The outline is given in the plane of the section, `x` and `y` in mm; the first section has its `x`
/// towards the x axis of space (see `geom::Frame::around`), and it is carried along without twist. On a closed path, what
/// is left of a turn after one round is spread along it by length. `stations` gives a scale and a twist for every point of
/// the path, or nothing. `lids` closes the two ends of a closed outline on an open path.
///
/// Sections are not stretched at bends (no mitre) and the sweep is not looked at for crossing itself. A twist that does
/// not agree between the last and first station of a closed path twists that one span.
/// Point `i` of station `k` is point `k * n + i` of the cage.
///
/// Refused: a path that folds back by nearly 180°, stations in another number than the points of the path, lids on an open
/// outline. On a closed path there is nothing for `lids` to close.
pub fn swept(
    outline: &[Vec2],
    closed: bool,
    path: &[Vec3],
    path_closed: bool,
    stations: Option<&[Station]>,
    lids: bool,
) -> Result<Cage> {
    let flat: Vec<Vec3> = outline.iter().map(|p| Vec3::new(p.x, p.y, 0.0)).collect();
    chain(&flat, closed, "the outline")?;
    chain(path, path_closed, "the path")?;
    if lids && !closed {
        return Err(Error::refused("an open outline cannot have lids"));
    }
    if let Some(stations) = stations {
        if stations.len() != path.len() {
            return Err(Error::refused("there has to be one station for each point of the path"));
        }
        if stations.iter().any(|s| !(s.scale > 0.0 && s.scale.is_finite() && s.twist.is_finite())) {
            return Err(Error::refused("the scale of a station has to be above 0 and its twist finite"));
        }
    }
    let t = tangents(path, path_closed)?;
    let (n, m) = (outline.len(), path.len());
    let first = Frame::around(path[0], t[0]).ok_or_else(|| Error::refused("the path has no direction at its start"))?;
    let mut r = vec![first.x];
    for k in 1..m {
        r.push(carry(r[k - 1], (path[k - 1], t[k - 1]), (path[k], t[k])));
    }
    let mut spread = vec![0.0; m];
    if path_closed {
        let back = carry(r[m - 1], (path[m - 1], t[m - 1]), (path[0], t[0]));
        // The angle from where one round ends to where it began
        let left = back.cross(r[0]).dot(t[0]).atan2(back.dot(r[0]));
        let lengths: Vec<f64> = (0..m).map(|k| (path[(k + 1) % m] - path[k]).length()).collect();
        let all: f64 = lengths.iter().sum();
        let mut gone = 0.0;
        for k in 0..m {
            spread[k] = left * gone / all;
            gone += lengths[k];
        }
    }
    let mut cage = Cage::default();
    for k in 0..m {
        let station = stations.map_or_else(Station::default, |s| s[k]);
        let angle = spread[k] + station.twist;
        let across = t[k].cross(r[k]);
        let x = r[k] * angle.cos() + across * angle.sin();
        let y = t[k].cross(x);
        cage.points.extend(outline.iter().map(|p| path[k] + (x * p.x + y * p.y) * station.scale));
    }
    sides(&mut cage, n, closed, m, path_closed);
    if lids && !path_closed {
        end_lids(&mut cage, n, m);
    }
    finish(cage)
}
