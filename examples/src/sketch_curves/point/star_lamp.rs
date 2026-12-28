// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A lamp whose holes are stars: the points are worked out from the places of real stars around the pole of the sky.

use crate::draw::{at, circle, raise, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec3,
    hole::{Depth, Hole, at_points, hole},
    join, measure,
    sketch::Drawing,
    topology,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "star_lamp",
    name: "Star lamp",
    about: "A round lamp that shows the northern sky. Each star is a point of the sketch, worked out from its place in the \
            sky, and each point gets a hole: the brighter the star, the larger the hole. The yellow disc behind the \
            plate shines through them.",
    look_at: "Find the Plough at the outside and the pole star near the middle. Turn the sky as the night does, and move \
              the parts together.",
    variants: &["in the plane"],
    settings: &[
        Setting::angle("night", "Turn of the sky", 200.0, 0.0, 360.0),
        Setting::factor("bright", "Size of the stars", 1.0, 0.5, 1.3),
        Setting::length("spread", "Millimetres for ten degrees of sky", 22.0, 16.0, 23.0),
        Setting::length("apart", "Distance between the parts", 30.0, 0.0, 80.0),
    ],
    build,
};

/// A figure of the sky: its stars in the order in which its line goes, and the star to which the line comes back at the end.
type Figure = (&'static [[f64; 3]], Option<usize>);

/// For each star right ascension in hours, declination in degrees, and magnitude, which is small for a bright star. They are
/// the Little Bear, the Plough, Cassiopeia, Cepheus and the Dragon.
const SKY: [Figure; 5] = [
    (
        &[
            [2.530, 89.26, 2.0],
            [17.537, 86.59, 4.4],
            [16.766, 82.04, 4.2],
            [15.734, 77.79, 4.3],
            [14.845, 74.16, 2.1],
            [15.345, 71.83, 3.0],
            [16.292, 75.76, 5.0],
        ],
        Some(3),
    ),
    (
        &[
            [13.792, 49.31, 1.9],
            [13.399, 54.93, 2.2],
            [12.900, 55.96, 1.8],
            [12.257, 57.03, 3.3],
            [11.897, 53.69, 2.4],
            [11.031, 56.38, 2.4],
            [11.062, 61.75, 1.8],
        ],
        Some(3),
    ),
    (&[[0.153, 59.15, 2.3], [0.675, 56.54, 2.2], [0.945, 60.72, 2.5], [1.430, 60.24, 2.7], [1.907, 63.67, 3.4]], None),
    (
        &[[21.310, 62.59, 2.5], [21.478, 70.56, 3.2], [23.656, 77.63, 3.2], [22.828, 66.20, 3.5], [22.181, 58.20, 3.4]],
        Some(0),
    ),
    (
        &[
            [11.523, 69.33, 3.8],
            [12.558, 69.79, 3.9],
            [14.073, 64.38, 3.7],
            [15.415, 58.97, 3.3],
            [16.400, 61.51, 2.7],
            [17.146, 65.71, 3.2],
            [18.351, 72.73, 3.6],
            [19.209, 67.66, 3.1],
            [17.892, 56.87, 3.7],
            [17.943, 51.49, 2.2],
            [17.507, 52.30, 2.8],
            [17.536, 55.18, 4.9],
        ],
        Some(8),
    ),
];
/// The radius of the lamp and the thickness of its front plate.
const LAMP: f64 = 100.0;
const PLATE: f64 = 4.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (night, spread, apart) = (values.angle("night")?, values.number("spread")?, values.number("apart")?);
    // The lamp stands upright: z of the sketch looks to the front.
    let upright = |front: f64| Frame { origin: Vec3::Y * -front, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let front = upright(PLATE);

    stage.step(
        "Points",
        "36 stars. The pole of the sky is the middle, ten degrees away from it count as many millimetres as you set.",
    );
    let mut sketch = Drawing::default();
    let (mut sizes, mut lines) = (Vec::new(), Vec::new());
    for (stars, closes_at) in SKY {
        let first = sketch.points.len();
        for [hours, height, magnitude] in stars {
            let angle = hours / 24.0 * TAU + night;
            sketch.point(at(angle.cos(), angle.sin()) * ((90.0 - height) / 10.0 * spread));
            sizes.push((6.4 - magnitude) * 0.06 * spread * values.number("bright")?);
        }
        let last = sketch.points.len() - 1;
        lines.extend((first..last).map(|star| (star, star + 1)));
        lines.extend(closes_at.map(|star| (last, first + star)));
    }

    stage.step("Front plate", "A disc of 200 mm and 4 mm thick, still dark.");
    let plate = raise(&mut stage.shapes, &upright(0.0), &[circle(Vec3::ZERO, LAMP)], PLATE)?;
    stage.before("Plate without stars", plate.clone())?;

    stage.step(
        "A hole on every point",
        "Each hole gets the size of its star: about 6 mm for a bright one, 2 mm for a faint one.",
    );
    let whole = measure(&stage.shapes, &plate)?.volume;
    let mut starry = plate;
    for (place, size) in at_points(&front, &sketch.points).into_iter().zip(&sizes) {
        let faces = topology(&stage.shapes, &starry)?;
        starry = hole(&mut stage.shapes, &starry, &faces, &[place], &Hole::new(*size, Depth::Through))?;
    }
    let taken = whole - measure(&stage.shapes, &starry)?.volume;
    let holes = sizes.iter().map(|size| PI / 4.0 * size * size * PLATE).sum::<f64>();
    stage.proof("Volume of all holes", taken, "mm³", holes);
    stage.show("Front plate", Look::Blue, starry)?;

    stage.step(
        "Lines",
        "Thin wires on the plate from star to star. They stop before the holes, so that the light gets out.",
    );
    let mut wires = Vec::new();
    for (from, to) in lines {
        let ends = [front.point(sketch.points[from]), front.point(sketch.points[to])].map(|p| p - Vec3::Y * 0.8);
        let way = (ends[1] - ends[0]).unit().unwrap_or(Vec3::X);
        let gaps = [from, to].map(|star| sizes[star] / 2.0 + 1.0);
        // Two stars of the smallest figure can be so close that no wire fits between them.
        if (ends[1] - ends[0]).length() > gaps[0] + gaps[1] + 1.0 {
            wires.push(rod(&mut stage.shapes, ends[0] + way * gaps[0], ends[1] - way * gaps[1], 0.8)?);
        }
    }
    stage.show("Lines of the figures", Look::White, together(&wires)?)?;

    stage.step("Light", "A disc that shines, 10 mm behind the plate when the lamp is closed.");
    let light = raise(&mut stage.shapes, &upright(-14.0 - apart), &[circle(Vec3::ZERO, LAMP - 6.0)], 4.0)?;
    stage.show("Light", Look::Yellow, light)?;

    stage.step("Housing", "A round tray, 40 mm deep, with a foot to stand on.");
    let back = upright(-40.0 - 2.0 * apart);
    let floor = raise(&mut stage.shapes, &back, &[circle(Vec3::ZERO, LAMP)], 4.0)?;
    let wall = raise(&mut stage.shapes, &back, &[circle(Vec3::ZERO, LAMP), round_hole(Vec3::ZERO, LAMP - 4.0)], 39.9)?;
    let foot = crate::draw::rectangle(at(-55.0, -LAMP - 6.0), at(55.0, 12.0 - LAMP))?;
    let foot = raise(&mut stage.shapes, &back, &[foot], 4.0)?;
    let housing = join(&stage.shapes, &[&floor, &wall, &foot])?;
    stage.show("Housing", Look::Wood, housing)
}
