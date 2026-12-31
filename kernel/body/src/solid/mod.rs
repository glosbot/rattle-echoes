// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cut, join, intersect and split closed meshes. `bodies` does the same for the bodies of a design.
//!
//! `meet` finds where two bodies cross, with the answers of `decide`; `patch` puts together what is kept, with `fill`
//! for flat areas; `part` gives every point its own ring of triangles; `check` looks at the result.
//!
//! The operations take the table of surfaces that the meshes name. It may be empty: then the numbers are only names.

mod apart;
mod beneath;
mod beside;
pub(crate) mod bodies;
pub(crate) mod bounds;
mod cap;
mod change;
pub(crate) mod check;
mod crescent;
mod decide;
mod faces;
mod fill;
mod flat;
pub(crate) mod grid;
mod input;
mod kiss;
pub(crate) mod meet;
pub(crate) mod origin;
pub(crate) mod part;
pub(crate) mod patch;
mod planes;
mod poles;
mod refine;
mod rim;
mod rims;
mod ring;
pub(crate) mod shape;
mod sheet;
mod slivers;
pub mod specks;
mod split;
pub(crate) mod touch;
mod walls;

use crate::Mesh;
use apart::hanging;
use bounds::Bounds;
pub use check::Fault;
use check::Size;
use geom::Surface;
pub(crate) use input::{belongs, sound};
use meet::Meeting;
pub use part::{pieces, sheets};
use patch::{Keep, assemble};
pub use split::{Split, split};

/// How exactly an operation decides what touches, in millimetres. Corners come together from twice as far, so the largest
/// gap that counts as touching is 2e-6 mm: a join closes it, `contact` sees it, and a wall that thin vanishes.
///
/// The join closes a gap that wide where borders of the two faces lie above each other. Where one face lies wholly inside
/// the other it is less in some directions: 1e-6 mm along y and 2.5e-7 mm along x were measured, 2e-6 mm along z.
/// `contact` counts 2e-6 mm there as well.
pub const TOLERANCE: f64 = 1e-6;

/// So far apart faces still touch, in millimetres: a join closes the gap, as `merge_points` takes both sides for one.
const TOUCHING: f64 = 2.0 * TOLERANCE;

/// The largest nearness that `join_near`, `cut_near` and `common_near` take. Corners come together from twice as far, and
/// a point 0.01 mm beside its surface is too far for `topology`.
pub const NEAREST: f64 = 0.005;

#[derive(Clone, Copy, PartialEq)]
enum Operation {
    Join,
    Cut,
    Intersect,
}

/// Both bodies as one. Bodies that share a face have no wall between them; bodies that share only an edge or a corner
/// stay apart there.
pub fn join(surfaces: &[Surface], a: &Mesh, b: &Mesh) -> Result<Mesh, Fault> {
    combine(Operation::Join, surfaces, a, b, TOLERANCE)
}

/// What is left of a body without the tools. A tool that ends in a face leaves no skin.
pub fn cut(surfaces: &[Surface], body: &Mesh, tools: &[&Mesh]) -> Result<Mesh, Fault> {
    cut_near(surfaces, body, tools, TOLERANCE)
}

/// What both bodies have in common.
pub fn intersect(surfaces: &[Surface], a: &Mesh, b: &Mesh) -> Result<Mesh, Fault> {
    combine(Operation::Intersect, surfaces, a, b, TOLERANCE)
}

/// All bodies as one. Bodies that are away from each other cost almost nothing.
pub fn join_all(surfaces: &[Surface], bodies: &[&Mesh]) -> Result<Mesh, Fault> {
    join_near(surfaces, bodies, TOLERANCE)
}

/// `cut`, but what is closer together than `near` counts as touching.
pub(crate) fn cut_near(surfaces: &[Surface], body: &Mesh, tools: &[&Mesh], near: f64) -> Result<Mesh, Fault> {
    if tools.is_empty() {
        return Ok(body.clone());
    }
    combine(Operation::Cut, surfaces, body, &join_near(surfaces, tools, near)?, near)
}

/// What all bodies have in common, the smallest boxes first, so that little is left to compute early.
pub(crate) fn common_near(surfaces: &[Surface], bodies: &[&Mesh], near: f64) -> Result<Mesh, Fault> {
    let size = |mesh: &Mesh| {
        let Bounds { low, high } = Bounds::of(&mesh.points);
        if mesh.points.is_empty() { 0.0 } else { (high.x - low.x) * (high.y - low.y) * (high.z - low.z) }
    };
    let mut order: Vec<(f64, &Mesh)> = bodies.iter().map(|&mesh| (size(mesh), mesh)).collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut rest = order.into_iter().map(|(_, mesh)| mesh);
    let mut left = rest.next().cloned().unwrap_or_default();
    for mesh in rest {
        if left.triangles.is_empty() {
            break;
        }
        left = combine(Operation::Intersect, surfaces, &left, mesh, near)?;
    }
    Ok(left)
}

/// `join_all`, but what is closer together than `near` counts as touching.
pub(crate) fn join_near(surfaces: &[Surface], bodies: &[&Mesh], near: f64) -> Result<Mesh, Fault> {
    let mut whole = Mesh::default();
    for parts in hanging(bodies, 4.0 * near) {
        add(&mut whole, &join_parts(surfaces, &parts, near)?);
    }
    Ok(whole)
}

fn join_parts(surfaces: &[Surface], bodies: &[&Mesh], near: f64) -> Result<Mesh, Fault> {
    // Groups in which no box touches another; each group is one mesh from the start.
    let mut groups: Vec<(Vec<Bounds>, Mesh)> = Vec::new();
    for body in bodies {
        let bounds = Bounds::of(&body.points).grown(4.0 * near);
        let place = groups.iter().position(|(others, _)| !others.iter().any(|other| other.meets(&bounds)));
        let (others, mesh) = match place {
            Some(i) => &mut groups[i],
            None => {
                groups.push((Vec::new(), Mesh::default()));
                let last = groups.len() - 1;
                &mut groups[last]
            }
        };
        others.push(bounds);
        add(mesh, body);
    }
    let mut meshes: Vec<Mesh> = groups.into_iter().map(|(_, mesh)| mesh).collect();
    while meshes.len() > 1 {
        let mut half = Vec::new();
        for pair in meshes.chunks(2) {
            half.push(if let [a, b] = pair {
                combine(Operation::Join, surfaces, a, b, near)?
            } else {
                pair[0].clone()
            });
        }
        meshes = half;
    }
    Ok(meshes.pop().unwrap_or_default())
}

/// Where two bodies touch from outside: the part of the first one's surface that lies on the second one. It is open, and
/// empty when only an edge or a corner touches. What the first one has inside the second one belongs to it as well, so
/// it is meant for bodies that share no room. What lies up to 0.000008 mm before the second one can belong to it, too;
/// `contact` looks at the gap.
pub fn touching(surfaces: &[Surface], a: &Mesh, b: &Mesh) -> Result<Mesh, Fault> {
    let inside = Keep { base: 0, per_depth: 1, doubled: false };
    let nothing = Keep { base: 0, per_depth: 0, doubled: false };
    // The first one grows, so that its faces on the second one lie inside of that. Along x only a quarter of the tolerance
    // counts as the same place, see `shape::keys`.
    match meeting(a, b, 1.0, 4.0 * TOUCHING) {
        Ok(meeting) => Ok(part::loose(assemble(&meeting, [inside, nothing], surfaces, TOLERANCE))),
        Err(reason) => Err(Fault { operation: "touch", reason, bodies: vec![a.clone(), b.clone()] }),
    }
}

fn add(mesh: &mut Mesh, other: &Mesh) {
    let first = mesh.points.len() as u32;
    mesh.points.extend_from_slice(&other.points);
    mesh.triangles.extend(other.triangles.iter().map(|t| t.map(|corner| corner + first)));
    mesh.surfaces.extend_from_slice(&other.surfaces);
}

fn combine(operation: Operation, surfaces: &[Surface], a: &Mesh, b: &Mesh, near: f64) -> Result<Mesh, Fault> {
    let name = match operation {
        Operation::Join => "join",
        Operation::Cut => "cut",
        Operation::Intersect => "intersect",
    };
    let fault = |reason: String| Fault { operation: name, reason, bodies: vec![a.clone(), b.clone()] };
    let mut result = arrange(operation, surfaces, a, b, near).map_err(fault)?;
    slivers::emptied(surfaces, &mut result);
    let sizes = [a, b].map(Size::of);
    let [own, other] = sizes.map(|size| size.volume);
    let (volume, inside): ([f64; 2], fn(bool, bool) -> bool) = match operation {
        Operation::Join => ([own.max(other), own + other], |a, b| a || b),
        Operation::Cut => ([own - other, own], |a, b| a && !b),
        Operation::Intersect => ([0.0, own.min(other)], |a, b| a && b),
    };
    check::check(&result, [a, b], sizes, volume, inside, near).map_err(fault)?;
    Ok(result)
}

fn arrange(operation: Operation, surfaces: &[Surface], a: &Mesh, b: &Mesh, near: f64) -> Result<Mesh, String> {
    let outside = Keep { base: 1, per_depth: -1, doubled: false };
    let inside = Keep { base: 0, per_depth: 1, doubled: false };
    let turned = Keep { base: 0, per_depth: -1, doubled: false };
    // Where the bodies only touch, the first one grows to join, so that nothing stays between them. It shrinks to cut
    // and to intersect, so that no skin is left.
    let (amount, keep) = match operation {
        Operation::Join => (1.0, [outside, outside]),
        Operation::Cut => (-1.0, [outside, turned]),
        Operation::Intersect => (-1.0, [inside, inside]),
    };
    part::separate(assemble(&meeting(a, b, amount, near)?, keep, surfaces, near), Some((near, surfaces)))
}

/// The two in one place, when both are closed.
fn meeting<'a>(a: &'a Mesh, b: &'a Mesh, amount: f64, near: f64) -> Result<Meeting<'a>, String> {
    let meeting = Meeting::new(a, b, amount, near)?;
    for body in 0..2 {
        if let Some(edge) = meeting.shapes[body].edges.border() {
            let which = ["first", "second"][body];
            return Err(format!("the {which} body is open between point {} and point {}", edge.ends[0], edge.ends[1]));
        }
    }
    Ok(meeting)
}
