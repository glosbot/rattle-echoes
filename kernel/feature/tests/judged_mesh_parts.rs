// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies that repeat against the two judges.

#[path = "../../body/tests/groups/build.rs"]
mod build;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
#[path = "periodic/tools.rs"]
#[allow(dead_code)]
mod tools;

use body::{Body, Shapes};
use feature::{Overhang, periodic, periodic_together, repeated_cell};
use judged::Case;
use num::{Result, Vec3};
use std::collections::BTreeMap;

fn steps(case: &Case) -> (Vec3, Vec<Vec3>) {
    let at = |v: &[f64]| Vec3::new(v[0], v[1], v[2]);
    (at(&case.three("low")), case.rows("steps").iter().map(|step| at(step)).collect())
}

fn cell(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let (low, steps) = steps(case);
    let whole = build::built(shapes, &case.rows("rows"))?;
    let made = if case.number("back") != 0.0 {
        periodic(shapes, &whole, low, &steps)?
    } else {
        periodic_together(shapes, &[&whole], low, &steps, Overhang::CutOff)?.bodies.remove(0)
    };
    tools::sides_fit(&made, low, &steps);
    Ok(made)
}

/// A side that is divided for its twin has several faces in one plane. The judges count what lies in one plane as one face,
/// so here they get one number again.
fn undivided(shapes: &mut Shapes, mut body: Body) -> Body {
    let mut known: BTreeMap<u32, u32> = BTreeMap::new();
    for surface in &mut body.mesh.surfaces {
        *surface = *known.entry(*surface).or_insert_with(|| shapes.number(shapes.surfaces[*surface as usize].clone()));
    }
    body
}

#[test]
fn periodic_as_the_judges_have_it() {
    judged::compare("mesh-parts-periodic", |case| {
        let mut shapes = Shapes::default();
        let made = cell(&mut shapes, case)?;
        let whole = undivided(&mut shapes, made);
        ours::body(&shapes, &whole)
    });
}

#[test]
fn repeated_as_the_judges_have_it() {
    judged::compare("mesh-parts-repeat", |case| {
        let mut shapes = Shapes::default();
        let made = cell(&mut shapes, case)?;
        let (low, steps) = steps(case);
        let counts: Vec<u32> = case.list("counts").iter().map(|&count| count as u32).collect();
        let whole = repeated_cell(&mut shapes, &made, low, &steps, &counts)?;
        ours::body(&shapes, &whole)
    });
}
