// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cut, join, intersect and split the bodies of a design. The work is done on their meshes, see `solid`.
//!
//! An operation looks at the bodies first. One with a corner that does not exist or is no place, one that names a surface
//! the table does not have, and one that lies on fewer than one in ten of the surfaces that it names is an `Argument`: it
//! was made wrongly, or it belongs to the table of another design. A body with another table that lies on some of the
//! surfaces by chance is not noticed. Spline surfaces and the plane of `Frame::WORLD` do not count.

use super::flat::{self, Part};
use super::grid::share;
use super::input::belongs;
use super::part::picked;
use super::shape::normal;
use super::{Fault, NEAREST, Split, TOLERANCE, TOUCHING};
use crate::measure::Tree;
use crate::{Body, Mesh, Shapes};
use num::{Error, Result, Vec3};

/// What is left of `target` without the tools. It may be empty or in several pieces.
pub fn cut(shapes: &Shapes, target: &Body, tools: &[&Body]) -> Result<Body> {
    cut_near(shapes, target, tools, TOLERANCE)
}

/// All bodies as one. Pieces that do not touch stay pieces.
pub fn join(shapes: &Shapes, bodies: &[&Body]) -> Result<Body> {
    join_near(shapes, bodies, TOLERANCE)
}

/// `cut` with a nearness of the caller's own, in millimetres: what is closer together than `near` counts as touching.
/// So a tool that ends up to that far before a face leaves no skin, and one that reaches so little into the body leaves
/// no mark. Every face stays on its own surface, and corners that come together are up to twice `near` beside it.
///
/// From `solid::TOLERANCE`, which `cut` uses, to `solid::NEAREST`. What is thinner than `near` can vanish.
pub fn cut_near(shapes: &Shapes, target: &Body, tools: &[&Body], near: f64) -> Result<Body> {
    is_near("cut", near)?;
    let mut all = vec![solid(shapes, "cut", "the target", target)?];
    all.extend(solids(shapes, "cut", tools)?);
    aligned(shapes, &all, near, Kind::Cut, |all| super::cut_near(&shapes.surfaces, all[0], &all[1..], near))
}

/// `join` with a nearness of the caller's own, see `cut_near`: bodies with a gap of less than `near` become one.
pub fn join_near(shapes: &Shapes, bodies: &[&Body], near: f64) -> Result<Body> {
    is_near("join", near)?;
    aligned(shapes, &solids(shapes, "join", bodies)?, near, Kind::Join, |all| {
        super::join_near(&shapes.surfaces, all, near)
    })
}

/// What is left of each of the targets without the tools, in their order. The targets stay bodies of their own, also
/// where they touch or overlap; what is cut out of several of them has the same facets in all.
pub fn cut_each(shapes: &Shapes, targets: &[&Body], tools: &[&Body]) -> Result<Vec<Body>> {
    let name = |i: usize| format!("target {}", i + 1);
    let named = targets.iter().enumerate().map(|(i, body)| solid(shapes, "cut", &name(i), body));
    let mut all: Vec<&Mesh> = named.collect::<Result<_>>()?;
    all.extend(solids(shapes, "cut", tools)?);
    let shared = share(&shapes.surfaces, &all, TOLERANCE);
    let all: Vec<&Mesh> = all.iter().zip(&shared).map(|(body, new)| new.as_ref().unwrap_or(body)).collect();
    let (targets, tools) = all.split_at(targets.len());
    let tool = super::join_all(&shapes.surfaces, tools).map_err(broken)?;
    let tools: &[&Mesh] = if tools.is_empty() { &[] } else { &[&tool] };
    targets.iter().map(|target| done(super::cut(&shapes.surfaces, target, tools))).collect()
}

/// What all bodies have in common: nothing as soon as one of them is apart from the others. Of one body it is that body.
/// Without any body there is no answer, and it is refused.
pub fn common(shapes: &Shapes, bodies: &[&Body]) -> Result<Body> {
    common_near(shapes, bodies, TOLERANCE)
}

/// `common` with a nearness of the caller's own, see `cut_near`: a common part thinner than `near` is none.
pub fn common_near(shapes: &Shapes, bodies: &[&Body], near: f64) -> Result<Body> {
    is_near("intersect", near)?;
    if bodies.is_empty() {
        return Err(Error::refused("intersect: there is no body"));
    }
    let all = solids(shapes, "intersect", bodies)?;
    aligned(shapes, &all, near, Kind::Intersect, |all| super::common_near(&shapes.surfaces, all, near))
}

/// The bodies that hang together, one by one, from the largest to the smallest. A cavity stays with the body around it.
/// An `Argument` where a triangle names a point that does not exist.
pub fn pieces(body: &Body) -> Result<Vec<Body>> {
    let meshes = if body.solid { super::pieces(&body.mesh)? } else { super::sheets(&body.mesh)? };
    Ok(meshes.into_iter().map(|mesh| Body { mesh, solid: body.solid }).collect())
}

/// What `a` and `b` have in common.
pub fn intersect(shapes: &Shapes, a: &Body, b: &Body) -> Result<Body> {
    let all = [solid(shapes, "intersect", "the first body", a)?, solid(shapes, "intersect", "the second body", b)?];
    aligned(shapes, &all, TOLERANCE, Kind::Intersect, |all| super::intersect(&shapes.surfaces, all[0], all[1]))
}

/// A place where a body that was cut, joined or intersected from `parts` has a border that only facets have given, up to
/// 0.002 mm beside their surfaces, because these surfaces cross at so flat an angle, or touch, that nobody can tell where.
/// `None` when it has none: every other border is known from the surfaces.
pub fn rough(shapes: &Shapes, parts: &[&Body], made: &Body) -> Option<Vec3> {
    let parts: Vec<Part> = parts.iter().map(|part| Part { mesh: &part.mesh, tool: false }).collect();
    flat::rough(&shapes.surfaces, &parts, &made.mesh)
}

/// Where two solids touch that share no room: the parts of `a`'s faces that lie on faces of `b`, as a surface body on the
/// surfaces of `a`. Its area is how much of them touches.
///
/// It is empty when the two are apart, and when they meet only in a line or a point, as a ball and the table under it.
/// Faces touch up to a gap of 2e-6 mm, the largest that `join` closes; see [`TOLERANCE`](super::TOLERANCE).
pub fn contact(shapes: &Shapes, a: &Body, b: &Body) -> Result<Body> {
    let (a, b) = (solid(shapes, "touch", "the first body", a)?, solid(shapes, "touch", "the second body", b)?);
    let shared = share(&shapes.surfaces, &[a, b], TOLERANCE);
    let [a, b] = [(a, &shared[0]), (b, &shared[1])].map(|(old, new)| new.as_ref().unwrap_or(old));
    let mesh = super::touching(&shapes.surfaces, a, b).map_err(broken)?;
    if mesh.triangles.is_empty() {
        return Ok(Body { mesh, solid: false });
    }
    let surface = |number: u32| &shapes.surfaces[number as usize];
    // A facet of a round face can lie in a plane that the face itself touches only along a line
    let tree = Tree::new(b)?;
    let mut kept = Vec::new();
    for (i, corners) in mesh.triangles.iter().enumerate() {
        let own = surface(mesh.surfaces[i]);
        let ends = corners.map(|corner| mesh.points[corner as usize]);
        let middle = (ends[0] + ends[1] + ends[2]) / 3.0;
        let is_near = |p: Vec3| {
            let foot = own.nearest(p);
            let (on, beside) = (own.point(foot.u, foot.v), tree.nearest(p).triangle as usize);
            let other = surface(b.surfaces[beside]);
            let there = other.nearest(on);
            let out = normal(&b.triangles[beside].map(|corner| b.points[corner as usize]));
            // How far the face lies before the other body: only a gap that a join closes is none.
            let gap = (on - other.point(there.u, there.v)).dot(out);
            // A crumb upright between the two faces lies beside a face to which it is square.
            let along = own.normal(foot.u, foot.v).is_none_or(|way| way.dot(out).abs() > 0.5);
            there.distance.abs() <= 10.0 * TOLERANCE && gap <= TOUCHING && along
        };
        if is_near(middle) && ends.iter().all(|&end| is_near((middle + end) / 2.0)) {
            kept.push(i as u32);
        }
    }
    Ok(Body { mesh: picked(&mesh, &kept), solid: false })
}

/// The parts of a solid behind a surface body and those in front of it, where its faces look; `pieces` tells the parts of
/// a side apart. A side can be empty.
///
/// A part that touches both sides of the surface body counts for the side of which it has more. The surface body may end
/// in the solid's surface or outside; one that ends inside is refused.
pub fn split(shapes: &Shapes, body: &Body, knife: &Body) -> Result<[Body; 2]> {
    let body = solid(shapes, "split", "the body", body)?;
    if knife.solid {
        return Err(Error::refused("split: the knife is a solid, not a surface body; cut and intersect do that"));
    }
    let knife = mesh_of(shapes, "split", "the knife", knife)?;
    let shared = share(&shapes.surfaces, &[body, knife], TOLERANCE);
    let [body, knife] = [(body, &shared[0]), (knife, &shared[1])].map(|(old, new)| new.as_ref().unwrap_or(old));
    match super::split(&shapes.surfaces, body, knife) {
        Ok(Split::Sides(sides)) => Ok(sides.map(|mesh| Body { mesh, solid: true })),
        Ok(Split::Ends(p)) => {
            Err(Error::refused(format!("split: the surface body ends inside the solid, at {} {} {}", p.x, p.y, p.z)))
        }
        Err(fault) => Err(broken(fault)),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Join,
    Cut,
    Intersect,
}

/// Works on the bodies after their common round surfaces have got the same facets. Where their surfaces cross at a flat
/// angle, the result gets its borders from the exact surfaces, unless the caller has a nearness of its own: then skins
/// that are closer to each other are one wherever they cross.
fn aligned(
    shapes: &Shapes,
    bodies: &[&Mesh],
    near: f64,
    kind: Kind,
    work: impl Fn(&[&Mesh]) -> std::result::Result<Mesh, Fault>,
) -> Result<Body> {
    let shared = share(&shapes.surfaces, bodies, near);
    let bodies: Vec<&Mesh> = bodies.iter().zip(&shared).map(|(body, new)| new.as_ref().unwrap_or(body)).collect();
    let made = work(&bodies).map_err(broken)?;
    let parts: Vec<Part> =
        bodies.iter().enumerate().map(|(i, &mesh)| Part { mesh, tool: kind == Kind::Cut && i > 0 }).collect();
    let is_exact = near <= TOLERANCE;
    let settled = is_exact.then(|| flat::settled(&shapes.surfaces, &parts, kind == Kind::Join, &made)).flatten();
    Ok(Body { mesh: settled.unwrap_or(made), solid: true })
}

fn is_near(operation: &str, near: f64) -> Result<()> {
    if (TOLERANCE..=NEAREST).contains(&near) {
        return Ok(());
    }
    let range = format!("from {TOLERANCE} to {NEAREST} mm");
    Err(Error::refused(format!("{operation}: a nearness of {near} mm; it goes {range}")))
}

fn solid<'a>(shapes: &Shapes, operation: &str, name: &str, body: &'a Body) -> Result<&'a Mesh> {
    if !body.solid {
        return Err(Error::refused(format!("{operation}: {name} is a surface body, not a solid")));
    }
    mesh_of(shapes, operation, name, body)
}

/// The mesh of a body that can be worked with.
fn mesh_of<'a>(shapes: &Shapes, operation: &str, name: &str, body: &'a Body) -> Result<&'a Mesh> {
    belongs(shapes, &body.mesh).map_err(|what| Error::argument(format!("{operation}: {name} {what}")))?;
    Ok(&body.mesh)
}

fn solids<'a>(shapes: &Shapes, operation: &str, bodies: &[&'a Body]) -> Result<Vec<&'a Mesh>> {
    let what = if operation == "cut" { "tool" } else { "body" };
    bodies.iter().enumerate().map(|(i, body)| solid(shapes, operation, &format!("{what} {}", i + 1), body)).collect()
}

fn done(result: std::result::Result<Mesh, Fault>) -> Result<Body> {
    result.map(|mesh| Body { mesh, solid: true }).map_err(broken)
}

/// The text says what went wrong and how large the bodies are; the bodies themselves are in the error's `case`.
fn broken(fault: Fault) -> Error {
    Error::broken(fault.summary()).with_case(fault.case())
}
