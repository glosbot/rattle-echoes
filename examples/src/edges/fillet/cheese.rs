// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A wedge of cheese on a board: all its edges get one radius, so a ball comes to rest in each of its six corners.

use super::round;
use crate::draw::{arc, at, border, level, line, raise, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Matrix, Result, Vec3, cut, measure, moved, solid::sphere};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "cheese",
    name: "Wedge of cheese",
    about: "A wedge cut from a round cheese, on a small board. Its tip is very sharp and its back is the round rind. \
            All nine edges get the same radius. Where three of them meet, a ball of this radius comes to rest and \
            leaves a part of its surface: at the two sharp corners of the tip and at the four corners beside the rind.",
    look_at: "Look at the tip on the left: the three roundings run into one smooth round nose, however sharp the angle \
              is. The grey wedge behind has the sharp edges. Make the angle smaller and see how far the nose draws back \
              from the old tip. Switch on the balls (tool) to see where they rest.",
    variants: &["corner of three beside a round face, or with a very sharp angle"],
    settings: &[
        Setting::angle("angle", "Angle of the tip", 28.0, 15.0, 50.0),
        Setting::length("radius", "Radius of all edges", 5.0, 1.5, 6.0),
        Setting::length("height", "Height of the wedge", 34.0, 24.0, 44.0),
        Setting::switch("holes", "Holes of the cheese", true),
    ],
    build,
};

/// Radius of the whole cheese that the wedge is cut from, and the thickness of the board.
const ROUND: f64 = 80.0;
const BOARD: f64 = 7.0;

/// The wedge with sharp edges: its tip at the origin, one side along x, standing on height 0.
fn wedge(stage: &mut Stage, angle: f64, height: f64) -> Result<Body> {
    let end = at(angle.cos(), angle.sin()) * ROUND;
    let outline =
        border([line(Vec3::ZERO, at(ROUND, 0.0))?, arc(Vec3::ZERO, ROUND, 0.0, angle), line(end, Vec3::ZERO)?]);
    raise(&mut stage.shapes, &level(0.0), &[outline], height)
}

/// The volume with all edges round, by the formula of Steiner: what a ball of radius r fills that moves in the wedge
/// moved inwards by r. That is a prism: V = A h + (2 A + P h) r + (pi h + pi/2 P) r² + 4/3 pi r³.
fn by_hand(angle: f64, height: f64, r: f64) -> f64 {
    let (half, back) = (angle / 2.0, ROUND - r);
    // The outline moved inwards: two straight sides of length s and an arc around the old tip
    let s = (back * back - r * r).sqrt() - r / half.tan();
    let open = angle - 2.0 * (r / back).asin();
    let area = back * back * open / 2.0 - s * r;
    let around = 2.0 * s + back * open;
    let high = height - 2.0 * r;
    area * high
        + (2.0 * area + around * high) * r
        + (PI * high + FRAC_PI_2 * around) * r * r
        + 4.0 / 3.0 * PI * r.powi(3)
}

/// The centres of the balls that rest in the six corners.
fn centres(angle: f64, height: f64, r: f64) -> [Vec3; 6] {
    let (half, back) = (angle / 2.0, ROUND - r);
    let tip = at(half.cos(), half.sin()) * (r / half.sin());
    let turned = |a: f64| at(a.cos(), a.sin()) * back;
    let beside = (r / back).asin();
    let plan = [tip, turned(beside), turned(angle - beside)];
    let low = plan.map(|p| p + Vec3::Z * r);
    let high = plan.map(|p| p + Vec3::Z * (height - r));
    [low[0], low[1], low[2], high[0], high[1], high[2]]
}

/// Shallow round holes in the top and in the front, well inside the flat faces.
fn holes(stage: &mut Stage, body: &Body, angle: f64, height: f64, r: f64) -> Result<Body> {
    let half = angle / 2.0;
    let way = at(half.cos(), half.sin());
    let side = at(-half.sin(), half.cos());
    let mut balls = Vec::new();
    // On the top: along the middle line, a little to one side; `room` is what is flat beside the middle line there
    for (far, off, size) in [(66.0, -0.35, 7.0), (52.0, 0.45, 4.0), (38.0, -0.1, 2.5)] {
        let room = far * half.sin() - r;
        let size: f64 = f64::min(size, room / 1.7);
        if size > 1.2 {
            let middle = way * far + side * (off * room);
            balls.push(sphere(&mut stage.shapes, middle + Vec3::Z * (height + size / 2.0), size)?);
        }
    }
    // On the front face, which lies along x
    let flat = height / 2.0 - r;
    for (x, z, size) in [(64.0, 0.55, 6.5), (52.0, 0.35, 3.5)] {
        let size: f64 = f64::min(size, flat - 1.0);
        if size > 1.2 {
            balls.push(sphere(&mut stage.shapes, Vec3::new(x, -size / 2.0, height * z), size)?);
        }
    }
    cut(&stage.shapes, body, &balls.iter().collect::<Vec<_>>())
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, radius) = (values.angle("angle")?, values.number("radius")?);
    let height = values.number("height")?;

    stage.step("Board", "A small board of 7 mm with round corners.");
    let wide = ROUND * angle.sin();
    let outline = rounded_rectangle(at(-12.0, -14.0), at(ROUND + 14.0, wide + 10.0), 10.0)?;
    let board = raise(&mut stage.shapes, &level(-BOARD), &[outline], BOARD)?;
    stage.show("Board", Look::Wood, board)?;

    stage.step("Wedge", format!("A piece of {} degrees from a cheese of 160 mm.", angle.to_degrees().round()));
    let sharp = wedge(stage, angle, height)?;
    stage.before("Wedge with sharp edges", sharp.clone())?;

    stage.step("All edges round", format!("{radius} mm on all nine edges at once. Each corner gets a part of a ball."));
    let soft = round(&mut stage.shapes, &sharp, &[(&|_| true, radius)])?;
    let volume = measure(&stage.shapes, &soft)?.volume;
    stage.proof("Volume of the rounded wedge", volume, "mm³", by_hand(angle, height, radius));
    let faces = echoes_kernel::topology(&stage.shapes, &soft)?.faces.len();
    stage.proof("Faces: 5 old ones, 9 roundings and 6 parts of balls", faces as f64, "", 20.0);
    stage.note("How far the tip ball rests from the old tip", radius / (angle / 2.0).sin(), "mm");
    let mut balls = Vec::new();
    for centre in centres(angle, height, radius) {
        balls.push(sphere(&mut stage.shapes, centre, radius)?);
    }
    stage.tool("Balls at rest in the six corners", crate::draw::together(&balls)?)?;

    let body = if values.is_on("holes")? {
        stage.step("Holes", "A few shallow holes in the flat faces, clear of the roundings.");
        holes(stage, &soft, angle, height, radius)?
    } else {
        soft
    };
    stage.show("Cheese", Look::Yellow, body)?;

    stage.step("Sharp one behind", "The same wedge with sharp edges, to compare.");
    let to = Matrix { origin: Vec3::new(0.0, wide + 26.0, -BOARD), ..Matrix::IDENTITY };
    let behind = moved(&mut stage.shapes, &sharp, &to)?;
    stage.show("Wedge with sharp edges, behind", Look::Grey, behind)
}
