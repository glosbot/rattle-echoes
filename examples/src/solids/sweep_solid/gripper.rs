// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Does the gripper pass the wall? Its room tells before the machine moves.

use crate::draw::{arrow, block, line, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Shapes, Vec3, cut, intersect, join, measure, moved,
    solid::{SweepSolid, sweep_solid},
};

pub(super) const EXAMPLE: Example = Example {
    key: "gripper",
    name: "Gripper that carries a box over a wall",
    about: "A gripper lifts a box from one table, goes over a wall and puts it down on the other one. The clear body is the \
            room that the gripper and its box need for this way. Nothing else may stand in it: where the wall does, the \
            design shows it in red.",
    look_at: "Lower the lift or raise the wall until red appears. The gripper stands in both end places inside its room, \
              and the line with the arrow is its way.",
    variants: &["the room that a moving tool passes through"],
    settings: &[
        Setting::length("lift", "Lift of the gripper", 90.0, 40.0, 130.0),
        Setting::length("wall", "Height of the wall", 105.0, 60.0, 150.0),
        Setting::length("part", "Width of the box", 40.0, 16.0, 50.0),
        Setting::length("side", "Way to the side on the way over", 40.0, 0.0, 60.0),
    ],
    build,
};

/// The height of the tables, that of the box, and how far the two places are apart.
const TABLE: f64 = 40.0;
const BOX: f64 = 32.0;
const APART: f64 = 230.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let at = Vec3::new;
    let (lift, wide, side) = (values.number("lift")?, values.number("part")?, values.number("side")?);

    stage.step("Tables", "Two tables, 40 mm high, with a stop for the box on each, and a wall between them.");
    let table = |shapes: &mut Shapes, x: f64, y: f64| -> Result<Body> {
        let top = block(shapes, at(x - 55.0, y - 50.0, TABLE - 8.0), at(x + 55.0, y + 50.0, TABLE))?;
        let mut parts = vec![top];
        for (right, back) in [(-47.0, -42.0), (47.0, -42.0), (47.0, 42.0), (-47.0, 42.0)] {
            parts.push(rod(shapes, at(x + right, y + back, 0.0), at(x + right, y + back, TABLE - 4.0), 5.0)?);
        }
        join(shapes, &parts.iter().collect::<Vec<_>>())
    };
    let first = table(&mut stage.shapes, 0.0, 0.0)?;
    let second = table(&mut stage.shapes, APART, side)?;
    stage.show("First table", Look::Wood, first)?;
    stage.show("Second table", Look::Wood, second)?;
    let height = values.number("wall")?;
    let half = APART / 2.0;
    let wall = block(&mut stage.shapes, at(half - 5.0, -60.0, 0.0), at(half + 5.0, 90.0, height))?;

    stage.step(
        "Gripper",
        "Two fingers on a hand, with the box between them and the arm above. All of it moves together.",
    );
    let hand = gripper(&mut stage.shapes, wide)?;
    let load = block(&mut stage.shapes, at(-wide / 2.0, -20.0, TABLE), at(wide / 2.0, 20.0, TABLE + BOX))?;

    stage.step(
        "Room",
        format!(
            "Up by {lift} mm, over the wall and down again. The path has corners; the gripper keeps its direction."
        ),
    );
    let up = Vec3::Z * lift;
    let over = at(APART, side, 0.0);
    let path = [line(Vec3::ZERO, up)?, line(up, up + over)?, line(up + over, over)?];
    // The hand and the box move as one body.
    let whole = join(&stage.shapes, &[&hand, &load])?;
    let room = sweep_solid(&mut stage.shapes, &SweepSolid { body: &whole, path: &path, keeps_direction: true })?;
    let tip = Vec3::Z * TABLE;
    let shown: Vec<_> =
        [(tip, tip + up), (tip + up, tip + up + over)].iter().map(|(a, b)| line(*a, *b)).collect::<Result<_>>()?;
    let shown = wires(&mut stage.shapes, &shown, 2.0)?;
    let last = arrow(&mut stage.shapes, tip + up + over, tip + over, 2.0)?;
    stage.mark("Way of the box", shown)?;
    stage.mark("End of the way", last)?;

    // The box alone, in front view: the two uprights and the bar between them, each as deep as it is swept.
    let alone = sweep_solid(&mut stage.shapes, &SweepSolid { body: &load, path: &path[..1], keeps_direction: true })?;
    stage.proof(
        "Room of the box on its way up",
        measure(&stage.shapes, &alone)?.volume,
        "mm³",
        wide * 40.0 * (BOX + lift),
    );
    let bar = sweep_solid(&mut stage.shapes, &SweepSolid { body: &load, path: &path[1..2], keeps_direction: true })?;
    let expected = BOX * (wide * 40.0 + 40.0 * APART + wide * side);
    stage.proof("Room of the box on its way over", measure(&stage.shapes, &bar)?.volume, "mm³", expected);

    stage.step("Does it fit?", "What the room and the wall have in common is where they would hit each other.");
    let hit = intersect(&stage.shapes, &room, &wall)?;
    if hit.mesh.triangles.is_empty() {
        stage.note("Hit by the gripper", 0.0, "mm³");
        stage.show("Wall", Look::Blue, wall)?;
    } else {
        stage.note("Hit by the gripper", measure(&stage.shapes, &hit)?.volume, "mm³");
        let rest = cut(&stage.shapes, &wall, &[&hit])?;
        stage.show("Wall", Look::Blue, rest)?;
        stage.show("Where it hits", Look::Red, hit)?;
    }
    let mut free = room;
    for (name, by) in [("start", Vec3::ZERO), ("end", over)] {
        let away = Matrix { origin: by, ..Matrix::IDENTITY };
        let hand = moved(&mut stage.shapes, &hand, &away)?;
        let load = moved(&mut stage.shapes, &load, &away)?;
        // The room is shown without the gripper and the box, so that they do not lie in each other.
        free = cut(&stage.shapes, &free, &[&hand, &load])?;
        stage.show(format!("Gripper at the {name}"), Look::Steel, hand)?;
        stage.show(format!("Box at the {name}"), Look::Yellow, load)?;
    }
    stage.show("Room of the gripper", Look::Clear, free)
}

/// The hand with its fingers beside a box of this width, and the arm that holds it.
fn gripper(shapes: &mut Shapes, wide: f64) -> Result<Body> {
    let at = Vec3::new;
    let (inner, foot) = (wide / 2.0, TABLE + 6.0);
    let top = TABLE + BOX + 12.0;
    let mut parts = vec![block(shapes, at(-38.0, -16.0, top), at(38.0, 16.0, top + 16.0))?];
    for sign in [-1.0, 1.0] {
        let (a, b) = (inner * sign, (inner + 7.0) * sign);
        parts.push(block(shapes, at(a.min(b), -10.0, foot), at(a.max(b), 10.0, top + 4.0))?);
    }
    parts.push(rod(shapes, Vec3::Z * (top + 10.0), Vec3::Z * (top + 30.0), 14.0)?);
    parts.push(rod(shapes, Vec3::Z * (top + 20.0), Vec3::Z * (top + 70.0), 8.0)?);
    join(shapes, &parts.iter().collect::<Vec<_>>())
}
