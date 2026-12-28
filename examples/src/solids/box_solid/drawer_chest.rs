// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A chest of drawers in which every single part is a box, or a box with boxes taken away.

use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Frame, Matrix, Result, Shapes, Vec3, cut, join, measure, solid::cuboid};

pub(super) const EXAMPLE: Example = Example {
    key: "drawer_chest",
    name: "Chest of drawers",
    about: "A piece of furniture made of nothing but boxes: board, legs, drawers and handles. A drawer is one box with a \
            smaller box taken out of it. The case is one large box, and a row of boxes makes the room for the drawers.",
    look_at: "The drawers stand open like steps, so you can look into them. Close them, choose another number of rows, and \
              watch every box take its new size.",
    variants: &["along any axes"],
    settings: &[
        Setting::count("rows", "Rows of drawers", 3, 2, 5),
        Setting::count("columns", "Drawers side by side", 2, 1, 3),
        Setting::factor("open", "How far they are open", 0.65, 0.0, 0.9),
        Setting::length("width", "Width of the chest", 900.0, 700.0, 1200.0),
        Setting::length("wall", "Thickness of the boards", 20.0, 12.0, 30.0),
    ],
    build,
};

/// Depth and height of the case, how high its legs are, and the gap around a drawer.
const DEPTH: f64 = 420.0;
const HEIGHT: f64 = 620.0;
const LEGS: f64 = 130.0;
const GAP: f64 = 3.0;
/// The boards of a drawer are thinner than those of the case.
const THIN: f64 = 10.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (rows, columns) = (values.count("rows")?, values.count("columns")?);
    let (width, wall, open) = (values.number("width")?, values.number("wall")?, values.number("open")?);
    let shapes = &mut stage.shapes;
    let whole = between(shapes, Vec3::ZERO, Vec3::new(width, DEPTH, HEIGHT))?;

    stage.step("Case", format!("One box of {width} x 420 x 620 mm, as if the chest were a solid block of wood."));
    stage.before("Case as a solid block", whole.clone())?;

    // One room is as large as the boards between the rooms leave it.
    let room = Vec3::new(share(width, wall, columns), DEPTH - wall, share(HEIGHT, wall, rows));
    stage.step(
        "Rooms",
        format!("{} boxes are taken out from the front. Boards of {wall} mm stay between them.", rows * columns),
    );
    let mut rooms = Vec::new();
    for (column, row) in places(rows, columns) {
        let low = corner(room, wall, column, row);
        // A little longer than the case, so that the front opens cleanly.
        rooms.push(between(&mut stage.shapes, low - Vec3::Y * 5.0, low + room)?);
    }
    let case = cut(&stage.shapes, &whole, &rooms.iter().collect::<Vec<_>>())?;
    let taken = f64::from(rows * columns) * room.x * room.y * room.z;
    let volume = measure(&stage.shapes, &case)?.volume;
    stage.proof("Wood in the case", volume, "mm³", width * DEPTH * HEIGHT - taken);
    stage.show("Case", Look::Wood, case)?;
    stage.tool("Boxes that make the rooms", crate::draw::together(&rooms)?)?;

    stage.step("Top and legs", "A wider board on top, and a square leg under each corner.");
    let edge = Vec3::new(20.0, 20.0, 0.0);
    let (low, high) = (Vec3::Z * HEIGHT - edge, Vec3::new(width, DEPTH, HEIGHT + 24.0) + edge);
    let top = between(&mut stage.shapes, low, high)?;
    stage.show("Top board", Look::White, top)?;
    let mut legs = Vec::new();
    for x in [30.0, width - 80.0] {
        for y in [30.0, DEPTH - 80.0] {
            legs.push(between(&mut stage.shapes, Vec3::new(x, y, -LEGS), Vec3::new(x + 50.0, y + 50.0, 0.0))?);
        }
    }
    stage.show("Legs", Look::Black, crate::draw::together(&legs)?)?;

    stage.step(
        "Drawers",
        format!("Each is a box with a smaller box taken out from above. The boards are {THIN} mm thick."),
    );
    let size = room - Vec3::new(2.0 * GAP, 10.0, 2.0 * GAP);
    let drawer = drawer(&mut stage.shapes, size)?;
    let hollow = (size.x - 2.0 * THIN) * (size.y - 2.0 * THIN - FRONT) * (size.z * 0.85 - THIN);
    let sides = size.x * (size.y - FRONT) * size.z * 0.85;
    let volume = measure(&stage.shapes, &drawer)?.volume;
    stage.proof("Wood in one drawer", volume, "mm³", size.x * FRONT * size.z + sides - hollow);
    let bar = handle(&mut stage.shapes, size)?;
    for (column, row) in places(rows, columns) {
        // The lowest row is open the farthest, so that one sees into all of them.
        let pulled = open * room.y * f64::from(rows - row) / f64::from(rows);
        let place = corner(room, wall, column, row) + Vec3::new(GAP, -pulled, GAP);
        let number = row * columns + column + 1;
        let way = echoes_kernel::Matrix { origin: place, ..Matrix::IDENTITY };
        let one = echoes_kernel::moved(&mut stage.shapes, &drawer, &way)?;
        let look = if (row + column) % 2 == 0 { Look::Blue } else { Look::White };
        stage.show(format!("Drawer {number}"), look, one)?;
        let one = echoes_kernel::moved(&mut stage.shapes, &bar, &way)?;
        stage.show(format!("Handle {number}"), Look::Brass, one)?;
    }
    Ok(())
}

/// The thickness of the front board of a drawer.
const FRONT: f64 = 18.0;

/// A drawer with its lower front corner at the origin. Behind its front board the sides are a little lower.
fn drawer(shapes: &mut Shapes, size: Vec3) -> Result<Body> {
    let back = size.z * 0.85;
    let front = between(shapes, Vec3::ZERO, Vec3::new(size.x, FRONT, size.z))?;
    let tray = between(shapes, Vec3::Y * FRONT, Vec3::new(size.x, size.y, back))?;
    let (low, high) = (Vec3::new(THIN, FRONT + THIN, THIN), Vec3::new(size.x - THIN, size.y - THIN, back + 5.0));
    let hollow = between(shapes, low, high)?;
    let tray = cut(shapes, &tray, &[&hollow])?;
    join(shapes, &[&front, &tray])
}

/// A bar on two feet, in front of the drawer of this size.
fn handle(shapes: &mut Shapes, size: Vec3) -> Result<Body> {
    let (middle, height, half) = (size.x / 2.0, size.z / 2.0, size.x * 0.2);
    let bar = cuboid(shapes, &at(middle, -29.0, height), Vec3::new(2.0 * half, 10.0, 12.0))?;
    let left = cuboid(shapes, &at(middle - half + 15.0, -12.0, height), Vec3::new(10.0, 24.0, 12.0))?;
    let right = cuboid(shapes, &at(middle + half - 15.0, -12.0, height), Vec3::new(10.0, 24.0, 12.0))?;
    join(shapes, &[&bar, &left, &right])
}

/// What is left for each of some rooms side by side, with a board before, between and after them.
fn share(length: f64, wall: f64, count: u32) -> f64 {
    (length - wall * f64::from(count + 1)) / f64::from(count)
}

fn places(rows: u32, columns: u32) -> impl Iterator<Item = (u32, u32)> {
    (0..rows).flat_map(move |row| (0..columns).map(move |column| (column, row)))
}

fn corner(room: Vec3, wall: f64, column: u32, row: u32) -> Vec3 {
    Vec3::new(wall + f64::from(column) * (room.x + wall), 0.0, wall + f64::from(row) * (room.z + wall))
}

/// The axes of space, with their origin here: the middle of a box that stands straight.
fn at(x: f64, y: f64, z: f64) -> Frame {
    Frame { origin: Vec3::new(x, y, z), ..Frame::WORLD }
}

/// A box by its two opposite corners.
fn between(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Result<Body> {
    let middle = (low + high) * 0.5;
    cuboid(shapes, &Frame { origin: middle, ..Frame::WORLD }, high - low)
}
