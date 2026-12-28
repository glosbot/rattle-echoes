// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A table lamp: a round wall of surface becomes a shade with arched windows, a scalloped edge and rings of holes.

use super::on_drum::{hole_area, window_area};
use crate::draw::{arc, at, border, circle, line, polygon, raise, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3, join, measure, moved,
    solid::{End, Extrude, cone, extrude, sphere},
    surface::{Cutter, Keep, trim},
    turn,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "lamp",
    name: "Lantern lamp shade",
    about: "A table lamp whose shade is a round brass wall of surface. It is cut three times in turn, and each \
            time many solids cut together: drills for the scalloped edge, window punches, then drills for the star holes.",
    look_at: "Change how many windows there are: the holes and the scallops follow. One cut-out window lies beside \
              the lamp. Switch on the tools to see the punches around the shade.",
    variants: &[
        "trim by a plane, a surface, a body or a sketch, and pick the pieces",
        "cut by several solids, together or in turn",
    ],
    settings: &[
        Setting::count("windows", "Arched windows", 6, 5, 8),
        Setting::length("window", "Width of a window", 44.0, 28.0, 46.0),
        Setting::length("star", "Radius of the star holes", 9.0, 5.0, 11.0),
        Setting::length("scallop", "Radius of the scallops", 17.0, 10.0, 22.0),
    ],
    build,
};

/// The radius of the shade, and its lower and upper rim.
const R: f64 = 110.0;
const LOW: f64 = 120.0;
const HIGH: f64 = 330.0;
/// Where the windows begin and where their arches begin.
const SILL: f64 = 165.0;
const SPRING: f64 = 248.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let windows = values.count("windows")?;
    let (half, star) = (values.number("window")? / 2.0, values.number("star")?);
    let scallop = values.number("scallop")?;

    stage.step("Plain shade", "A circle of 220 mm raised 210 mm as a surface: a wall without any thickness.");
    let step = Extrude {
        place: Frame { origin: Vec3::Z * LOW, ..Frame::WORLD },
        borders: &[circle(Vec3::ZERO, R)],
        start: 0.0,
        end: HIGH - LOW,
        taper: [0.0; 2],
        solid: false,
    };
    let wall = extrude(&mut stage.shapes, &step)?;
    stage.before("Plain round wall", wall.clone())?;
    let whole = TAU * R * (HIGH - LOW);
    let area = measure(&stage.shapes, &wall)?.area;
    stage.proof("Area of the plain wall", area, "mm²", whole);

    stage.step(
        "Scalloped edge",
        format!(
            "Drills of radius {scallop} mm stand on the lower rim. All of them cut in one go, two for each window."
        ),
    );
    // Neighbours keep 2 mm of the edge between them
    let radius = scallop.min(R * PI / f64::from(2 * windows) - 1.0);
    let mut drills = Vec::new();
    for number in 0..2 * windows {
        let way = around(f64::from(number) / f64::from(2 * windows));
        drills.push(drill(&mut stage.shapes, way, LOW, radius)?);
    }
    for (number, body) in drills.iter().enumerate() {
        stage.tool(format!("Scallop drill {}", number + 1), body.clone())?;
    }
    let cutters: Vec<Cutter> = drills.iter().map(Cutter::Body).collect();
    let shade = trim(&mut stage.shapes, &wall, &cutters, &Keep::Outside)?;
    // Each drill is centred on the rim, so half of what it would take from a wall is there to take
    let mut left = whole - f64::from(2 * windows) * hole_area(R, radius) / 2.0;
    let area = measure(&stage.shapes, &shade)?.area;
    stage.proof("Area after the scallops", area, "mm²", left);

    stage.step("Arched windows", "An arched punch for each window. All punches cut in one go.");
    let mut punches = Vec::new();
    for number in 0..windows {
        let way = around((f64::from(number) + 0.25) / f64::from(windows));
        punches.push(punch(&mut stage.shapes, way, half)?);
    }
    let cutters: Vec<Cutter> = punches.iter().map(Cutter::Body).collect();
    let shade = trim(&mut stage.shapes, &shade, &cutters, &Keep::Outside)?;
    left -= f64::from(windows) * window_area(R, half, SPRING - SILL);
    let area = measure(&stage.shapes, &shade)?.area;
    stage.proof("Area after the windows", area, "mm²", left);
    let fallen = trim(&mut stage.shapes, &wall, &[Cutter::Body(&punches[0])], &Keep::Inside)?;
    for (number, body) in punches.into_iter().enumerate() {
        stage.tool(format!("Window punch {}", number + 1), body)?;
    }

    stage.step("Star holes", "One ring of round holes above the arches and one between the windows, cut last.");
    let mut drills = Vec::new();
    for (shift, height, radius) in [(0.25, 296.0, star), (0.75, 222.0, star * 0.75)] {
        for number in 0..windows {
            let way = around((f64::from(number) + shift) / f64::from(windows));
            drills.push(drill(&mut stage.shapes, way, height, radius)?);
        }
        left -= f64::from(windows) * hole_area(R, radius);
    }
    let cutters: Vec<Cutter> = drills.iter().map(Cutter::Body).collect();
    let shade = trim(&mut stage.shapes, &shade, &cutters, &Keep::Outside)?;
    let area = measure(&stage.shapes, &shade)?.area;
    stage.proof("Area of the finished shade", area, "mm²", left);
    for (number, body) in drills.into_iter().enumerate() {
        stage.tool(format!("Star drill {}", number + 1), body)?;
    }
    stage.show("Shade", Look::Brass, shade)?;

    stage.step("Cut-out window", "The piece that the first punch took, picked as the piece inside and laid beside.");
    {
        let way = around(0.25 / f64::from(windows));
        // Turned so that it faces the front, and set down to the right of the lamp
        let upright = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
        let turned = turn(&upright, -PI / 2.0 - way.y.atan2(way.x))?;
        let aside = Matrix { origin: Vec3::new(R + 75.0, 0.0, -SILL), ..turned };
        let piece = moved(&mut stage.shapes, &fallen, &aside)?;
        stage.show("Cut-out window", Look::Copper, piece)?;
    }

    stage.step("Lamp", "A wooden foot, a stem, the bulb and a ring with three arms that carries the shade.");
    let shapes = &mut stage.shapes;
    let parts = [
        ("Foot", Look::Wood, up(shapes, 0.0, 22.0, 82.0, 74.0)?),
        ("Stem", Look::Steel, up(shapes, 22.0, 165.0, 9.0, 9.0)?),
        ("Socket", Look::Black, up(shapes, 165.0, 196.0, 16.0, 16.0)?),
        ("Bulb", Look::Yellow, sphere(shapes, Vec3::Z * 226.0, 30.0)?),
    ];
    for (name, look, body) in parts {
        stage.show(name, look, body)?;
    }
    let shapes = &mut stage.shapes;
    // A flat ring and flat arms: round bars that run into a round ring are not written rightly to STEP yet
    let level = |z: f64| Frame { origin: Vec3::Z * z, ..Frame::WORLD };
    let band = [circle(Vec3::ZERO, R + 4.0), round_hole(Vec3::ZERO, R - 4.0)];
    let mut arms = vec![raise(shapes, &level(HIGH - 4.0), &band, 8.0)?];
    arms.push(up(shapes, HIGH - 4.0, HIGH + 4.0, 16.0, 16.0)?);
    for number in 0..3 {
        let way = around(f64::from(number) / 3.0 + 0.1);
        let side = Vec3::Z.cross(way) * 3.0;
        let (near, far) = (way * 10.0, way * (R - 1.0));
        let bar = polygon(&[near - side, far - side, far + side, near + side])?;
        arms.push(raise(shapes, &level(HIGH - 2.0), &[bar], 4.0)?);
    }
    arms.push(up(shapes, 256.0, HIGH, 3.5, 3.5)?);
    arms.push(up(shapes, HIGH, HIGH + 24.0, 9.0, 2.0)?);
    let carrier = join(shapes, &arms.iter().collect::<Vec<_>>())?;
    stage.show("Carrier ring", Look::Brass, carrier)
}

/// The direction at this share of a turn, counted from the front.
fn around(share: f64) -> Vec3 {
    let angle = TAU * share - PI / 2.0;
    Vec3::new(angle.cos(), angle.sin(), 0.0)
}

/// A cylinder or cone on the axis of the lamp.
fn up(shapes: &mut Shapes, from: f64, to: f64, low: f64, high: f64) -> Result<Body> {
    cone(shapes, End { centre: Vec3::Z * from, radius: low }, End { centre: Vec3::Z * to, radius: high })
}

/// A round drill that points outwards through one side of the wall only.
fn drill(shapes: &mut Shapes, way: Vec3, height: f64, radius: f64) -> Result<Body> {
    let from = End { centre: way * (R - 45.0) + Vec3::Z * height, radius };
    let to = End { centre: way * (R + 18.0) + Vec3::Z * height, radius };
    cone(shapes, from, to)
}

/// An arched punch that points outwards.
fn punch(shapes: &mut Shapes, way: Vec3, half: f64) -> Result<Body> {
    let across = Vec3::Z.cross(way);
    // The sketch lies upright: x goes around the wall and y is the height
    let place = Frame { origin: way * (R - 45.0), x: across, y: Vec3::Z, z: way };
    let outline = border([
        line(at(-half, SILL), at(half, SILL))?,
        line(at(half, SILL), at(half, SPRING))?,
        arc(at(0.0, SPRING), half, 0.0, PI),
        line(at(-half, SPRING), at(-half, SILL))?,
    ]);
    raise(shapes, &place, &[outline], 63.0)
}
