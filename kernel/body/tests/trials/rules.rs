// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What has to hold for every trial, without any judge.

use crate::chance::Dice;
use crate::recipe::{Solid, Trial, Work, depth, volume};
use crate::sound;
use body::{Body, Shapes, measure, topology};
use num::{Result, Vec3};

/// Volume and area of the exact body.
#[derive(Clone, Copy, Debug)]
struct Size {
    volume: f64,
    area: f64,
}

/// What went wrong, with the rule that says so.
#[derive(Clone, Debug)]
pub struct Wrong {
    pub rule: &'static str,
    pub text: String,
}

fn size(shapes: &Shapes, body: &Body) -> Result<Size> {
    if body.mesh.triangles.is_empty() {
        return Ok(Size { volume: 0.0, area: 0.0 });
    }
    // Whoever goes on with the body needs its faces and edges.
    topology(shapes, body)?;
    let size = measure(shapes, body)?;
    Ok(Size { volume: size.volume, area: size.area })
}

/// The first body of a result that has no size of its own.
fn crumb(shapes: &Shapes, body: &Body) -> Option<String> {
    let pieces = match body::pieces(body) {
        Ok(pieces) => pieces,
        Err(error) => return Some(error.to_string()),
    };
    if pieces.len() < 2 {
        return None;
    }
    let of = |piece: &Body| measure(shapes, piece).err().map(|error| (piece.mesh.triangles.len(), error));
    pieces.iter().find_map(of).map(|(count, error)| format!("a piece of {count} triangles: {error}"))
}

/// Is a point inside of a closed mesh? A line from it along z counts how often it goes in and out.
fn holds(body: &Body, p: Vec3) -> bool {
    let mut count = 0;
    for t in &body.mesh.triangles {
        let [a, b, c] = t.map(|corner| body.mesh.points[corner as usize] - p);
        let side = |a: Vec3, b: Vec3| a.x * b.y - a.y * b.x;
        let sides = [side(a, b), side(b, c), side(c, a)];
        if sides.iter().all(|&side| side > 0.0) || sides.iter().all(|&side| side < 0.0) {
            let all = sides[0] + sides[1] + sides[2];
            if (sides[1] * a.z + sides[2] * b.z + sides[0] * c.z) / all > 0.0 {
                count += if all > 0.0 { 1 } else { -1 };
            }
        }
    }
    count != 0
}

/// Points close to the faces of the solids and in them, and whether the result has them as the formulas say. The first
/// one that is on the wrong side.
fn misplaced(trial: &Trial, bodies: &[&Body], work: Work, result: &Body) -> Option<Vec3> {
    let mut dice = Dice(trial.solids.len() as u64 ^ trial.solids[0].numbers[7].to_bits());
    let count = 1 + 3_000_000 / (1000 + result.mesh.triangles.len());
    for _ in 0..count.min(300) {
        let mesh = &bodies[dice.below(bodies.len())].mesh;
        let t = mesh.triangles[dice.below(mesh.triangles.len())];
        let [a, b, c] = t.map(|corner| mesh.points[corner as usize]);
        let (x, y) = (dice.between(0.0, 1.0), dice.between(0.0, 1.0));
        let (x, y) = if x + y > 1.0 { (1.0 - x, 1.0 - y) } else { (x, y) };
        let off = 10f64.powf(dice.between(-2.0, 1.0)) * if dice.below(2) == 0 { 1.0 } else { -1.0 };
        let p = a + (b - a) * x + (c - a) * y + (b - a).cross(c - a).unit()? * off;
        let depths: Vec<f64> = trial.solids.iter().map(|solid| depth(solid, p)).collect::<Option<_>>()?;
        // Facets are up to 0.002 mm away from the exact face.
        if depths.iter().any(|depth| depth.abs() < 0.0025) {
            continue;
        }
        let mut is_in = depths.iter().map(|&depth| depth > 0.0);
        let wanted = match work {
            Work::Join => is_in.any(|is_in| is_in),
            Work::Cut => is_in.next()? && !is_in.any(|is_in| is_in),
            Work::Common => is_in.all(|is_in| is_in),
        };
        if holds(result, p) != wanted {
            return Some(p);
        }
    }
    None
}

/// What `measure::Tree::overlap` says of two solids, when that is below nothing or an error.
fn overlap(a: &Body, b: &Body, common: &Body) -> Option<String> {
    if a.mesh.triangles.is_empty() || b.mesh.triangles.is_empty() {
        return None;
    }
    let found = measure::Tree::new(&a.mesh).and_then(|one| {
        let two = measure::Tree::new(&b.mesh)?;
        one.overlap(&two, || Ok::<_, num::Error>(common.mesh.clone()))
    });
    match found {
        Ok(measure::Overlap::Common { volume, .. }) if volume < 0.0 => Some(format!("overlap: the volume {volume:e}")),
        Ok(_) => None,
        Err(error) => Some(format!("overlap: {error}")),
    }
}

/// The same trial in another place.
pub fn moved(trial: &Trial) -> Trial {
    let mut dice = Dice(trial.solids.len() as u64 + trial.solids[0].numbers[7].to_bits());
    let (axis, angle, by) = (dice.way(), dice.between(5.0, 355.0), dice.way() * 50.0);
    let elsewhere = |solid: &Solid| solid.carried(axis, angle).shifted(by);
    Trial { name: format!("moved_{}", trial.name), solids: trial.solids.iter().map(elsewhere).collect() }
}

/// Breaks no rule: an empty list. A long text is the case that the kernel wrote.
pub fn broken(trial: &Trial) -> Vec<Wrong> {
    let mut wrong = Vec::new();
    let (shapes, bodies) = match trial.build() {
        Ok(built) => built,
        Err(error) => return vec![Wrong { rule: "build", text: error.to_string() }],
    };
    let all: Vec<&Body> = bodies.iter().collect();
    let mut run = |name: &'static str, shapes: &Shapes, work: Work, given: &[&Body]| {
        let done = work.run(shapes, given).and_then(|body| Ok((size(shapes, &body)?, body)));
        if let Ok((size, body)) = &done {
            if size.volume < 0.0 {
                wrong.push(Wrong { rule: "negative", text: format!("{}: the volume {:e}", work.name(), size.volume) });
            }
            for (rule, text) in sound::check(trial, shapes, body) {
                wrong.push(Wrong { rule, text: format!("{}: {text}", work.name()) });
            }
        }
        // Only this rule gets all solids in the order in which the trial names them.
        if let Ok((_, body)) = &done
            && name == "works"
            && given.len() == all.len()
            && all.len() < 8
            && let Some(p) = misplaced(trial, &all, work, body)
        {
            wrong.push(Wrong { rule: "points", text: format!("{}: {p:?} is on the wrong side", work.name()) });
        }
        if let Ok((_, body)) = &done
            && let Some(text) = crumb(shapes, body)
        {
            wrong.push(Wrong { rule: "crumb", text: format!("{}: {text}", work.name()) });
        }
        done.map_err(|error| wrong.push(Wrong { rule: name, text: format!("{}: {error}", work.name()) })).ok()
    };
    let (first, others) = (all[0], &all[1..]);
    let sizes: Vec<Option<Size>> = all.iter().map(|body| size(&shapes, body).ok()).collect();
    let join = run("works", &shapes, Work::Join, &all).map(|found| found.0);
    let cut = run("works", &shapes, Work::Cut, &all).map(|found| found.0);
    let tools = run("works", &shapes, Work::Join, others);
    let common = tools.as_ref().and_then(|tools| run("works", &shapes, Work::Common, &[first, &tools.1]));
    let overlapped =
        tools.as_ref().zip(common.as_ref()).and_then(|(tools, common)| overlap(first, &tools.1, &common.1));
    let (tools, common) = (tools.map(|found| found.0), common.map(|found| found.0));
    let mut back = all.clone();
    back.reverse();
    let join_back = run("order", &shapes, Work::Join, &back).map(|found| found.0);
    let mut turned = vec![first];
    turned.extend(others.iter().rev());
    let cut_back = run("order", &shapes, Work::Cut, &turned).map(|found| found.0);
    let every = if all.len() < 8 { run("works", &shapes, Work::Common, &all).map(|found| found.0) } else { None };
    let every_back = if all.len() < 8 { run("order", &shapes, Work::Common, &back).map(|found| found.0) } else { None };

    // Somewhere else and turned, everything is the same.
    let moved = moved(trial);
    let mut there = [None; 3];
    match moved.build() {
        Ok((shapes, bodies)) => {
            let all: Vec<&Body> = bodies.iter().collect();
            for (found, work) in there.iter_mut().zip(Work::ALL) {
                if all.len() < 8 {
                    *found = run("moved", &shapes, work, &all).map(|found| found.0);
                }
            }
        }
        Err(error) => wrong.push(Wrong { rule: "build", text: format!("moved: {error}") }),
    }

    if let Some(text) = overlapped {
        wrong.push(Wrong { rule: "negative", text });
    }
    let known: Vec<Size> = sizes.iter().flatten().copied().collect();
    if known.len() < all.len() {
        wrong.push(Wrong { rule: "build", text: "a solid of the trial has no size".to_string() });
        return wrong;
    }
    // A place may be off by a few times the tolerance of 1e-6 mm, and `measure` by about a millionth part.
    let areas: f64 = known.iter().map(|size| size.area).sum();
    let volumes = known.iter().map(|size| size.volume).fold(0.0, f64::max);
    let slack = 5e-6 * areas + 2e-6 * volumes;
    let mut same = |rule: &'static str, what: &str, a: Option<f64>, b: Option<f64>, slack: f64| {
        if let (Some(a), Some(b)) = (a, b)
            && (a - b).abs() > slack
        {
            wrong.push(Wrong { rule, text: format!("{what}: {a} and {b}, {:.2e} apart", (a - b).abs()) });
        }
    };
    let volume_of = |size: Option<Size>| size.map(|size| size.volume);
    for (solid, size) in trial.solids.iter().zip(&known) {
        let near = 2e-6 * size.volume + 1e-6 * size.area;
        same("formula", &solid.kind, volume(solid), Some(size.volume), near);
    }
    let sum = |a: Option<Size>, b: Option<Size>| Some(a?.volume + b?.volume);
    same("a + b = join + common", "", sum(sizes[0], tools), sum(join, common), slack);
    same("cut + common = a", "", sum(cut, common), volume_of(sizes[0]), slack);
    let pairs = [
        ("join", join, join_back, there[0]),
        ("cut", cut, cut_back, there[1]),
        ("common", every, every_back, there[2]),
    ];
    for (what, here, back, there) in pairs {
        same("order", what, volume_of(here), volume_of(back), slack);
        same("moved", what, volume_of(here), volume_of(there), slack);
    }
    if all.len() < 8
        && let (Some(join), Some(cut)) = (join, cut)
    {
        for (rule, text) in sound::parts(&shapes, &all, join.volume, cut.volume, slack) {
            wrong.push(Wrong { rule, text });
        }
    }
    wrong
}
