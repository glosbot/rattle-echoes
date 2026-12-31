// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A set of wooden building blocks for small children: no sharp edge, no sharp point.

use super::{painted, steiner};
use crate::draw::{at, block, circle, level, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Vec3, cut,
    edge::round_all,
    measure, moved,
    solid::{End, cone},
    topology,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "toy_blocks",
    name: "Wooden building blocks",
    about: "Building blocks for small children must not have sharp edges or points. A ball rolls over each of them: straight \
            edges, the rims of the round ones, the curved edges of the arch and even the tip of the cone become round. The \
            flat faces stay where they were, so the blocks still stand and stack.",
    look_at: "In front the blocks are painted: red is what the ball made. Look at the tip of the cone and at the edge of \
              the arch. Behind stand the same blocks as they come out of the workshop. The sharp ones can be switched on.",
    variants: &["every outer edge and corner, as rolled over by a ball"],
    settings: &[
        Setting::length("radius", "Radius of all edges and corners", 3.0, 1.0, 3.5),
        Setting::length("module", "Edge of the cube", 30.0, 24.0, 36.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (r, a) = (values.number("radius")?, values.number("module")?);
    // Width and height of the roof, radius of the round ones
    let (wide, high, round) = (2.0 * a, 0.8 * a, 0.45 * a);

    stage.step("Sharp blocks", format!("Cube, arch, roof, pillar and cone, on a measure of {a} mm."));
    let shapes = &mut stage.shapes;
    let cube = block(shapes, Vec3::ZERO, Vec3::new(a, a, a))?;
    let arch = block(shapes, Vec3::new(1.4 * a, 0.0, 0.0), Vec3::new(3.4 * a, a, a))?;
    let under = Vec3::new(2.4 * a, -a, 0.0);
    let bore = rod(shapes, under, under + Vec3::Y * (3.0 * a), 0.6 * a)?;
    let arch = cut(shapes, &arch, &[&bore])?;
    // Seen from the front: x to the right, y up.
    let front = Frame { origin: Vec3::new(3.8 * a, a, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let gable = polygon(&[at(0.0, 0.0), at(wide, 0.0), at(a, high)])?;
    let roof = raise(shapes, &front, &[gable], a)?;
    let pillar = raise(shapes, &level(0.0), &[circle(at(1.2 * a, 2.0 * a), round)], 1.4 * a)?;
    let foot = Vec3::new(3.6 * a, 2.0 * a, 0.0);
    let tall = 1.4 * a;
    let tip = cone(shapes, End { centre: foot, radius: round }, End { centre: foot + Vec3::Z * tall, radius: 0.0 })?;

    // What Steiner's formula gives for the convex ones
    let edge = a - 2.0 * r;
    let cube_wanted = steiner(edge.powi(3), 6.0 * edge * edge, 3.0 * PI * edge, r);
    let slope = high.hypot(a);
    let inside = a * high / (a + slope);
    let k = (inside - r) / inside;
    let (area, about, long) = (a * high * k * k, (wide + 2.0 * slope) * k, a - 2.0 * r);
    let roof_wanted = steiner(area * long, 2.0 * area + about * long, 0.5 * PI * about + PI * long, r);
    let (small, h) = (round - r, tall - 2.0 * r);
    let pillar_wanted = steiner(PI * small * small * h, 2.0 * PI * small * (small + h), PI * h + PI * PI * small, r);
    let side = round.hypot(tall);
    let inside = round * tall / (round + side);
    let k = (inside - r) / inside;
    let bend = (PI * round * (PI - (tall / round).atan()) + PI * tall) * k;
    let cone_wanted =
        steiner(PI * round * round * tall / 3.0 * k.powi(3), PI * round * (round + side) * k * k, bend, r);

    let blocks: [(&str, Body, Option<f64>); 5] = [
        ("Cube", cube, Some(cube_wanted)),
        ("Arch", arch, None),
        ("Roof", roof, Some(roof_wanted)),
        ("Pillar", pillar, Some(pillar_wanted)),
        ("Cone", tip, Some(cone_wanted)),
    ];
    for (name, sharp, wanted) in blocks {
        stage
            .step(format!("Roll over the {}", name.to_lowercase()), format!("A ball of {r} mm, all over in one call."));
        stage.before(format!("Sharp {}", name.to_lowercase()), sharp.clone())?;
        let faces = topology(&stage.shapes, &sharp)?;
        let body = round_all(&mut stage.shapes, &sharp, &faces, r)?;
        let volume = measure(&stage.shapes, &body)?.volume;
        match wanted {
            Some(wanted) => stage.proof(format!("Volume, {}", name.to_lowercase()), volume, "mm³", wanted),
            None => stage.note(format!("Volume, {}", name.to_lowercase()), volume, "mm³"),
        }
        painted(stage, name, &sharp, &body, Look::Wood, Look::Red)?;
        let back = Matrix { origin: Vec3::Y * (4.0 * a), ..Matrix::IDENTITY };
        let twin = moved(&mut stage.shapes, &body, &back)?;
        stage.show(format!("{name} as it comes out"), Look::Wood, twin)?;
    }
    Ok(())
}
