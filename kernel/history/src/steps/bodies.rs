// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Joining, cutting, moving, dividing and removing bodies. Their faces keep their names.

use super::places::{axis_of, axis_settings, plane_of, plane_settings, with_all};
use crate::{Kind, Named, Operation, Setting, Use, Work};
use body::{Body, common, cut, join};
use feature::{Knife, split, turn};
use num::{Error, Matrix, Result, Vec3};

pub(super) fn all() -> Vec<Operation> {
    let tools = |key, about, make: fn(&mut Work) -> Result<()>| {
        Operation::new(key, about, make)
            .with(Setting::new("body", "Body that is changed", Kind::Body(Use::Change)))
            .with(Setting::new("tools", "Bodies that are used up", Kind::Bodies(Use::Take)))
            .with(Setting::switch("keep", "The tools stay", false))
    };
    let moved = Operation::new("move", "Moves bodies, and turns them around an axis before.", moved)
        .with(Setting::new("bodies", "Bodies", Kind::Bodies(Use::Change)))
        .with(Setting::length("x", "Along x", 0.0))
        .with(Setting::length("y", "Along y", 0.0))
        .with(Setting::length("z", "Along z", 0.0))
        .with(Setting::angle("angle", "Turned by", 0.0));
    vec![
        tools("join", "Several bodies become one.", |work: &mut Work| tooled(work, "join")),
        tools("cut", "Takes from a body what lies inside of others.", |work: &mut Work| tooled(work, "cut")),
        tools("common", "Leaves of a body what lies in all others, too.", |work: &mut Work| tooled(work, "common")),
        with_all(moved, axis_settings()),
        with_all(
            Operation::new("split", "Divides a body at a plane: what lies before it gets a name of its own.", divided)
                .with(Setting::new("body", "Body", Kind::Body(Use::Change)))
                .with(Setting::new("name", "Name of the part before the plane", Kind::New)),
            plane_settings(),
        ),
        Operation::new("remove", "Takes bodies out of the design.", |_: &mut Work| Ok(())).with(Setting::new(
            "bodies",
            "Bodies",
            Kind::Bodies(Use::Take),
        )),
    ]
}

/// Joins, cuts or intersects a body with others, and names what comes out.
pub(super) fn combined(work: &Work, how: &str, body: &Named, tools: &[&Named]) -> Result<Named> {
    let mut all = vec![body];
    all.extend(tools);
    let bodies: Vec<&Body> = all.iter().map(|one| &one.body).collect();
    let made = match how {
        "join" => join(&work.shapes, &bodies)?,
        "cut" => cut(&work.shapes, bodies[0], &bodies[1..])?,
        _ => common(&work.shapes, &bodies)?,
    };
    work.after(made, &all, &[])
}

/// What a step with the settings `how`, `name` and `body` does with the body that it has made.
pub(super) fn combine(work: &mut Work, made: Named) -> Result<()> {
    let how = work.text("how")?.to_string();
    let mut bodies = work.bodies("body")?;
    if how == "new" {
        if !bodies.is_empty() {
            return Err(Error::argument("a new body changes no other one: leave the setting body empty"));
        }
        let name = work.text("name")?.to_string();
        return work.put(&name, made);
    }
    if bodies.len() != 1 {
        return Err(Error::argument(format!("{how} needs one body")));
    }
    let (name, body) = bodies.swap_remove(0);
    let made = combined(work, &how, &body, &[&made])?;
    work.put(&name, made)
}

fn tooled(work: &mut Work, how: &str) -> Result<()> {
    let (name, body) = work.body("body")?;
    let tools = work.bodies("tools")?;
    if tools.is_empty() {
        return Err(Error::argument(format!("{how} needs another body")));
    }
    let made = combined(work, how, &body, &tools.iter().map(|(_, tool)| &**tool).collect::<Vec<_>>())?;
    work.put(&name, made)?;
    if work.is_on("keep")? {
        for (name, tool) in tools {
            work.put(&name, (*tool).clone())?;
        }
    }
    Ok(())
}

fn moved(work: &mut Work) -> Result<()> {
    let shift = Vec3::new(work.number("x")?, work.number("y")?, work.number("z")?);
    let shift = Matrix { origin: shift, ..Matrix::IDENTITY };
    let angle = work.number("angle")?;
    let matrix = if angle == 0.0 { shift } else { turn(&axis_of(work)?, angle)?.then(&shift) };
    for (name, body) in work.bodies("bodies")? {
        let body = work.moved(&body, &matrix)?;
        work.put(&name, body)?;
    }
    Ok(())
}

fn divided(work: &mut Work) -> Result<()> {
    let (name, body) = work.body("body")?;
    let plane = plane_of(work)?;
    let parts = split(&mut work.shapes, &body.body, Knife::Plane(&plane))?;
    let (mut back, mut front) = (Vec::new(), Vec::new());
    for part in parts {
        // Every part lies on one side as a whole: its farthest corner says on which
        let heights = part.mesh.points.iter().map(|p| (*p - plane.origin).dot(plane.z));
        let far = heights.fold(0.0, |far: f64, height| if height.abs() > far.abs() { height } else { far });
        if far > 0.0 { front.push(part) } else { back.push(part) }
    }
    if back.is_empty() || front.is_empty() {
        return Err(Error::refused(format!("the plane does not go through {name}")));
    }
    let other = work.text("name")?.to_string();
    for (name, parts) in [(name, back), (other, front)] {
        let made = join(&work.shapes, &parts.iter().collect::<Vec<_>>())?;
        let made = work.after(made, &[&body], &[])?;
        work.put(&name, made)?;
    }
    Ok(())
}
