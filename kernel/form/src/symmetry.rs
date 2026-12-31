// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Mirror and turn symmetry: a whole cage from a half or a sector, and moves that keep a cage symmetric.

use crate::cage::{Cage, edge};
use crate::pull::chosen_points;
use geom::Frame;
use num::{Error, Matrix, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

/// How near a point has to be to the plane, to the axis or to another point to count as on it, in millimetres: far
/// below any size that is made.
const NEAR: f64 = 1e-6;
/// Rim points that miss each other by less than this part of the size of a sector are taken for a slit.
const SLIT: f64 = 1e-3;
/// The most copies of a sector.
const MOST: u32 = 1000;

fn usable(frame: &Frame) -> Result<()> {
    let axes = [frame.x, frame.y, frame.z];
    if frame.origin.is_finite() && axes.iter().all(|a| (a.length() - 1.0).abs() < 1e-9) {
        Ok(())
    } else {
        Err(Error::refused("the frame of a symmetry is not finite or its axes do not have the length 1"))
    }
}

/// The mirror at the plane of a frame.
fn mirror(plane: &Frame) -> Matrix {
    let n = plane.z;
    let turn = |v: Vec3| v - n * (2.0 * v.dot(n));
    let origin = n * (2.0 * plane.origin.dot(n));
    Matrix { x: turn(Vec3::X), y: turn(Vec3::Y), z: turn(Vec3::Z), origin }
}

/// The turn around the z axis of a frame.
fn turn(axis: &Frame, angle: f64) -> Matrix {
    let (sin, cos) = angle.sin_cos();
    let n = axis.z;
    let rotate = |v: Vec3| v * cos + n.cross(v) * sin + n * (n.dot(v) * (1.0 - cos));
    let origin = axis.origin - rotate(axis.origin);
    Matrix { x: rotate(Vec3::X), y: rotate(Vec3::Y), z: rotate(Vec3::Z), origin }
}

/// The points sorted along x, to find those near a place.
struct Index<'a> {
    points: &'a [Vec3],
    order: Vec<u32>,
}

impl<'a> Index<'a> {
    fn new(points: &'a [Vec3]) -> Index<'a> {
        let mut order: Vec<u32> = (0..points.len() as u32).collect();
        order.sort_by(|a, b| points[*a as usize].x.total_cmp(&points[*b as usize].x).then(a.cmp(b)));
        Index { points, order }
    }

    fn near(&self, place: Vec3, tolerance: f64) -> impl Iterator<Item = u32> + '_ {
        let from = self.order.partition_point(|i| self.points[*i as usize].x < place.x - tolerance);
        self.order[from..]
            .iter()
            .copied()
            .take_while(move |i| self.points[*i as usize].x <= place.x + tolerance)
            .filter(move |i| (self.points[*i as usize] - place).length() <= tolerance)
    }
}

/// Cuts a cage at the plane and keeps the positive side, without the faces that lie in the plane. Points near the plane
/// are put onto it. Returns the cage, which may be open there, and which of its points lie on the plane.
fn half(cage: &Cage, plane: &Frame) -> Result<(Cage, Vec<bool>)> {
    let normal = plane.z;
    let height: Vec<f64> = cage
        .points
        .iter()
        .map(|p| {
            let h = (*p - plane.origin).dot(normal);
            if h.abs() <= NEAR { 0.0 } else { h }
        })
        .collect();
    let mut points: Vec<Vec3> = cage.points.clone();
    for (p, h) in points.iter_mut().zip(&height) {
        if *h == 0.0 {
            *p = *p - normal * (*p - plane.origin).dot(normal);
        }
    }
    let mut on: Vec<bool> = height.iter().map(|h| *h == 0.0).collect();
    let mut cuts: BTreeMap<[u32; 2], u32> = BTreeMap::new();
    let mut creases = cage.creases.clone();
    let mut faces = Vec::new();
    for (number, face) in cage.faces.iter().enumerate() {
        let n = face.len();
        let h = |i: usize| height[face[i % n] as usize];
        if (0..n).filter(|&i| h(i) >= 0.0 && h(i + 1) < 0.0).count() > 1 {
            return Err(Error::refused(format!("face {number} crosses the plane more than once")));
        }
        let mut kept = Vec::new();
        for i in 0..n {
            let (a, b) = (face[i], face[(i + 1) % n]);
            if h(i) >= 0.0 {
                kept.push(a);
            }
            if (h(i) > 0.0 && h(i + 1) < 0.0) || (h(i) < 0.0 && h(i + 1) > 0.0) {
                let key = edge(a, b);
                let cut = *cuts.entry(key).or_insert_with(|| {
                    let [low, high] = key;
                    let (u, v) = (height[low as usize], height[high as usize]);
                    let place = points[low as usize] + (points[high as usize] - points[low as usize]) * (u / (u - v));
                    points.push(place - normal * (place - plane.origin).dot(normal));
                    on.push(true);
                    let new = points.len() as u32 - 1;
                    if let Some(s) = creases.remove(&key) {
                        let stays = if u > 0.0 { low } else { high };
                        creases.insert(edge(stays, new), s);
                    }
                    new
                });
                kept.push(cut);
            }
        }
        if kept.len() >= 3 && kept.iter().any(|p| !on[*p as usize]) {
            faces.push(kept);
        }
    }
    if faces.is_empty() {
        return Err(Error::refused("nothing of the cage lies on the positive side of the plane"));
    }
    // Only the points that faces still use, in their old order
    let used: BTreeSet<u32> = faces.iter().flatten().copied().collect();
    let number: BTreeMap<u32, u32> = used.iter().enumerate().map(|(new, old)| (*old, new as u32)).collect();
    let mut result = Cage {
        points: used.iter().map(|i| points[*i as usize]).collect(),
        faces: faces.iter().map(|f| f.iter().map(|p| number[p]).collect()).collect(),
        ..Cage::default()
    };
    let edges = result.edge_faces();
    for ([a, b], s) in creases {
        if let (Some(&a), Some(&b)) = (number.get(&a), number.get(&b))
            && edges.contains_key(&edge(a, b))
        {
            result.creases.insert(edge(a, b), s);
        }
    }
    result.corners = cage.corners.iter().filter_map(|(i, s)| number.get(i).map(|i| (*i, *s))).collect();
    let on = used.iter().map(|i| on[*i as usize]).collect();
    Ok((result, on))
}

/// The half of the cage on the side of the plane to which its z axis points, joined with its mirror image.
///
/// Faces that cross the plane are cut there first (a face that crosses more than once is refused); faces that lie in the
/// plane are left out; points within 0.000001 mm of the plane are put onto it and shared by both halves. So the input
/// may be a whole cage or a half that ends in the plane. A sharp edge in the plane stays sharp; the edges of the cut are
/// smooth. The kept points come first in their old order, then the mirrored ones; faces likewise. Refused when the
/// halves cannot be joined, as where the cage only touches the plane along an edge.
pub fn mirrored_half(cage: &Cage, plane: &Frame) -> Result<Cage> {
    cage.check()?;
    usable(plane)?;
    let (half, on) = half(cage, plane)?;
    let mirror = mirror(plane);
    let mut result = half.clone();
    let image: Vec<u32> = half
        .points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if on[i] {
                return i as u32;
            }
            result.points.push(mirror.point(*p));
            result.points.len() as u32 - 1
        })
        .collect();
    result.faces.extend(half.faces.iter().map(|f| f.iter().rev().map(|p| image[*p as usize]).collect::<Vec<_>>()));
    result.creases.extend(half.creases.iter().map(|([a, b], s)| (edge(image[*a as usize], image[*b as usize]), *s)));
    result.corners.extend(half.corners.iter().map(|(i, s)| (image[*i as usize], *s)));
    result.check().map_err(|why| Error::refused(format!("the two halves cannot be joined: {why}")))?;
    Ok(result)
}

/// A sector of a cage, turned `count` times around the z axis of `axis` and joined to a whole. Point k of copy k is
/// the sector turned by k / count of a turn. Points of different copies within 0.000001 mm are one; a face that two
/// copies have back to back (a wall on the side of a sector) is left out. So the borders of the sector have to fit each
/// other after the turn. Sharp edges and points are copied; where two meet the sharper counts.
///
/// Refused: fewer than two copies, borders that do not meet, rims that miss each other by a slit, and a result that is
/// no cage (copies that overlap). Whether faces cross each other is not looked at.
pub fn turned_copies(cage: &Cage, axis: &Frame, count: u32) -> Result<Cage> {
    cage.check()?;
    usable(axis)?;
    if count < 2 {
        return Err(Error::refused("a turned cage has two copies or more"));
    }
    if count > MOST {
        return Err(Error::limit(format!("more than {MOST} copies of a sector")));
    }
    let n = cage.points.len();
    let turns: Vec<Matrix> = (0..count).map(|k| turn(axis, TAU * f64::from(k) / f64::from(count))).collect();
    let all: Vec<Vec3> = turns.iter().flat_map(|m| cage.points.iter().map(|p| m.point(*p))).collect();
    if all.len() > 4_000_000 {
        return Err(Error::limit("a turned cage with more than four million points"));
    }
    let index = Index::new(&all);
    // Each point is one with the first point of an earlier copy near it
    let mut one: Vec<u32> = (0..all.len() as u32).collect();
    for i in n..all.len() {
        let earlier = index.near(all[i], NEAR).filter(|j| (*j as usize) / n < i / n).min();
        if let Some(j) = earlier {
            one[i] = one[j as usize];
        }
    }
    if !(n..2 * n).any(|i| one[i] != i as u32 && all[i] != cage.points[i - n]) {
        return Err(Error::refused("the borders of the sector do not meet after the turn"));
    }
    let used: BTreeSet<u32> = one.iter().copied().collect();
    let number: BTreeMap<u32, u32> = used.iter().enumerate().map(|(new, old)| (*old, new as u32)).collect();
    let at = |copy: usize, p: u32| number[&one[copy * n + p as usize]];
    let mut faces: Vec<Vec<u32>> = Vec::new();
    for copy in 0..count as usize {
        faces.extend(cage.faces.iter().map(|f| f.iter().map(|p| at(copy, *p)).collect::<Vec<_>>()));
    }
    // Walls back to back
    let mut by_corners: BTreeMap<Vec<u32>, Vec<usize>> = BTreeMap::new();
    for (i, face) in faces.iter().enumerate() {
        let mut key = face.clone();
        key.sort_unstable();
        by_corners.entry(key).or_default().push(i);
    }
    let gone: BTreeSet<usize> = by_corners.into_values().filter(|f| f.len() == 2).flatten().collect();
    let faces: Vec<Vec<u32>> =
        faces.into_iter().enumerate().filter(|(i, _)| !gone.contains(i)).map(|(_, f)| f).collect();
    // Points that only the walls used go
    let kept: BTreeSet<u32> = faces.iter().flatten().copied().collect();
    let fresh: BTreeMap<u32, u32> = kept.iter().enumerate().map(|(new, old)| (*old, new as u32)).collect();
    let places: Vec<u32> = used.iter().copied().collect();
    let mut result = Cage {
        points: kept.iter().map(|i| all[places[*i as usize] as usize]).collect(),
        faces: faces.iter().map(|f| f.iter().map(|p| fresh[p]).collect()).collect(),
        ..Cage::default()
    };
    let edges = result.edge_faces();
    for copy in 0..count as usize {
        for (&[a, b], &s) in &cage.creases {
            if let (Some(&a), Some(&b)) = (fresh.get(&at(copy, a)), fresh.get(&at(copy, b)))
                && edges.contains_key(&edge(a, b))
            {
                let old = result.creases.entry(edge(a, b)).or_insert(s);
                *old = old.max(s);
            }
        }
        for (&i, &s) in &cage.corners {
            if let Some(&i) = fresh.get(&at(copy, i)) {
                let old = result.corners.entry(i).or_insert(s);
                *old = old.max(s);
            }
        }
    }
    result.check().map_err(|why| Error::refused(format!("the copies cannot be joined: {why}")))?;
    slits(&result)?;
    Ok(result)
}

/// Refuses two points of a rim that nearly meet but are not one.
fn slits(cage: &Cage) -> Result<()> {
    let rim: Vec<u32> = cage.rims().into_iter().flatten().collect();
    let places: Vec<Vec3> = rim.iter().map(|i| cage.points[*i as usize]).collect();
    let index = Index::new(&places);
    let first = cage.points[0];
    let size = cage.points.iter().map(|p| (*p - first).length()).fold(0.0, f64::max);
    let joined = cage.edge_faces();
    for (k, p) in places.iter().enumerate() {
        let near = index.near(*p, SLIT * size).find(|j| {
            let other = rim[*j as usize];
            *j as usize != k && !joined.contains_key(&edge(rim[k], other))
        });
        if let Some(j) = near {
            return Err(Error::refused(format!(
                "the borders of the sector miss each other: points {} and {} are apart by a slit",
                rim[k], rim[j as usize]
            )));
        }
    }
    Ok(())
}

/// Which points of a cage belong to each other under a mirror or a count-fold turn.
#[derive(Clone, Debug, PartialEq)]
pub struct Symmetry {
    /// The maps of the symmetry, the first the identity.
    maps: Vec<Matrix>,
    /// `images[k][i]` is the point where map k takes point i.
    images: Vec<Vec<u32>>,
    /// For a mirror its plane: the side of its z axis counts first.
    plane: Option<Frame>,
}

/// The points to which each map takes the points, refused where there is not exactly one.
fn partners(cage: &Cage, maps: &[Matrix], tolerance: f64) -> Result<Vec<Vec<u32>>> {
    if !(tolerance >= 0.0 && tolerance.is_finite()) {
        return Err(Error::refused("the tolerance of a symmetry is 0 or more"));
    }
    let index = Index::new(&cage.points);
    let images: Result<Vec<Vec<u32>>> = maps
        .iter()
        .enumerate()
        .map(|(k, map)| {
            let mut taken = vec![false; cage.points.len()];
            (0..cage.points.len())
                .map(|i| {
                    if k == 0 {
                        return Ok(i as u32);
                    }
                    let mut near = index.near(map.point(cage.points[i]), tolerance);
                    match (near.next(), near.next()) {
                        (Some(j), None) if !std::mem::replace(&mut taken[j as usize], true) => Ok(j),
                        (None, _) => {
                            Err(Error::refused(format!("point {i} has no partner: the cage is not symmetric")))
                        }
                        _ => Err(Error::refused(format!("point {i} has no single partner within the tolerance"))),
                    }
                })
                .collect()
        })
        .collect();
    images
}

/// A face as a cycle that begins with its smallest point.
fn cycle(corners: impl Iterator<Item = u32>) -> Vec<u32> {
    let mut face: Vec<u32> = corners.collect();
    let least = (0..face.len()).min_by_key(|i| face[*i]).unwrap_or(0);
    face.rotate_left(least);
    face
}

/// Refuses a cage whose faces do not follow its points.
fn faces_follow(cage: &Cage, images: &[Vec<u32>], mirrored: bool) -> Result<()> {
    let known: BTreeSet<Vec<u32>> = cage.faces.iter().map(|f| cycle(f.iter().copied())).collect();
    for image in images.iter().skip(1) {
        for (f, face) in cage.faces.iter().enumerate() {
            let there = face.iter().map(|p| image[*p as usize]);
            let there = if mirrored { cycle(there.rev()) } else { cycle(there) };
            if !known.contains(&there) {
                return Err(Error::refused(format!("face {f} has no partner: the cage is not symmetric")));
            }
        }
    }
    Ok(())
}

impl Symmetry {
    /// The mirror symmetry of a cage at the plane of a frame: every point has exactly one partner within `tolerance`
    /// millimetres of its mirror image (itself on the plane), and every face its mirrored face. Refused otherwise.
    pub fn find(cage: &Cage, plane: &Frame, tolerance: f64) -> Result<Symmetry> {
        cage.check()?;
        usable(plane)?;
        let maps = vec![Matrix::IDENTITY, mirror(plane)];
        let images = partners(cage, &maps, tolerance)?;
        faces_follow(cage, &images, true)?;
        Ok(Symmetry { maps, images, plane: Some(*plane) })
    }

    /// The `count`-fold turn symmetry of a cage around the z axis of a frame, as `find`.
    pub fn find_turned(cage: &Cage, axis: &Frame, count: u32, tolerance: f64) -> Result<Symmetry> {
        cage.check()?;
        usable(axis)?;
        if !(2..=MOST).contains(&count) {
            return Err(Error::refused("a turn symmetry has from 2 to 1000 sectors"));
        }
        let maps: Vec<Matrix> = (0..count).map(|k| turn(axis, TAU * f64::from(k) / f64::from(count))).collect();
        let images = partners(cage, &maps, tolerance)?;
        faces_follow(cage, &images, false)?;
        Ok(Symmetry { maps, images, plane: None })
    }

    /// The partners of a point, itself first: for a mirror the point and its image, for a turn the point after each
    /// part of a turn. Empty for a number that was not there.
    pub fn partners(&self, point: u32) -> Vec<u32> {
        self.images.iter().filter_map(|image| image.get(point as usize).copied()).collect()
    }

    /// The cage `before` with the chosen points moved by `change` (a place in millimetres to a new one; for a matrix
    /// `|p| matrix.point(p)`) and their partners moved the same way, mirrored or turned, so that the cage stays
    /// symmetric. A point on the mirror plane or the axis stays on it: it takes the mean of the ways that its partners
    /// would ask for. Where several partners are chosen, the one on the positive side of a mirror counts, for a turn the
    /// one with the smallest number. `before` has to have the points that the symmetry was found for.
    pub fn follow(&self, before: &Cage, points: &[u32], change: impl Fn(Vec3) -> Vec3) -> Result<Cage> {
        let chosen = chosen_points(before, points)?;
        if self.images[0].len() != before.points.len() {
            return Err(Error::refused("the symmetry was found for another cage"));
        }
        let mut order: Vec<u32> = chosen.iter().copied().collect();
        if let Some(plane) = self.plane {
            let side = |i: &u32| (before.points[*i as usize] - plane.origin).dot(plane.z) < -NEAR;
            order.sort_by_key(|i| (side(i), *i));
        }
        let mut result = before.clone();
        let mut done = vec![false; before.points.len()];
        for point in order {
            if done[point as usize] {
                continue;
            }
            let to = change(before.points[point as usize]);
            // The maps that keep the point where it is
            let still: Vec<Vec3> = (0..self.maps.len())
                .filter(|k| self.images[*k][point as usize] == point)
                .map(|k| self.maps[k].point(to))
                .collect();
            let mean = still.iter().fold(Vec3::ZERO, |s, p| s + (*p - to)) / still.len() as f64 + to;
            for (map, image) in self.maps.iter().zip(&self.images) {
                let other = image[point as usize];
                if !std::mem::replace(&mut done[other as usize], true) {
                    result.points[other as usize] = map.point(mean);
                }
            }
        }
        result.check()?;
        Ok(result)
    }
}

/// The cage made symmetric at the plane of a frame, with the side of its z axis as the truth: each point of the other
/// side goes to the mirror image of its partner, points within `tolerance` millimetres of the plane go onto it, and
/// creases and corners of the positive side are copied to the other. Partners have to lie within `tolerance` of the
/// mirror images already; faces and numbers stay.
pub fn symmetric(cage: &Cage, plane: &Frame, tolerance: f64) -> Result<Cage> {
    let found = Symmetry::find(cage, plane, tolerance)?;
    let mirror = found.maps[1];
    let image = &found.images[1];
    let height: Vec<f64> = cage.points.iter().map(|p| (*p - plane.origin).dot(plane.z)).collect();
    let mut result = cage.clone();
    for (i, &j) in image.iter().enumerate() {
        let p = cage.points[i];
        if i as u32 == j {
            result.points[i] = p - plane.z * height[i];
        } else if height[i] < height[j as usize] {
            result.points[i] = mirror.point(cage.points[j as usize]);
        }
    }
    // Whether a point or an edge lies on the other side
    let behind = |points: &[u32]| points.iter().map(|p| height[*p as usize]).sum::<f64>() < -NEAR;
    let there = |[a, b]: [u32; 2]| edge(image[a as usize], image[b as usize]);
    result.creases = BTreeMap::new();
    for (&e, &s) in &cage.creases {
        if !behind(&e) {
            result.creases.insert(e, s);
            result.creases.insert(there(e), s);
        }
        // One that lies across the plane or in it stays as it is
        if e == there(e) {
            result.creases.insert(e, s);
        }
    }
    result.corners = BTreeMap::new();
    for (&i, &s) in &cage.corners {
        if !behind(&[i]) {
            result.corners.insert(i, s);
            result.corners.insert(image[i as usize], s);
        }
    }
    result.check()?;
    Ok(result)
}
