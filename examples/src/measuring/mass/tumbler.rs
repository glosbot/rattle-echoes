// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A tumbler toy: a hollow figure with a weight low in its round bottom, which therefore stands up again.

use super::tumbler_figure::{dress, head, outer, spans};
use crate::draw::{arc, at, border, dots, line, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Shapes, Vec3, measure, moved, sketch,
    solid::{Revolve, revolve},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "tumbler",
    name: "Tumbler toy that stands up again",
    about: "A toy figure with a round bottom, a thin plastic shell and a metal weight inside. The operation measures the \
            volume and centre of mass of the shell and of the weight, whose upper part is a spline surface. Both centres \
            together give the centre of mass of the toy. While it lies below the centre of the round bottom, the toy \
            stands up again.",
    look_at: "The middle figure is cut open: the orange ball is the centre of mass, the orange line marks the centre \
              of the round bottom. The right one is tipped: the arrow is its weight, which pulls beside the point of \
              contact and turns it back. Make the weight small or the head tall until the ball rises above the line.",
    variants: &["volume, area, centre of flat and round bodies", "the same with spline faces"],
    settings: &[
        Setting::length("ballast", "Height of the metal weight", 14.0, 1.0, 26.0),
        Setting::choice("metal", "Metal of the weight", &["iron", "lead", "aluminium"]),
        Setting::length("tall", "Height of the figure", 118.0, 104.0, 160.0),
        Setting::angle("tilt", "Tilt of the right figure", 35.0, 10.0, 60.0),
    ],
    build,
};

/// The radius of the round bottom, which is also the height of its centre, and the thickness of the shell there.
pub(super) const ROUND: f64 = 40.0;
const WALL: f64 = 2.4;
/// Densities in g per cm³: the plastic of the shell, then the metals to choose.
const PLASTIC: f64 = 1.05;
const METALS: [f64; 3] = [7.85, 11.3, 2.7];
/// How far apart the three figures stand.
const APART: f64 = 120.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (high, tall, tilt) = (values.number("ballast")?, values.number("tall")?, values.angle("tilt")?);
    let metal = METALS[values.number("metal")? as usize];
    let head = head(tall);
    // The inner side is the outer one made smaller about the centre of the round bottom.
    let small = (ROUND - WALL) / ROUND;
    let shrunk = |p: Vec3| Vec3::new(p.x * small, (p.y - ROUND) * small + ROUND, 0.0);
    let inside: Vec<Vec3> = head.iter().map(|p| shrunk(*p)).collect();
    let (upper, lower) = (spans(&head)?, spans(&inside)?);
    let outline = border([
        arc(at(0.0, ROUND), ROUND, -PI / 2.0, 0.0),
        upper[0].clone(),
        upper[1].clone(),
        upper[2].clone(),
        line(at(0.0, tall), shrunk(at(0.0, tall)))?,
        lower[2].reversed(),
        lower[1].reversed(),
        lower[0].reversed(),
        arc(at(0.0, ROUND), ROUND - WALL, 0.0, -PI / 2.0),
        line(at(0.0, WALL), at(0.0, 0.0))?,
    ]);

    stage.step(
        "Shell",
        format!("The outline is a quarter circle with a spline above it, turned around. The wall is {WALL} mm."),
    );
    let cut = turned(&mut stage.shapes, &[outline], PI)?;
    // The whole toy looks the same from outside without its inner face.
    let skin = border([
        arc(at(0.0, ROUND), ROUND, -PI / 2.0, 0.0),
        upper[0].clone(),
        upper[1].clone(),
        upper[2].clone(),
        line(at(0.0, tall), at(0.0, 0.0))?,
    ]);
    let skin = turned(&mut stage.shapes, &[skin], TAU)?;

    stage.step("Weight", format!("A metal cap, {high} mm high, that fills the bottom of the shell."));
    let inner = ROUND - WALL;
    let open = (1.0 - high / inner).acos();
    let cap = border([
        arc(at(0.0, ROUND), inner, -PI / 2.0, open - PI / 2.0),
        line(at(inner * open.sin(), WALL + high), at(0.0, WALL + high))?,
        line(at(0.0, WALL + high), at(0.0, WALL))?,
    ]);
    let weight_cut = turned(&mut stage.shapes, &[cap], PI)?;

    stage.step(
        "Measure",
        "Volume and centre of shell and weight, beside the formulas. Their weighted mean is the toy's.",
    );
    // One half of each is enough: the other half is the same, and its centre lies at the same height.
    let (one, two) = (measure(&stage.shapes, &cut)?, measure(&stage.shapes, &weight_cut)?);
    let (volume, moment) = outer(&head)?;
    // A shell between two bodies of the same shape: what is left after taking away the smaller one.
    let hollow = volume * (1.0 - small.powi(3));
    let lever = moment * (1.0 - small.powi(4));
    let filled = PI * high * high * (3.0 * inner - high) / 3.0;
    let below = 3.0 * (2.0 * inner - high).powi(2) / (4.0 * (3.0 * inner - high));
    stage.proof("Volume of the shell", 2.0 * one.volume, "mm³", hollow);
    stage.proof("Centre of the shell, height", one.centre.z, "mm", ROUND + lever / hollow);
    stage.proof("Volume of the weight", 2.0 * two.volume, "mm³", filled);
    stage.proof("Centre of the weight, height", two.centre.z, "mm", ROUND - below);
    let (light, heavy) = (2.0 * one.volume * PLASTIC, 2.0 * two.volume * metal);
    let height = (one.centre.z * light + two.centre.z * heavy) / (light + heavy);
    let expected = ROUND + (lever * PLASTIC - filled * below * metal) / (hollow * PLASTIC + filled * metal);
    stage.proof("Centre of mass of the toy, height", height, "mm", expected);
    stage.note("Mass of the toy, g", (light + heavy) / 1000.0, "");
    stage.note("How far it lies below the centre of the round bottom (below 0: falls over)", ROUND - height, "mm");

    stage.step("Toys", "One whole, one cut open, and one cut open and tipped, on a board.");
    let left = Matrix { origin: Vec3::X * -APART, ..Matrix::IDENTITY };
    let whole = moved(&mut stage.shapes, &skin, &left)?;
    stage.show("Toy", Look::Red, whole)?;
    dress(stage, &head, &left)?;
    stage.show("Toy, cut open", Look::Blue, cut.clone())?;
    stage.show("Weight, cut open", Look::Brass, weight_cut.clone())?;
    let centre = Vec3::new(0.0, -0.5, height);
    marks(stage, "", centre, &Matrix::IDENTITY)?;

    // Rolled along the floor without slipping: the centre of the bottom goes to the side by the arc that has rolled.
    let pivot = Vec3::Z * ROUND;
    let (sin, cos) = tilt.sin_cos();
    let turn = Matrix { x: Vec3::new(cos, 0.0, -sin), y: Vec3::Y, z: Vec3::new(sin, 0.0, cos), origin: Vec3::ZERO };
    let over = APART + ROUND * tilt;
    let tipped = Matrix { origin: pivot - turn.vector(pivot) + Vec3::X * over, ..turn };
    let leaning = moved(&mut stage.shapes, &cut, &tipped)?;
    stage.show("Tipped toy", Look::Green, leaning)?;
    let leaning = moved(&mut stage.shapes, &weight_cut, &tipped)?;
    stage.show("Tipped weight", Look::Brass, leaning)?;
    let centre = tipped.point(Vec3::new(0.0, -0.5, height));
    marks(stage, "Tipped: ", centre, &tipped)?;
    // The weight of the toy, down to the board, and the upright line through the point of contact.
    let weight = crate::draw::arrow(&mut stage.shapes, centre - Vec3::Y * 4.0, Vec3::new(centre.x, -4.5, 1.0), 2.6)?;
    stage.mark("Pull of its weight", weight)?;
    let contact = line(Vec3::new(over, -1.0, 0.0), Vec3::new(over, -1.0, ROUND + 22.0))?;
    let contact = wires(&mut stage.shapes, [&contact], 1.4)?;
    stage.mark("Upright through the point of contact", contact)?;

    let edge = APART + ROUND + 40.0 * tilt + 20.0;
    let board =
        crate::draw::block(&mut stage.shapes, Vec3::new(-APART - 60.0, -48.0, -6.0), Vec3::new(edge, 48.0, 0.0))?;
    stage.show("Board", Look::Wood, board)
}

/// The ball at the centre of mass and the line at the height of the centre of the round bottom.
fn marks(stage: &mut Stage, name: &str, centre: Vec3, place: &Matrix) -> Result<()> {
    let ball = dots(&mut stage.shapes, &[centre], 10.0)?;
    stage.mark(format!("{name}Centre of mass"), ball)?;
    let level = |x: f64| place.point(Vec3::new(x, -0.6, ROUND));
    let across = line(level(-ROUND + 3.0), level(ROUND - 3.0))?;
    let across = wires(&mut stage.shapes, [&across], 1.6)?;
    stage.mark(format!("{name}Centre of the round bottom"), across)
}

/// Turns an outline, drawn as radius and height, about the upright axis. Half a turn leaves the back half.
fn turned(shapes: &mut Shapes, borders: &[sketch::Border], angle: f64) -> Result<Body> {
    let place = Frame::new(Vec3::ZERO, -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("no plane"))?;
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    revolve(shapes, &Revolve { place, borders, axis, start: 0.0, end: angle, solid: true })
}
