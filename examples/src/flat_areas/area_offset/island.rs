// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A model of an island in terraces: each level is the coast shrunk a step further.

use super::moved_borders;
use crate::draw::{at, border, level, raise, rectangle, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec3,
    curve::{Curve, Segment, Spline},
    sketch::{Border, Corners},
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "island",
    name: "Terraced island with a crater lake",
    about: "A landscape model cut from plates. Only the coast and the lake are drawn. Every level is the island \
            shrunk by one more step, so the lake grows from level to level, the narrow waist gives way, the island \
            falls into two hills and at last the hills vanish.",
    look_at: "Count the pieces from level to level: one, then two. Make the steps wider and the top levels disappear; \
              make the lake larger and it breaks through to the coast.",
    variants: &["sharp, round and bevelled corners; areas that split or vanish; holes"],
    settings: &[
        Setting::length("step", "Each level further in", 5.0, 3.0, 8.0),
        Setting::count("levels", "Levels", 7, 3, 9),
        Setting::length("height", "Thickness of a level", 7.0, 3.0, 9.0),
        Setting::length("lake", "Radius of the lake", 7.0, 4.0, 20.0),
    ],
    build,
};

const LOOKS: [Look; 9] = [
    Look::Yellow,
    Look::Brass,
    Look::Green,
    Look::Green,
    Look::Wood,
    Look::Copper,
    Look::Grey,
    Look::Aluminium,
    Look::White,
];

/// A smooth curve through the points that leaves the first one and reaches the last one in the given directions.
fn coast(points: &[Vec3], start: Vec3, end: Vec3) -> Result<Segment> {
    let curve = Spline::through(points, Some(start), Some(end)).map_err(Error::argument)?;
    let (start, end) = curve.domain();
    Ok(Segment { curve: Curve::Spline(Arc::new(curve)), start, end })
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (step, levels) = (values.number("step")?, values.count("levels")?);
    let (height, lake) = (values.number("height")?, values.number("lake")?);

    stage.step("Sea", "A clear blue plate under the island.");
    let water = rectangle(at(-112.0, -68.0), at(112.0, 68.0))?;
    let sea = raise(&mut stage.shapes, &level(-6.0), &[water], 6.0)?;
    stage.show("Sea", Look::Blue, sea)?;

    stage
        .step("Coast and lake", "Four smooth curves around the island and a circle for the lake: an area with a hole.");
    // Where two curves meet they run the same way, so the coast has no corner.
    let (down, level_way) = (Vec3::new(0.0, -1.0, 0.0), Vec3::X);
    let (west, east) = (at(-98.0, 4.0), at(98.0, -4.0));
    let (strait, bay) = (at(-20.0, -17.0), at(2.0, 13.0));
    let outer = border([
        coast(&[west, at(-66.0, -48.0), strait], down, level_way)?,
        coast(&[strait, at(14.0, -14.0), at(62.0, -50.0), east], level_way, -down)?,
        coast(&[east, at(72.0, 42.0), at(28.0, 30.0), bay], -down, -level_way)?,
        coast(&[bay, at(-34.0, 46.0), at(-76.0, 42.0), west], -level_way, down)?,
    ]);
    let shore: Vec<Border> = vec![outer, round_hole(at(-54.0, 0.0), lake)];

    let inside = green(&shore[0]) - std::f64::consts::PI * lake * lake;
    let drawn = moved_borders(&shore, 0.0, Corners::Round)?;
    stage.proof("Area of the island as drawn", drawn.iter().map(|area| area.size).sum(), "mm²", inside);
    let pieces = shore.iter().flatten().map(|(_, piece)| piece.clone()).collect::<Vec<_>>();
    let mut worst: (f64, f64) = (f64::MAX, 0.0);
    for number in 0..levels {
        let inwards = step * f64::from(number);
        let found = moved_borders(&shore, -inwards, Corners::Round)?;
        stage.step(
            format!("Level {}", number + 1),
            format!("The island {inwards} mm further in than the coast: {} area(s).", found.len()),
        );
        stage.note(format!("Areas on level {}", number + 1), found.len() as f64, "");
        // Crumbs that nobody could cut out of a plate are left off the model.
        for (piece, area) in found.iter().filter(|area| area.size > 20.0).enumerate() {
            if number > 0 {
                // A second way: every point of the new border is exactly this far from coast and lake.
                for (_, segment) in area.borders.iter().flatten() {
                    for i in 0..5 {
                        let t = segment.start + (segment.end - segment.start) * (f64::from(i) + 0.5) / 5.0;
                        let point = segment.curve.point(t);
                        let near = pieces.iter().map(|old| (old.curve.point(old.nearest(point)) - point).length());
                        let away = near.fold(f64::MAX, f64::min) / inwards;
                        worst = (worst.0.min(away), worst.1.max(away));
                    }
                }
            }
            let low = level(height * f64::from(number));
            let plate = raise(&mut stage.shapes, &low, &area.borders, height)?;
            let name = format!("Level {} piece {}", number + 1, piece + 1);
            stage.show(name, LOOKS[number as usize], plate)?;
        }
    }
    stage.proof("Nearest point of a level border, share of its distance", worst.0, "", 1.0);
    stage.proof("Farthest point of a level border, share of its distance", worst.1, "", 1.0);
    Ok(())
}

/// The area inside of a closed curve by Green's theorem, added up over small steps: a second way to measure it.
fn green(outline: &Border) -> f64 {
    let mut sum = 0.0;
    for (_, piece) in outline {
        let steps = 20000;
        let step = (piece.end - piece.start) / f64::from(steps);
        for i in 0..=steps {
            // Simpson's rule: 1 4 2 4 ... 4 1.
            let weight = if i == 0 || i == steps {
                1.0
            } else if i % 2 == 1 {
                4.0
            } else {
                2.0
            };
            let [point, slope, _] = piece.curve.derivatives(piece.start + step * f64::from(i));
            sum += weight * (point.x * slope.y - point.y * slope.x) * step / 3.0;
        }
    }
    sum / 2.0
}
