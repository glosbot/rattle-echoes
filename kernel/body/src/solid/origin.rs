// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which face of a result came from which face of the bodies it was made of.

use crate::measure::Patch;
use crate::{Body, Mesh, Shapes, Topology, topology};
use geom::DISTANCE;
use num::{Error, Result, Vec3};

/// A face of one of the bodies: the number of the body in the list, and that of the face in its `Topology::faces`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Source {
    /// In the list of the bodies.
    pub body: u32,
    /// In the list of its faces.
    pub face: u32,
}

/// What became of the faces of the bodies in an operation, see `origins`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Origins {
    /// For each face of the result the faces that cover it, in rising order. Several, where faces in one surface became
    /// one or lay on each other.
    pub sources: Vec<Vec<Source>>,
    /// For each body and each of its faces the faces of the result that are left of it. None: the face is gone. Several:
    /// it was divided.
    pub left: Vec<Vec<Vec<u32>>>,
    /// For each body and each of its faces: it came through whole, with no other face joined to it.
    pub unchanged: Vec<Vec<bool>>,
    /// The edges of the result in which faces of different bodies cross, as numbers in its `Topology::edges`.
    pub crossings: Vec<u32>,
}

/// Compares the result of a join, a cut or a common part with the bodies it was made of. All of them count on the same
/// `shapes`. It is refused when a face of the result lies on no face of the bodies: then it was made of others.
///
/// The numbers of the faces are those that `topology` gives for the same body, now and in every later run.
pub fn origins(shapes: &Shapes, bodies: &[&Body], result: &Body) -> Result<Origins> {
    let made = topology(shapes, result)?;
    let given: Vec<Topology> = bodies.iter().map(|body| topology(shapes, body)).collect::<Result<_>>()?;
    let bodies: Vec<(&Body, &Topology)> = bodies.iter().copied().zip(&given).collect();
    let all = traced(shapes, &bodies, (result, &made))?;
    if let Some(face) = all.sources.iter().position(Vec::is_empty) {
        return Err(Error::refused(format!("origins: face {face} of the result lies on no face of these bodies")));
    }
    Ok(all)
}

/// As `origins`, for any step that makes one body out of others, also one that makes faces of its own: a rounding, a
/// shell. Such a face has no `sources`. Each body comes with its `topology`.
pub fn traced(shapes: &Shapes, bodies: &[(&Body, &Topology)], result: (&Body, &Topology)) -> Result<Origins> {
    let (result, made) = result;
    let given: Vec<&Topology> = bodies.iter().map(|(_, own)| *own).collect();
    let mut all = Origins {
        sources: vec![Vec::new(); made.faces.len()],
        left: given.iter().map(|own| vec![Vec::new(); own.faces.len()]).collect(),
        unchanged: given.iter().map(|own| vec![false; own.faces.len()]).collect(),
        crossings: Vec::new(),
    };
    let places: Vec<Vec<Vec3>> = made.faces.iter().map(|face| inner_points(&result.mesh, &face.triangles)).collect();
    for (i, (body, own)) in bodies.iter().enumerate() {
        for (k, face) in own.faces.iter().enumerate() {
            let patch = Patch::new(shapes, &body.mesh, own, k)?;
            let (low, high) = around(&body.mesh, &face.triangles);
            for (j, _) in made.faces.iter().enumerate().filter(|(_, other)| other.surface == face.surface) {
                // Most faces on one surface are far apart, as with copies in a row: the box tells it at once
                let near = |p: &&Vec3| {
                    p.x > low.x && p.y > low.y && p.z > low.z && p.x < high.x && p.y < high.y && p.z < high.z
                };
                if places[j].iter().filter(near).any(|p| {
                    let foot = patch.surface().nearest(*p);
                    patch.has(foot.u, foot.v)
                }) {
                    all.sources[j].push(Source { body: i as u32, face: k as u32 });
                    all.left[i][k].push(j as u32);
                }
            }
        }
    }
    for (i, own) in given.iter().enumerate() {
        for (k, face) in own.faces.iter().enumerate() {
            if let [only] = all.left[i][k][..] {
                let other = &made.faces[only as usize];
                // As exact as `topology` says an area is.
                all.unchanged[i][k] = (face.area - other.area).abs() <= 1e-6 * face.area
                    && (face.centre - other.centre).length() <= 1e-6 * face.area.sqrt().max(1.0)
                    && face.loops.len() == other.loops.len();
            }
        }
    }
    let of_one = |a: u32, b: u32| {
        let [a, b] = [a, b].map(|face| &all.sources[face as usize]);
        a.iter().any(|one| b.iter().any(|other| one.body == other.body))
    };
    let crossed = made.edges.iter().enumerate();
    all.crossings = crossed
        .filter_map(|(k, edge)| match edge.faces[..] {
            [a, b] if !of_one(a, b) => Some(k as u32),
            _ => None,
        })
        .collect();
    Ok(all)
}

/// The box around these triangles, wider by more than triangles lie beside their surface.
fn around(mesh: &Mesh, triangles: &[u32]) -> (Vec3, Vec3) {
    let mut low = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut high = -low;
    for p in triangles.iter().flat_map(|t| mesh.triangles[*t as usize]).map(|corner| mesh.points[corner as usize]) {
        low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
        high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
    }
    let more = Vec3::new(1.0, 1.0, 1.0) * (10.0 * DISTANCE);
    (low - more, high + more)
}

/// The middles of the triangles that are wide enough to tell a face from its neighbour, or that of the largest one.
fn inner_points(mesh: &Mesh, triangles: &[u32]) -> Vec<Vec3> {
    let mut points = Vec::new();
    let mut largest = (-1.0, Vec3::ZERO);
    for &t in triangles {
        let [a, b, c] = mesh.triangles[t as usize].map(|corner| mesh.points[corner as usize]);
        let twice = (b - a).cross(c - a).length();
        let longest = (b - a).length().max((c - b).length()).max((a - c).length());
        let middle = (a + b + c) / 3.0;
        if twice > largest.0 {
            largest = (twice, middle);
        }
        // The middle is a third of the height from the sides; a border counts up to 1e-6 mm on both sides of it.
        if twice > longest * 12.0 * super::TOLERANCE {
            points.push(middle);
        }
    }
    if points.is_empty() {
        points.push(largest.1);
    }
    points
}
