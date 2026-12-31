// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cast lever and the smallest box around it: a tight packing case, far smaller than the box along the drawing axes.

use super::exact::{around, cage};
use crate::draw::{at, block, level, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3, cut, join,
    measures::{Least, Reach},
    moved,
};

pub(super) const EXAMPLE: Example = Example {
    key: "packed_lever",
    name: "Lever packed in its smallest box",
    about: "A cast bell crank lies at a slant in the room. The box along x, y and z has a lot of air in it. The \
            operation turns the box until it is as small as it can be, and that box is the packing case that is \
            milled for the casting.",
    look_at: "The orange cage stands upright, the wooden case is turned to fit the casting. Change the angle between \
              the arms or lay the casting down differently: the cage changes, the case keeps fitting.",
    variants: &["the smallest box in any direction"],
    settings: &[
        Setting::angle("angle", "Angle between the arms", 135.0, 100.0, 160.0),
        Setting::length("long", "Length of the long arm", 120.0, 90.0, 150.0),
        Setting::length("short", "Length of the short arm", 80.0, 60.0, 90.0),
        Setting::angle("turn", "Turn on the table", 62.0, -90.0, 90.0),
        Setting::angle("lean", "Lean of the casting", 20.0, 0.0, 40.0),
    ],
    build,
};

/// Radius and height of the middle hub and of the two end bosses, and the thickness of the arms.
const HUB: (f64, f64) = (20.0, 26.0);
const BOSS: (f64, f64) = (13.0, 18.0);
const ARM: f64 = 9.0;
/// Room between the casting and the case, and the wall of the case.
const GAP: f64 = 1.0;
const WALL: f64 = 4.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, long, short) = (values.angle("angle")?, values.number("long")?, values.number("short")?);
    let (turn, lean) = (values.angle("turn")?, values.angle("lean")?);

    stage.step("Casting", "A hub with two arms, a boss with a bore at the end of each, and a rib on each arm.");
    let flat = lever(&mut stage.shapes, angle, long, short)?;

    stage.step("In the room", "The casting is turned and leant, as it may come to lie in an assembly.");
    let (sin, cos) = lean.sin_cos();
    let leant = Matrix { x: Vec3::X, y: Vec3::new(0.0, cos, sin), z: Vec3::new(0.0, -sin, cos), origin: Vec3::ZERO };
    let (sin, cos) = turn.sin_cos();
    let spun = Matrix { x: Vec3::new(cos, sin, 0.0), y: Vec3::new(-sin, cos, 0.0), z: Vec3::Z, origin: Vec3::ZERO };
    let body = moved(&mut stage.shapes, &flat, &leant.then(&spun))?;
    stage.before("Casting as drawn", flat)?;
    stage.show("Casting", Look::Aluminium, body.clone())?;

    stage.step("Upright box", "The box along the axes of the room, from the exact faces.");
    let upright = around(&stage.shapes, &[&body], &Frame::WORLD)?;
    let size = upright.size();
    stage.note("Volume of the upright box", size.x * size.y * size.z / 1000.0, "cm³");
    let orange = cage(&mut stage.shapes, upright, &Frame::WORLD, 1.4)?;
    stage.mark("Upright box", orange)?;

    stage.step("Smallest box", "Now the box may be turned any way. The least volume wins.");
    let found = Reach::new(&stage.shapes, &[&body])?.smallest_box(Least::Volume)?;
    let tight = found.size;
    stage.note("Longest side", tight.x, "mm");
    stage.note("Middle side", tight.y, "mm");
    stage.proof("Shortest side, the height of the hub", tight.z, "mm", HUB.1);
    stage.note("Volume of the smallest box", found.volume / 1000.0, "cm³");
    stage.note("The upright box is this many times larger", size.x * size.y * size.z / found.volume, "");
    let along = around(&stage.shapes, &[&body], &found.frame)?.size();
    stage.proof("The exact faces along the same axes give the length again", along.x, "mm", tight.x);

    stage.step("Packing case", "A case milled from wood: the box with 1 mm of room, cut open at half its depth.");
    // The short side of the box points up, so that the case is open at the top.
    let Frame { origin, x, y, z } = found.frame;
    let frame = if z.z < 0.0 { Frame { origin, x, y: -y, z: -z } } else { found.frame };
    let inner = tight / 2.0 + Vec3::new(GAP, GAP, GAP);
    let outer = inner + Vec3::new(WALL, WALL, WALL);
    let shell = block(&mut stage.shapes, -outer, Vec3::new(outer.x, outer.y, 0.0))?;
    let hollow = block(&mut stage.shapes, -inner, Vec3::new(inner.x, inner.y, 4.0))?;
    let case = cut(&stage.shapes, &shell, &[&hollow])?;
    let stood = Matrix { x: frame.x, y: frame.y, z: frame.z, origin: frame.origin };
    let case = moved(&mut stage.shapes, &case, &stood)?;
    stage.show("Packing case", Look::Wood, case)
}

/// The bell crank flat on the plane z = 0, its hub at the origin, one arm along x.
fn lever(shapes: &mut Shapes, angle: f64, long: f64, short: f64) -> Result<Body> {
    let (sin, cos) = angle.sin_cos();
    let arms = [(Vec3::X, long), (Vec3::new(cos, sin, 0.0), short)];
    let mid = |height: f64| height / 2.0;
    let mut pieces = vec![rod(shapes, at(0.0, 0.0) - Vec3::Z * mid(HUB.1), Vec3::Z * mid(HUB.1), HUB.0)?];
    let mut bores = vec![rod(shapes, Vec3::Z * -20.0, Vec3::Z * 20.0, 9.0)?];
    for (way, length) in arms {
        let side = Vec3::new(-way.y, way.x, 0.0);
        let end = way * length;
        let outline = [side * -13.0, end - side * 8.0, end + side * 8.0, side * 13.0];
        pieces.push(raise(shapes, &level(-mid(ARM)), &[polygon(&outline)?], ARM)?);
        let rib = [side * -2.0 + way * 8.0, end - side * 2.0 - way * 6.0, end + side * 2.0 - way * 6.0];
        let rib = [rib[0], rib[1], rib[2], side * 2.0 + way * 8.0];
        pieces.push(raise(shapes, &level(mid(ARM) - 1.0), &[polygon(&rib)?], 5.0)?);
        pieces.push(rod(shapes, end - Vec3::Z * mid(BOSS.1), end + Vec3::Z * mid(BOSS.1), BOSS.0)?);
        bores.push(rod(shapes, end - Vec3::Z * 20.0, end + Vec3::Z * 20.0, 6.0)?);
    }
    let solid = join(shapes, &pieces.iter().collect::<Vec<_>>())?;
    cut(shapes, &solid, &bores.iter().collect::<Vec<_>>())
}
