// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A ballpoint pen, its tip cut open: a small compression spring pushes the refill back into the pen.

use crate::draw::{at, polygon, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3, measure, moved,
    solid::{Revolve, revolve},
    spring::{Spring, SpringEnd, compression},
    turn,
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "pen",
    name: "Ballpoint pen",
    about: "The spring that every retractable pen has. It stands around the thin end of the refill, between a step \
            inside the tip and a collar on the refill, and pushes the refill back. The tip is cut open. The ends of the \
            spring can be made in four ways.",
    look_at: "Look at the two ends of the spring and change how they are made: closed turns stand straight, ground \
              ends are flat on their seats, cut ends touch them in one place.",
    variants: &["compression spring, open and closed, as cut and ground"],
    settings: &[
        Setting::choice(
            "ends",
            "Ends of the spring",
            &["Closed and ground", "Closed as cut", "Open as cut", "Open and ground"],
        ),
        Setting::length("length", "Length of the spring", 11.0, 9.0, 13.0),
        Setting::count("turns", "Active turns", 3, 2, 4),
    ],
    build,
};

const WIRE: f64 = 0.5;
const COIL: f64 = 4.2;

/// Turned about the axis of the pen, from corners given as radius and place along it, between two angles.
fn turned(shapes: &mut Shapes, outline: &[(f64, f64)], from: f64, to: f64) -> Result<Body> {
    let corners: Vec<Vec3> = outline.iter().map(|(r, z)| at(*r, *z)).collect();
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let borders = [polygon(&corners)?];
    revolve(shapes, &Revolve { place, borders: &borders, axis, start: from, end: to, solid: true })
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let ends = values.choice("ends")?;
    let length = values.number("length")?;
    let active = f64::from(values.count("turns")?);
    let (end, ground) = match ends {
        "Closed and ground" => (SpringEnd::Closed { turns: 1.0, gap: 0.05 }, true),
        "Closed as cut" => (SpringEnd::Closed { turns: 1.0, gap: 0.05 }, false),
        "Open as cut" => (SpringEnd::Open, false),
        _ => (SpringEnd::Open, true),
    };
    // The pen lies along x: everything is made standing and then laid down.
    let lay = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Y }, FRAC_PI_2)?;

    stage.step(
        "Spring",
        format!("{active:.0} active turns of {WIRE} mm wire, {length} mm long, {}.", ends.to_lowercase()),
    );
    let spring = Spring { axis: Frame::WORLD, wire: WIRE, diameter: COIL, left: false };
    let body = compression(&mut stage.shapes, &spring, active, length, end, ground)?;
    let size = measure(&stage.shapes, &body)?;
    // Both ends are alike, so the middle of the wire is halfway.
    stage.proof("Middle of the spring above its seat", size.centre.z, "mm", length / 2.0);
    if ground {
        stage.proof("Height over the ground ends", size.high.z - size.low.z, "mm", length);
    } else if ends == "Open as cut" {
        // The round end of the wire leans, so the middle of the wire climbs less than the length by its height.
        let mut climb = length;
        for _ in 0..60 {
            climb = length - WIRE * (climb / active / (PI * COIL)).atan().cos();
        }
        let way = (TAU * COIL / 2.0 * active).hypot(climb);
        stage.proof("Volume of the wire", size.volume, "mm³", PI * WIRE * WIRE / 4.0 * way);
    }
    stage.note("Volume of the wire", size.volume, "mm³");
    let body = moved(&mut stage.shapes, &body, &lay)?;
    stage.show("Spring", Look::Red, body)?;

    stage.step("Tip", "A turned tip with a step for the spring to stand on; a quarter is left out to look inside.");
    let outline = [
        (1.0, -9.0),
        (1.7, -9.0),
        (4.2, -3.0),
        (4.2, length + 2.5),
        (3.0, length + 2.5),
        (3.0, 0.0),
        (1.4, 0.0),
        (1.0, -4.0),
    ];
    let tip = turned(&mut stage.shapes, &outline, -FRAC_PI_2, PI)?;
    let tip = moved(&mut stage.shapes, &tip, &lay)?;
    stage.show("Tip", Look::Blue, tip)?;

    stage.step("Refill", "A thin metal end with a ball, the collar that holds the spring, and the ink tube.");
    let outline = [
        (0.0, -11.0),
        (0.5, -10.8),
        (1.1, -8.0),
        (1.1, length),
        (2.7, length),
        (2.7, length + 1.4),
        (1.7, length + 1.4),
        (1.7, length + 2.4),
        (0.0, length + 2.4),
    ];
    let nose = turned(&mut stage.shapes, &outline, 0.0, TAU)?;
    let nose = moved(&mut stage.shapes, &nose, &lay)?;
    stage.show("Metal end of the refill", Look::Brass, nose)?;
    let top = length + 30.0;
    let ink = rod(&mut stage.shapes, Vec3::Z * (length + 2.4), Vec3::Z * (top - 2.0), 1.6)?;
    let ink = moved(&mut stage.shapes, &ink, &lay)?;
    stage.show("Ink tube", Look::Black, ink)?;

    stage.step("Barrel", "A clear barrel, so that the ink tube shows, with a button and a clip.");
    let outline = [(3.2, length + 2.5), (4.2, length + 2.5), (4.2, top), (3.2, top)];
    let barrel = turned(&mut stage.shapes, &outline, 0.0, TAU)?;
    let barrel = moved(&mut stage.shapes, &barrel, &lay)?;
    stage.show("Barrel", Look::Clear, barrel)?;
    let outline = [
        (0.0, top - 2.0),
        (3.1, top - 2.0),
        (3.1, top),
        (4.4, top),
        (4.4, top + 3.0),
        (2.2, top + 3.0),
        (2.2, top + 8.0),
        (0.0, top + 8.0),
    ];
    let button = turned(&mut stage.shapes, &outline, 0.0, TAU)?;
    let button = moved(&mut stage.shapes, &button, &lay)?;
    stage.show("Button", Look::Blue, button)?;
    let clip = polygon(&[
        at(top + 3.0, 4.4),
        at(top + 3.0, 5.8),
        at(top - 20.0, 5.8),
        at(top - 20.0, 4.3),
        at(top - 17.0, 4.3),
        at(top - 17.0, 4.9),
        at(top, 4.9),
        at(top, 4.4),
    ])?;
    let front = Frame { origin: Vec3::Y * 1.2, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let clip = crate::draw::raise(&mut stage.shapes, &front, &[clip], 2.4)?;
    stage.show("Clip", Look::Aluminium, clip)
}
