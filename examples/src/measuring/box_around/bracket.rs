// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A tilted bracket in two boxes: one along the axes of the room, and a tight one along its own axes.

use super::exact::{around, cage};
use crate::draw::{arc, at, block, border, line, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Error, Frame, Matrix, Result, Shapes, Vec3, cut, join, moved};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "bracket",
    name: "Tilted bracket in two boxes",
    about: "A wall bracket lies at a slant, as a part often does in a drawing. The operation puts a box around it twice: \
            along the axes of the room, and along the axes of the bracket itself. The second box is the size of the \
            stock it is cut from, however the bracket is turned.",
    look_at: "The blue box stands upright and has much empty room. The orange box is turned with the bracket and fits \
              it. Change the tilt and the turn: the blue box grows and shrinks, the orange one stays the same size.",
    variants: &["along the axes, exact", "along any given axes"],
    settings: &[
        Setting::angle("tilt", "Tilt of the bracket", 28.0, -45.0, 45.0),
        Setting::angle("turn", "Turn of the bracket", 30.0, -90.0, 90.0),
        Setting::length("arm", "Length of the arm", 120.0, 80.0, 160.0),
        Setting::length("tall", "Height of the upright", 90.0, 60.0, 130.0),
    ],
    build,
};

/// Width of the bracket and thickness of its plates.
const WIDE: f64 = 44.0;
const PLATE: f64 = 9.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (arm, tall) = (values.number("arm")?, values.number("tall")?);
    let (tilt, turn) = (values.angle("tilt")?, values.angle("turn")?);

    stage.step("Bracket", "An arm and an upright with a round end, a rib between them, and three holes.");
    let flat = bracket(&mut stage.shapes, arm, tall)?;

    stage.step("Slant", "The bracket is turned and tilted. Nothing else about it changes.");
    let (sin, cos) = tilt.sin_cos();
    let tipped = Matrix { x: Vec3::new(cos, 0.0, -sin), y: Vec3::Y, z: Vec3::new(sin, 0.0, cos), origin: Vec3::ZERO };
    let (sin, cos) = turn.sin_cos();
    let spun = Matrix { x: Vec3::new(cos, sin, 0.0), y: Vec3::new(-sin, cos, 0.0), z: Vec3::Z, origin: Vec3::ZERO };
    let leaning = tipped.then(&spun);
    let lowest = lowest_and_highest(&leaning, arm, tall, Vec3::Z)[0];
    let placed = Matrix { origin: Vec3::Z * -lowest, ..leaning };
    let body = moved(&mut stage.shapes, &flat, &placed)?;
    stage.before("Bracket lying flat", flat)?;
    stage.show("Bracket", Look::Aluminium, body.clone())?;

    stage.step("Box of the room", "The smallest box whose sides run along x, y and z, found from the exact faces.");
    let room = around(&stage.shapes, &[&body], &Frame::WORLD)?;
    let size = room.size();
    for (axis, name, got) in [(Vec3::X, "Width", size.x), (Vec3::Y, "Depth", size.y), (Vec3::Z, "Height", size.z)] {
        let [low, high] = lowest_and_highest(&placed, arm, tall, axis);
        stage.proof(format!("{name} of the upright box"), got, "mm", high - low);
    }
    let blue = cage(&mut stage.shapes, room, &Frame::WORLD, 1.6)?;
    stage.show("Upright box", Look::Blue, blue)?;

    stage.step("Box of the part", "The same question along the axes that the bracket brought with it.");
    let own = Frame { origin: placed.origin, x: placed.x, y: placed.y, z: placed.z };
    let fit = around(&stage.shapes, &[&body], &own)?;
    let size = fit.size();
    stage.proof("Length of the fitting box", size.x, "mm", arm);
    stage.proof("Width of the fitting box", size.y, "mm", WIDE);
    stage.proof("Height of the fitting box", size.z, "mm", tall);
    let upright = room.size();
    stage.note(
        "The upright box holds this many times more",
        upright.x * upright.y * upright.z / (arm * WIDE * tall),
        "",
    );
    let red = cage(&mut stage.shapes, fit, &own, 1.6)?;
    stage.mark("Fitting box", red)?;

    stage.step("Table", "A plate under it: the lowest point of the bracket rests on it.");
    let middle = room.middle();
    let half = Vec3::new(room.size().x / 2.0 + 20.0, room.size().y / 2.0 + 20.0, 0.0);
    let base = Vec3::new(middle.x, middle.y, -1.6);
    let table = block(&mut stage.shapes, base - half - Vec3::Z * 5.0, base + half)?;
    stage.show("Table", Look::Wood, table)
}

/// The bracket with its corner at the origin: the arm along x, the upright along z.
fn bracket(shapes: &mut Shapes, arm: f64, tall: f64) -> Result<Body> {
    let half = WIDE / 2.0;
    let base = block(shapes, Vec3::new(0.0, -half, 0.0), Vec3::new(arm, half, PLATE))?;
    let across = Frame::new(Vec3::ZERO, Vec3::X, Vec3::Y).ok_or_else(|| Error::broken("no plane"))?;
    let outline = border([
        line(at(-half, 0.0), at(half, 0.0))?,
        line(at(half, 0.0), at(half, tall - half))?,
        arc(at(0.0, tall - half), half, 0.0, PI),
        line(at(-half, tall - half), at(-half, 0.0))?,
    ]);
    let upright = raise(shapes, &across, &[outline], PLATE)?;
    let side = Frame::new(Vec3::Y * 4.0, -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("no plane"))?;
    let reach = (tall - half - PLATE).min(arm / 2.0);
    let corner = [at(PLATE, PLATE), at(PLATE + reach, PLATE), at(PLATE, PLATE + reach)];
    let rib = raise(shapes, &side, &[crate::draw::polygon(&corner)?], 8.0)?;
    let solid = join(shapes, &[&base, &upright, &rib])?;
    let mut drills = Vec::new();
    for x in [arm - 18.0, arm - 48.0] {
        drills.push(rod(shapes, Vec3::new(x, 0.0, -2.0), Vec3::new(x, 0.0, PLATE + 2.0), 7.0)?);
    }
    let high = tall - half;
    drills.push(rod(shapes, Vec3::new(-2.0, 0.0, high), Vec3::new(PLATE + 2.0, 0.0, high), 9.0)?);
    cut(shapes, &solid, &drills.iter().collect::<Vec<_>>())
}

/// How far the bracket reaches along an axis of the room after it is placed, worked out from its corners and its round
/// end.
fn lowest_and_highest(placed: &Matrix, arm: f64, tall: f64, axis: Vec3) -> [f64; 2] {
    let half = WIDE / 2.0;
    let reach = |way: Vec3| {
        let mut far = f64::NEG_INFINITY;
        let corners = [(0.0, 0.0), (0.0, PLATE), (arm, 0.0), (arm, PLATE), (0.0, tall - half), (PLATE, tall - half)];
        for (x, z) in corners {
            for y in [-half, half] {
                far = far.max(placed.point(Vec3::new(x, y, z)).dot(way));
            }
        }
        // The half circle of the upright, at both of its faces.
        let (side, up) = (placed.y.dot(way), placed.z.dot(way));
        let out = if up >= 0.0 { side.hypot(up) } else { side.abs() };
        for x in [0.0, PLATE] {
            far = far.max(placed.point(Vec3::new(x, 0.0, tall - half)).dot(way) + half * out);
        }
        far
    };
    [-reach(-axis), reach(axis)]
}
