// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A rounding between two groups of faces, whatever lies between them.

use super::rule::{Rule, edges_by_rule};
use super::skin::Skin;
use super::{missing, on_face};
use crate::fillet::{Radius, Rounding, fillet};
use body::{Body, Shapes, Topology, topology};
use geom::Surface;
use num::{Error, Fault, Result, Vec3};
use std::collections::BTreeSet;

/// A ball of this radius rolls between two groups of faces, which need not touch, and leaves a round face that touches both.
/// What lies between them goes away under it: a bevel, a step, a groove, an old rounding or several of them.
///
/// The faces of both groups go on until they meet, and the ball rolls there as [`fillet`] lets it. So an outer edge that a
/// bevel has taken away becomes the rounding that the sharp edge would have, and an inner one is filled. Where the bevel is
/// wider than the rounding would take, the rounding adds material in front of it, up to the bevel whose borders the ball
/// just touches. Faces that touch already are rounded along their common edges.
///
/// Refused: a group without a face, a face in both groups, a radius of 0, a ball that does not touch both groups on the
/// faces that are there, or not everywhere between them. Missing: groups that do not meet when what lies between them is
/// gone, as two pins on a plate, and everything that [`fillet`] misses. Between two parallel faces [`full_round`] is the
/// right operation.
///
/// [`full_round`]: super::full_round
pub fn round_between(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    one: &[u32],
    other: &[u32],
    radius: f64,
) -> Result<Body> {
    // Checks the names as well
    let direct = edges_by_rule(shapes, topology, &Rule::Between(one, other))?;
    if !(radius.is_finite() && radius > 0.0) {
        return Err(Error::argument("the radius of a rounding is a number above 0"));
    }
    if !body.solid {
        return Err(missing("a rounding between the faces of a surface body"));
    }
    let skin = Skin::new(body, topology);
    let mut contacts = 0;
    let mut gone = BTreeSet::new();
    let mut free = false;
    for side in [-1.0, 1.0] {
        for contact in skin.contacts(shapes, [one, other], radius, side) {
            contacts += 1;
            if let Some(faces) = skin.between(&contact, one, other) {
                free = true;
                gone.extend(faces);
            }
        }
    }
    if contacts == 0 {
        let flat = |faces: &[u32]| match &shapes.surfaces[topology.faces[faces[0] as usize].surface as usize] {
            Surface::Plane { frame } => Some(frame.z),
            _ => None,
        };
        let parallel = matches!((flat(one), flat(other)), (Some(a), Some(b)) if a.cross(b).length() < 1e-9);
        let hint = if parallel { "; between parallel faces a full round fits" } else { "" };
        return Err(Error::refused(format!(
            "a ball with the radius {radius} does not touch both groups of faces at once{hint}"
        )));
    }
    if !free {
        return Err(missing("a rounding between faces with something else than edges of the corner between them"));
    }
    let faces: Vec<u32> = gone.iter().copied().collect();
    // A trial that fails leaves nothing behind in the table
    let mut table = shapes.clone();
    let (sharp, edges) = if faces.is_empty() {
        (body.clone(), direct)
    } else {
        let sharp = crate::faces::delete_face(&mut table, body, topology, &faces).map_err(|why| Error {
            fault: Fault::Missing,
            text: format!("a rounding between faces that do not meet without what lies between them ({})", why.text),
            ..why
        })?;
        let after = self::topology(&table, &sharp)?;
        let groups = [one, other].map(|group| again(&table, [body, &sharp], [topology, &after], group));
        if groups.iter().any(Vec::is_empty) {
            return Err(Error::refused("a group of faces is gone without what lies between them"));
        }
        let edges = edges_by_rule(&table, &after, &Rule::Between(&groups[0], &groups[1]))?;
        (sharp, edges)
    };
    if edges.is_empty() {
        return Err(missing("a rounding between faces that do not meet when what lies between them is gone"));
    }
    let after = self::topology(&table, &sharp)?;
    let rounding = Rounding { edges, radius: Radius::Constant(radius), smooth: false };
    let made = fillet(&mut table, &sharp, &after, &[rounding], true)?;
    stays_on(&table, body, topology, [one, other], &made, &after)?;
    *shapes = table;
    Ok(made)
}

/// The faces of the second body that are what is left of these faces of the first one.
fn again(shapes: &Shapes, bodies: [&Body; 2], topologies: [&Topology; 2], group: &[u32]) -> Vec<u32> {
    let [body, after] = bodies;
    let mut found = BTreeSet::new();
    for old in group.iter().map(|face| &topologies[0].faces[*face as usize]) {
        let surface = &shapes.surfaces[old.surface as usize];
        let centre = |t: &u32| {
            let [a, b, c] = body.mesh.triangles[*t as usize].map(|i| body.mesh.points[i as usize]);
            ((a + b + c) * (1.0 / 3.0), (b - a).cross(c - a).length())
        };
        let mut places: Vec<(Vec3, f64)> = old.triangles.iter().map(centre).collect();
        places.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (number, face) in (0..).zip(&topologies[1].faces) {
            let same = face.surface == old.surface || shapes.surfaces[face.surface as usize].same(surface).is_some();
            if same && places.iter().take(8).any(|(p, _)| on_face(after, topologies[1], number, *p)) {
                found.insert(number);
            }
        }
    }
    found.into_iter().collect()
}

/// Refuses a rounding that ends beyond the faces that were there: the ball would touch what is gone.
fn stays_on(
    shapes: &Shapes,
    body: &Body,
    topology: &Topology,
    groups: [&[u32]; 2],
    made: &Body,
    sharp: &Topology,
) -> Result<()> {
    let known: BTreeSet<u32> = sharp.faces.iter().map(|face| face.surface).collect();
    let after = self::topology(shapes, made)?;
    let of = |face: u32| after.faces[face as usize].surface;
    for edge in after.edges.iter().filter(|edge| edge.faces.len() == 2) {
        let [a, b] = [of(edge.faces[0]), of(edge.faces[1])];
        let old = match (known.contains(&a), known.contains(&b)) {
            (true, false) => a,
            (false, true) => b,
            _ => continue,
        };
        let same = |face: &&u32| {
            let own = topology.faces[**face as usize].surface;
            own == old || shapes.surfaces[own as usize].same(&shapes.surfaces[old as usize]).is_some()
        };
        let faces: Vec<u32> = groups.iter().flat_map(|group| group.iter()).filter(same).copied().collect();
        if faces.is_empty() {
            continue;
        }
        let curve = &edge.curve;
        for share in [0.1, 0.3, 0.5, 0.7, 0.9] {
            let p = curve.curve.point(curve.start + (curve.end - curve.start) * share);
            if !faces.iter().any(|face| on_face(body, topology, *face, p)) {
                let at = crate::faces::parts::place(p);
                return Err(Error::refused(format!(
                    "the ball does not touch both groups of faces everywhere between them: near {at} a face has ended"
                )));
            }
        }
    }
    Ok(())
}
