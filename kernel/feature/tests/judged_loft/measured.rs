// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the judges measure of a body with free faces.

use crate::judged::Ours;
use crate::ours;
use body::measure::inertia;
use body::{Body, Edge, Mesh, Shapes, measure, topology};
use geom::Surface;
use num::{Result, Vec3};
use std::collections::HashMap;
use std::f64::consts::PI;

/// Bodies with more triangles are divided once and not twice for the moments of inertia, as in `ours`.
const MANY: usize = 20_000;

/// Everything about a body that the judges measure. `ours::body` goes wrong in the moments of inertia where two faces
/// meet in an edge at whose end they have one tangent plane, as twisted sides do: to put the middle of a facet's side
/// onto both, it divides by the square of the sine between them. Here such a point lies on both faces already, and only
/// one that lies on a single face is moved.
pub fn measured(shapes: &Shapes, body: &Body) -> Result<Ours> {
    let is_flat = |surface: &u32| matches!(shapes.surfaces[*surface as usize], Surface::Plane { .. });
    let flat = body.mesh.surfaces.iter().all(is_flat);
    // As a sheet it is asked for everything but what is measured here
    let mut ours = ours::body(shapes, &Body { mesh: body.mesh.clone(), solid: flat })?;
    let joints = joints(shapes, body)?;
    ours.counts.iter_mut().filter(|count| count.0 == "edges").for_each(|count| count.1 -= joints);
    if flat {
        return Ok(ours);
    }
    let size = measure(shapes, body)?;
    let centre = vec![size.centre.x, size.centre.y, size.centre.z];
    ours.values.iter_mut().filter(|value| value.0 == "centre").for_each(|value| value.1.clone_from(&centre));
    ours.values.push(("volume".into(), vec![size.volume]));
    ours.values.push(("inertia".into(), moments(shapes, body)?));
    let shells = shells(&body.mesh);
    let bodies = shells.iter().filter(|content| **content > 0.0).count();
    ours.counts.extend([("bodies".into(), bodies), ("cavities".into(), shells.len() - bodies)]);
    Ok(ours)
}

/// Facets, those divided once and those divided twice, and where their values go on to.
fn moments(shapes: &Shapes, body: &Body) -> Result<Vec<f64>> {
    let of = |mesh: &Mesh| -> Result<Vec<f64>> {
        let i = inertia(&Body { mesh: mesh.clone(), solid: true })?;
        Ok(vec![i.xx, i.yy, i.zz, i.xy, i.yz, i.zx])
    };
    let better =
        |a: &[f64], b: &[f64], n: f64| -> Vec<f64> { a.iter().zip(b).map(|(a, b)| (n * b - a) / (n - 1.0)).collect() };
    let one = divided(shapes, &body.mesh);
    let rough = better(&of(&body.mesh)?, &of(&one)?, 4.0);
    if body.mesh.triangles.len() > MANY {
        return Ok(rough);
    }
    Ok(better(&rough, &better(&of(&one)?, &of(&divided(shapes, &one))?, 4.0), 16.0))
}

/// The content of each closed skin of a mesh, below 0 around a cavity.
fn shells(mesh: &Mesh) -> Vec<f64> {
    let mut group: Vec<usize> = (0..mesh.points.len()).collect();
    let top = |group: &mut Vec<usize>, mut i: usize| {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    };
    for &[a, b, c] in &mesh.triangles {
        let one = top(&mut group, a as usize);
        for other in [b, c] {
            let two = top(&mut group, other as usize);
            group[two] = one;
        }
    }
    let mut contents: HashMap<usize, f64> = HashMap::new();
    let origin = mesh.points[0];
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|i| mesh.points[i as usize] - origin);
        *contents.entry(top(&mut group, triangle[0] as usize)).or_default() += a.cross(b).dot(c) / 6.0;
    }
    contents.into_values().collect()
}

/// The judge counts sharp pieces between the same two faces once when they meet at a corner where no other sharp edge
/// ends (`joints` in `judges/occt.py`), and `ours::body` counts each piece. This is how many there are too many.
fn joints(shapes: &Shapes, body: &Body) -> Result<usize> {
    let parts = topology(shapes, body)?;
    let is_sharp = |edge: &&Edge| {
        let middle = edge.curve.curve.point((edge.curve.start + edge.curve.end) / 2.0);
        let normals: Vec<Option<Vec3>> = edge
            .faces
            .iter()
            .map(|&face| {
                let face = &parts.faces[face as usize];
                let surface = &shapes.surfaces[face.surface as usize];
                let foot = surface.nearest(middle);
                surface.normal(foot.u, foot.v).map(|n| if face.reversed { -n } else { n })
            })
            .collect();
        match normals[..] {
            [Some(a), Some(b)] => a.cross(b).length().atan2(a.dot(b)) >= PI / 180.0,
            _ => true,
        }
    };
    let sharp: Vec<&Edge> = parts.edges.iter().filter(is_sharp).collect();
    let mut at: HashMap<u32, Vec<usize>> = HashMap::new();
    for (number, edge) in sharp.iter().enumerate() {
        edge.corners.iter().flatten().for_each(|&corner| at.entry(corner).or_default().push(number));
    }
    let pair = |i: usize| {
        let mut faces = sharp[i].faces.clone();
        faces.sort_unstable();
        faces
    };
    let (mut group, mut links): (Vec<usize>, usize) = ((0..sharp.len()).collect(), 0);
    for ends in at.values() {
        let &[a, b] = &ends[..] else { continue };
        if pair(a).len() == 2 && pair(a) == pair(b) && group[a] != group[b] {
            let (from, to) = (group[a], group[b]);
            group.iter_mut().filter(|g| **g == from).for_each(|g| *g = to);
            links += 1;
        }
    }
    Ok(links)
}

/// Every triangle in four, with the new points on the exact surfaces.
fn divided(shapes: &Shapes, mesh: &Mesh) -> Mesh {
    let mut sides: HashMap<(u32, u32), [u32; 2]> = HashMap::new();
    let side = |t: &[u32; 3], i: usize| (t[i].min(t[(i + 1) % 3]), t[i].max(t[(i + 1) % 3]));
    for (triangle, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        for i in 0..3 {
            sides.entry(side(triangle, i)).and_modify(|s| s[1] = surface).or_insert([surface; 2]);
        }
    }
    let finders: Vec<_> = shapes
        .surfaces
        .iter()
        .map(|surface| if let Surface::Spline(spline) = surface { Some(spline.finder()) } else { None })
        .collect();
    let foot = |number: u32, point: Vec3| {
        let surface = &shapes.surfaces[number as usize];
        let foot =
            finders[number as usize].as_ref().map_or_else(|| surface.nearest(point), |finder| finder.nearest(point));
        surface.point(foot.u, foot.v)
    };
    let mut result = Mesh { points: mesh.points.clone(), ..Mesh::default() };
    let mut middles: HashMap<(u32, u32), u32> = HashMap::new();
    for (triangle, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        let [x, y, z] = [0, 1, 2].map(|i| {
            let key = side(triangle, i);
            *middles.entry(key).or_insert_with(|| {
                let middle = (result.points[key.0 as usize] + result.points[key.1 as usize]) * 0.5;
                result.points.push(onto(sides[&key], middle, &foot));
                result.points.len() as u32 - 1
            })
        });
        let [a, b, c] = *triangle;
        result.triangles.extend([[a, x, z], [x, b, y], [z, y, c], [x, y, z]]);
        result.surfaces.extend([surface; 4]);
    }
    result
}

/// The nearest place on one surface, or on the edge of two: from the one to the other until both hold the point.
fn onto([one, two]: [u32; 2], point: Vec3, foot: &dyn Fn(u32, Vec3) -> Vec3) -> Vec3 {
    let mut point = foot(one, point);
    if one == two {
        return point;
    }
    for _ in 0..50 {
        let from = point;
        point = foot(one, foot(two, point));
        if (point - from).length() < 1e-10 {
            break;
        }
    }
    point
}
