// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A light barrier through a ball valve: is it open, and what does a beam meet when it is not?

use super::{Beams, inside};
use crate::draw::{block, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Shapes, Vec3, cut, inspect::Subject, join, moved, solid::sphere, topology, turn,
};

pub(super) const EXAMPLE: Example = Example {
    key: "ball_valve",
    name: "Light barrier through a ball valve",
    about: "A valve with a bored ball, cut open along the plane of the beams. A beam along the pipe tells whether the \
            valve is open: it comes through the bore only then. A second beam through the wall lists every face that it \
            meets, one beam runs down the face of the flange and one passes exactly through its outer edge.",
    look_at: "Turn the ball and watch the low beam: at 90 degrees it meets the ball four times, at 0 it passes. The \
              balls are green where a beam goes into the material, red where it comes out and white where it runs along \
              a face; the thick pieces are inside the metal.",
    variants: &["all faces that a ray meets, in order, exactly"],
    settings: &[
        Setting::angle("turned", "Ball turned from open", 90.0, 0.0, 90.0),
        Setting::length("height", "Height of the low beam", 6.0, 0.0, 9.0),
        Setting::angle("tilt", "Tilt of the beams", 0.0, -4.0, 4.0),
    ],
    build,
};

/// The radii of the bore, the ball and the room around it, and where the beams start.
const BORE: f64 = 10.0;
const BALL: f64 = 17.0;
const ROOM: f64 = 18.5;
const HIGH: f64 = 13.0;
const START: f64 = -100.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (turned, height, tilt) = (values.number("turned")?, values.number("height")?, values.angle("tilt")?);

    stage.step("Valve", "A housing with two flanges and a ball with a bore of 20 mm that the lever turns.");
    let shell = housing(&mut stage.shapes)?;
    let core = core(&mut stage.shapes, turned)?;
    let valve = join(&stage.shapes, &[&shell, &core])?;

    stage.step("Shoot", "Four beams in the middle plane of the valve; each gives all its places in their order.");
    let way = Vec3::new(tilt.cos(), 0.0, tilt.sin());
    let low = Vec3::new(START, 0.0, height);
    let high = Vec3::new(START, 0.0, HIGH);
    let down = Vec3::new(-60.0, 0.0, 60.0);
    let slant = Vec3::new(-80.0, 0.0, 56.0);
    let mut beams = Beams::default();
    let shots =
        [(low, way, 200.0), (high, way, 200.0), (down, -Vec3::Z, 100.0), (slant, Vec3::new(1.0, 0.0, -1.0), 60.0)];
    // The body is prepared once and asked for every beam.
    let faces = topology(&stage.shapes, &valve)?;
    let subject = Subject::new(&stage.shapes, &valve, &faces)?;
    let mut found = Vec::new();
    for (origin, way, length) in shots {
        let meets = subject.ray(origin, way)?;
        beams.add(origin, way, length, &meets)?;
        found.push(meets);
    }
    drop(subject);
    stage.note("Places met by the low beam", found[0].len() as f64, "");
    stage.note("Metal on the way of the low beam", inside(&found[0]), "mm");
    stage.note("Places met by the high beam", found[1].len() as f64, "");
    stage.note("Metal on the way of the high beam", inside(&found[1]), "mm");
    if tilt == 0.0 {
        // By hand: the flange face stands at x = -60, the room is a ball around the middle.
        stage.proof("High beam enters the flange", found[1][0].t, "mm", -60.0 - START);
        stage.proof(
            "High beam leaves the housing into the room",
            found[1][1].t,
            "mm",
            -START - (ROOM * ROOM - HIGH * HIGH).sqrt(),
        );
        if turned == 90.0 {
            stage.proof(
                "Low beam meets the ball",
                found[0][0].t,
                "mm",
                -START - (BALL * BALL - height * height).sqrt(),
            );
            stage.proof(
                "Low beam reaches the bore of the ball",
                found[0][1].t,
                "mm",
                -START - (BORE * BORE - height * height).sqrt(),
            );
        }
    }
    stage.note("Edge of the flange, distance from the source", found[3][0].t, "mm");

    stage.step("Cut open", "The front half is taken away so that the beams can be seen.");
    let front = block(&mut stage.shapes, Vec3::new(-100.0, -60.0, -60.0), Vec3::new(100.0, 0.0, 90.0))?;
    stage.before("Whole valve", together(&[shell.clone(), core.clone()])?)?;
    let half = cut(&stage.shapes, &shell, &[&front])?;
    stage.show("Housing, back half", Look::Aluminium, half)?;
    let half = cut(&stage.shapes, &core, &[&front])?;
    stage.show("Ball, stem and lever", Look::Brass, half)?;
    let source = block(&mut stage.shapes, Vec3::new(START - 14.0, -5.0, -2.0), Vec3::new(START, 5.0, 18.0))?;
    stage.show("Light source", Look::Black, source)?;
    beams.show(stage, 1.0)
}

fn housing(shapes: &mut Shapes) -> Result<Body> {
    let along = |x: f64| Vec3::new(x, 0.0, 0.0);
    let pipe = rod(shapes, along(-55.0), along(55.0), 16.0)?;
    let left = rod(shapes, along(-60.0), along(-52.0), 36.0)?;
    let right = rod(shapes, along(52.0), along(60.0), 36.0)?;
    let middle = sphere(shapes, Vec3::ZERO, 27.0)?;
    let neck = rod(shapes, Vec3::Z * 10.0, Vec3::Z * 36.0, 14.0)?;
    let collar = rod(shapes, Vec3::Z * 33.0, Vec3::Z * 40.0, 20.0)?;
    let whole = join(shapes, &[&pipe, &left, &right, &middle, &neck, &collar])?;
    let mut tools = vec![
        rod(shapes, along(-62.0), along(62.0), BORE)?,
        sphere(shapes, Vec3::ZERO, ROOM)?,
        rod(shapes, Vec3::Z * 8.0, Vec3::Z * 42.0, 6.0)?,
    ];
    for end in [-56.0, 56.0] {
        for (y, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let place = Vec3::new(end, 19.5 * y, 19.5 * z);
            tools.push(rod(shapes, place - Vec3::X * 7.0, place + Vec3::X * 7.0, 3.5)?);
        }
    }
    cut(shapes, &whole, &tools.iter().collect::<Vec<_>>())
}

/// The ball with its bore, the stem and the lever, turned about the stem.
fn core(shapes: &mut Shapes, turned: f64) -> Result<Body> {
    let ball = sphere(shapes, Vec3::ZERO, BALL)?;
    let bore = rod(shapes, Vec3::X * -20.0, Vec3::X * 20.0, BORE)?;
    let ball = cut(shapes, &ball, &[&bore])?;
    let stem = rod(shapes, Vec3::Z * 14.0, Vec3::Z * 50.0, 5.0)?;
    let lever = block(shapes, Vec3::new(-6.0, -5.0, 47.0), Vec3::new(48.0, 5.0, 53.0))?;
    let whole = join(shapes, &[&ball, &stem, &lever])?;
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let matrix: Matrix = turn(&axis, turned.to_radians())?;
    moved(shapes, &whole, &matrix)
}
