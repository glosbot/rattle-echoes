// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A light alloy wheel: one window between two spokes and one wheel bolt hole are made, and each is repeated round.

use crate::draw::{arc, at, block, border, line, polygon, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3, cut, join, measure,
    pattern::{Operation, Step, circle, copies, repeated, repeated_faces},
    solid::{Revolve, revolve},
    topology,
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "car_wheel",
    name: "Alloy car wheel",
    about: "Only one window between two spokes is cut, and only one bolt hole is drilled. The window is repeated by \
            its faces, so nobody has to remember how it was made; the bolt hole is repeated as a cut with its tool. \
            The tread blocks of the tyre are a third pattern around the same axle.",
    look_at: "Switch on the disc before the cut and the cutting body. Change the number of spokes, their width and \
              the number of bolts: the two patterns are free of each other.",
    variants: &["full turn", "of features and of faces instead of bodies"],
    settings: &[
        Setting::count("spokes", "Spokes", 7, 5, 9),
        Setting::length("width", "Width of a spoke", 28.0, 18.0, 34.0),
        Setting::count("bolts", "Wheel bolts", 5, 4, 6),
    ],
    build,
};

/// The radius from which and up to which a window goes, and the thickness of the disc.
const FROM: f64 = 80.0;
const TO: f64 = 168.0;
const DISC: f64 = 16.0;
/// The circle of the bolts.
const BOLTS: f64 = 41.0;
/// The hole of a bolt and its recess.
const HOLE: f64 = 7.0;
const RECESS: f64 = 12.0;

const AXLE: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (spokes, bolts) = (values.count("spokes")?, values.count("bolts")?);
    let half = values.number("width")? / 2.0;

    stage.step("Turned wheel", "Barrel, flanges, disc and hub in one outline, turned around the axle.");
    let outline = [
        at(20.0, -64.0),
        at(60.0, -64.0),
        at(66.0, -50.0),
        at(182.0, -50.0),
        at(182.0, -62.0),
        at(214.0, -62.0),
        at(214.0, -52.0),
        at(200.0, -52.0),
        at(200.0, 52.0),
        at(214.0, 52.0),
        at(214.0, 62.0),
        at(182.0, 62.0),
        at(182.0, -50.0 + DISC),
        at(20.0, -50.0 + DISC),
    ];
    let blank = turned(&mut stage.shapes, &outline)?;
    stage.before("Disc before the cuts", blank.clone())?;

    stage.step("One bolt hole", "A hole of 14 mm with a recess of 24 mm, straight above the centre.");
    let up = Vec3::Z * BOLTS;
    let deep = rod(&mut stage.shapes, up - Vec3::Y * 75.0, up + Vec3::Y * 10.0, HOLE)?;
    let wide = rod(&mut stage.shapes, up - Vec3::Y * 75.0, up - Vec3::Y * 56.0, RECESS)?;
    let drill = join(&stage.shapes, &[&deep, &wide])?;
    let one_hole = cut(&stage.shapes, &blank, &[&drill])?;

    stage.step("Bolt holes", format!("The cut is done again at {bolts} places around the axle."));
    let steps = [Step { tool: &drill, operation: Operation::Cut }];
    let drilled = repeated(&mut stage.shapes, &one_hole, &steps, &circle(&AXLE, bolts, TAU, false)?)?;
    let taken = measure(&stage.shapes, &blank)?.volume - measure(&stage.shapes, &drilled)?.volume;
    // The hub is 30 mm thick, the recess 8 mm deep.
    let each = PI * (RECESS * RECESS * 8.0 + HOLE * HOLE * 22.0);
    stage.proof("Volume of the bolt holes", taken, "mm³", f64::from(bolts) * each);

    stage.step("One window", "A cut between two spokes, with straight sides that stay the same width from the spoke.");
    let window = window(&mut stage.shapes, spokes, half)?;
    stage.tool("Cutting body of the first window", window.clone())?;
    let one_window = cut(&stage.shapes, &drilled, &[&window])?;

    stage.step("Windows", format!("The faces of that window are taken and repeated {spokes} times around the axle."));
    let parts = topology(&stage.shapes, &one_window)?;
    let new: Vec<u32> = (0..parts.faces.len() as u32)
        .filter(|face| !drilled.mesh.surfaces.contains(&parts.faces[*face as usize].surface))
        .collect();
    let places = circle(&AXLE, spokes, TAU, false)?;
    let wheel = repeated_faces(&mut stage.shapes, &one_window, &parts, &new, &places)?;
    let taken = measure(&stage.shapes, &drilled)?.volume - measure(&stage.shapes, &wheel)?.volume;
    // The area between two circles and two lines beside the spokes, by the integral over the radius.
    let beside = |r: f64| r * r / 2.0 * (half / r).asin() + half / 2.0 * (r * r - half * half).sqrt();
    let area = (TO * TO - FROM * FROM) * PI / f64::from(spokes) - 2.0 * (beside(TO) - beside(FROM));
    stage.proof("Volume of the windows", taken, "mm³", f64::from(spokes) * area * DISC);
    stage.show("Wheel", Look::Aluminium, wheel)?;

    stage.step("Tyre", "Also turned from an outline; one flat block of its tread, repeated 48 times round.");
    let tyre =
        [at(200.5, -48.0), at(236.0, -54.0), at(262.0, -42.0), at(262.0, 42.0), at(236.0, 54.0), at(200.5, 48.0)];
    let tyre = turned(&mut stage.shapes, &tyre)?;
    stage.show("Tyre", Look::Black, tyre)?;
    let block = block(&mut stage.shapes, Vec3::new(-11.0, -38.0, 261.0), Vec3::new(11.0, 38.0, 268.0))?;
    let treads = copies(&mut stage.shapes, &block, &circle(&AXLE, 48, TAU, false)?)?;
    stage.show("Tread blocks", Look::Black, together(&treads)?)?;

    stage.step("Caps and valve", "A cap over the middle and the valve on the rim.");
    let cap = rod(&mut stage.shapes, Vec3::Y * -72.0, Vec3::Y * -63.0, 22.0)?;
    stage.show("Centre cap", Look::Red, cap)?;
    let foot = Vec3::new(0.0, -62.0, -196.0);
    let valve = rod(&mut stage.shapes, foot, foot + Vec3::new(0.0, -14.0, 8.0), 5.0)?;
    stage.show("Valve", Look::Brass, valve)
}

/// Turned around the axle from corners given as radius and place along the axle, which grows to the back.
fn turned(shapes: &mut Shapes, corners: &[Vec3]) -> Result<Body> {
    let place = Frame::WORLD;
    let borders = [polygon(corners)?];
    revolve(shapes, &Revolve { place, borders: &borders, axis: AXLE, start: 0.0, end: TAU, solid: true })
}

/// The cutting body of the window beside the spoke that points up.
fn window(shapes: &mut Shapes, spokes: u32, half: f64) -> Result<Body> {
    let share = PI / f64::from(spokes);
    let middle = FRAC_PI_2 + share;
    let point = |radius: f64, side: f64| {
        let a = middle + side * (share - (half / radius).asin());
        at(radius * a.cos(), radius * a.sin())
    };
    let span = |radius: f64| share - (half / radius).asin();
    let outline = border([
        line(point(FROM, -1.0), point(TO, -1.0))?,
        arc(at(0.0, 0.0), TO, middle - span(TO), middle + span(TO)),
        line(point(TO, 1.0), point(FROM, 1.0))?,
        arc(at(0.0, 0.0), FROM, middle - span(FROM), middle + span(FROM)).reversed(),
    ]);
    let upright = Frame { origin: Vec3::Y * -20.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    raise(shapes, &upright, &[outline], 55.0)
}
