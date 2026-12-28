// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An oval pipe joint: rim, bore and the circle of bolts are whole ellipses of one sketch.

use crate::draw::{at, dots, polygon, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Vec3,
    curve::Segment,
    join, measure, moved,
    sketch::{
        self, Area, Drawing, areas,
        shapes::{circle as sketch_circle, ellipse},
    },
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "oval_flange",
    name: "Oval pipe joint",
    about: "Exhaust and air ducts are often flattened so that they fit under a floor. This joint of an oval duct has two \
            flanges, a gasket and bolts. Every edge of the opening and of the rim is a whole ellipse.",
    look_at: "The orange lines on the left are the sketch: bore, pipe wall, bolt ellipse and rim. Set the explode distance \
              to 0 to close the joint, and change the two half axes of the bore.",
    variants: &["whole"],
    settings: &[
        Setting::length("long", "Half the width of the bore", 55.0, 42.0, 65.0),
        Setting::length("short", "Half the height of the bore", 30.0, 22.0, 40.0),
        Setting::length("rim", "Width of the flange rim", 26.0, 24.0, 32.0),
        Setting::count("bolts", "Bolts", 8, 6, 12),
        Setting::length("apart", "Explode distance", 34.0, 0.0, 50.0),
    ],
    build,
};

/// The thickness of a flange and of the gasket, the wall of the pipe and the length of its stubs.
const FLANGE: f64 = 10.0;
const GASKET: f64 = 2.0;
const WALL: f64 = 4.0;
const STUB: f64 = 55.0;
const BOLT: f64 = 8.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (a, b) = (values.number("long")?, values.number("short")?);
    let (rim, count) = (values.number("rim")?, values.count("bolts")?);
    let apart = values.number("apart")?;
    // The axis of the pipe runs level: z of this frame goes along it, y stands upright.
    let axis = Vec3::new(0.9, -0.436, 0.0).unit().unwrap_or(Vec3::X);
    let along = Frame { origin: Vec3::ZERO, x: Vec3::Z.cross(axis), y: Vec3::Z, z: axis };
    let place = |z: f64| Frame { origin: along.point(Vec3::Z * z), ..along };

    stage.step(
        "Ellipses",
        format!("Four ellipses around one centre: the bore with half axes {a} and {b} mm, the pipe wall, the bolts and the rim."),
    );
    let mut lines = Drawing::default();
    let bore = ellipse(&mut lines, Vec3::ZERO, at(a, 0.0), b)?;
    let wall = ellipse(&mut lines, Vec3::ZERO, at(a + WALL, 0.0), b + WALL)?;
    let bolts = ellipse(&mut lines, Vec3::ZERO, at(a + rim / 2.0, 0.0), b + rim / 2.0)?;
    let edge = ellipse(&mut lines, Vec3::ZERO, at(a + rim, 0.0), b + rim)?;
    let ring = lines.segment(bolts)?;
    let mut steps = ring.evenly(count as usize + 1)?;
    steps.pop();
    let holes: Vec<Vec3> = steps.iter().map(|&t| ring.curve.point(t)).collect();

    stage.step(
        "Flange sketch",
        format!("The rim and the bore once more, with {count} bolt holes spaced evenly along the middle ellipse."),
    );
    let mut flange = Drawing::default();
    ellipse(&mut flange, Vec3::ZERO, at(a + rim, 0.0), b + rim)?;
    ellipse(&mut flange, Vec3::ZERO, at(a, 0.0), b)?;
    for &hole in &holes {
        sketch_circle(&mut flange, hole, BOLT / 2.0 + 0.2)?;
    }
    let face = largest(areas(&flange)?)?;
    let mut tube = Drawing::default();
    ellipse(&mut tube, Vec3::ZERO, at(a + WALL, 0.0), b + WALL)?;
    ellipse(&mut tube, Vec3::ZERO, at(a, 0.0), b)?;
    let tube = largest(areas(&tube)?)?;

    stage.step(
        "Flanges and pipes",
        "Each flange is the face pushed 10 mm. The oval pipe stub, 4 mm thick, grows out of its back.",
    );
    let low = -(FLANGE + GASKET / 2.0);
    let mut halves = Vec::new();
    for side in [-1.0, 1.0] {
        let (from, far) = if side < 0.0 { (low, low - STUB) } else { (GASKET / 2.0, GASKET / 2.0 + FLANGE) };
        let plate = raise(&mut stage.shapes, &place(from + side * apart), &face.borders, FLANGE)?;
        let stub = raise(&mut stage.shapes, &place(far + side * apart), &tube.borders, STUB)?;
        halves.push(join(&stage.shapes, &[&plate, &stub])?);
    }
    let [left, right] = <[Body; 2]>::try_from(halves).map_err(|_| Error::broken("two halves"))?;
    let taken = measure(&stage.shapes, &left)?.volume;
    let plate = PI * ((a + rim) * (b + rim) - a * b - f64::from(count) * (BOLT / 2.0 + 0.2).powi(2)) * FLANGE;
    let pipe = PI * ((a + WALL) * (b + WALL) - a * b) * STUB;
    stage.proof("Volume of one flange with its pipe", taken, "mm³", plate + pipe);
    stage.show("Flange with pipe", Look::Steel, left)?;
    stage.show("Second flange with pipe", Look::Aluminium, right)?;

    stage.step("Gasket", "The same flange sketch, only 2 mm thick, seals the two faces.");
    let gasket = raise(&mut stage.shapes, &place(-GASKET / 2.0), &face.borders, GASKET)?;
    stage.show("Gasket", Look::Red, gasket)?;

    stage.step("Bolts", "Bolts go through from one side and nuts come from the other.");
    let (mut screws, mut nuts) = (Vec::new(), Vec::new());
    for &hole in &holes {
        let spot = |z: f64| along.point(Vec3::new(hole.x, hole.y, z));
        let head_at = low - 6.0 - 1.8 * apart;
        let head = raise(&mut stage.shapes, &Frame { origin: spot(head_at), ..along }, &[hexagon(6.5)?], 6.0)?;
        let shank =
            rod(&mut stage.shapes, spot(head_at + 6.0), spot(head_at + 6.0 + 2.0 * FLANGE + GASKET + 9.0), BOLT / 2.0)?;
        screws.push(join(&stage.shapes, &[&head, &shank])?);
        let nut_at = -low + 1.8 * apart;
        let borders = [hexagon(6.5)?, crate::draw::round_hole(Vec3::ZERO, BOLT / 2.0 + 0.05)];
        nuts.push(raise(&mut stage.shapes, &Frame { origin: spot(nut_at), ..along }, &borders, 7.0)?);
    }
    stage.show("Bolts", Look::Black, together(&screws)?)?;
    stage.show("Nuts", Look::Brass, together(&nuts)?)?;

    stage.step("Sketch beside", "The four ellipses and the bolt points are shown again, beyond the end of the pipe.");
    let shown = low - STUB - apart - 55.0;
    let sketch = [bore, wall, bolts, edge].iter().map(|&n| lines.segment(n)).collect::<Result<Vec<Segment>>>()?;
    let body = wires(&mut stage.shapes, &sketch, 1.8)?;
    let points = dots(&mut stage.shapes, &holes, 4.5)?;
    let to = Matrix { x: along.x, y: along.y, z: along.z, origin: place(shown).origin };
    let body = moved(&mut stage.shapes, &body, &to)?;
    let points = moved(&mut stage.shapes, &points, &to)?;
    stage.mark("Sketch of the ellipses", body)?;
    stage.mark("Bolt points", points)
}

/// The area with the most holes and the largest size.
fn largest(all: Vec<Area>) -> Result<Area> {
    let found = all.into_iter().max_by(|x, y| {
        (x.borders.len(), x.size).partial_cmp(&(y.borders.len(), y.size)).unwrap_or(std::cmp::Ordering::Equal)
    });
    found.ok_or_else(|| Error::broken("the sketch has no area"))
}

/// A hexagon around the centre, counter-clockwise, with this distance from the centre to a corner.
fn hexagon(radius: f64) -> Result<sketch::Border> {
    let corners: Vec<Vec3> =
        (0..6).map(|i| at((TAU * f64::from(i) / 6.0).cos(), (TAU * f64::from(i) / 6.0).sin()) * radius).collect();
    polygon(&corners)
}
