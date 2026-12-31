// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The stem of a hip joint with a porous coat into which bone can grow.

use crate::draw::{block, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Matrix, Result, Vec3, cut,
    lattice::{Bar, Skin, Wall, bars, join_round, mesh, skin_by},
    measure,
    solid::sphere,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "hip",
    name: "Short hip joint with a porous stem",
    about: "The stem goes into the thigh bone. Its upper part has a coat full of pores, so that bone grows into it and \
            holds it. Stem and coat are functions in space: round bars that flow into each other, and a skin whose cells \
            lie around them.",
    look_at: "Compare the whole joint with the one that is cut open: the coat grows out of a solid core. Change how \
              many pores there are around the stem and along it, and the thickness of the coat.",
    variants: &["gyroid and strut lattices, by a function in space, as a mesh"],
    settings: &[
        Setting::count("rows", "Rows of pores along the stem", 3, 2, 4),
        Setting::count("count", "Pores around the stem", 6, 5, 8),
        Setting::length("coat", "Thickness of the coat", 6.0, 5.0, 7.0),
        Setting::length("round", "Rounding between neck and stem", 8.0, 3.0, 12.0),
    ],
    build,
};

/// The middle of the ball, and where the neck begins.
const BALL: Vec3 = Vec3::new(34.0, 0.0, 30.0);
const NECK: Vec3 = Vec3::new(0.0, 0.0, 0.0);
/// The lower end of the stem, and the heights between which the coat lies.
const END: Vec3 = Vec3::new(4.0, 0.0, -80.0);
const COAT: [f64; 2] = [-60.0, -16.0];
/// The height of the solid ring at each end of the coat.
const RING: f64 = 2.0;
/// The width of the net, and how far the mesh may be from the true surface.
const STEP: f64 = 4.0;
const LIMIT: f64 = 0.35;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (rows, count) = (f64::from(values.count("rows")?), f64::from(values.count("count")?));
    let (coat, round) = (values.number("coat")?, values.number("round")?);

    stage.step("Core", "Two bars that get thinner, the stem and the neck, with a rounding between them.");
    let stem = bars(&[Bar { from: NECK, to: END, radius: [13.0, 6.0] }])?;
    let neck = bars(&[Bar { from: NECK, to: BALL, radius: [10.0, 6.5] }])?;
    let core = join_round(&stem, &neck, round);
    let (low, high) = (Vec3::new(-22.0, -22.0, -90.0), Vec3::new(45.0, 22.0, 42.0));
    let smooth = mesh(&core, low, high, STEP, LIMIT)?;
    let inner = smooth.volume();
    let smooth = smooth.body(&mut stage.shapes)?;
    stage.before("Core without its coat", smooth)?;

    stage.step(
        "Coat",
        "One half of a primitive skin, whose cells run around the stem. Its rooms are the pores, \
         which open outwards. A ring of solid metal closes the coat at both ends.",
    );
    // Whole rows of pores between two rings of solid metal. Halfway between two rows there is most metal.
    let [pores_from, pores_to] = [COAT[0] + RING, COAT[1] - RING];
    let size = (pores_to - pores_from) / rows;
    // Cells around the axis, from the core outwards and downwards: whole ones around, so that they close.
    let cells = |p: Vec3| {
        let axis = (END - NECK) * (p.z / END.z);
        let (around, out) = ((p.y - axis.y).atan2(p.x - axis.x) / TAU, stem(p) - coat / 2.0);
        Vec3::new(around * count, 0.5 + out / size, 0.5 + (p.z - pores_to) / size)
    };
    let pores = skin_by(Skin::Primitive, cells, |_| Wall::Below);
    let place = |p: Vec3| (stem(p) - coat).max(p.z - COAT[1]).max(COAT[0] - p.z);
    // Far from its place and deep in the core nobody asks for the pores, which take long.
    let grown = |p: Vec3| {
        if place(p) > 4.0 || stem(p) < -4.0 {
            return place(p);
        }
        // How far the place is from the rooms between the two rings
        let rings = (pores_from - p.z).max(p.z - pores_to);
        place(p).max(pores(p).min(-rings))
    };
    // The coat grows out of the core with a rounding, and both are one function.
    let joined = join_round(&core, grown, 3.0);
    let whole = mesh(&joined, low, high, STEP, LIMIT)?;
    let body = whole.body(&mut stage.shapes)?;
    let sizes = measure(&stage.shapes, &body)?;
    stage.proof("Volume, as a mesh and as a body", whole.volume(), "mm³", sizes.volume);
    stage.note("Triangles", whole.triangles.len() as f64, "");
    let full = mesh(&|p| core(p).min(place(p)), low, high, STEP, LIMIT)?.volume();
    stage.note("Part of the coat that is metal", (whole.volume() - inner) / (full - inner), "");
    stage.show("Stem", Look::Aluminium, body)?;

    stage.step("Ball", "A ball of 32 mm with a bore sits on the neck and turns in the hip.");
    let ball = sphere(&mut stage.shapes, BALL, 16.0)?;
    let along = (BALL - NECK).unit().ok_or_else(|| Error::argument("a neck without a length"))?;
    let bore = rod(&mut stage.shapes, BALL - along * 30.0, BALL + along * 7.0, 8.0)?;
    let ball = cut(&stage.shapes, &ball, &[&bore])?;
    stage.show("Ball", Look::White, ball)?;

    stage.step("Cut open", "The same stem without its front half, moved to the side.");
    let aside = Matrix { origin: Vec3::X * 72.0, ..Matrix::IDENTITY };
    let copy = whole.moved(&aside)?.body(&mut stage.shapes)?;
    let front = block(&mut stage.shapes, Vec3::new(0.0, -60.0, -150.0), Vec3::new(200.0, 0.0, 80.0))?;
    let half = cut(&stage.shapes, &copy, &[&front])?;
    stage.show("Stem, cut open", Look::Blue, half)
}
