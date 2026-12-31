// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cut, join, intersect and split the bodies of a design. The work is done on their meshes, see `solid`.
//!
//! An operation looks at the bodies first. One with a corner that does not exist or is no place, one that names a surface
//! the table does not have, and one that names a surface on which none of its triangles lies is an `Argument`: it was made
//! wrongly, or it belongs to the table of another design. Spline surfaces and the plane of `Frame::WORLD` do not count.
//! `by_tools` does not ask this of its tools.

use super::beneath::uncover;
use super::flat::{self, Part};
use super::grid::share;
use super::input::{belongs, leads, rests};
use super::planes::united;
use super::rims::onto_edges;
use super::slivers::{emptied, without_crumbs, without_short_edges};
use super::specks::without_specks;
use super::{Fault, NEAREST, Split, TOLERANCE};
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

/// Is this solid one that counts on this table? An `Argument` says why not. All operations ask it but `by_tools`.
pub fn counts_on(shapes: &Shapes, body: &Body) -> Result<()> {
    solid(shapes, "a body", "it", body).map(|_| ())
}

/// `join`, `cut` or `intersect` with tools whose sides may name a surface on which they do not lie, as those of roundings
/// and bevels: an end that leans out of a face names that face. Nothing is asked but that every surface is there: only
/// the caller can know that the bodies belong to this table, see `counts_on`, and has to make sure that no such side is
/// part of the result.
pub fn by_tools(shapes: &Shapes, work: Work, bodies: &[&Body]) -> Result<Body> {
    by_tools_near(shapes, work, bodies, TOLERANCE)
}

/// `by_tools` with a nearness of the caller's own, see `cut_near`.
pub fn by_tools_near(shapes: &Shapes, work: Work, bodies: &[&Body], near: f64) -> Result<Body> {
    is_near("a tool", near)?;
    let mut all = Vec::new();
    for (i, body) in bodies.iter().enumerate() {
        if !body.solid {
            return Err(Error::refused(format!("body {} is a surface body, not a solid", i + 1)));
        }
        leads(shapes, &body.mesh).map_err(|what| Error::argument(format!("body {} {what}", i + 1)))?;
        all.push(&body.mesh);
    }
    if all.is_empty() {
        return Err(Error::refused("there is no body"));
    }
    aligned(shapes, &all, near, work, |all| match work {
        Work::Join => super::join_near(&shapes.surfaces, all, near),
        Work::Cut => super::cut_near(&shapes.surfaces, all[0], &all[1..], near),
        Work::Intersect => super::common_near(&shapes.surfaces, all, near),
    })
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
    aligned(shapes, &all, near, Work::Cut, |all| super::cut_near(&shapes.surfaces, all[0], &all[1..], near))
}

/// `join` with a nearness of the caller's own, see `cut_near`: bodies with a gap of less than `near` become one.
pub fn join_near(shapes: &Shapes, bodies: &[&Body], near: f64) -> Result<Body> {
    is_near("join", near)?;
    aligned(shapes, &solids(shapes, "join", bodies)?, near, Work::Join, |all| {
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
    let each = targets.iter().map(|target| done(super::cut(&shapes.surfaces, target, tools)));
    each.map(|made| {
        let mut made = made?;
        united(shapes, &mut made.mesh);
        Ok(made)
    })
    .collect()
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
    aligned(shapes, &all, near, Work::Intersect, |all| super::common_near(&shapes.surfaces, all, near))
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
    aligned(shapes, &all, TOLERANCE, Work::Intersect, |all| super::intersect(&shapes.surfaces, all[0], all[1]))
}

/// A place where a body that was cut, joined or intersected from `parts` has a border that only facets have given, up to
/// 0.002 mm beside their surfaces, because these surfaces cross at so flat an angle, or touch, that nobody can tell where.
/// `None` when it has none: every other border is known from the surfaces. Also `None` for bodies that no operation
/// would take, with numbers that lead nowhere or with the table of another design.
pub fn rough(shapes: &Shapes, parts: &[&Body], made: &Body) -> Option<Vec3> {
    if parts.iter().copied().chain([made]).any(|body| belongs(shapes, &body.mesh).is_err()) {
        return None;
    }
    let parts: Vec<Part> = parts.iter().map(|part| Part { mesh: &part.mesh, tool: false }).collect();
    flat::rough(&shapes.surfaces, &parts, &made.mesh)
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

/// What an operation does with several bodies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    /// All of them become one.
    Join,
    /// The first one loses what the others take.
    Cut,
    /// What all of them share is left.
    Intersect,
}

/// Works on the bodies after their common round surfaces have got the same facets. Where their surfaces cross at a flat
/// angle, the result gets its borders from the exact surfaces, unless the caller has a nearness of its own: then skins
/// that are closer to each other are one wherever they cross. Flat faces beside each other in nearly one plane become
/// one, see `planes`. What of a face lies wholly on the one beside it is a part of that, see `specks`.
fn aligned(
    shapes: &Shapes,
    bodies: &[&Mesh],
    near: f64,
    kind: Work,
    work: impl Fn(&[&Mesh]) -> std::result::Result<Mesh, Fault>,
) -> Result<Body> {
    let shared = share(&shapes.surfaces, bodies, near);
    let bodies: Vec<&Mesh> = bodies.iter().zip(&shared).map(|(body, new)| new.as_ref().unwrap_or(body)).collect();
    let made = work(&bodies).map_err(broken)?;
    let parts: Vec<Part> =
        bodies.iter().enumerate().map(|(i, &mesh)| Part { mesh, tool: kind == Work::Cut && i > 0 }).collect();
    let is_exact = near <= TOLERANCE;
    let settled = is_exact.then(|| flat::settled(&shapes.surfaces, &parts, kind == Work::Join, &made)).flatten();
    let mut mesh = settled.map_or(made, |mut mesh| {
        emptied(&shapes.surfaces, &mut mesh);
        mesh
    });
    if is_exact {
        uncover(&shapes.surfaces, &mut mesh, kind == Work::Join);
        // A step between two planes that is gone can bring others beside each other
        for _ in 0..3 {
            if !united(shapes, &mut mesh) {
                break;
            }
            emptied(&shapes.surfaces, &mut mesh);
        }
        // Planes that have become one can leave two skins on each other with nothing between them
        onto_edges(&shapes.surfaces, &mut mesh);
        without_short_edges(&shapes.surfaces, &mut mesh);
        // Where points have come to their edges, a face can end in two edges that nearly touch, with a speck beyond them
        emptied(&shapes.surfaces, &mut mesh);
        // The sides of a tool that stand in the air are on no surface, and nothing can be measured there
        without_crumbs(&mut mesh, |mesh| {
            rests(&shapes.surfaces, &mesh) && crate::measure(shapes, &Body { mesh, solid: true }).is_err()
        });
    }
    without_specks(&shapes.surfaces, &mut mesh);
    Ok(Body { mesh, solid: true })
}

fn is_near(operation: &str, near: f64) -> Result<()> {
    if (TOLERANCE..=NEAREST).contains(&near) {
        return Ok(());
    }
    let range = format!("from {TOLERANCE} to {NEAREST} mm");
    Err(Error::refused(format!("{operation}: a nearness of {near} mm; it goes {range}")))
}

pub(super) fn solid<'a>(shapes: &Shapes, operation: &str, name: &str, body: &'a Body) -> Result<&'a Mesh> {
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
pub(super) fn broken(fault: Fault) -> Error {
    Error::broken(fault.summary()).with_case(fault.case())
}
