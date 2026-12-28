// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Steps done again at other places of a body.

use super::copies::copy;
use super::places::begins_with_original;
use crate::outline::SAME;
use body::measure::{Bounds, Overlap, Place, Tree, bounds};
use body::{Body, Shapes, cut, intersect, join, pieces};
use geom::Frame;
use num::{Error, Matrix, Result};

/// What a step does with its tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// The tool becomes a part of the body.
    Join,
    /// The tool is taken away.
    Cut,
    /// Only what lies in the tool stays.
    Intersect,
}

/// A step that a body has already gone through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step<'a> {
    /// The solid that was joined, cut or intersected with, where the original lies.
    pub tool: &'a Body,
    /// See `Operation`.
    pub operation: Operation,
}

/// The body with its steps done again at every place but the first one, which is that of the original. At each place
/// all steps follow each other in their order, one place after the other, so a boss with a hole is `[join, cut]`.
///
/// Every tool is copied as it is: a hole that ended in a face of the body before does not grow to a face that is
/// farther away. Refused, with the numbers of place and step: a copy that is cut and meets nothing, and one that is
/// joined and hangs in the air. `without` leaves such copies out.
pub fn repeated(shapes: &mut Shapes, body: &Body, steps: &[Step], places: &[Matrix]) -> Result<Body> {
    begins_with_original(places)?;
    if !body.solid || steps.iter().any(|step| !step.tool.solid) {
        return Err(Error::refused("steps can only be repeated on a solid, with solids as tools"));
    }
    if steps.iter().any(|step| step.tool.mesh.triangles.is_empty()) {
        return Err(Error::refused("an empty tool cannot be repeated"));
    }
    let mut all = Vec::with_capacity(steps.len() * (places.len() - 1));
    for (number, place) in places.iter().enumerate().skip(1) {
        for (step, Step { tool, operation }) in steps.iter().enumerate() {
            let tool = copy(shapes, tool, place)?;
            let room = bounds(&tool.mesh, &Frame::WORLD)?;
            all.push(Copy { tool, operation: *operation, room, number, step, layer: 0 });
        }
    }
    let count = layers(&mut all);
    let mut now = body.clone();
    for layer in 0..count {
        for operation in [Operation::Join, Operation::Cut, Operation::Intersect] {
            let these: Vec<&Copy> =
                all.iter().filter(|copy| copy.layer == layer && copy.operation == operation).collect();
            if !these.is_empty() {
                now = done(shapes, &now, operation, &these)?;
            }
        }
    }
    Ok(now)
}

struct Copy {
    tool: Body,
    operation: Operation,
    room: Bounds,
    /// Of its place and its step.
    number: usize,
    step: usize,
    /// Copies in one layer may be used in any order.
    layer: usize,
}

/// Puts the copies into as few layers as can be, and says how many. Two that join, or two that cut, may change places,
/// and so may any two that do not meet.
fn layers(all: &mut [Copy]) -> usize {
    for i in 1..all.len() {
        let (before, now) = all.split_at_mut(i);
        let copy = &mut now[0];
        for other in before {
            let same = other.operation == copy.operation;
            let both = [other.operation, copy.operation];
            // What an intersection takes away can lie anywhere.
            if both.contains(&Operation::Intersect) || meets(&other.room, &copy.room) {
                copy.layer = copy.layer.max(other.layer + usize::from(!same));
            }
        }
    }
    all.iter().map(|copy| copy.layer + 1).max().unwrap_or(0)
}

fn meets(a: &Bounds, b: &Bounds) -> bool {
    let apart = |low: f64, high: f64| low > high + 4.0 * SAME;
    !(apart(a.min.x, b.max.x)
        || apart(b.min.x, a.max.x)
        || apart(a.min.y, b.max.y)
        || apart(b.min.y, a.max.y)
        || apart(a.min.z, b.max.z)
        || apart(b.min.z, a.max.z))
}

fn done(shapes: &Shapes, body: &Body, operation: Operation, copies: &[&Copy]) -> Result<Body> {
    let empty = |body: &Body| body.mesh.triangles.is_empty();
    if empty(body) {
        return Err(Error::refused("nothing is left of the body for the other copies"));
    }
    let tools: Vec<&Body> = copies.iter().map(|copy| &copy.tool).collect();
    match operation {
        Operation::Join => {
            let mut all = vec![body];
            all.extend(&tools);
            let result = join(shapes, &all)?;
            hangs(body, &result, copies)?;
            Ok(result)
        }
        Operation::Cut => {
            let tree = Tree::new(&body.mesh)?;
            for copy in copies {
                if !shares(shapes, body, &tree, copy)? {
                    return Err(named(copy, "meets nothing that it could take away"));
                }
            }
            cut(shapes, body, &tools)
        }
        Operation::Intersect => {
            let mut now = body.clone();
            for copy in copies {
                now = intersect(shapes, &now, &copy.tool)?;
                if empty(&now) {
                    return Err(named(copy, "leaves nothing of the body"));
                }
            }
            Ok(now)
        }
    }
}

fn named(copy: &Copy, what: &str) -> Error {
    Error::refused(format!("copy {} of step {} {what}", copy.number, copy.step))
}

/// Has a copy room in common with the body?
fn shares(shapes: &Shapes, body: &Body, tree: &Tree, copy: &Copy) -> Result<bool> {
    if !meets(&tree.bounds(), &copy.room) {
        return Ok(false);
    }
    let own = Tree::new(&copy.tool.mesh)?;
    // The middle of a hole or a pocket nearly always lies in both; that is quickly seen.
    let middle = copy.room.middle();
    if [tree, &own].iter().all(|tree| tree.place(middle, SAME) == Some(Place::Inside)) {
        return Ok(true);
    }
    let common = || intersect(shapes, body, &copy.tool).map(|common| common.mesh);
    Ok(matches!(tree.overlap(&own, common)?, Overlap::Common { .. }))
}

/// Refuses copies that touch neither the body nor another copy that does.
fn hangs(before: &Body, after: &Body, copies: &[&Copy]) -> Result<()> {
    let parts = pieces(after)?;
    if parts.len() == 1 {
        return Ok(());
    }
    let old = Tree::new(&before.mesh)?;
    for part in &parts {
        let part = Tree::new(&part.mesh)?;
        if old.gap(&part).distance <= SAME {
            continue;
        }
        for copy in copies {
            if part.gap(&Tree::new(&copy.tool.mesh)?).distance <= SAME {
                return Err(named(copy, "hangs in the air beside the body"));
            }
        }
        return Err(Error::broken("a piece of the pattern belongs to no copy"));
    }
    Ok(())
}
