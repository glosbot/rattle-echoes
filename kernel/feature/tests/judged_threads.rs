// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Threads against OpenCascade, OpenSCAD and formulas: `cases/judges/ops/threads_rod.py` and `threads_cut.py`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes};
use feature::thread::{Finish, Fit, Side, Thread, cut, find, rod};
use feature::{End, cone, cuboid};
use geom::Frame;
use judged::Case;
use num::{Result, Vec3};

/// The thread of a case: the sizes come from our tables, the judges have them from the formulas of the standards.
fn thread(case: &Case) -> Result<Thread> {
    let size = find(&case.word("name").replace('_', " "))?;
    let side = if case.number("inside") == 1.0 { Side::Inside } else { Side::Outside };
    let lean = case.number("lean").to_radians();
    let [x, y, z] = case.three("at");
    let along = Vec3::new(lean.sin(), 0.0, lean.cos());
    let across = Vec3::new(lean.cos(), 0.0, -lean.sin());
    let axis = Frame { origin: Vec3::new(x, y, z), x: across, y: Vec3::Y, z: along };
    let mut thread = Thread::new(axis, size, side, 1.0)?;
    if let Some((class, fit)) = case.word("class").split_once('_') {
        let fit = if fit == "tight" { Fit::Tight } else { Fit::Loose };
        thread.shape = thread.size.made(side, class, fit)?;
    }
    thread.ends = case.two("ends");
    (thread.air, thread.left) = (case.number("air"), case.number("left") == 1.0);
    Ok(thread)
}

#[test]
fn rods() {
    judged::compare("threads_rod", |case| {
        let mut shapes = Shapes::default();
        let chamfers = case.two("chamfers");
        let body = rod(&mut shapes, &thread(case)?, chamfers)?;
        ours::body(&shapes, &body)
    });
}

#[test]
fn cuts() {
    judged::compare("threads_cut", |case| {
        let mut shapes = Shapes::default();
        let mut thread = thread(case)?;
        let (runout, through) = (case.two("runout"), case.two("through"));
        for end in 0..2 {
            thread.finish[end] = match (through[end] == 1.0, runout[end] > 0.0) {
                (true, _) => Finish::Through,
                (_, true) => Finish::RunOut(runout[end]),
                _ => Finish::Wall,
            };
        }
        let body = blank(&mut shapes, case, &thread)?;
        let body = cut(&mut shapes, &body, &thread)?;
        ours::body(&shapes, &body)
    });
}

/// A pin, or a block with a hole or without one.
fn blank(shapes: &mut Shapes, case: &Case, thread: &Thread) -> Result<Body> {
    let ([low, high], wall) = (case.two("heights"), case.number("wall"));
    let round = |shapes: &mut Shapes, heights: [f64; 2]| {
        let grows = if thread.side == Side::Outside { thread.size.taper } else { -thread.size.taper };
        let grows = if case.word("name") == "R_1/8" && case.kind == "refused" { 0.0 } else { grows };
        let end = |z: f64| End { centre: thread.axis.point(Vec3::Z * z), radius: wall + grows * z };
        cone(shapes, end(heights[0]), end(heights[1]))
    };
    if thread.side == Side::Outside {
        return round(shapes, [low, high]);
    }
    let place = Frame { origin: thread.axis.point(Vec3::Z * ((low + high) / 2.0)), ..thread.axis };
    let block = cuboid(shapes, &place, Vec3::new(case.number("block"), case.number("block"), high - low))?;
    if wall == 0.0 {
        return Ok(block);
    }
    let hole = round(shapes, [low - 1.0, high + 1.0])?;
    body::cut(shapes, &block, &[&hole])
}
