// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pedestal bearing in the middle of a glass box: its front, top and side view on three boards.

use super::{board, dashed, ink, is_circle, lettering, show, sorted, total};
use crate::draw::{at, block, border, circle, line, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec2, Vec3, cut,
    drawing::{View, hidden_lines},
    join, moved,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "bearing",
    name: "Bearing block and its three views",
    about: "A pedestal bearing stands inside three boards. On each board lies what one sees when one looks at the block \
            straight towards that board: seen edges and outlines as thick black lines, hidden ones as thin blue \
            dashes. The operation gives these lines as exact curves, so the holes are true circles.",
    look_at: "Look at the block from the front, then at the back board: it is the same picture. The dashes are what lies \
              inside, such as the bore and the hole for grease. Turn the block and all three views follow. Switch the hidden \
              lines off to see how much they tell.",
    variants: &[
        "visible and hidden edges of a body from any direction, as exact curves",
        "outlines of round faces (silhouettes)",
    ],
    settings: &[
        Setting::angle("turn", "Turn the bearing on the table", 0.0, 0.0, 90.0),
        Setting::length("bore", "Diameter of the bore", 36.0, 24.0, 44.0),
        Setting::switch("hidden", "Hidden lines", true),
    ],
    build,
};

/// The base plate, the middle of the bore above its underside, and the radius around it.
const BASE: Vec3 = Vec3::new(140.0, 56.0, 14.0);
const AXIS: f64 = 56.0;
const OUTER: f64 = 32.0;
/// How deep the round housing is.
const DEPTH: f64 = 44.0;
/// The top of the flat boss.
const TOP: f64 = AXIS + 36.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (turn, bore) = (values.angle("turn")?, values.number("bore")? / 2.0);
    stage.step(
        "Bearing block",
        "A base plate with two screw holes, a round housing on a pedestal, the bore with a recess in front, and a flat \
         boss on top with a hole for a grease cup.",
    );
    let body = bearing(&mut stage.shapes, bore)?;
    let (sin, cos) = turn.sin_cos();
    let turned = Matrix { x: Vec3::new(cos, sin, 0.0), y: Vec3::new(-sin, cos, 0.0), ..Matrix::IDENTITY };
    let body = moved(&mut stage.shapes, &body, &turned)?;
    stage.show("Bearing block", Look::Aluminium, body.clone())?;

    stage.step("Boards", "Three boards around it, as the walls of a glass box: behind, below and at the left side.");
    // Each board has the axes of its view, so a drawing lies straight behind what it shows.
    let views = [
        ("Front", View::front(), Vec3::new(0.0, 165.0, 0.0), [Vec2::new(-90.0, -25.0), Vec2::new(90.0, 118.0)]),
        ("Top", View::top(), Vec3::new(0.0, 0.0, -45.0), [Vec2::new(-90.0, -105.0), Vec2::new(90.0, 85.0)]),
        ("Side", View::right(), Vec3::new(-115.0, 0.0, 0.0), [Vec2::new(-90.0, -25.0), Vec2::new(90.0, 118.0)]),
    ];
    let mut boards = Vec::new();
    for (name, view, origin, [low, high]) in views {
        let frame = Frame { origin, ..view.place };
        let plate = board(&mut stage.shapes, &frame, low, high)?;
        stage.show(format!("{name} board"), Look::White, plate)?;
        let title = if name == "Top" { low.y + 8.0 } else { high.y - 15.0 };
        boards.push((name, view, frame, title));
    }

    stage.step(
        "Lines",
        "For each board the lines of the view towards it: seen ones thick and black, hidden ones dashed and blue.",
    );
    let shown = values.is_on("hidden")?;
    let mut sizes = Vec::new();
    for (name, view, frame, height) in boards {
        let lines = hidden_lines(&stage.shapes, &[&body], &view)?;
        let found = sorted(&lines);
        let seen = ink(&mut stage.shapes, &frame, &found.seen, 1.8)?;
        show(stage, &format!("{name} view, seen lines"), Look::Black, seen)?;
        if shown {
            let dashes = dashed(&found.hidden, 8.0, 3.5)?;
            let hidden = ink(&mut stage.shapes, &frame, &dashes, 1.3)?;
            show(stage, &format!("{name} view, hidden lines"), Look::Blue, hidden)?;
        }
        let text = format!("{} VIEW", name.to_uppercase());
        let title = lettering(&mut stage.shapes, &frame, &text, Vec2::new(0.0, height), 9.0)?;
        stage.show(format!("{name} view, title"), Look::Black, title)?;
        stage.note(format!("Seen lines of the {} view", name.to_lowercase()), total(&found.seen), "mm");
        stage.note(format!("Hidden lines of the {} view", name.to_lowercase()), total(&found.hidden), "mm");

        let mut drawing = echoes_kernel::drawing::Ink::default();
        found.seen.iter().for_each(|c| drawing.draw(c.clone(), echoes_kernel::drawing::Pen::Visible));
        sizes.push(drawing.bounds()?.map_or(Vec2::new(0.0, 0.0), |[a, b]| b - a));
        if name == "Front" && turn == 0.0 {
            // Both mouths of the bore are whole circles that one looks at head on: the near one is seen.
            let mouth = lines.iter().filter(|l| l.visible && is_circle(&l.curve, bore));
            let length = mouth.map(|l| l.curve.length()).sum();
            stage.proof("Seen edge of the bore in the front view", length, "mm", TAU * bore);
        }
    }
    let width = BASE.x * turn.cos().abs() + BASE.y * turn.sin().abs();
    stage.proof("Width of the top view", sizes[1].x, "mm", width);
    stage.proof("Height of the front view", sizes[0].y, "mm", TOP);
    stage.note("Area of the bore", PI * bore * bore, "mm²");
    Ok(())
}

/// The pedestal bearing with its underside at z = 0 and its axis along y.
fn bearing(shapes: &mut Shapes, bore: f64) -> Result<Body> {
    let base =
        block(shapes, Vec3::new(-BASE.x / 2.0, -BASE.y / 2.0, 0.0), Vec3::new(BASE.x / 2.0, BASE.y / 2.0, BASE.z))?;
    let along = |from: f64, to: f64| (Vec3::new(0.0, from, AXIS), Vec3::new(0.0, to, AXIS));
    let (from, to) = along(-DEPTH / 2.0, DEPTH / 2.0);
    let round = rod(shapes, from, to, OUTER)?;
    // The pedestal: from the plate to where its sides touch the round housing.
    let upright = Frame { origin: Vec3::new(0.0, 14.0, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let (foot, height) = (44.0_f64, AXIS - BASE.z);
    let touch = (OUTER / foot.hypot(height)).acos() - height.atan2(foot);
    let side = Vec3::new(OUTER * touch.cos(), AXIS + OUTER * touch.sin(), 0.0);
    let outline = border([
        line(at(-foot, BASE.z - 1.0), at(foot, BASE.z - 1.0))?,
        line(at(foot, BASE.z - 1.0), at(foot, BASE.z))?,
        line(at(foot, BASE.z), side)?,
        line(side, at(-side.x, side.y))?,
        line(at(-side.x, side.y), at(-foot, BASE.z))?,
        line(at(-foot, BASE.z), at(-foot, BASE.z - 1.0))?,
    ]);
    let pedestal = raise(shapes, &upright, &[outline], 28.0)?;
    // A flat boss on top of the round housing.
    let boss = block(shapes, Vec3::new(-11.0, -11.0, AXIS + 24.0), Vec3::new(11.0, 11.0, TOP))?;
    let body = join(shapes, &[&base, &round, &pedestal, &boss])?;
    let (from, to) = along(-40.0, 40.0);
    let shaft = rod(shapes, from, to, bore)?;
    let (from, to) = along(-30.0, -DEPTH / 2.0 + 7.0);
    let recess = rod(shapes, from, to, bore + 4.0)?;
    // A hole for the grease cup, which ends in the wall of the housing.
    let seat = rod(shapes, Vec3::new(0.0, 0.0, TOP - 12.0), Vec3::new(0.0, 0.0, TOP + 5.0), 5.0)?;
    let mut tools = vec![shaft, recess, seat];
    for x in [-56.0, 56.0] {
        let hole = circle(at(x, 0.0), 6.0);
        let level = Frame { origin: Vec3::new(0.0, 0.0, -1.0), ..Frame::WORLD };
        tools.push(raise(shapes, &level, &[hole], BASE.z + 2.0)?);
    }
    cut(shapes, &body, &tools.iter().collect::<Vec<_>>())
}
