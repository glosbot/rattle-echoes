// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A set of test weights in its wooden block: each is turned so tall that it weighs what it should, and measured with
//! the largest error that each number can have.

use crate::draw::{arc, at, block, border, dots, line, rod, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Shapes, Vec3, cut,
    measures::{Mass, warranted},
    moved,
    solid::{Revolve, revolve},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "test_weights",
    name: "Set of test weights",
    about: "Scales are checked with weights whose mass is known together with its largest error. The operation does the \
            same for a body: volume, centre and moments come with a bound that the true value cannot leave. Here it \
            sets the height of each weight. The best class of real weights may be 0.5 mg wrong on a kilogram; the \
            measured mass is sure to less than a thousandth of that.",
    look_at: "The large weight on the right is cut open: a hole in its foot, and the orange ball is its centre of mass. \
              Make the hole deeper or the metal lighter, and the weights grow so that they weigh the same.",
    variants: &["a warranted error for each number"],
    settings: &[
        Setting::length("density", "Density of the metal, g/cm³", 8.4, 7.8, 8.9),
        Setting::length("hole", "Depth of the hole in the foot, % of the radius", 60.0, 10.0, 150.0),
    ],
    build,
};

/// What the weights should weigh in grams, and where each stands on the block.
const WEIGHTS: [(f64, f64, f64); 6] = [
    (1000.0, -28.0, 20.0),
    (500.0, 31.0, 24.0),
    (200.0, -44.0, -32.0),
    (200.0, -7.0, -32.0),
    (100.0, 24.0, -32.0),
    (50.0, 49.0, -32.0),
];
/// Half the size of the block along x and y, its height, and the play of a weight in its hole.
const BLOCK: Vec3 = Vec3::new(66.0, 56.0, 36.0);
const PLAY: f64 = 0.5;
/// The cut weight stands so far to the right.
const ASIDE: f64 = 115.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    // From g/cm³ to g/mm³.
    let (density, hole) = (values.number("density")? * 1e-3, values.number("hole")? / 100.0);
    stage.step(
        "Turn the weights",
        "Each is measured, and made taller by what is missing, divided by its cross section.",
    );
    let mut rack = Vec::new();
    let mut sockets = Vec::new();
    let mut parts = Vec::new();
    for (number, &(grams, x, y)) in WEIGHTS.iter().enumerate() {
        let radius = (grams / density / (2.3 * PI)).cbrt();
        let mut tall = 1.7 * radius;
        let first = turned(&mut stage.shapes, radius, tall, hole * radius)?;
        tall += (grams / density - solid(&stage.shapes, &first)?.amount.value) / (PI * radius * radius);
        let weight = turned(&mut stage.shapes, radius, tall, hole * radius)?;

        let mass = solid(&stage.shapes, &weight)?.with_density(density)?;
        if !mass.amount.holds(grams) && (mass.amount.value - grams).abs() > 1e-9 * grams {
            return Err(Error::broken("a weight has the wrong mass"));
        }
        let floor = BLOCK.z - 0.6 * radius;
        let stands = Matrix { origin: Vec3::new(x, y, floor), ..Matrix::IDENTITY };
        sockets.push(rod(&mut stage.shapes, stands.origin, stands.origin + Vec3::Z * BLOCK.z, radius + PLAY)?);
        rack.push(mass.placed(&stands)?);
        parts.push((format!("Weight {}, {grams} g", number + 1), moved(&mut stage.shapes, &weight, &stands)?));
        stage.proof(format!("Weight {}", number + 1), mass.amount.value, "g", grams);
        if number == 0 {
            stage
                .step("Cut open", "The front half of a second weight of 1 kg is away. The ball is its centre of mass.");
            show_open(stage, &weight, &mass, radius)?;
            let spin = mass.about(Vec3::ZERO, Vec3::Z)?;
            stage.note("Moment of the largest about its axis, g mm²", spin.value, "");
            stage.note("Its largest error, g mm²", spin.within, "");
            stage.note("Largest error of its mass, ng", mass.amount.within * 1e9, "");
            stage.note("Largest error of its centre, nm", mass.centre_within * 1e6, "");
        }
    }

    stage.step("Block", "A block of beech with a socket for each weight, half a millimetre wider than the weight.");
    let mut wood = block(&mut stage.shapes, Vec3::new(-BLOCK.x, -BLOCK.y, 0.0), BLOCK)?;
    for socket in &sockets {
        wood = cut(&stage.shapes, &wood, &[socket])?;
    }
    stage.show("Block", Look::Wood, wood)?;
    for (name, weight) in parts {
        stage.show(name, Look::Brass, weight)?;
    }

    stage.step("The whole set", "The numbers of placed parts add up, and so do their errors.");
    let set = Mass::together(&rack)?;
    stage.proof("All weights together", set.amount.value, "g", WEIGHTS.iter().map(|weight| weight.0).sum());
    stage.note("Largest error of that, ng", set.amount.within * 1e9, "");
    stage.note("Their common centre above the table", set.centre.z, "mm");
    Ok(())
}

/// Volume, centre and moments of a solid with their errors.
fn solid(shapes: &Shapes, body: &Body) -> Result<Mass> {
    warranted(shapes, body)?.solid.ok_or_else(|| Error::broken("a weight is not solid"))
}

/// A weight on the ground: a round body with a hole in its foot, a narrow neck and a knob to lift it by.
fn turned(shapes: &mut Shapes, radius: f64, tall: f64, deep: f64) -> Result<Body> {
    let (edge, bore) = (0.08 * radius, 0.3 * radius);
    let (neck, knob) = (0.16 * radius, 0.18 * radius);
    // The middles of the hollow of the neck and of the round of the knob stand this far from the axis.
    let out = 0.42 * radius;
    let top = tall + 2.0 * neck + 2.0 * knob;
    let outline = border([
        line(at(0.0, deep), at(bore, deep))?,
        line(at(bore, deep), at(bore, 0.0))?,
        line(at(bore, 0.0), at(radius - edge, 0.0))?,
        arc(at(radius - edge, edge), edge, -FRAC_PI_2, 0.0),
        line(at(radius, edge), at(radius, tall - edge))?,
        arc(at(radius - edge, tall - edge), edge, 0.0, FRAC_PI_2),
        line(at(radius - edge, tall), at(out, tall))?,
        arc(at(out, tall + neck), neck, -FRAC_PI_2, -3.0 * FRAC_PI_2),
        arc(at(out, top - knob), knob, -FRAC_PI_2, FRAC_PI_2),
        line(at(out, top), at(0.0, top))?,
        line(at(0.0, top), at(0.0, deep))?,
    ]);
    let place = Frame::new(Vec3::ZERO, -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("no plane"))?;
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    revolve(shapes, &Revolve { place, borders: &[outline], axis, start: 0.0, end: TAU, solid: true })
}

/// The back half of the weight on a wooden foot, with the ball at the centre of mass of the whole one.
fn show_open(stage: &mut Stage, weight: &Body, mass: &Mass, radius: f64) -> Result<()> {
    let shapes = &mut stage.shapes;
    let stands = Matrix { origin: Vec3::new(ASIDE, 0.0, 8.0), ..Matrix::IDENTITY };
    let front = block(shapes, Vec3::new(-99.0, -99.0, -1.0), Vec3::new(99.0, 0.0, 199.0))?;
    let half = cut(shapes, weight, &[&front])?;
    let half = moved(shapes, &half, &stands)?;
    let foot = [crate::draw::circle(Vec3::ZERO, radius + 8.0), round_hole(Vec3::ZERO, 0.2 * radius)];
    let foot = crate::draw::raise(shapes, &Frame::WORLD, &foot, 8.0)?;
    let foot = moved(shapes, &foot, &Matrix { origin: Vec3::X * ASIDE, ..Matrix::IDENTITY })?;
    let ball = dots(shapes, &[stands.point(mass.centre)], 7.0)?;
    stage.show("Weight of 1 kg, cut open", Look::Brass, half)?;
    stage.show("Foot of the cut weight", Look::Wood, foot)?;
    stage.mark("Centre of mass", ball)
}
