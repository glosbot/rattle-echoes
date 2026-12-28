// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bird house: the roof planes are turned around the eaves, their line is the ridge, and the perch lies on an axis.

use crate::draw::{block, circle, line, polygon, raise, rectangle, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Result, Vec3, cut,
    hole::{Depth, Hole, hole},
    measure, topology, turn,
};

pub(super) const EXAMPLE: Example = Example {
    key: "birdhouse",
    name: "Bird house",
    about: "A nesting box built on helping geometry. Each roof plane is a level plane turned around a line, the top edge \
            of a side wall. Where the two planes meet lies the axis of the ridge. The entrance is drilled along an axis \
            square to the front, and the perch lies on an axis given by a line.",
    look_at: "The two clear plates are the turned planes; they cross exactly at the ridge dowel. Change the pitch of the \
              roof and watch the gable, the boards and the tiles follow.",
    variants: &[
        "plane turned around a line",
        "plane beside a plane or face",
        "axis by a line",
        "axis where two planes meet, axis square to a face at a point",
    ],
    settings: &[
        Setting::angle("pitch", "Pitch of the roof", 42.0, 28.0, 55.0),
        Setting::length("width", "Width of the house", 90.0, 70.0, 110.0),
        Setting::length("height", "Height of the side walls", 90.0, 70.0, 110.0),
        Setting::switch("planes", "Show the two roof planes", true),
    ],
    build,
};

/// Depth of the house from front to back, how far the roof reaches beyond it, and thickness of walls and boards.
const DEPTH: f64 = 80.0;
const OVER: f64 = 14.0;
const WALL: f64 = 8.0;
const BOARD: f64 = 7.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (pitch, width, high) = (values.angle("pitch")?, values.number("width")?, values.number("height")?);
    let (half, deep) = (width / 2.0, DEPTH / 2.0);

    stage.step("Roof planes", "A level plane at each eave, turned around the eave line by the pitch of the roof.");
    // The left plane rises to the right, so it is turned backwards around the line that runs to the back.
    let left = roof_plane(Vec3::new(-half, 0.0, high), -pitch)?;
    let right = roof_plane(Vec3::new(half, 0.0, high), pitch)?;
    let ridge = meet(&left, &right)?;
    let top = high + half * pitch.tan();
    stage.proof("Height where the two planes meet", ridge.origin.z, "mm", top);

    stage.step("Walls", "A block, cut off above the two planes, and hollow: a plane beside each face, 8 mm inside.");
    let peak = top + 10.0;
    let outer = block(&mut stage.shapes, Vec3::new(-half, -deep, 0.0), Vec3::new(half, deep, peak))?;
    let above_left = above(stage, &left, 0.0)?;
    let above_right = above(stage, &right, 0.0)?;
    let walls = cut(&stage.shapes, &outer, &[&above_left, &above_right])?;
    stage.tool("Space above the left plane", above_left)?;
    let under = [above(stage, &left, -WALL)?, above(stage, &right, -WALL)?];
    let room = block(
        &mut stage.shapes,
        Vec3::new(-half + WALL, -deep + WALL, WALL),
        Vec3::new(half - WALL, deep - WALL, peak),
    )?;
    let room = cut(&stage.shapes, &room, &[&under[0], &under[1]])?;
    let walls = cut(&stage.shapes, &walls, &[&room])?;

    stage.step("Entrance", "A round hole along an axis that is square to the front face at a point.");
    let door = Vec3::new(0.0, -deep, high * 0.68);
    let entrance = Axis { origin: door, direction: Vec3::Y };
    let faces = topology(&stage.shapes, &walls)?;
    let walls = hole(&mut stage.shapes, &walls, &faces, &[entrance], &Hole::new(32.0, Depth::Shoulder(WALL + 1.0)))?;

    stage.step("Perch", "A line from the front wall slightly upwards gives the axis of the perch.");
    let foot = Vec3::new(0.0, -deep, high * 0.68 - 29.0);
    let perch_line = line(foot, foot + Vec3::new(0.0, -30.0, 5.0))?;
    let perch = rod(&mut stage.shapes, foot + Vec3::Y * 4.0, perch_line.end_point(), 4.0)?;
    let walls = cut(&stage.shapes, &walls, &[&perch])?;
    let stem = block(&mut stage.shapes, Vec3::new(-11.0, -11.0, -90.0), Vec3::new(11.0, 11.0, 0.0))?;
    stage.show("Walls", Look::Wood, walls)?;
    stage.show("Perch", Look::Black, perch)?;
    stage.show("Post", Look::Grey, stem)?;

    stage.step("Roof boards and tiles", "A board lies on each roof plane, rows of tiles on the plane beside its top.");
    let slant = half / pitch.cos();
    let reach = (slant + BOARD * pitch.tan(), OVER + 6.0);
    // Local x runs up the slope on the left and down the slope on the right.
    let one = board(stage, &left, -reach.1, reach.0, 0.0, BOARD)?;
    let two = board(stage, &right, -reach.0, reach.1, 0.0, BOARD)?;
    let two = cut(&stage.shapes, &two, &[&one])?;
    let mut tiles = [Vec::new(), Vec::new()];
    let rows = 4;
    let step = (slant + reach.1) / f64::from(rows);
    for row in 0..rows {
        let from = -reach.1 + step * f64::from(row);
        let lower = board(stage, &left, from, from + step * 0.82, BOARD, 2.5)?;
        let upper = board(stage, &right, -(from + step * 0.82), -from, BOARD, 2.5)?;
        tiles[row as usize % 2].push(lower);
        tiles[row as usize % 2].push(upper);
    }
    stage.show("Left board", Look::Red, one)?;
    stage.show("Right board", Look::Red, two)?;
    stage.show("Dark tiles", Look::Black, together(&tiles[0])?)?;
    stage.show("Light tiles", Look::Grey, together(&tiles[1])?)?;

    stage.step("Ridge", "A dowel on the axis where the two planes meet, and the axes themselves as thin rods.");
    let along = |y: f64| Vec3::new(ridge.origin.x, y, ridge.origin.z);
    let dowel = rod(&mut stage.shapes, along(-deep - OVER - 8.0), along(deep + OVER + 8.0), 3.5)?;
    let volume = measure(&stage.shapes, &dowel)?.volume;
    stage.proof("Volume of the dowel", volume, "mm³", std::f64::consts::PI * 3.5 * 3.5 * (DEPTH + 2.0 * OVER + 16.0));
    stage.show("Ridge dowel", Look::Yellow, dowel)?;
    let axes = [
        line(along(-deep - 45.0), along(deep + 30.0))?,
        line(door - Vec3::Y * 34.0, door + Vec3::Y * 20.0)?,
        line(foot, foot + (perch_line.end_point() - foot) * 1.6)?,
    ];
    let axes = wires(&mut stage.shapes, &axes, 1.1)?;
    stage.mark("Axes of ridge, entrance and perch", axes)?;
    let rim = raise(
        &mut stage.shapes,
        &front(door.y - 0.3, door.z),
        &[circle(Vec3::ZERO, 19.0), crate::draw::round_hole(Vec3::ZERO, 16.0)],
        1.5,
    )?;
    stage.show("Ring around the entrance", Look::Brass, rim)?;

    if values.is_on("planes")? {
        for (name, plane, from, to) in [
            ("Left roof plane", &left, -reach.1 - 30.0, slant + 34.0),
            ("Right roof plane", &right, -slant - 34.0, reach.1 + 30.0),
        ] {
            let corners = [
                (from, -deep - OVER - 6.0),
                (to, -deep - OVER - 6.0),
                (to, deep + OVER + 6.0),
                (from, deep + OVER + 6.0),
            ];
            let corners: Vec<Vec3> = corners.iter().map(|(x, y)| Vec3::new(*x, *y, 0.0)).collect();
            let plate = raise(&mut stage.shapes, plane, &[polygon(&corners)?], 0.4)?;
            stage.show(name, Look::Clear, plate)?;
        }
    }
    Ok(())
}

/// A level plane through a point, turned around the line through it that runs to the back.
fn roof_plane(through: Vec3, by: f64) -> Result<Frame> {
    let turned = turn(&Axis { origin: through, direction: Vec3::Y }, by)?;
    Ok(Frame { origin: through, x: turned.vector(Vec3::X), y: turned.vector(Vec3::Y), z: turned.vector(Vec3::Z) })
}

/// The line that two planes share: square to both normals, through a point that lies on both.
fn meet(one: &Frame, two: &Frame) -> Result<Axis> {
    let direction = one.z.cross(two.z).unit().ok_or_else(|| Error::refused("the two planes are parallel"))?;
    let (a, b) = (one.z.dot(one.origin), two.z.dot(two.origin));
    let across = one.z.cross(two.z);
    let origin = (two.z.cross(across) * a + across.cross(one.z) * b) * (1.0 / across.dot(across));
    Ok(Axis { origin, direction })
}

/// Everything above a plane, moved by `by` along its normal.
fn above(stage: &mut Stage, plane: &Frame, by: f64) -> Result<Body> {
    let beside = Frame { origin: plane.origin + plane.z * by, ..*plane };
    let outline = rectangle(Vec3::new(-300.0, -100.0, 0.0), Vec3::new(300.0, 100.0, 0.0))?;
    raise(&mut stage.shapes, &beside, &[outline], 200.0)
}

/// A flat bar on a roof plane, from one place up the slope to another, on the plane `lift` beside it.
fn board(stage: &mut Stage, plane: &Frame, from: f64, to: f64, lift: f64, thick: f64) -> Result<Body> {
    let beside = Frame { origin: plane.origin + plane.z * lift, ..*plane };
    let deep = DEPTH / 2.0 + OVER;
    let outline = rectangle(Vec3::new(from, -deep, 0.0), Vec3::new(to, deep, 0.0))?;
    raise(&mut stage.shapes, &beside, &[outline], thick)
}

/// The upright plane of the front, with its middle at a height.
fn front(y: f64, z: f64) -> Frame {
    Frame { origin: Vec3::new(0.0, y, z), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}
