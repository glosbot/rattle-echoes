// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A turnbuckle: a right-hand and a left-hand eye bolt in a frame that pulls them together when it turns.

use super::{half, mean_square, rod_volume};
use crate::draw::{block, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Result, Vec3, cut, join, measure,
    solid::torus,
    thread::{self, Finish, Side, Thread, Tip, find},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "turnbuckle",
    name: "Turnbuckle with eye bolts",
    about: "Turning the frame pulls both eyes together or pushes them apart, because one end has a right-hand thread \
            and the other a left-hand one. The eye bolts are made as rods that are all thread, with a chamfer at each \
            end; the inside threads are cut into the two bosses of the frame.",
    look_at: "Look into the bosses: the flanks slope one way on the left and the other way on the right. Turn the \
              frame by a few turns and see both eyes come closer.",
    variants: &[
        "table of sizes: ISO metric, UN, pipe, trapezoid",
        "cut into the body: outside and inside, left and right, with run-out",
        "a rod that is all thread, with chamfers",
    ],
    settings: &[
        Setting::choice("size", "Size", &["5/8-11 UNC", "1/2-13 UNC", "3/4-10 UNC"]),
        Setting::count("turns", "Turns taken up", 1, 0, 3),
        Setting::length("chamfer", "Chamfer at the ends of the bolts", 1.5, 0.5, 2.0),
    ],
    build,
};

/// Where the two bosses of the frame begin and end, and the free ends of the eye bolts before the first turn.
const INNER: f64 = 24.0;
const OUTER: f64 = 36.0;
const FREE: f64 = 21.0;
const LENGTH: f64 = 24.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let size = find(values.choice("size")?)?;
    let (d, pitch) = (size.diameter, size.pitch);
    let chamfer = values.number("chamfer")?;
    let taken = f64::from(values.count("turns")?) * pitch;

    let mut frame_bars = Vec::new();
    let mut bolts = Vec::new();
    for (side, left, name) in [(1.0, false, "right-hand"), (-1.0, true, "left-hand")] {
        // The axis of a bolt runs from its free end to its eye.
        let axis = |x: f64| Frame::new(Vec3::X * (x * side), Vec3::X * side, Vec3::Z).ok_or_else(no_axis);
        stage.step(
            format!("Bolt, {name}"),
            format!("{} {name}, a rod that is all thread with a chamfer of {chamfer} mm at both ends.", size.name),
        );
        let mut bolt = Thread::new(axis(FREE - taken)?, size.clone(), Side::Outside, LENGTH)?;
        (bolt.shape.at_major, bolt.shape.at_minor) = (Tip::Flat, Tip::Flat);
        bolt.shape.major -= 0.2 * pitch;
        (bolt.air, bolt.left) = (0.1, left);
        if !left {
            let plain = thread::rod(&mut stage.shapes, &bolt, [0.0; 2])?;
            let volume = measure(&stage.shapes, &plain)?.volume;
            stage.proof("Volume of a rod without its chamfers", volume, "mm³", rod_volume(&bolt, LENGTH));
            stage.before("Rod without chamfers", plain)?;
        }
        let shank = thread::rod(&mut stage.shapes, &bolt, [chamfer; 2])?;
        let end = FREE - taken + LENGTH;
        let eye_at = end + 1.25 * d;
        let eye = torus(
            &mut stage.shapes,
            &Axis { origin: Vec3::X * (eye_at * side), direction: Vec3::Y },
            0.85 * d,
            0.32 * d,
        )?;
        // A collar covers the chamfer at this end and carries the eye.
        let neck =
            rod(&mut stage.shapes, Vec3::X * ((end - 2.0) * side), Vec3::X * ((end + 0.3 * d) * side), 0.55 * d)?;
        // The threaded part is shown cut open, the collar and the eye stay whole.
        let shank = half(&mut stage.shapes, &shank)?;
        let bolt_body = join(&stage.shapes, &[&shank, &neck, &eye])?;

        stage
            .step(format!("Boss, {name}"), format!("A round boss with the {name} thread cut into it from both faces."));
        let mut boss_thread =
            Thread { axis: axis(FREE)?, side: Side::Inside, shape: size.inside.ok_or_else(no_axis)?, ..bolt.clone() };
        (boss_thread.shape.at_major, boss_thread.shape.at_minor) = (Tip::Flat, Tip::Flat);
        boss_thread.shape.minor += 0.2 * pitch;
        (boss_thread.ends, boss_thread.finish) = ([INNER - FREE, OUTER - FREE], [Finish::Through; 2]);
        let blank = rod(&mut stage.shapes, Vec3::X * (INNER * side), Vec3::X * (OUTER * side), d * 0.95)?;
        let boss = thread::cut(&mut stage.shapes, &blank, &boss_thread)?;
        if !left {
            let area = PI * (d * 0.95).powi(2) - PI * mean_square(&boss_thread);
            stage.proof("Volume of a boss", measure(&stage.shapes, &boss)?.volume, "mm³", area * (OUTER - INNER));
        }
        frame_bars.push(boss);
        bolts.push((name, bolt_body));
    }

    stage.step("Frame", "Two flat bars join the bosses, with a window between them that takes a spanner or a pin.");
    for side in [1.0, -1.0] {
        let (low, high) = (d * 0.62 * side, d * 1.02 * side);
        let bar = block(
            &mut stage.shapes,
            Vec3::new(-INNER - 8.0, -0.3 * d, low.min(high)),
            Vec3::new(INNER + 8.0, 0.3 * d, low.max(high)),
        )?;
        let clear = rod(&mut stage.shapes, Vec3::X * (-OUTER - 1.0), Vec3::X * (OUTER + 1.0), d * 0.55)?;
        let bar = cut(&stage.shapes, &bar, &[&clear])?;
        frame_bars.push(bar);
    }
    let frame = join_all(stage, &frame_bars)?;

    stage.step(
        "Cut open",
        "The front half of the frame and of both threads is taken away: one looks into both threads.",
    );
    let frame = half(&mut stage.shapes, &frame)?;
    stage.show("Frame", Look::Blue, frame)?;
    for (name, body) in bolts {
        stage.show(format!("Eye bolt, {name}"), Look::Steel, body)?;
    }
    stage.note("Both eyes move together by one turn", 2.0 * pitch, "mm");
    Ok(())
}

fn join_all(stage: &mut Stage, bodies: &[Body]) -> Result<Body> {
    join(&stage.shapes, &bodies.iter().collect::<Vec<_>>())
}

fn no_axis() -> Error {
    Error::broken("the axis or the nut of the thread")
}
