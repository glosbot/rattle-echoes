// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A body from its faces.

use crate::checks::finite;
use crate::outline::SAME;
use area2d::triangulate;
use body::{Body, Mesh, Shapes};
use geom::{Frame, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::collections::BTreeSet;

/// A body from flat faces, each given by the corners of its borders: the outer one counter-clockwise seen from outside,
/// then its holes in either direction, all in millimetres. Corners closer together than 1e-6 mm become one, and faces
/// in one plane that touch become one face. It is a solid when no side stays open, otherwise a surface body.
///
/// Refused: a corner more than 1e-6 mm beside the plane of its face, borders that cross, a face without area, a side
/// with more than two faces, faces that look inwards.
pub fn sew(shapes: &mut Shapes, faces: &[Vec<Vec<Vec3>>]) -> Result<Body> {
    let corners: Vec<Vec3> = faces.iter().flatten().flatten().copied().collect();
    if corners.is_empty() || !corners.iter().all(|p| finite(*p)) {
        return Err(Error::refused("sew: there are no faces, or a corner is not a number"));
    }
    let (points, mut numbers) = joined(&corners);
    let mut mesh = Mesh { points, ..Mesh::default() };
    for (i, face) in faces.iter().enumerate() {
        let mut loops = Vec::new();
        for border in face {
            let rest = numbers.split_off(border.len());
            let mut own = std::mem::replace(&mut numbers, rest);
            own.dedup();
            if own.len() > 1 && own[0] == own[own.len() - 1] {
                own.pop();
            }
            loops.push(own);
        }
        let (frame, triangles) =
            filled(&mesh.points, &loops).map_err(|e| Error { text: format!("sew: face {i}: {e}"), ..e })?;
        let surface = shapes.number(Surface::Plane { frame });
        mesh.surfaces.extend(triangles.iter().map(|_| surface));
        mesh.triangles.extend(triangles);
    }

    let mut edges = BTreeSet::new();
    for t in &mesh.triangles {
        for k in 0..3 {
            let edge = (t[k], t[(k + 1) % 3]);
            if !edges.insert(edge) {
                let [a, b] = [edge.0, edge.1].map(|p| mesh.points[p as usize]);
                return Err(Error::refused(format!(
                    "sew: two faces have the same side, or a third face, at the edge from {a:?} to {b:?}"
                )));
            }
        }
    }
    let solid = edges.iter().all(|(a, b)| edges.contains(&(*b, *a)));
    if solid {
        mesh.check().map_err(|why| Error::broken(format!("sew: {why}")))?;
        let first = mesh.points[0];
        let six = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|p| mesh.points[p as usize] - first);
            a.dot(b.cross(c))
        };
        if mesh.triangles.iter().map(six).sum::<f64>() <= 0.0 {
            return Err(Error::refused("sew: the faces look inwards"));
        }
    }
    Ok(Body { mesh, solid })
}

/// The corners without repetitions, and the new number of each one. The first of several in one place counts.
fn joined(corners: &[Vec3]) -> (Vec<Vec3>, Vec<u32>) {
    let mut order: Vec<usize> = (0..corners.len()).collect();
    order.sort_by(|a, b| corners[*a].x.total_cmp(&corners[*b].x));
    let mut first: Vec<usize> = (0..corners.len()).collect();
    for (at, &i) in order.iter().enumerate() {
        for &j in order[..at].iter().rev().take_while(|j| corners[i].x - corners[**j].x < SAME) {
            if (corners[i] - corners[j]).length() < SAME {
                let (a, b) = (root(&first, i), root(&first, j));
                first[a.max(b)] = a.min(b);
            }
        }
    }
    let (mut points, mut numbers) = (Vec::new(), Vec::<u32>::new());
    for (i, corner) in corners.iter().enumerate() {
        let first = root(&first, i);
        if first == i {
            points.push(*corner);
            numbers.push(points.len() as u32 - 1);
        } else {
            numbers.push(numbers[first]);
        }
    }
    (points, numbers)
}

fn root(first: &[usize], mut i: usize) -> usize {
    while first[i] != i {
        i = first[i];
    }
    i
}

/// The plane of a face and its triangles.
fn filled(points: &[Vec3], loops: &[Vec<u32>]) -> Result<(Frame, Vec<[u32; 3]>)> {
    let at = |i: u32| points[i as usize];
    let Some(outer) = loops.first().filter(|_| loops.iter().all(|own| own.len() > 2)) else {
        return Err(Error::refused("a border has fewer than three corners in different places"));
    };
    let start = at(outer[0]);
    let normal = outer.windows(2).fold(Vec3::ZERO, |sum, pair| sum + (at(pair[0]) - start).cross(at(pair[1]) - start));
    let size = outer.iter().map(|i| (at(*i) - start).length()).fold(0.0, f64::max);
    let frame = Frame::around(start, normal).filter(|_| normal.length() > size * SAME);
    let frame = frame.ok_or_else(|| Error::refused("it has no area"))?;
    let (mut flat, mut numbers, mut borders) = (Vec::new(), Vec::new(), Vec::new());
    for (k, own) in loops.iter().enumerate() {
        let from = flat.len() as u32;
        for i in own {
            let p = frame.local(at(*i));
            if p.z.abs() > SAME {
                return Err(Error::refused(format!("a corner lies {} mm beside its plane", p.z)));
            }
            flat.push(Vec2::new(p.x, p.y));
            numbers.push(*i);
        }
        let mut border: Vec<u32> = (from..flat.len() as u32).collect();
        let place = |i: u32| flat[i as usize] - flat[from as usize];
        let area: f64 = border.windows(2).map(|pair| place(pair[0]).cross(place(pair[1]))).sum();
        if (area > 0.0) != (k == 0) {
            border.reverse();
        }
        borders.push(border);
    }
    let filled = triangulate(&flat, &borders)?;
    if filled.fault > SAME {
        return Err(Error::refused(format!("its borders cross by {} mm", filled.fault)));
    }
    Ok((frame, filled.triangles.iter().map(|t| t.map(|i| numbers[i as usize])).collect()))
}
