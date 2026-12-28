// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bolt in its nut with a washer and two plates, cut open, with a gap so that all of it can be printed.

use super::{chamfered, half, hexagon, mean_square};
use crate::draw::{block, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Vec3, cut, join, measure, moved,
    solid::{End, cone},
    thread::{self, Finish, Side, Thread, Tip, find},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "bolted_joint",
    name: "Bolted joint for printing",
    about: "A hexagon bolt clamps two plates with a washer and a nut. The thread is cut into the bolt from outside, with \
            a run-out towards the smooth shank, and into the nut from inside. Both have the same gap, so that the parts \
            can be printed and still turn.",
    look_at: "Look into the cut: the flanks of bolt and nut follow each other with the gap between them. Choose another \
              size, or make the gap wide to see it better.",
    variants: &[
        "table of sizes: ISO metric, UN, pipe, trapezoid",
        "cut into the body: outside and inside, left and right, with run-out",
        "bolt in its nut with a gap for printing, cut open",
    ],
    settings: &[
        Setting::choice("size", "Size", &["M12", "M8", "M16"]),
        Setting {
            key: "gap",
            name: "Gap on each part",
            kind: crate::Kind::Number { default: 0.15, low: 0.05, high: 0.25, step: 0.05, unit: "mm" },
        },
        Setting::length("grip", "Thickness of both plates together", 20.0, 14.0, 30.0),
        Setting::switch("left", "Left-hand thread", false),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let size = find(values.choice("size")?)?;
    let (d, pitch) = (size.diameter, size.pitch);
    let (grip, gap) = (values.number("grip")?, values.number("gap")?);
    // The usual proportions of a hexagon bolt.
    let (across, head, nut_high, washer) = (1.6 * d, 0.65 * d, 0.85 * d, 0.2 * d);
    // Heights along the axis, from the tip of the bolt at the bottom to its head.
    let nut_from = 2.0 * pitch;
    let washer_from = nut_from + nut_high;
    let plate_from = washer_from + washer;
    let under_head = plate_from + grip;
    let threaded = plate_from + 3.5 * pitch;

    stage.step("Blank of the bolt", format!("A pin of {d} mm with a hexagon head of {across} mm across."));
    let pin = rod(&mut stage.shapes, Vec3::ZERO, Vec3::Z * (under_head + 0.1), d / 2.0)?;
    let top = hexagon(&mut stage.shapes, across, under_head, under_head + head)?;
    let top = chamfered(&mut stage.shapes, &top, across, &[(under_head + head, 1.0)])?;
    let blank = join(&stage.shapes, &[&pin, &top])?;
    stage.before("Bolt without thread", blank.clone())?;

    // Flat crest and root, as a printer can make them.
    let mut outside = Thread::new(Frame::WORLD, size.clone(), Side::Outside, threaded)?;
    (outside.shape.at_major, outside.shape.at_minor) = (Tip::Flat, Tip::Flat);
    // The crests are flattened a little more, so that even a wide gap leaves them their shape.
    outside.shape.major -= 0.2 * pitch;
    (outside.air, outside.left) = (gap, values.is_on("left")?);
    outside.finish = [Finish::Through, Finish::RunOut(2.0 * pitch)];
    stage.step(
        "Thread of the bolt",
        format!(
            "{} cut into the pin from the tip, running out over {} mm before the smooth shank.",
            size.name,
            2.0 * pitch
        ),
    );
    let bolt = thread::cut(&mut stage.shapes, &blank, &outside)?;
    let point = cone(
        &mut stage.shapes,
        End { centre: Vec3::ZERO, radius: d / 2.0 - 0.9 * pitch },
        End { centre: Vec3::Z * (1.5 * pitch), radius: d / 2.0 + 0.6 * pitch },
    )?;
    let above = rod(&mut stage.shapes, Vec3::Z * (1.5 * pitch), Vec3::Z * (under_head + head), across)?;
    let keep = join(&stage.shapes, &[&point, &above])?;
    let bolt = echoes_kernel::intersect(&stage.shapes, &bolt, &keep)?;

    stage.step(
        "Thread of the nut",
        format!("The same {} cut into a hexagon of {nut_high} mm, open on both faces.", size.name),
    );
    let mut inside = Thread { side: Side::Inside, shape: size.inside.ok_or_else(no_nut)?, ..outside.clone() };
    (inside.shape.at_major, inside.shape.at_minor) = (Tip::Flat, Tip::Flat);
    inside.shape.minor += 0.2 * pitch;
    (inside.ends, inside.finish) = ([nut_from, washer_from], [Finish::Through; 2]);
    let prism = hexagon(&mut stage.shapes, across, nut_from, washer_from)?;
    let nut = thread::cut(&mut stage.shapes, &prism, &inside)?;
    let taken = PI * mean_square(&inside) * nut_high;
    let area = 3f64.sqrt() / 2.0 * across * across;
    stage.proof(
        "Volume of the nut before its chamfers",
        measure(&stage.shapes, &nut)?.volume,
        "mm³",
        area * nut_high - taken,
    );
    let nut = chamfered(&mut stage.shapes, &nut, across, &[(nut_from, -1.0), (washer_from, 1.0)])?;
    stage.proof(
        "Volume of the nut with its chamfers",
        measure(&stage.shapes, &nut)?.volume,
        "mm³",
        area * nut_high - taken - 2.0 * corners_off(across),
    );

    stage.step(
        "Washer and plates",
        format!("A washer and two plates of {} mm with holes a little wider than the bolt.", grip / 2.0),
    );
    let bore = rod(&mut stage.shapes, Vec3::Z * (washer_from - 1.0), Vec3::Z * (under_head + 1.0), 0.55 * d)?;
    let ring = rod(&mut stage.shapes, Vec3::Z * washer_from, Vec3::Z * plate_from, d)?;
    let ring = cut(&stage.shapes, &ring, &[&bore])?;
    let mut plates = Vec::new();
    for (i, (wide, deep)) in [(2.0 * d + 12.0, 1.4 * d), (1.7 * d + 6.0, 1.2 * d)].into_iter().enumerate() {
        let low = plate_from + grip / 2.0 * i as f64;
        let plate = block(&mut stage.shapes, Vec3::new(-wide, -deep, low), Vec3::new(wide, deep, low + grip / 2.0))?;
        plates.push(cut(&stage.shapes, &plate, &[&bore])?);
    }

    stage.step(
        "Cut open",
        "The front half of the joint is taken away. A bolt with a groove along its thread and a nut without a quarter stand beside it.",
    );
    for (name, look, body) in [
        ("Bolt", Look::Steel, &bolt),
        ("Nut", Look::Brass, &nut),
        ("Washer", Look::Aluminium, &ring),
        ("Lower plate", Look::Blue, &plates[0]),
        ("Upper plate", Look::Green, &plates[1]),
    ] {
        let cut_open = half(&mut stage.shapes, body)?;
        stage.show(name, look, cut_open)?;
    }
    let beside = 2.0 * d + 12.0 + 1.6 * d;
    // A narrow groove along the thread of the loose bolt shows how deep it is; it cuts through every turn.
    let wide = 0.08 * d;
    let slot =
        block(&mut stage.shapes, Vec3::new(-wide, -d, -1.0), Vec3::new(wide, -0.36 * d, threaded + 0.5 * pitch))?;
    let grooved = cut(&stage.shapes, &bolt, &[&slot])?;
    let loose = put(stage, &grooved, Vec3::new(beside, -0.6 * d, 0.0))?;
    stage.show("Loose bolt", Look::Steel, loose)?;
    // A quarter of the loose nut is taken away: one sees its thread, and OpenCascade can measure it (see the faults).
    let quarter = block(&mut stage.shapes, Vec3::new(0.0, -2.0 * d, 0.0), Vec3::new(2.0 * d, 0.0, 9.0 * d))?;
    let open = cut(&stage.shapes, &nut, &[&quarter])?;
    let spare = put(stage, &open, Vec3::new(beside - 0.4 * d, -3.2 * d, -nut_from))?;
    stage.show("Loose nut", Look::Brass, spare)?;
    stage.note("Gap between the flanks, across them", 2.0 * gap, "mm");
    Ok(())
}

/// What the 30 degree chamfer takes from one end of a hexagon. It begins with a circle of 0.48 times the width.
fn corners_off(across: f64) -> f64 {
    let (flat, first) = (across / 2.0, 0.48 * across);
    let hexagon = 3f64.sqrt() / 2.0 * across * across;
    // At first the whole circle lies inside the hexagon: a prism less the piece of a cone.
    let high = (flat - first) / 3f64.sqrt();
    let inside = hexagon * high - PI * high / 3.0 * (first * first + first * flat + flat * flat);
    // Then only the corners stick out. `turn` is the angle from the middle of a side to where the circle crosses it.
    let out = |turn: f64| {
        let r = flat / turn.cos();
        let shared = 6.0 * (flat * flat * turn.tan() + r * r * (PI / 6.0 - turn));
        (hexagon - shared) * r * turn.tan() / 3f64.sqrt()
    };
    // Simpson's rule in 60 steps, up to the corner at 30 degrees.
    let step = PI / 6.0 / 60.0;
    let sum: f64 =
        (0..60).map(f64::from).map(|i| out(i * step) + 4.0 * out((i + 0.5) * step) + out((i + 1.0) * step)).sum();
    inside + sum * step / 6.0
}

fn put(stage: &mut Stage, body: &Body, to: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: to, ..Matrix::IDENTITY })
}

fn no_nut() -> echoes_kernel::Error {
    Error::broken("the size has no nut")
}
