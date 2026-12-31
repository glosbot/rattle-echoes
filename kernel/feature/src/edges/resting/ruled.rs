// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Gives round faces a line of points through places where contact lines end: where a ball at rest touches them, or
//! where another face cuts across them. The facets of a face lie up to 0.002 mm beside it, but their lines lie on it. So
//! all tools that end there end in one exact place.

use super::centre::Skins;
use body::{Body, Mesh, Shapes, Topology};
use geom::{Curve, Surface};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// A place where a line of contact ends on a face.
#[derive(Clone, Copy, Debug)]
pub(crate) struct End {
    pub face: u32,
    /// The face that cuts across there, if it is not a ball that rests.
    pub across: Option<u32>,
    pub place: Vec3,
}

/// The body with a line through each of these places, and its topology with the same numbers. `None` if none of the
/// faces is round, or if they have these lines already.
pub(crate) fn ruled(
    shapes: &Shapes,
    body: &Body,
    topology: &Topology,
    ends: &[End],
) -> Result<Option<(Body, Topology)>> {
    let mut found: Option<(Body, Topology)> = None;
    for End { face, across, place } in ends {
        let surface = &shapes.surfaces[topology.faces[*face as usize].surface as usize];
        let frame = match surface {
            Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } | Surface::Torus { frame, .. } => frame,
            _ => continue,
        };
        let way = *place - frame.origin;
        let way = (way - frame.z * way.dot(frame.z)).unit();
        let way = way.ok_or_else(|| Error::broken("a rounding touches a round face on its axis"))?;
        let cut = Cut { origin: frame.origin, across: frame.z.cross(way), way };
        if let Some(across) = across {
            let (body, topology) = found.as_ref().map_or((body, topology), |(body, topology)| (body, topology));
            found = Some((settled(shapes, body, topology, [*face, *across]), topology.clone()));
        }
        let (body, topology) = found.as_ref().map_or((body, topology), |(body, topology)| (body, topology));
        if let Some(next) = cut.divide(shapes, body, topology, *face) {
            found = Some(next);
        }
    }
    Ok(found)
}

/// The body with the points that two faces have in common on their exact curve. A cut through the facets of a round face
/// leaves them up to 0.002 mm beside it, and a new point that lies on the curve would stand right beside such a one.
fn settled(shapes: &Shapes, body: &Body, topology: &Topology, pair: [u32; 2]) -> Body {
    // Facets lie up to 0.002 mm beside a face, and a border at a flat angle further.
    const BESIDE: f64 = 0.01;
    let of = |face: u32| -> BTreeSet<u32> {
        let triangles = &topology.faces[face as usize].triangles;
        triangles.iter().flat_map(|t| body.mesh.triangles[*t as usize]).collect()
    };
    let own = of(pair[0]);
    let mut common: BTreeSet<u32> = own.intersection(&of(pair[1])).copied().collect();
    // A straight edge that ends there moves as a whole. With one end on the facets it would be askew.
    for edge in topology.edges.iter().filter(|edge| edge.faces.contains(&pair[0])) {
        let (Curve::Line { origin, direction }, Some(other)) =
            (&edge.curve.curve, edge.faces.iter().find(|face| **face != pair[0]))
        else {
            continue;
        };
        let beside = |p: Vec3| (p - *origin).cross(*direction).length() < BESIDE;
        for point in own.intersection(&of(*other)).copied() {
            if beside(body.mesh.points[point as usize]) {
                common.insert(point);
            }
        }
    }
    let mut faces: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (number, face) in topology.faces.iter().enumerate() {
        for point in face.triangles.iter().flat_map(|t| body.mesh.triangles[*t as usize]) {
            if common.contains(&point) {
                let known = faces.entry(point).or_default();
                if known.last() != Some(&(number as u32)) {
                    known.push(number as u32);
                }
            }
        }
    }
    let mut result = body.clone();
    for (point, faces) in faces {
        let point = &mut result.mesh.points[point as usize];
        *point = exact(shapes, topology, *point, &faces, None);
    }
    result
}

/// The place on all of these faces, and on a plane that is given by its normal and a point, next to a place that lies
/// beside them by less than a facet.
fn exact(shapes: &Shapes, topology: &Topology, near: Vec3, faces: &[u32], plane: Option<(Vec3, Vec3)>) -> Vec3 {
    const TRIES: u32 = 200;
    let skins = Skins::new(shapes, topology, faces);
    let mut p = near;
    for _ in 0..TRIES {
        let mut rest = 0.0f64;
        for k in 0..faces.len() {
            let seen = skins.foot(k, p);
            rest = rest.max((seen - p).length());
            p = seen;
        }
        if let Some((normal, origin)) = plane {
            p = p - normal * (p - origin).dot(normal);
        }
        if rest < 1e-13 {
            break;
        }
    }
    if (p - near).length() < 0.01 { p } else { near }
}

/// Half a plane that begins in the axis of a round face.
struct Cut {
    origin: Vec3,
    /// Square to the plane.
    across: Vec3,
    /// From the axis into it.
    way: Vec3,
}

impl Cut {
    fn off(&self, p: Vec3) -> f64 {
        (p - self.origin).dot(self.across)
    }

    /// Divides the triangles of a face along it, and those beside them.
    fn divide(&self, shapes: &Shapes, body: &Body, topology: &Topology, face: u32) -> Option<(Body, Topology)> {
        const NEAR: f64 = 1e-8;
        let mesh = &body.mesh;
        let mut face_of = vec![0u32; mesh.triangles.len()];
        for (number, face) in topology.faces.iter().enumerate() {
            face.triangles.iter().for_each(|t| face_of[*t as usize] = number as u32);
        }
        let side = |a: u32, b: u32| if a < b { (a, b) } else { (b, a) };
        let mut beside: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
        for t in &topology.faces[face as usize].triangles {
            let corners = mesh.triangles[*t as usize];
            for k in 0..3 {
                beside.entry(side(corners[k], corners[(k + 1) % 3])).or_default();
            }
        }
        for (number, t) in mesh.triangles.iter().enumerate() {
            for k in 0..3 {
                if let Some(faces) = beside.get_mut(&side(t[k], t[(k + 1) % 3])) {
                    faces.push(face_of[number]);
                }
            }
        }
        let mut points = mesh.points.clone();
        let mut new: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        for ((a, b), faces) in &beside {
            let (p, q) = (mesh.points[*a as usize], mesh.points[*b as usize]);
            let (one, other) = (self.off(p), self.off(q));
            if one.abs() < NEAR || other.abs() < NEAR || one * other > 0.0 {
                continue;
            }
            let crossing = p + (q - p) * (one / (one - other));
            if (crossing - self.origin).dot(self.way) <= 0.0 {
                continue;
            }
            let other = faces.iter().copied().find(|other| *other != face);
            new.insert((*a, *b), points.len() as u32);
            let faces: Vec<u32> = std::iter::once(face).chain(other).collect();
            points.push(exact(shapes, topology, crossing, &faces, Some((self.across, self.origin))));
        }
        if new.is_empty() {
            return None;
        }
        let mut result = Mesh { points, ..Mesh::default() };
        let mut topology = topology.clone();
        let mut own: Vec<Vec<u32>> = vec![Vec::new(); topology.faces.len()];
        for (number, t) in mesh.triangles.iter().enumerate() {
            let marks = [0, 1, 2].map(|k| new.get(&side(t[k], t[(k + 1) % 3])).copied());
            for triangle in divided(*t, marks) {
                own[face_of[number] as usize].push(result.triangles.len() as u32);
                result.triangles.push(triangle);
                result.surfaces.push(mesh.surfaces[number]);
            }
        }
        for (face, triangles) in topology.faces.iter_mut().zip(own) {
            face.triangles = triangles;
        }
        Some((Body { mesh: result, solid: body.solid }, topology))
    }
}

/// The parts of a triangle with a new point on some of its sides.
fn divided(t: [u32; 3], marks: [Option<u32>; 3]) -> Vec<[u32; 3]> {
    let count = marks.iter().flatten().count();
    match count {
        0 => vec![t],
        3 => {
            let [ab, bc, ca] = marks.map(|mark| mark.unwrap_or(t[0]));
            vec![[t[0], ab, ca], [ab, t[1], bc], [ca, bc, t[2]], [ab, bc, ca]]
        }
        _ => {
            // Turned so that the last side has no point, and with two of them the first two have
            let first = (0..3).find(|k| marks[*k].is_some() && marks[(k + 2) % 3].is_none()).unwrap_or(0);
            let [a, b, c] = [0, 1, 2].map(|k| t[(first + k) % 3]);
            let one = marks[first].unwrap_or(a);
            match marks[(first + 1) % 3] {
                Some(two) => vec![[one, b, two], [a, one, two], [a, two, c]],
                None => vec![[a, one, c], [one, b, c]],
            }
        }
    }
}
