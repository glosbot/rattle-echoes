// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An ice cube tray: every pocket is wider at the top than at its floor, so that the ice falls out.

use super::{Lean, lean};
use crate::draw::{at, block, level, raise, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Vec3, cut,
    face::{Around, Slant},
    intersect, measure, moved,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "ice_tray",
    name: "Ice cube tray",
    about: "Ice grips a wall that stands upright. With a draft every pocket opens towards the top: the walls turn \
            around the line where they meet the top face, so the openings keep their size and the floors get smaller. \
            The round corners go on from the flat walls and lean with them.",
    look_at: "The cubes above are what comes out. Look at the slice in front: the walls lean, and the slice through \
              a pocket is narrower at the floor. Set the angle to 0 and the cubes are stuck.",
    variants: &["flat faces around a fixed plane, one angle", "with the faces that go on from them"],
    settings: &[
        Setting::angle("angle", "Angle of the walls", 10.0, 0.0, 14.0),
        Setting::length("depth", "Depth of the pockets", 22.0, 14.0, 24.0),
        Setting::length("corner", "Radius of the upright corners", 7.0, 6.5, 10.0),
    ],
    build,
};

/// Side of a pocket at the top, the wall between two pockets, and the floor under them.
const SIDE: f64 = 26.0;
const WALL: f64 = 3.5;
const FLOOR: f64 = 3.0;
const COLUMNS: u32 = 4;
const ROWS: u32 = 2;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, depth) = (values.angle("angle")?, values.number("depth")?);
    let corner = values.number("corner")?;
    let top = FLOOR + depth;
    let pitch = SIDE + WALL;
    let size = Vec3::new(f64::from(COLUMNS) * pitch + WALL, f64::from(ROWS) * pitch + WALL, top);

    stage.step("Block with upright pockets", "Eight pockets with round corners and walls that stand straight up.");
    let mut tray = block(&mut stage.shapes, Vec3::ZERO, size)?;
    let outline = rounded_rectangle(at(0.0, 0.0), at(SIDE, SIDE), corner)?;
    let pocket = raise(&mut stage.shapes, &level(FLOOR), &[outline], depth + 2.0)?;
    let mut places = Vec::new();
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            places.push(Vec3::new(WALL + pitch * f64::from(column), WALL + pitch * f64::from(row), 0.0));
        }
    }
    for place in &places {
        let pocket = placed(stage, &pocket, *place)?;
        tray = cut(&stage.shapes, &tray, &[&pocket])?;
    }
    stage.before("Tray with upright walls", tray.clone())?;

    let degrees = angle.to_degrees().round();
    stage.step("Draft", format!("Every wall of the pockets leans by {degrees} degrees around the top face."));
    let surface = level(top);
    let inside = |c: Vec3| c.z > FLOOR + 0.1 && c.z < top - 0.1 && c.x > 0.1 && c.x < size.x - 0.1 && c.y > 0.1;
    let inside = |c: Vec3| inside(c) && c.y < size.y - 0.1;
    let step = Lean { choose: &inside, pull: Vec3::Z, around: Around::Plane(&surface), slant: Slant::Whole(angle) };
    let tray = lean(&mut stage.shapes, &tray, &step)?;

    stage.step("Ice", "The cube that comes out: the same draft on a solid of the size of a pocket, the other way.");
    let cube =
        raise(&mut stage.shapes, &level(FLOOR), &[rounded_rectangle(at(0.0, 0.0), at(SIDE, SIDE), corner)?], depth)?;
    let wall = |c: Vec3| c.z > FLOOR + 0.1 && c.z < top - 0.1;
    let step = Lean { choose: &wall, pull: Vec3::Z, around: Around::Plane(&surface), slant: Slant::Whole(-angle) };
    let cube = lean(&mut stage.shapes, &cube, &step)?;
    // At the height z below the top, every side has come in by z times the tangent. Simpson's rule is exact here.
    let area = |d: f64| (SIDE - 2.0 * d) * (SIDE - 2.0 * d) - (4.0 - PI) * (corner - d) * (corner - d);
    let drop = depth * angle.tan();
    let volume = depth / 6.0 * (area(0.0) + 4.0 * area(drop / 2.0) + area(drop));
    stage.proof("Volume of one ice cube", measure(&stage.shapes, &cube)?.volume, "mm³", volume);
    stage.note("Millilitres of water in the whole tray", 8.0 * volume / 1000.0, "");

    stage.step("Shown apart", "The tray, two cubes lifted out of it, and a slice through the front row of pockets.");
    stage.show("Tray", Look::Blue, tray.clone())?;
    for (number, place) in [(1, places[1]), (2, places[6])] {
        let body = placed(stage, &cube, place + Vec3::Z * 24.0)?;
        stage.show(format!("Ice cube {number}"), Look::Clear, body)?;
    }
    let band = block(&mut stage.shapes, Vec3::new(-5.0, 12.0, -5.0), Vec3::new(size.x + 5.0, 17.0, top + 5.0))?;
    let slice = intersect(&stage.shapes, &tray, &band)?;
    let slice = placed(stage, &slice, Vec3::new(0.0, -64.0, 0.0))?;
    stage.show("Slice through the tray", Look::Yellow, slice)
}

fn placed(stage: &mut Stage, body: &Body, place: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: place, ..Matrix::IDENTITY })
}
