// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the tests of the judged cases share: a cage out of the parameters of a case, and its body measured.
#![allow(dead_code)]

use crate::judged::{Case, Ours};
use crate::ours;
use body::{Body, Shapes};
use form::{Cage, Faces, Limits, edge, smooth_body};
use num::{Result, Vec3};
use std::collections::BTreeMap;

/// Sharp for ever, in the files of the judges.
const EVER: f64 = 100.0;

/// A sharpness of the files of the judges.
pub fn sharpness(number: f64) -> f64 {
    if number >= EVER { f64::INFINITY } else { number }
}

/// The cage in the parameters `points`, `faces`, `edges` and `corners`.
pub fn cage(case: &Case) -> Result<Cage> {
    let points = case.rows("points").iter().map(|p| Vec3::new(p[0], p[1], p[2])).collect();
    let faces = case.rows("faces").iter().map(|f| f.iter().map(|i| *i as u32).collect()).collect();
    let mut cage = Cage { points, faces, ..Cage::default() };
    for row in case.rows("edges") {
        if let [a, b, s] = row[..] {
            cage.creases.insert(edge(a as u32, b as u32), sharpness(s));
        }
    }
    for row in case.rows("corners") {
        if let [a, s] = row[..] {
            cage.corners.insert(a as u32, sharpness(s));
        }
    }
    cage.check()?;
    Ok(cage)
}

/// The smooth body of a cage, a face for each face of the cage with four corners, as the judges have it. Cages below 50 mm
/// are asked to be nearer to the true surface, by the same part of their size.
pub fn smoothed(cage: &Cage) -> Result<Ours> {
    smoothed_within(cage, Limits::default().distance)
}

/// The same no farther than `distance` from the true surface. Beside a round corner of a rim, where the surface turns
/// fast, the usual distance leaves some tenths of a degree inside a face, and the judges allow one tenth.
pub fn smoothed_within(cage: &Cage, distance: f64) -> Result<Ours> {
    let size = cage.points.iter().map(|p| (*p - cage.points[0]).length()).fold(0.0, f64::max);
    // The judges allow 0.1 degrees for a normal, the usual angle between two pieces is 0.3. Beyond 10 m from the origin the
    // rounding of the places turns the smallest pieces by more than that
    let far = cage.points.iter().any(|p| p.length() > 1e4);
    let angle = if far { Limits::default().angle } else { 0.05_f64.to_radians() };
    let limits = Limits { distance: distance.min(1e-5 * size), angle };
    let mut shapes = Shapes::default();
    let (body, _) = smooth_body(&mut shapes, cage, Faces::Each, &limits)?;
    // The triangles of every body lie within 0.002 mm, which is rough for a body of a millimetre
    let body = if size < 5.0 { divided(&shapes, &divided(&shapes, &body)) } else { body };
    let mut found = ours::body(&shapes, &body)?;
    if let Some((_, value)) = found.values.iter_mut().find(|(name, _)| name == "box") {
        *value = size_of(&shapes, &body);
    }
    Ok(found)
}

/// The box of the exact faces. That of `measure` is the box of the triangles, whose corners pass a round top by up to
/// 0.002 mm: here the triangles near each side are looked at in 45 places, put onto their surface.
fn size_of(shapes: &Shapes, body: &Body) -> Vec<f64> {
    let mesh = &body.mesh;
    let of = |p: Vec3| [p.x, p.y, p.z];
    let mut found =
        [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    let take = |found: &mut [f64; 6], p: Vec3| {
        for (i, x) in of(p).into_iter().enumerate() {
            found[i] = found[i].min(x);
            found[i + 3] = found[i + 3].max(x);
        }
    };
    mesh.triangles.iter().flatten().for_each(|i| take(&mut found, mesh.points[*i as usize]));
    let rough = found;
    for (t, surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        let [a, b, c] = t.map(|i| mesh.points[i as usize]);
        let near = [a, b, c]
            .into_iter()
            .any(|p| of(p).into_iter().enumerate().any(|(i, x)| x - rough[i] < 0.01 || rough[i + 3] - x < 0.01));
        if !near {
            continue;
        }
        let surface = &shapes.surfaces[*surface as usize];
        for i in 0..=8 {
            for j in 0..=8 - i {
                let p = a + (b - a) * (f64::from(i) / 8.0) + (c - a) * (f64::from(j) / 8.0);
                let foot = surface.nearest(p);
                take(&mut found, surface.point(foot.u, foot.v));
            }
        }
    }
    found.to_vec()
}

/// The same body with four triangles for each one, the new corners on the exact faces.
fn divided(shapes: &Shapes, body: &Body) -> Body {
    let mut new = body.clone();
    let mut middles: BTreeMap<[u32; 2], (u32, Vec<u32>)> = BTreeMap::new();
    new.mesh.triangles.clear();
    new.mesh.surfaces.clear();
    for (t, &surface) in body.mesh.triangles.iter().zip(&body.mesh.surfaces) {
        let half = [0, 1, 2].map(|i| {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            let entry = middles.entry(edge(a, b)).or_insert_with(|| {
                new.mesh.points.push((body.mesh.points[a as usize] + body.mesh.points[b as usize]) * 0.5);
                (new.mesh.points.len() as u32 - 1, Vec::new())
            });
            entry.1.push(surface);
            entry.0
        });
        for piece in [[t[0], half[0], half[2]], [half[0], t[1], half[1]], [half[2], half[1], t[2]], half] {
            new.mesh.triangles.push(piece);
            new.mesh.surfaces.push(surface);
        }
    }
    for (point, own) in middles.into_values() {
        // On an edge to and fro between its two faces
        for number in own.iter().cycle().take(if own.windows(2).all(|p| p[0] == p[1]) { 1 } else { 40 }) {
            let surface = &shapes.surfaces[*number as usize];
            let foot = surface.nearest(new.mesh.points[point as usize]);
            new.mesh.points[point as usize] = surface.point(foot.u, foot.v);
        }
    }
    new
}

pub fn vector(p: &[f64]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

/// A parameter of numbers of points or faces.
pub fn chosen(case: &Case, name: &str) -> Vec<u32> {
    case.list(name).into_iter().map(|i| i as u32).collect()
}

/// A parameter of edges, each by its two points. None where it is empty.
pub fn pairs(case: &Case, name: &str) -> Vec<[u32; 2]> {
    case.rows(name).iter().filter(|e| e.len() == 2).map(|e| [e[0] as u32, e[1] as u32]).collect()
}

/// Numbers of a case as the numbers of points or faces.
pub fn whole(numbers: &[f64]) -> Vec<u32> {
    numbers.iter().map(|x| *x as u32).collect()
}
