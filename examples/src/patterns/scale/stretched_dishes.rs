// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A set of soap dishes: one round dish, brought to an oval, and the oval one made larger.

use crate::draw::{border, line};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Frame, Matrix, Result, Vec3,
    deform::transformed,
    edge::{Radius, Rounding, fillet},
    measure, moved,
    solid::{End, Revolve, cone, resized, revolve},
    topology,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "stretched_dishes",
    name: "Oval soap dishes",
    about: "A round dish turned from one outline is stretched to an oval: round walls become elliptical ones and the \
            slanted ones spline surfaces. A tray is the same oval dish made larger, and the cake of soap is a round \
            one with soft edges brought to an oval.",
    look_at: "Switch on the round dish that was there before. Set length and width apart; make them equal and the dish \
              is round again.",
    variants: &[
        "unevenly: cylinders become elliptical, faces become splines",
        "evenly, curved bodies more than 1.25 times as large",
    ],
    settings: &[
        Setting::length("length", "Length of the small dish", 92.0, 70.0, 110.0),
        Setting::length("width", "Width of the small dish", 62.0, 48.0, 78.0),
        Setting::factor("larger", "Size of the tray beside the dish", 1.6, 1.3, 2.0),
    ],
    build,
};

/// Radius of the round dish at its rim, and its height.
const RADIUS: f64 = 30.0;
const HEIGHT: f64 = 13.0;
/// The inside floor of the dish.
const FLOOR: f64 = 3.0;
/// The cake of soap, along x, y and z.
const SOAP: [f64; 3] = [46.0, 30.0, 12.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (length, width) = (values.number("length")?, values.number("width")?);
    let larger = values.number("larger")?;

    stage.step("Round dish", "An outline turned once around the upright axis: a foot, a slanted wall and a rim.");
    // Distance from the axis and height, around the cross section
    let corners = [(0.0, 0.0), (22.0, 0.0), (RADIUS, HEIGHT), (RADIUS - 3.0, HEIGHT), (20.5, FLOOR), (0.0, FLOOR)];
    let points: Vec<Vec3> = corners.iter().map(|&(r, z)| Vec3::new(r, z, 0.0)).collect();
    let sides = points.iter().zip(points.iter().cycle().skip(1)).map(|(a, b)| line(*a, *b));
    let outline = border(sides.collect::<Result<Vec<_>>>()?);
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let turn = Revolve { place: upright, borders: &[outline], axis, start: 0.0, end: TAU, solid: true };
    let round = revolve(&mut stage.shapes, &turn)?;
    stage.before("Round dish", round.clone())?;
    let whole = measure(&stage.shapes, &round)?.volume;

    stage.step("Oval dish", format!("Resized to {length:.0} by {width:.0} mm; the height stays."));
    let parts = topology(&stage.shapes, &round)?;
    let size = [length, width, 0.0];
    let oval = resized(&mut stage.shapes, &round, &parts, size, [false; 3])?;
    let volume = measure(&stage.shapes, &oval)?.volume;
    stage.proof("Volume of the oval dish", volume, "mm³", whole * length * width / (4.0 * RADIUS * RADIUS));
    stage.show("Oval dish", Look::White, oval.clone())?;

    stage.step(
        "Soap",
        "A round cake of 20 mm with soft edges brought to 46 by 30 mm: its rim becomes a spline surface.",
    );
    let low = End { centre: Vec3::ZERO, radius: 10.0 };
    let top = End { centre: Vec3::Z * SOAP[2], radius: 10.0 };
    let disc = cone(&mut stage.shapes, low, top)?;
    let parts = topology(&stage.shapes, &disc)?;
    let edges = (0..parts.edges.len() as u32).collect();
    let soft = Rounding { edges, radius: Radius::Constant(4.0), smooth: false };
    let disc = fillet(&mut stage.shapes, &disc, &parts, &[soft], true)?;
    let round_soap = measure(&stage.shapes, &disc)?.volume;
    let parts = topology(&stage.shapes, &disc)?;
    let cake = resized(&mut stage.shapes, &disc, &parts, [SOAP[0], SOAP[1], 0.0], [false; 3])?;
    let volume = measure(&stage.shapes, &cake)?.volume;
    stage.proof("Volume of the soap", volume, "mm³", round_soap * SOAP[0] * SOAP[1] / 400.0);
    // It lies on the floor of the dish
    let down = Matrix { origin: Vec3::Z * (FLOOR - 0.1), ..Matrix::IDENTITY };
    let cake = moved(&mut stage.shapes, &cake, &down)?;
    stage.show("Soap", Look::Yellow, cake)?;

    stage.step("Tray", format!("The oval dish made {larger} times as large, beside it, with finer facets."));
    let aside = Matrix {
        x: Vec3::X * larger,
        y: Vec3::Y * larger,
        z: Vec3::Z * larger,
        origin: Vec3::Y * (width * (1.0 + larger) / 2.0 + 15.0),
    };
    let tray = transformed(&mut stage.shapes, &oval, &aside)?;
    let volume_tray = measure(&stage.shapes, &tray)?.volume;
    let expected = whole * length * width / (4.0 * RADIUS * RADIUS) * larger.powi(3);
    stage.proof("Volume of the tray", volume_tray, "mm³", expected);
    stage.show("Tray", Look::Blue, tray)
}
