// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A stone garden lamp: bevels that are sharp corners inside, and a roof tip that is a ridge inside.

use super::chosen;
use crate::draw::{block, line, raise, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Vec3, cut,
    face::{Shell, shell},
    measure, moved,
    sketch::Border,
    surface::sew,
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "stone_lamp",
    name: "Stone garden lamp",
    about: "A garden lamp of cast stone: a hollow body with bevelled upright edges under a pointed roof. Its walls are \
            thicker than the bevels, so inside they vanish into sharp corners, and the four faces that meet in the \
            roof tip can not meet in one point inside: there they form a short ridge.",
    look_at: "Left is the lamp with its roof lifted. Right, in yellow, is the room inside both parts as if it were \
              solid: square corners where the body has bevels, and a red ridge where the roof has a tip.",
    variants: &["faces that vanish inside, corners of four faces that fall apart"],
    settings: &[
        Setting::length("wall", "Thickness of the walls", 20.0, 18.0, 24.0),
        Setting::length("bevel", "Bevel of the upright edges", 9.0, 5.0, 10.0),
        Setting::length("rise", "Height of the roof", 80.0, 65.0, 100.0),
    ],
    build,
};

/// Length, width and height of the body, the half length and half width of the roof, and its upright rim.
const LONG: f64 = 240.0;
const WIDE: f64 = 100.0;
const HIGH: f64 = 140.0;
const EAVE: [f64; 2] = [170.0, 65.0];
const RIM: f64 = 20.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wall, bevel, rise) = (values.number("wall")?, values.number("bevel")?, values.number("rise")?);

    stage.step("Body", format!("A block with its four upright edges bevelled by {bevel} mm."));
    let solid = raise(&mut stage.shapes, &crate::draw::level(0.0), &[bevelled(bevel)?], HIGH)?;
    stage.before("Body before", solid.clone())?;

    stage.step("Hollow body", format!("Top and bottom are taken away, the walls reach {wall} mm inwards."));
    let (parts, open) = chosen(&stage.shapes, &solid, |c| c.z.abs() < 0.1 || (c.z - HIGH).abs() < 0.1)?;
    let tube = shell(&mut stage.shapes, &solid, &parts, &Shell { open: &open, inside: wall, ..Shell::default() })?;
    let around = (LONG * WIDE - 2.0 * bevel * bevel - (LONG - 2.0 * wall) * (WIDE - 2.0 * wall)) * HIGH;
    stage.proof("Stone of the body", measure(&stage.shapes, &tube)?.volume, "mm³", around);

    stage.step("Roof", format!("A rim of {RIM} mm and four slopes that meet in one tip, {rise} mm above it."));
    let cap = roof(stage, rise)?;
    let above = placed(stage, &cap, Vec3::Z * (HIGH + 90.0))?;
    stage.before("Roof before", above)?;

    stage.step("Hollow roof", format!("Its floor is taken away and the slopes get walls of {wall} mm."));
    let (parts, open) = chosen(&stage.shapes, &cap, |c| c.z.abs() < 0.1)?;
    let hood = shell(&mut stage.shapes, &cap, &parts, &Shell { open: &open, inside: wall, ..Shell::default() })?;
    let [inside, half, top] = room(wall, rise);
    let stone = measure(&stage.shapes, &cap)?.volume - measure(&stage.shapes, &hood)?.volume;
    stage.proof("Room in the roof", stone, "mm³", inside);

    stage.step("Windows", "A window through each long wall of the body, and a base slab under it.");
    let hole = block(&mut stage.shapes, Vec3::new(-70.0, -80.0, 35.0), Vec3::new(70.0, 80.0, 115.0))?;
    let windowed = cut(&stage.shapes, &tube, &[&hole])?;
    let slab = block(&mut stage.shapes, Vec3::new(-150.0, -70.0, -18.0), Vec3::new(150.0, 70.0, 0.0))?;
    stage.show("Base slab", Look::Black, slab)?;
    stage.show("Lamp body", Look::Grey, windowed)?;
    let lifted = placed(stage, &hood, Vec3::Z * (HIGH + 55.0))?;
    stage.show("Lamp roof", Look::Steel, lifted)?;

    stage.step(
        "The room inside",
        "What the walls leave free, shown as solid blocks: the corners are sharp and the roof ends in a ridge.",
    );
    let aside = Vec3::X * 390.0;
    let body_room = cut(&stage.shapes, &solid, &[&tube])?;
    let roof_room = cut(&stage.shapes, &cap, &[&hood])?;
    let parts = topology(&stage.shapes, &roof_room)?;
    let level = parts.edges.iter().filter(|edge| {
        let curve = &edge.curve;
        let [from, to] = [curve.curve.point(curve.start), curve.curve.point(curve.end)];
        (from.z - top).abs() < 0.01 && (to.z - top).abs() < 0.01
    });
    stage.proof("Length of the ridge", level.map(|edge| edge.length).sum(), "mm", 2.0 * half);
    let body_room = placed(stage, &body_room, aside)?;
    let lifted = aside + Vec3::Z * (HIGH + 55.0);
    let roof_room = placed(stage, &roof_room, lifted)?;
    stage.show("Room in the body", Look::Yellow, body_room)?;
    stage.show("Room in the roof", Look::Yellow, roof_room)?;
    let ridge = line(lifted + Vec3::new(-half, 0.0, top), lifted + Vec3::new(half, 0.0, top))?;
    let ridge = wires(&mut stage.shapes, [&ridge], 4.0)?;
    let corners = [-1.0, 1.0].map(|side| (side * (LONG / 2.0 - wall), [-1.0, 1.0]));
    let mut uprights = Vec::new();
    for (x, sides) in corners {
        for side in sides {
            let foot = aside + Vec3::new(x, side * (WIDE / 2.0 - wall), 0.0);
            uprights.push(line(foot, foot + Vec3::Z * HIGH)?);
        }
    }
    let uprights = wires(&mut stage.shapes, &uprights, 4.0)?;
    stage.mark("Ridge and sharp corners", together(&[ridge, uprights])?)
}

/// The outline of the body: a rectangle with its corners cut off.
fn bevelled(b: f64) -> Result<Border> {
    let (x, y) = (LONG / 2.0, WIDE / 2.0);
    let at = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let corners = [
        at(x - b, -y),
        at(x, b - y),
        at(x, y - b),
        at(x - b, y),
        at(b - x, y),
        at(-x, y - b),
        at(-x, b - y),
        at(b - x, -y),
    ];
    crate::draw::polygon(&corners)
}

/// The roof as a solid: an upright rim and four slopes up to one tip.
fn roof(stage: &mut Stage, rise: f64) -> Result<Body> {
    let [a, b] = EAVE;
    let ring = |z: f64| [[-a, -b], [a, -b], [a, b], [-a, b]].map(|[x, y]| Vec3::new(x, y, z));
    let (low, high) = (ring(0.0), ring(RIM));
    let tip = Vec3::new(0.0, 0.0, RIM + rise);
    let mut faces = vec![vec![vec![low[3], low[2], low[1], low[0]]]];
    for i in 0..4 {
        let j = (i + 1) % 4;
        faces.push(vec![vec![low[i], low[j], high[j], high[i]]]);
        faces.push(vec![vec![high[i], high[j], tip]]);
    }
    sew(&mut stage.shapes, &faces)
}

/// By hand: the volume of the room under the roof, half the length of its ridge and the height of the ridge. A slope
/// moved inwards by the wall stands at the half width `a - a (z - RIM) / rise - wall slant / rise`.
fn room(wall: f64, rise: f64) -> [f64; 3] {
    let [a, b] = EAVE;
    let (long, short) = (a.hypot(rise), b.hypot(rise));
    let half = |z: f64, a: f64, slant: f64| (a - wall).min(a * (1.0 - (z - RIM) / rise) - wall * slant / rise);
    // The short way across ends first
    let top = RIM + rise - wall * short / b;
    let knees = [0.0, RIM - wall * (long - rise) / a, RIM - wall * (short - rise) / b, top];
    let mut knees = knees.to_vec();
    knees.sort_by(f64::total_cmp);
    let area = |z: f64| 4.0 * half(z, a, long) * half(z, b, short);
    // Simpson's rule is exact for each piece, whose area is a square function of the height
    let piece = |w: &[f64]| (w[1] - w[0]) / 6.0 * (area(w[0]) + 4.0 * area((w[0] + w[1]) / 2.0) + area(w[1]));
    [knees.windows(2).map(piece).sum(), half(top, a, long), top]
}

fn placed(stage: &mut Stage, body: &Body, by: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })
}
