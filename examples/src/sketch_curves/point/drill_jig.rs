// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A drilling jig: the points of one sketch say where the bushings sit in the jig and where the holes come in the part.

use crate::draw::{arrow, at, circle, dots, level, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Shapes, Vec3,
    hole::{DRILL_TIP, Depth, Hole, Mouth, at_points, hole},
    join, measure, moved,
    pattern::{copies, onto_points},
    sketch::Drawing,
    solid::{End, cone},
    topology,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "drill_jig",
    name: "Drilling jig",
    about: "A jig saves measuring: hard steel bushings in a plate lead the drill to the right places of every part. The \
            places are points of one sketch. The jig, the bushings and the part below all use the same points, so they \
            fit without another dimension.",
    look_at: "The orange dots between the plates are the points of the sketch. Follow one of them up to its bushing and \
              down to its hole. Change the number of points or their circle, and all three layers follow.",
    variants: &["in the plane"],
    settings: &[
        Setting::count("points", "Points on the circle", 6, 3, 9),
        Setting::length("circle", "Radius of the circle", 30.0, 24.0, 33.0),
        Setting::length("drill", "Diameter of the drill", 6.0, 3.0, 8.0),
        Setting::length("apart", "Distance between the layers", 58.0, 25.0, 80.0),
    ],
    build,
};

/// Half the size of both plates, and how thick the part and the jig are.
const HALF: Vec3 = Vec3::new(75.0, 45.0, 0.0);
const PART: f64 = 12.0;
const JIG: f64 = 14.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (count, radius, drill) = (values.count("points")?, values.number("circle")?, values.number("drill")?);
    let apart = values.number("apart")?;
    // The upper side of the part, the plane of the points, and the upper side of the jig.
    let (part, middle, jig) = (level(PART), level(PART + apart), level(PART + 2.0 * apart + JIG));

    stage.step(
        "Points",
        format!("One sketch with {} points: a circle, one more in its middle, and one near each corner.", count + 5),
    );
    let mut sketch = Drawing::default();
    for number in 0..count {
        let angle = TAU * (f64::from(number) + 0.5) / f64::from(count);
        sketch.point(at(angle.cos(), angle.sin()) * radius);
    }
    sketch.point(Vec3::ZERO);
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        sketch.point(at(x * 60.0, y * 32.0));
    }
    let seen: Vec<Vec3> = sketch.points.iter().map(|p| middle.point(*p)).collect();
    let balls = dots(&mut stage.shapes, &seen, 5.0)?;
    stage.mark("Points of the sketch", balls)?;

    stage.step(
        "Part",
        format!("A plate of 150 x 90 x 12 mm. On every point comes a hole of {drill} mm, right through."),
    );
    let outline = rounded_rectangle(-HALF, HALF, 10.0)?;
    let raw = raise(&mut stage.shapes, &level(0.0), std::slice::from_ref(&outline), PART)?;
    stage.before("Part before drilling", raw.clone())?;
    let drilled = holes(&mut stage.shapes, &raw, &at_points(&part, &sketch.points), &Hole::new(drill, Depth::Through))?;
    let taken = measure(&stage.shapes, &raw)?.volume - measure(&stage.shapes, &drilled)?.volume;
    let all = sketch.points.len() as f64;
    stage.proof("Volume of the holes in the part", taken, "mm³", all * PI / 4.0 * drill * drill * PART);
    stage.show("Part", Look::Aluminium, drilled)?;

    stage.step(
        "Jig",
        "A thicker plate with wider holes on the same points, each with a step for the collar of its bushing.",
    );
    let outer = drill + 5.0;
    let below = level(jig.origin.z - JIG);
    let plate = raise(&mut stage.shapes, &below, &[outline], JIG)?;
    let seat = Hole { mouth: Mouth::Bore { diameter: outer + 3.0, depth: 3.0 }, ..Hole::new(outer, Depth::Through) };
    let plate = holes(&mut stage.shapes, &plate, &at_points(&jig, &sketch.points), &seat)?;
    stage.show("Jig", Look::Blue, plate)?;

    stage.step("Bushings", "One bushing, copied onto every point. It stands 6 mm above the jig.");
    let foot = below.origin;
    let shank = rod(&mut stage.shapes, foot, foot + Vec3::Z * (JIG - 2.0), outer / 2.0 - 0.02)?;
    let low = foot + Vec3::Z * (JIG - 3.0);
    let collar = rod(&mut stage.shapes, low, low + Vec3::Z * 9.0, outer / 2.0 + 1.48)?;
    let raw = join(&stage.shapes, &[&shank, &collar])?;
    let mouth = Mouth::Sink { diameter: drill + 3.0, angle: PI / 2.0, recess: 0.0 };
    let top = Axis { origin: low + Vec3::Z * 9.0, direction: -Vec3::Z };
    let bushing = holes(&mut stage.shapes, &raw, &[top], &Hole { mouth, ..Hole::new(drill + 0.1, Depth::Through) })?;
    let first = moved(&mut stage.shapes, &bushing, &Matrix { origin: sketch.points[0], ..Matrix::IDENTITY })?;
    let bushings = copies(&mut stage.shapes, &first, &onto_points(sketch.points[0], &sketch.points)?)?;
    stage.show("Bushings", Look::Brass, together(&bushings)?)?;

    stage.step("Drill", "It stands above the point in the middle, ready to go down.");
    let tip = jig.origin + Vec3::Z * 22.0;
    let point = drill / 2.0 / (DRILL_TIP / 2.0).tan();
    let cutting = cone(
        &mut stage.shapes,
        End { centre: tip, radius: 0.0 },
        End { centre: tip + Vec3::Z * point, radius: drill / 2.0 },
    )?;
    let shaft = rod(&mut stage.shapes, tip + Vec3::Z * point, tip + Vec3::Z * 55.0, drill / 2.0)?;
    let chuck = cone(
        &mut stage.shapes,
        End { centre: tip + Vec3::Z * 50.0, radius: 8.0 },
        End { centre: tip + Vec3::Z * 68.0, radius: 14.0 },
    )?;
    let body = raise(&mut stage.shapes, &level(tip.z + 68.0), &[circle(Vec3::ZERO, 14.0)], 14.0)?;
    let drill = join(&stage.shapes, &[&cutting, &shaft, &chuck, &body])?;
    stage.show("Drill", Look::Steel, drill)?;
    let way = arrow(&mut stage.shapes, tip + Vec3::new(24.0, 0.0, 45.0), tip + Vec3::new(24.0, 0.0, 5.0), 2.0)?;
    stage.mark("Way of the drill", way)
}

fn holes(shapes: &mut Shapes, body: &Body, places: &[Axis], kind: &Hole) -> Result<Body> {
    let faces = topology(shapes, body)?;
    hole(shapes, body, &faces, places, kind)
}
