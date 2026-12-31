// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rounding and bevelling. A new face is called after the edge that was there, `#5.on(…|…)`.

use crate::{Kind, Operation, Setting, Use, Work};
use feature::{Bevel, BevelSize, Radius, Rounding, chamfer, fillet, tangent_chain};
use num::{Error, Result};

pub(super) fn all() -> Vec<Operation> {
    let edges = |key, about, make: fn(&mut Work) -> Result<()>| {
        Operation::new(key, about, make)
            .with(Setting::new("body", "Body", Kind::Body(Use::Change)))
            .with(Setting::new("edges", "Edges", Kind::Edges))
            .with(Setting::switch("chain", "Edges that go on smoothly from them, too", true))
    };
    vec![
        edges("fillet", "Rounds edges.", rounded)
            .with(Setting::new("radius", "Radius", Kind::Length))
            .with(Setting::switch("smooth", "Bends as much as its neighbours where it meets them", false)),
        edges("chamfer", "Bevels edges.", bevelled).with(Setting::new(
            "distance",
            "Distance on both faces",
            Kind::Length,
        )),
    ]
}

/// The body with its name and the edges of the step.
fn asked(work: &Work) -> Result<(String, std::sync::Arc<crate::Named>, Vec<u32>)> {
    let (name, body) = work.body("body")?;
    let mut edges = work.edges_of("edges", &name)?;
    if edges.is_empty() {
        return Err(Error::argument("no edge was chosen"));
    }
    if work.is_on("chain")? {
        edges = tangent_chain(&work.shapes, &body.topology, &edges)?;
    }
    Ok((name, body, edges))
}

fn rounded(work: &mut Work) -> Result<()> {
    let (name, body, edges) = asked(work)?;
    let radius = work.number("radius")?;
    if radius <= 0.0 {
        return Err(Error::refused(format!("a rounding with a radius of {radius} mm")));
    }
    let smooth = work.is_on("smooth")?;
    let rounding = Rounding { edges: edges.clone(), radius: Radius::Constant(radius), smooth };
    let made = fillet(&mut work.shapes, &body.body, &body.topology, &[rounding], true)?;
    let made = work.after_edges(made, (&name, &body), &edges)?;
    work.put(&name, made)
}

fn bevelled(work: &mut Work) -> Result<()> {
    let (name, body, edges) = asked(work)?;
    let distance = work.number("distance")?;
    if distance <= 0.0 {
        return Err(Error::refused(format!("a bevel of {distance} mm")));
    }
    let bevel = Bevel { edges: edges.clone(), size: BevelSize::Equal(distance) };
    let made = chamfer(&mut work.shapes, &body.body, &body.topology, &[bevel])?;
    let made = work.after_edges(made, (&name, &body), &edges)?;
    work.put(&name, made)
}
