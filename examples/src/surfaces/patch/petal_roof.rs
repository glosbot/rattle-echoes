// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A garden roof like a flower: leaves in borders of four and of three bent sides.

use super::{between, volume_between};
use crate::draw::{circle, level, line, raise, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Result, Vec3,
    curve::{Segment, Spline},
    cut,
    file::faces::Piece,
    join, measure, moved,
    surface::{
        patch,
        patches::{Blend, coons, whole},
        stitch, stitch_pieces,
    },
    turn,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "petal_roof",
    name: "Garden roof like a flower",
    about: "The model of a roof over a round bench, 1 to 40. Only four curves were drawn for a large leaf, and none of them \
            lies in the plane of another. The patch between them is the leaf. The small leaves have three sides and end in \
            a point. Both are made thicker and set around the column.",
    look_at: "The wires show the border of one leaf of each kind. Change how far the large leaves hang down or arch, and \
              the surface follows its four sides.",
    variants: &["three or four sides in no plane", "three or four bent sides"],
    settings: &[
        Setting::count("leaves", "Leaves", 7, 5, 9),
        Setting::length("tip", "Height of the outer ends", 62.0, 50.0, 90.0),
        Setting::length("arch", "Arch of the sides", 24.0, 5.0, 35.0),
        Setting::length("bow", "Bow of the outer end", 16.0, 2.0, 24.0),
    ],
    build,
};

/// Where the leaves begin: their distance from the axis and their height. How far the large ones reach.
const HUB: f64 = 9.0;
const HIGH: f64 = 74.0;
const REACH: f64 = 92.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let leaves = values.count("leaves")?;
    let (tip, arch, bow) = (values.number("tip")?, values.number("arch")?, values.number("bow")?);
    // Half of the angle that belongs to one leaf, less a gap.
    let half = PI / f64::from(leaves) * 0.93;
    let out = |far: f64, angle: f64, z: f64| Vec3::new(far * angle.cos(), far * angle.sin(), z);

    stage.step(
        "Border of a large leaf",
        "Four curves: a short one at the column, two that arch outwards, and the bow of the tip.",
    );
    let [a, b, c, d] =
        [out(HUB, -half, HIGH), out(HUB, half, HIGH), out(REACH, half, tip - 12.0), out(REACH, -half, tip - 12.0)];
    let up = (HIGH + tip) / 2.0 + arch;
    let four = [
        bent(&[a, out(HUB + 1.5, 0.0, HIGH + 2.0), b]),
        bent(&[b, out(40.0, half, up), out(70.0, half, up), c]),
        bent(&[c, out(REACH + bow * 2.0, 0.0, tip + 24.0), d]),
        bent(&[d, out(70.0, -half, up), out(40.0, -half, up), a]),
    ];
    let shown = wires(&mut stage.shapes, &four, 1.6)?;
    stage.mark("Border of a large leaf", shown)?;

    stage.step("Large leaves", format!("The patch in these four sides, 1 mm thick, {leaves} times around the column."));
    let sheet = patch(&mut stage.shapes, &four, &[])?;
    stage.tool("Patch of a large leaf", sheet.clone())?;
    // The patch stays in the middle: half a millimetre above it and below it lie the two skins of the leaf.
    let leaf = between(&mut stage.shapes, &sheet, -0.5, 0.5)?;
    let areas = volume_between(&mut stage.shapes, &sheet, -0.5, 0.5)?;
    stage.proof("Volume of a large leaf, and from three areas", measure(&stage.shapes, &leaf)?.volume, "mm³", areas);
    for number in 0..leaves {
        let place = around(f64::from(number) / f64::from(leaves))?;
        let one = moved(&mut stage.shapes, &leaf, &place)?;
        stage.show(format!("Large leaf {}", number + 1), Look::Blue, one)?;
    }

    stage.step(
        "Small leaves",
        "They stand up between the large ones. Three sides are enough: the third corner is the point.",
    );
    let small = half * 0.8;
    let [a, b, c] = [out(HUB, -small, HIGH + 4.0), out(HUB, small, HIGH + 4.0), out(50.0, 0.0, HIGH + 38.0)];
    let sides =
        [bent(&[b, out(34.0, half * 1.25, HIGH + 12.0), c]), bent(&[c, out(34.0, -half * 1.25, HIGH + 12.0), a])];
    // Two patches share both long sides. Their third sides are bows in one plane, one above the other, and a flat patch
    // closes what is open between them: together a leaf with a belly.
    let foot = |high: f64| bent(&[a, (a + b) / 2.0 + Vec3::new(-1.0, 0.0, 2.0) * high, b]);
    let (above, below) = (foot(3.0), foot(-1.0));
    let mut skins = vec![patch(&mut stage.shapes, &[above.clone(), below.clone()], &[])?];
    for low in [&above, &below] {
        let surface = coons(&[low.clone(), sides[0].clone(), sides[1].clone()], Blend::Even)?;
        skins.push(stitch_pieces(&mut stage.shapes, &[Piece::whole(surface)?], 1e-6, false)?.bodies.swap_remove(0));
    }
    let leaf = stitch(&mut stage.shapes, &skins.iter().collect::<Vec<_>>(), 1e-4, true)?.bodies.swap_remove(0);
    let three = [above, sides[0].clone(), sides[1].clone()];
    let shown = wires(&mut stage.shapes, &three, 1.3)?;
    let shift = 0.5 / f64::from(leaves);
    let shown = moved(&mut stage.shapes, &shown, &around(-shift)?)?;
    stage.mark("Border of a small leaf", shown)?;
    for number in 0..leaves {
        let place = around(f64::from(number) / f64::from(leaves) + shift)?;
        let one = moved(&mut stage.shapes, &leaf, &place)?;
        stage.show(format!("Small leaf {}", number + 1), Look::Yellow, one)?;
    }

    stage.step("Column and bench", "A steel column carries all leaves. The bench runs around it.");
    let column = rod(&mut stage.shapes, Vec3::ZERO, Vec3::Z * (HIGH + 10.0), 4.0)?;
    let hub = rod(&mut stage.shapes, Vec3::Z * (HIGH - 6.0), Vec3::Z * (HIGH + 7.0), HUB + 0.6)?;
    let floor = rod(&mut stage.shapes, -Vec3::Z * 3.0, Vec3::ZERO, 78.0)?;
    let column = join(&stage.shapes, &[&column, &hub])?;
    stage.show("Column", Look::Steel, column)?;
    stage.show("Floor", Look::Grey, floor)?;
    let seat = raise(&mut stage.shapes, &level(8.0), &[circle(Vec3::ZERO, 34.0)], 3.0)?;
    let inner = rod(&mut stage.shapes, Vec3::Z * 7.0, Vec3::Z * 12.0, 20.0)?;
    let seat = cut(&stage.shapes, &seat, &[&inner])?;
    stage.show("Bench", Look::Wood, seat)?;
    let legs = (0..6).map(|leg| {
        let foot = out(27.0, TAU * f64::from(leg) / 6.0, 0.0);
        line(foot, foot + Vec3::Z * 8.0)
    });
    let legs = wires(&mut stage.shapes, &legs.collect::<Result<Vec<_>>>()?, 3.0)?;
    stage.show("Legs of the bench", Look::Black, legs)
}

/// The place after this share of a turn around the column.
fn around(share: f64) -> Result<echoes_kernel::Matrix> {
    turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, TAU * share)
}

/// A curve that begins at the first point, ends at the last one, and is pulled by those between them.
fn bent(points: &[Vec3]) -> Segment {
    let degree = points.len() - 1;
    let knots = [vec![0.0; degree + 1], vec![1.0; degree + 1]].concat();
    whole(Spline { degree, knots, points: points.to_vec(), weights: Vec::new() })
}
