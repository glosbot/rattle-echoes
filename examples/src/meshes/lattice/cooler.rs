// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An oil cooler whose inside is one gyroid wall between two fluids.

use crate::draw::{block, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Shapes, Vec3, common, cut, join,
    lattice::{Skin, Wall, fill_body, join_round, mesh, skin},
    measure, pieces,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "cooler",
    name: "Oil cooler with a gyroid core",
    about: "One thin wall in the shape of a gyroid divides the inside of the housing into two rooms that never meet. Hot oil \
            flows through one and water through the other, everywhere only a wall apart.",
    look_at: "The housing is cut open. Beside it float the oil and the water that fill it: two nets of tunnels that go \
              through each other. Change the size of the cells and the thickness of the wall.",
    variants: &["gyroid and strut lattices, by a function in space, as a mesh"],
    settings: &[
        Setting::length("cell", "Size of a cell", 24.0, 22.0, 27.0),
        Setting::length("wall", "Thickness of the gyroid wall", 3.0, 2.6, 3.6),
        Setting::length("shell", "Thickness of the housing", 3.0, 2.5, 4.0),
    ],
    build,
};

/// The housing from its lowest corner, and the radii of the pipes outside and inside.
const SIZE: Vec3 = Vec3::new(64.0, 36.0, 36.0);
const PIPE: [f64; 2] = [9.0, 7.0];
/// The radius of the openings in the housing. Each pipe stands around it with a small step.
const OPENING: f64 = 6.5;
/// How far the mesh of the housing may be from the true wall.
const LIMIT: f64 = 0.6;
/// The width of the net in the fluids, and how far it may be from the true wall.
const FLUID: (f64, f64) = (4.0, 0.3);
/// The radius between the wall and the sides of the housing.
const ROUND: f64 = 3.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (cell, wall, shell) = (values.number("cell")?, values.number("wall")?, values.number("shell")?);
    let cells = Vec3::new(cell, cell, cell);
    let middle = SIZE * 0.5;
    // Oil goes in and out at the ends, water at the top, each where the room of its fluid is widest.
    let end = |x: f64, y: f64| Vec3::new(x, middle.y + y, 20.0);
    let oil = [(end(0.0, -4.0), -Vec3::X), (end(SIZE.x, 4.0), Vec3::X)];
    let top = |x: f64, y: f64| (Vec3::new(x, y, SIZE.z), Vec3::Z);
    let water = [top(10.0, 18.0), top(54.0, 20.0)];

    stage.step("Housing with four pipes", "A solid block. Oil goes in and out at its ends, water at the top.");
    let shapes = &mut stage.shapes;
    let mut raw = block(shapes, Vec3::ZERO, SIZE)?;
    for (place, out) in oil.into_iter().chain(water) {
        let tube = pipe(shapes, place, out)?;
        raw = join(shapes, &[&raw, &tube])?;
    }
    stage.before("Solid block with pipes", raw.clone())?;

    stage.step(
        "Core",
        "One function fills it: a solid skin, the gyroid wall that grows into it with a rounding, and under each pipe an opening that lies only where the \
         room of its own fluid is, so that the two cannot mix.",
    );
    // The pattern lies so that no corner of the housing cuts a pocket off from its room, at any setting.
    let first = middle + Vec3::new(0.5, 0.25, 0.0) * cell;
    let [gyroid, below, above] =
        [Wall::Thick(wall), Wall::Below, Wall::Above].map(|own| skin(Skin::Gyroid, cells, own));
    let (gyroid, rooms) = (gyroid?, [below?, above?]);
    let gyroid = |p: Vec3| gyroid(p - first);
    // Half of the wall stays beside each opening. The function grows by about 1.5 for each radian.
    let edge = 0.75 * wall * TAU / cell;
    let open = |p: Vec3, (place, out): (Vec3, Vec3)| {
        let from = p - place;
        let depth = from.dot(out);
        ((from - out * depth).length() - OPENING).max(depth - 1.0).max(-depth - shell - 0.4)
    };
    let sides = |p: Vec3| {
        let beside = (p - middle).x.abs() - middle.x;
        -beside.max((p.y - middle.y).abs() - middle.y).max((p.z - middle.z).abs() - middle.z) - shell
    };
    // The wall grows into the sides with a rounding, as oil and water like it.
    let grown = join_round(&gyroid, sides, ROUND);
    let metal = |p: Vec3| {
        let solid = grown(p);
        let hole = |room: usize, places: [(Vec3, Vec3); 2]| {
            places
                .into_iter()
                .map(|place| open(p, place).max(rooms[room](p - first) + edge))
                .fold(f64::INFINITY, f64::min)
        };
        solid.max(-hole(0, oil)).max(-hole(1, water))
    };
    let housing = fill_body(&mut stage.shapes, &raw, &metal, 0.0, 1.25 * wall, LIMIT)?;
    stage.note("Triangles of the housing", housing.mesh.triangles.len() as f64, "");
    let whole = measure(&stage.shapes, &housing)?.volume;
    stage.note("Volume of the metal", whole, "mm³");

    stage.step("Cut open", "The front half is taken away. Both halves together have the volume of the whole.");
    let front = block(&mut stage.shapes, Vec3::new(-50.0, -50.0, -50.0), Vec3::new(150.0, middle.y, 150.0))?;
    let half = cut(&stage.shapes, &housing, &[&front])?;
    let other = common(&stage.shapes, &[&housing, &front])?;
    let [back, gone] = [&half, &other].map(|body| measure(&stage.shapes, body).map(|sizes| sizes.volume));
    stage.proof("Both halves together", back? + gone?, "mm³", whole);
    stage.show("Housing, cut open", Look::Aluminium, half)?;
    stage.tool("Front half", other)?;

    stage.step(
        "Oil and water",
        "What fills the two rooms, as two bodies of their own, without what stands in the pipes.",
    );
    for (name, look, room, y) in [("Oil", Look::Red, &rooms[0], -48.0), ("Water", Look::Blue, &rooms[1], -96.0)] {
        let fluid = mesh(&|p| room(p - first).max(-grown(p)), Vec3::ZERO, SIZE, FLUID.0, FLUID.1)?;
        stage.note(format!("Volume of the {}", name.to_lowercase()), fluid.volume(), "mm³");
        let aside = Matrix { origin: Vec3::Y * y, ..Matrix::IDENTITY };
        let fluid = fluid.moved(&aside)?.body(&mut stage.shapes)?;
        stage.proof(format!("Pieces of the {}", name.to_lowercase()), pieces(&fluid)?.len() as f64, "", 1.0);
        stage.show(name, look, fluid)?;
    }
    Ok(())
}

/// A pipe with a collar at its end. It reaches a little into the housing, but its bore does not.
fn pipe(shapes: &mut Shapes, from: Vec3, out: Vec3) -> Result<Body> {
    let whole = rod(shapes, from - out, from + out * 14.0, PIPE[0])?;
    let collar = rod(shapes, from + out * 11.0, from + out * 14.0, PIPE[0] + 2.0)?;
    let bore = rod(shapes, from, from + out * 15.0, PIPE[1])?;
    let whole = join(shapes, &[&whole, &collar])?;
    cut(shapes, &whole, &[&bore])
}
