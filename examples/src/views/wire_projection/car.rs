// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Racing stripes and a door number ring on a toy car, thrown along a direction.

use super::throw::{closed, line, thrown};
use crate::draw::{arc, arrow, at, border, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    cut, join,
    view::Throw,
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "car",
    name: "Toy car with racing stripes",
    about: "A painter wants two stripes over the whole car and a ring on each door. Both are drawn flat, away from the car, \
            and thrown along a direction: the stripes straight down, the rings straight across. They land on every face \
            that lies in the way, over nose, windows and tail.",
    look_at: "Thin wires above and in front are the flat originals, the arrows show the way of the throw. The red lines lie \
              on the body. Turn the car: the ring comes out on the far door too, because the throw goes through.",
    variants: &["along a direction or from a point, onto all faces that are met"],
    settings: &[
        Setting::length("gap", "Distance of the stripes from the middle", 4.5, 3.0, 14.0),
        Setting::length("width", "Width of a stripe", 9.0, 3.0, 10.0),
        Setting::length("ring", "Radius of the ring on the door", 11.0, 6.0, 12.0),
    ],
    build,
};

/// Half the width of the body.
const HALF: f64 = 32.0;
/// The top of the car from the nose to the tail, between its two round corners: x and height.
const TOP: [(f64, f64); 6] = [(72.0, 42.0), (30.0, 48.0), (12.0, 70.0), (-34.0, 70.0), (-56.0, 49.0), (-72.0, 46.0)];
const NOSE: f64 = 10.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (gap, width, ring) = (values.number("gap")?, values.number("width")?, values.number("ring")?);

    stage.step("Car", "A body with a sloping nose, windows and wheel arches, on four wheels.");
    let body = body(&mut stage.shapes)?;
    stage.show("Car body", Look::Yellow, body.clone())?;
    wheels(stage)?;

    stage.step("Flat drawing", "Four straight lines above the car and a circle beside the door: the originals.");
    let y = [-(gap + width), -gap, gap, gap + width];
    let stripes = y.map(|y| line(Vec3::new(-92.0, y, 102.0), Vec3::new(92.0, y, 102.0)));
    let stripes = stripes.into_iter().collect::<Result<Vec<_>>>()?;
    let place = Frame { origin: Vec3::new(-8.0, -80.0, 32.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let door = [Segment { curve: Curve::Circle { frame: place, radius: ring }, start: 0.0, end: TAU }];
    let drawn = wires(&mut stage.shapes, stripes.iter().chain(&door), 0.8)?;
    stage.mark("Flat drawing", drawn)?;

    stage.step("Throw", "The stripes fall straight down onto the faces that look up, the ring flies across the car.");
    let up = |_: &echoes_kernel::Face, out: Vec3| out.z > 0.1;
    let on_top = thrown(&stage.shapes, &body, Some(&up), &stripes, Throw::Along(-Vec3::Z))?;
    let on_doors = thrown(&stage.shapes, &body, None, &door, Throw::Along(Vec3::Y))?;
    let shown = wires(&mut stage.shapes, &on_top, 1.8)?;
    stage.show("Stripes on the car", Look::Red, shown)?;
    let shown = wires(&mut stage.shapes, &on_doors, 1.8)?;
    stage.show("Rings on the doors", Look::Red, shown)?;
    let shapes = &mut stage.shapes;
    let arrows = [
        arrow(shapes, Vec3::new(-92.0, 0.0, 100.0), Vec3::new(-92.0, 0.0, 80.0), 1.6)?,
        arrow(shapes, Vec3::new(92.0, 0.0, 100.0), Vec3::new(92.0, 0.0, 80.0), 1.6)?,
        arrow(shapes, Vec3::new(-8.0, -74.0, 32.0), Vec3::new(-8.0, -54.0, 32.0), 1.6)?,
    ];
    let arrows = together(&arrows)?;
    stage.mark("Way of the throw", arrows)?;

    let long: f64 = on_top.iter().map(Segment::length).sum();
    stage.proof("Length of the four stripe edges", long, "mm", 4.0 * outline());
    let round: f64 = on_doors.iter().map(Segment::length).sum();
    stage.proof("Length of both rings", round, "mm", 2.0 * TAU * ring);
    stage.note("Pieces of the stripes", on_top.len() as f64, "");
    stage.note("Pieces of the rings", on_doors.len() as f64, "");
    Ok(())
}

/// The length of the outline of the top, all that looks upwards.
fn outline() -> f64 {
    let flat: f64 = TOP.windows(2).map(|pair| (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1)).sum();
    flat + 2.0 * NOSE * FRAC_PI_2
}

fn body(shapes: &mut Shapes) -> Result<Body> {
    let low = 16.0;
    let (nose, tail) = (TOP[0], TOP[5]);
    let p = |(x, z): (f64, f64)| at(x, z);
    let mut sides = vec![
        line(at(-72.0 - NOSE, low), at(72.0 + NOSE, low))?,
        line(at(72.0 + NOSE, low), at(nose.0 + NOSE, nose.1 - NOSE))?,
        arc(at(nose.0, nose.1 - NOSE), NOSE, 0.0, FRAC_PI_2),
    ];
    for pair in TOP.windows(2) {
        sides.push(line(p(pair[0]), p(pair[1]))?);
    }
    sides.push(arc(at(tail.0, tail.1 - NOSE), NOSE, FRAC_PI_2, PI));
    sides.push(line(at(tail.0 - NOSE, tail.1 - NOSE), at(-72.0 - NOSE, low))?);
    let front = Frame { origin: Vec3::Y * HALF, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let whole = raise(shapes, &front, &[border(sides)], 2.0 * HALF)?;
    let mut tools = Vec::new();
    for x in [-52.0, 52.0] {
        tools.push(rod(shapes, Vec3::new(x, -40.0, 16.0), Vec3::new(x, 40.0, 16.0), 17.0)?);
    }
    // The side windows, sunk into both sides.
    for side in [-1.0, 1.0] {
        for corners in [
            [(-44.0, 51.0), (-14.0, 51.0), (-14.0, 65.0), (-31.0, 65.0)],
            [(-8.0, 51.0), (22.0, 51.0), (11.0, 65.0), (-8.0, 65.0)],
        ] {
            let outline = border(closed(&corners.map(p))?);
            let face = Frame { origin: Vec3::Y * (side * HALF + 1.5), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
            tools.push(raise(shapes, &face, &[outline], 3.0)?);
        }
    }
    cut(shapes, &whole, &tools.iter().collect::<Vec<_>>())
}

fn wheels(stage: &mut Stage) -> Result<()> {
    let shapes = &mut stage.shapes;
    let (mut tyres, mut hubs) = (Vec::new(), Vec::new());
    for x in [-52.0, 52.0] {
        let axle = rod(shapes, Vec3::new(x, -HALF + 4.0, 16.0), Vec3::new(x, HALF - 4.0, 16.0), 3.0)?;
        hubs.push(axle);
        for side in [-1.0, 1.0] {
            let p = |y: f64| Vec3::new(x, side * y, 16.0);
            let tyre = rod(shapes, p(HALF - 4.0), p(HALF + 6.0), 15.0)?;
            let hole = rod(shapes, p(HALF - 6.0), p(HALF + 8.0), 7.0)?;
            tyres.push(cut(shapes, &tyre, &[&hole])?);
            let disc = rod(shapes, p(HALF - 4.0), p(HALF + 7.0), 7.0)?;
            let knob = rod(shapes, p(HALF + 7.0), p(HALF + 9.0), 4.0)?;
            hubs.push(join(shapes, &[&disc, &knob])?);
        }
    }
    let tyres = together(&tyres)?;
    stage.show("Tyres", Look::Black, tyres)?;
    let hubs = join(&stage.shapes, &hubs.iter().collect::<Vec<_>>())?;
    stage.show("Hubs and axles", Look::Steel, hubs)
}
