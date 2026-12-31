// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bell crank that turns the pull of one rod by a right angle into the pull of another.

use super::{AUTO, add, by_size, solved};
use crate::draw::{at, block, circle, level, raise, rod, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Result, Vec3, cut, join,
    sketch::{CurveKind, Drawing},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "bell_crank",
    name: "Bell crank with two push rods",
    about: "A three-eyed lever on a pivot: the pull of one rod comes out of the other at a right angle. Its outline of \
            three arcs, three straight flanks and three bores is drawn by hand; the kernel finds that the flanks touch \
            the eyes, that the bores share their centres and which round sizes are meant.",
    look_at: "Beside the mechanism lie the hand drawing with enlarged errors (red) and the solved sketch (green): see \
              how the flanks now run smoothly into the eyes.",
    variants: &[AUTO],
    settings: &[
        Setting::length("first", "Arm to the first rod", 46.0, 38.0, 60.0),
        Setting::length("second", "Arm to the second rod", 36.0, 30.0, 46.0),
        Setting {
            key: "off",
            name: "How far the drawing is off",
            kind: crate::Kind::Number { default: 0.05, low: 0.02, high: 0.08, step: 0.01, unit: "mm" },
        },
    ],
    build,
};

/// Radii of the eyes and of their bores, and the thickness of the lever.
const EYE: [f64; 3] = [10.0, 7.0, 7.0];
const BORE: [f64; 3] = [5.0, 3.0, 3.0];
const THICK: f64 = 5.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (first, second) = (values.number("first")?, values.number("second")?);
    let centres = [at(0.0, 0.0), at(first, 0.0), at(0.0, second)];
    // Outward normals of the three flanks: the line that touches two circles from outside.
    let normals: Vec<Vec3> = (0..3)
        .map(|i| {
            let j = (i + 1) % 3;
            let way = centres[j] - centres[i];
            let (long, along) = (way.length(), way * (1.0 / way.length()));
            let lean = (EYE[i] - EYE[j]) / long;
            along * lean + Vec3::new(along.y, -along.x, 0.0) * (1.0 - lean * lean).sqrt()
        })
        .collect();

    let mut meant = Drawing::default();
    let ends: Vec<[u32; 2]> = (0..3)
        .map(|i| {
            let j = (i + 1) % 3;
            [meant.point(centres[i] + normals[i] * EYE[i]), meant.point(centres[j] + normals[i] * EYE[j])]
        })
        .collect();
    let middles = centres.map(|c| meant.point(c));
    for i in 0..3 {
        let j = (i + 1) % 3;
        add(&mut meant, CurveKind::Line { start: ends[i][0], end: ends[i][1] });
        add(&mut meant, CurveKind::Arc { centre: middles[j], start: ends[i][1], end: ends[j][0] });
    }
    for (centre, radius) in centres.iter().zip(BORE) {
        let centre = meant.point(*centre);
        add(&mut meant, CurveKind::Circle { centre, radius });
    }
    let sketch = solved(stage, &meant, values.number("off")?, Vec3::new(first + 30.0, 0.0, 0.0))?;

    // Triangle of the centres, a trapezium along every flank, a sector at every eye, less the bores.
    let mut by_formula = first * second / 2.0;
    for i in 0..3 {
        let (j, before) = ((i + 1) % 3, (i + 2) % 3);
        let along = (centres[j] - centres[i]).length();
        by_formula += (EYE[i] + EYE[j]) / 2.0 * (along * along - (EYE[i] - EYE[j]).powi(2)).sqrt();
        let turn = |n: Vec3| n.y.atan2(n.x);
        let sweep = (turn(normals[i]) - turn(normals[before])).rem_euclid(TAU);
        by_formula += sweep * EYE[i] * EYE[i] / 2.0 - PI * BORE[i] * BORE[i];
    }
    let found = by_size(&sketch)?;
    let lever = found.first().ok_or_else(|| Error::broken("the lever"))?;
    stage.note("Area of the sketch of the lever", lever.size, "mm²");
    stage.note("Area by the sizes that were meant", by_formula, "mm²");

    stage.step("Lever", format!("The solved outline with its three bores, raised {THICK} mm."));
    let body = raise(&mut stage.shapes, &level(0.0), &lever.borders, THICK)?;
    stage.show("Bell crank", Look::Blue, body)?;

    stage.step("Pivot", "A base plate with a post that the large eye turns on, a washer and a screw head on top.");
    let base = block(&mut stage.shapes, Vec3::new(-16.0, -16.0, -9.0), Vec3::new(16.0, 16.0, -4.0))?;
    stage.show("Base plate", Look::Grey, base)?;
    // The post: a collar under the lever, the journal in the bore, a washer and a head above.
    let post = stepped(
        stage,
        centres[0],
        &[(-4.0, 0.0, 8.0), (0.0, THICK, 4.9), (THICK, THICK + 1.5, 8.5), (THICK + 1.5, THICK + 5.0, 5.0)],
    )?;
    stage.show("Pivot post", Look::Steel, post)?;

    stage.step("Push rods", "A rod with an eye at each arm, held by a pin through the small bores.");
    let names = [("First push rod", "First pin", -Vec3::Y), ("Second push rod", "Second pin", -Vec3::X)];
    for ((name, pin, way), centre) in names.into_iter().zip([centres[1], centres[2]]) {
        let (low, high) = (THICK + 0.4, THICK + 4.4);
        let ring = [circle(centre, 6.0), round_hole(centre, BORE[1])];
        let eye = raise(&mut stage.shapes, &level(low), &ring, high - low)?;
        let lift = Vec3::Z * ((low + high) / 2.0);
        let shaft = rod(&mut stage.shapes, centre + way * 5.0 + lift, centre + way * 40.0 + lift, 2.0)?;
        let whole = join(&stage.shapes, &[&eye, &shaft])?;
        let bore = rod(&mut stage.shapes, centre, centre + Vec3::Z * 20.0, BORE[1])?;
        let whole = cut(&stage.shapes, &whole, &[&bore])?;
        stage.show(name, Look::Aluminium, whole)?;
        let bolt = stepped(stage, centre, &[(-1.5, 0.0, 4.5), (0.0, high, 2.9), (high, high + 1.5, 4.5)])?;
        stage.show(pin, Look::Brass, bolt)?;
    }
    Ok(())
}

/// A turned part around an upright axis: pieces from one height to another with their radius, one on the other.
fn stepped(stage: &mut Stage, centre: Vec3, pieces: &[(f64, f64, f64)]) -> Result<Body> {
    let mut all = Vec::new();
    for &(low, high, radius) in pieces {
        all.push(rod(&mut stage.shapes, centre + Vec3::Z * low, centre + Vec3::Z * high, radius)?);
    }
    join(&stage.shapes, &all.iter().collect::<Vec<_>>())
}
