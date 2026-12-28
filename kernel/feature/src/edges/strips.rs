// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Gives a bent wall beside a straight edge facets that go from one end of the edge to the other.

use super::SAME;
use super::cut::Cut;
use super::path::Path;
use body::{Body, Mesh, Shapes, Topology};
use std::collections::BTreeMap;

/// The body with such facets on the walls beside the cuts, and its topology. `None` if there are no such walls. The
/// facets of a body that comes from a file can be cut across everywhere, so that no tool would lie on them.
///
/// A wall that is no simple strip, because it has a hole for example, stays as it is.
pub(crate) fn straightened(
    shapes: &Shapes,
    body: &Body,
    topology: &Topology,
    cuts: &[Cut],
) -> Option<(Body, Topology)> {
    let mut strips = BTreeMap::new();
    for cut in cuts.iter().filter(|cut| matches!(cut.site.path, Path::Line(_))) {
        for side in 0..2 {
            let face = cut.site.faces[side];
            if !cut.site.flat(shapes, topology, side) && !strips.contains_key(&face) {
                strips.insert(face, strip(&body.mesh, topology, face, &cut.site.path));
            }
        }
    }
    if strips.values().all(Option::is_none) {
        return None;
    }
    let mut mesh = Mesh { points: body.mesh.points.clone(), ..Mesh::default() };
    let mut topology = topology.clone();
    for (number, face) in topology.faces.iter_mut().enumerate() {
        let old = face.triangles.iter().map(|t| body.mesh.triangles[*t as usize]);
        let triangles = strips.remove(&(number as u32)).flatten().unwrap_or_else(|| old.collect());
        let first = mesh.triangles.len() as u32;
        face.triangles = (first..first + triangles.len() as u32).collect();
        mesh.surfaces.extend(vec![face.surface; triangles.len()]);
        mesh.triangles.extend(triangles);
    }
    Some((Body { mesh, solid: body.solid }, topology))
}

/// New triangles for a face between two lines along the path. The points on its border stay, those inside go.
fn strip(mesh: &Mesh, topology: &Topology, face: u32, path: &Path) -> Option<Vec<[u32; 3]>> {
    let ring = ring(mesh, topology, face)?;
    let place = |k: usize| path.place(mesh.points[ring[k % ring.len()] as usize]);
    let along = |k: usize| (place(k).1 - place(k + 1).1).length() < SAME;
    // Around the border: along the first line, over to the second one, back along it and over to the first one.
    let count = ring.len();
    let start = (0..count).find(|k| along(*k) && !along(k + count - 1))?;
    let mut turns = vec![start];
    for k in start..start + count {
        if along(k) != along(k + 1) {
            turns.push(k + 1);
        }
    }
    let [a, b, c, d, end] = turns[..] else { return None };
    let steps = c - b;
    if end != a + count || end - d != steps {
        return None;
    }
    let up = (place(b).0 - place(a).0).signum();
    // Across from place `k` between the lines lies this one.
    let across = |k: usize| end - (k - b);
    let level = |k: usize| {
        let ((low, one), (high, other)) = (place(across(k)), place(k));
        (one - other).length() < SAME && (high - low) * up > SAME
    };
    if !(b..=c).all(level) {
        return None;
    }
    let point = |k: usize| ring[k % count];
    let mut triangles = Vec::new();
    for k in b..c {
        let first: Vec<usize> = if k == b { (a..=b).collect() } else { vec![across(k), k] };
        let second: Vec<usize> = if k + 1 == c { (c..=d).collect() } else { vec![k + 1, across(k + 1)] };
        for (line, tip) in [(&first, second[0]), (&second, first[0])] {
            triangles.extend(line.windows(2).map(|ends| [point(ends[0]), point(ends[1]), point(tip)]));
        }
    }
    Some(triangles)
}

/// The points around a face with a single border.
fn ring(mesh: &Mesh, topology: &Topology, face: u32) -> Option<Vec<u32>> {
    let mut sides = BTreeMap::new();
    for triangle in &topology.faces[face as usize].triangles {
        let t = mesh.triangles[*triangle as usize];
        for k in 0..3 {
            let (from, to) = (t[k], t[(k + 1) % 3]);
            // The two directions of an inner side leave nothing.
            if sides.remove(&(to, from)).is_none() {
                sides.insert((from, to), ());
            }
        }
    }
    let next: BTreeMap<u32, u32> = sides.keys().copied().collect();
    let first = *next.keys().next()?;
    let mut ring = vec![first];
    let mut at = *next.get(&first)?;
    while at != first && ring.len() < next.len() {
        ring.push(at);
        at = *next.get(&at)?;
    }
    (at == first && ring.len() == sides.len()).then_some(ring)
}
