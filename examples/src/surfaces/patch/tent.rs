// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A festival tent: one cloth between its corners, over two masts and a rope.

use super::cut_off;
use crate::draw::{arrow, dots, line, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Result, Vec3,
    curve::{Segment, Spline},
    surface::{
        Surface,
        patches::{Inside, Limits, Side, filled, whole},
    },
};
use std::f64::consts::TAU;
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "tent",
    name: "Festival tent",
    about: "The model of a big tent, 1 to 50. Its cloth hangs between poles in a circle and is closed by one patch that has \
            as many sides as there are poles. Two masts push it up from below: the patch goes through their tips. A rope \
            between the masts lies in the cloth as well, so it makes a ridge.",
    look_at: "Raise the masts: the cloth follows their tips, and its border stays where it is. Switch the rope off and the \
              cloth sinks between the masts.",
    variants: &[
        "also through given points and curves inside",
        "any number of sides, smooth, touching the neighbours (G0, G1, G2)",
    ],
    settings: &[
        Setting::count("poles", "Poles around it", 8, 5, 12),
        Setting::length("mast", "Height of the masts", 92.0, 60.0, 120.0),
        Setting::length("sag", "Sag of the border between the poles", 9.0, 0.0, 14.0),
        Setting::switch("rope", "Rope between the masts", true),
    ],
    build,
};

/// The half length and half width of the tent, the height of its poles, and how far the masts stand from the middle.
const LONG: f64 = 130.0;
const WIDE: f64 = 88.0;
const POLE: f64 = 36.0;
const MAST: f64 = 46.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (poles, mast, sag) = (values.count("poles")?, values.number("mast")?, values.number("sag")?);

    stage.step("Poles", format!("{poles} poles, 36 mm high, that lean outwards. A rope pulls each of them outwards."));
    let out = |pole: u32, far: f64, z: f64| {
        let angle = TAU * (f64::from(pole) + 0.5) / f64::from(poles);
        Vec3::new((LONG + far) * angle.cos(), (WIDE + far) * angle.sin(), z)
    };
    let tips: Vec<Vec3> = (0..poles).map(|pole| out(pole, 0.0, POLE)).collect();
    let bars = tips
        .iter()
        .enumerate()
        .map(|(pole, tip)| rod(&mut stage.shapes, out(pole as u32, -7.0, 0.0), *tip - Vec3::Z * 0.8, 1.3));
    let bars = together(&bars.collect::<Result<Vec<_>>>()?)?;
    stage.show("Poles", Look::Wood, bars)?;
    let ropes = tips
        .iter()
        .enumerate()
        .map(|(pole, tip)| line(*tip + (out(pole as u32, 1.0, POLE) - *tip), out(pole as u32, 30.0, 0.0)));
    let ropes = wires(&mut stage.shapes, &ropes.collect::<Result<Vec<_>>>()?, 0.7)?;
    stage.show("Ropes to the ground", Look::Grey, ropes)?;
    let pegs: Vec<Vec3> = (0..poles).map(|pole| out(pole, 30.0, 0.0)).collect();
    let pegs = dots(&mut stage.shapes, &pegs, 3.0)?;
    stage.show("Pegs", Look::Black, pegs)?;

    stage.step(
        "Border of the cloth",
        format!("From pole to pole, {sag} mm lower in the middle and pulled inwards a little."),
    );
    let sides = (0..poles as usize).map(|side| {
        let (from, to) = (tips[side], tips[(side + 1) % tips.len()]);
        let half = (from + to) / 2.0;
        // A curve of degree 2 goes half as far as its middle point pulls.
        bent(&[from, half * (1.0 - sag * 0.012) + Vec3::Z * (POLE - half.z * (1.0 - sag * 0.012) - 2.0 * sag), to])
    });
    let sides: Vec<Segment> = sides.collect();
    let seam = wires(&mut stage.shapes, &sides, 1.4)?;
    stage.mark("Border", seam)?;

    stage.step(
        "Masts and rope",
        format!("The tips of the masts, {mast} mm high, are points of the cloth. The rope is a curve in it."),
    );
    let tops = [Vec3::new(-MAST, 0.0, mast), Vec3::new(MAST, 0.0, mast)];
    let mut masts = Vec::new();
    for top in tops {
        masts.push(rod(&mut stage.shapes, Vec3::new(top.x, 0.0, 0.0), top - Vec3::Z * 1.0, 2.2)?);
    }
    stage.show("Masts", Look::Wood, together(&masts)?)?;
    let mut inside = Inside { points: tops.to_vec(), curves: Vec::new() };
    if values.is_on("rope")? {
        let rope = bent(&[tops[0], Vec3::new(0.0, 0.0, mast - 16.0), tops[1]]);
        let seen = wires(&mut stage.shapes, std::slice::from_ref(&rope), 1.6)?;
        stage.mark("Rope", seen)?;
        inside.curves.push(rope);
    }

    stage.step("Cloth", "One patch: it keeps the whole border, both tips and the rope, and bends as little as it can.");
    let free: Vec<Side> = sides.iter().cloned().map(Side::free).collect();
    let patch = filled(&free, &inside, None, &Limits { gap: 1e-3, ..Limits::USUAL })?;
    stage.note("Largest distance of the cloth from border, tips and rope", patch.gap, "mm");
    let surface = Surface::Spline(Arc::new(patch.surface.clone()));
    let foot = surface.nearest(tops[1]);
    stage.proof("Height of the cloth at the tip of a mast", surface.point(foot.u, foot.v).z, "mm", mast);
    let cloth = cut_off(&mut stage.shapes, patch, &sides, Vec3::Z)?;
    stage.show("Cloth", Look::White, cloth)?;

    stage.step("Flags", "One on each mast.");
    let mut flags = Vec::new();
    for top in tops {
        flags.push(arrow(&mut stage.shapes, top + Vec3::Z * 2.0, top + Vec3::Z * 20.0, 1.2)?);
    }
    stage.show("Flags", Look::Red, together(&flags)?)
}

/// A curve that begins at the first point, ends at the last one, and is pulled by those between them.
fn bent(points: &[Vec3; 3]) -> Segment {
    let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    whole(Spline { degree: 2, knots, points: points.to_vec(), weights: Vec::new() })
}
