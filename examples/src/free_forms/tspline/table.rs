// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A side table whose foot branches like a tree: a skin around a network of links, cut flat for the floor and the glass.

use super::{CAGE, EXACT, bars};
use crate::draw::{block, circle, level, raise};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::form::{Faces, Limits, Node, PipeOptions, along_normals, pipe, smooth_body};
use echoes_kernel::{Result, Vec3, cut};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "table",
    name: "Side table with a branching foot",
    about: "The foot is drawn as straight links between points with a radius each. A skin of flat faces grows around them, \
            and its smooth surface runs from every leg over the trunk into every branch without an edge. The exact body is \
            then cut flat, for the floor and for the glass.",
    look_at: "The bars are the cage around the smooth foot. Change the number of legs and \
              branches: the joints form anew by themselves. The cut ends are flat faces like those of any other body.",
    variants: &[CAGE, EXACT],
    settings: &[
        Setting::count("legs", "Legs", 3, 3, 5),
        Setting::count("branches", "Branches", 4, 3, 5),
        Setting::length("height", "Height", 480.0, 400.0, 560.0),
        Setting::length("spread", "Spread of the legs", 190.0, 150.0, 220.0),
        Setting::length("trunk", "Half width of the trunk", 24.0, 18.0, 28.0),
    ],
    build,
};

const GLASS: f64 = 10.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (height, spread, trunk) = (values.number("height")?, values.number("spread")?, values.number("trunk")?);
    let (legs, branches) = (values.count("legs")?, values.count("branches")?);

    stage.step("Links", "The trunk, and a leg or a branch for every end. All ends reach 30 mm beyond the later cuts.");
    let mut nodes = vec![
        Node { place: Vec3::Z * (0.36 * height), radius: trunk },
        Node { place: Vec3::Z * (0.60 * height), radius: trunk },
    ];
    let mut links = vec![[0, 1]];
    for (from, count, end) in [(0, legs, -30.0), (1, branches, height + 30.0)] {
        for i in 0..count {
            let angle = TAU * (f64::from(i) + 0.5 * f64::from(from)) / f64::from(count);
            let out = Vec3::new(angle.cos(), angle.sin(), 0.0);
            let last = nodes.len() as u32;
            let knee = if from == 0 { 0.22 * height } else { 0.74 * height };
            nodes.push(Node { place: out * (0.55 * spread) + Vec3::Z * knee, radius: 0.72 * trunk });
            nodes.push(Node { place: out * spread + Vec3::Z * end, radius: 0.55 * trunk });
            links.extend([[from, last], [last, last + 1]]);
        }
    }

    stage.step("Skin", "A tube with four sides around each link, joined around every point where links meet.");
    let cage = pipe(&nodes, &links, &PipeOptions { along: 1 })?;
    // The smooth surface lies inside of the cage: a little more brings it back to the asked thickness
    let all: Vec<u32> = (0..cage.points.len() as u32).collect();
    let cage = along_normals(&cage, &all, 0.08 * trunk)?;
    let wires = bars(&mut stage.shapes, &cage, 3.0)?;
    stage.mark("Cage", wires)?;

    stage.step("Exact body", "The smooth surface of the skin as a solid of spline faces.");
    let (whole, smooth) = smooth_body(&mut stage.shapes, &cage, Faces::Large, &Limits::default())?;
    stage.before("Foot before the cuts", whole.clone())?;
    stage.note("Spline faces", smooth.faces.faces.len() as f64, "");
    stage.note("Largest distance from the true surface", smooth.gap, "mm");

    stage.step("Cut flat", "Two blocks take away what lies below the floor and above the glass.");
    let wide = 2.0 * spread;
    let below = block(&mut stage.shapes, Vec3::new(-wide, -wide, -100.0), Vec3::new(wide, wide, 0.0))?;
    let above = block(&mut stage.shapes, Vec3::new(-wide, -wide, height), Vec3::new(wide, wide, height + 100.0))?;
    let foot = cut(&stage.shapes, &whole, &[&below, &above])?;
    let heights = foot.mesh.points.iter().map(|p| p.z);
    let (low, high) = heights.fold((f64::MAX, f64::MIN), |(low, high), z| (low.min(z), high.max(z)));
    stage.proof("Height of the foot", high - low, "mm", height);
    stage.show("Foot", Look::Wood, foot)?;

    stage.step("Glass", "A round pane lies on the flat ends of the branches.");
    let pane = raise(&mut stage.shapes, &level(height), &[circle(Vec3::ZERO, spread + 45.0)], GLASS)?;
    stage.show("Glass", Look::Clear, pane)
}
