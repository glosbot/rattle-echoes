// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A small engine with glass walls, and its view twice: from exact curves and quickly from triangles.

use super::parts::{ROD, THROW, WHEEL, along_y, bearings, connecting, crankshaft, cylinder, flywheel, piston_body};
use super::quick::{apart, length, wires_of};
use super::{board, dashed, ink, is_circle, lettering, show, sorted, total};
use crate::{Example, Kind as Range, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Vec2, Vec3,
    drawing::{Kind, QUICK_TOLERANCE, QuickBody, View, hidden_lines, quick_lines},
    view::Coarse,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "engine",
    name: "One-cylinder engine, exact and quick view",
    about: "Piston, connecting rod, crankshaft, flywheel, bearings and a finned cylinder hide each other. The left board \
            shows their lines as exact curves. The right board shows the quick version, which works on the triangles of \
            the parts: it is made of straight pieces, and coarse triangles give coarse rings.",
    look_at: "Turn the crank and both drawings follow. Make the triangles coarse: on the right board the circles get \
              corners, the left one stays as it is. The blue dashes show the piston inside its cylinder.",
    variants: &["quick version on triangles", "visible and hidden edges of a body from any direction, as exact curves"],
    settings: &[
        Setting::angle("crank", "Turn of the crank", 60.0, 0.0, 360.0),
        Setting::choice("look", "Direction of the look", &["from the front", "from above at a slant"]),
        Setting {
            key: "coarse",
            name: "How far the triangles may be from the round faces",
            kind: Range::Number { default: 0.8, low: 0.1, high: 2.0, step: 0.1, unit: "mm" },
        },
        Setting::switch("hidden", "Hidden lines", true),
    ],
    build,
};

/// The middle of the engine, which comes to the middle of each drawing.
const MIDDLE: Vec3 = Vec3::new(0.0, 0.0, 40.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let angle = values.angle("crank")?;
    let pin = Vec3::new(THROW * angle.sin(), 0.0, THROW * angle.cos());
    let piston = pin.z + (ROD * ROD - pin.x * pin.x).sqrt();
    stage.step("Crankshaft", "Two cheeks with counterweights, the crank pin, and a flywheel with six holes.");
    let shapes = &mut stage.shapes;
    let parts = [
        ("Crankshaft", Look::Steel, crankshaft(shapes, angle)?),
        ("Flywheel", Look::Grey, flywheel(shapes, angle)?),
        ("Bearing blocks", Look::Aluminium, bearings(shapes)?),
        ("Connecting rod", Look::Brass, connecting(shapes, pin, piston)?),
        ("Piston", Look::Aluminium, piston_body(shapes, piston)?),
        ("Gudgeon pin", Look::Steel, along_y(shapes, Vec3::new(0.0, 0.0, piston), -21.5, 21.5, 5.8)?),
        ("Cylinder", Look::Clear, cylinder(shapes)?),
    ];
    let mut bodies = Vec::new();
    for (name, look, body) in parts {
        if name == "Connecting rod" {
            stage.step("Rod and piston", "The piston stands where the rod puts it at this turn of the crank.");
        }
        if name == "Cylinder" {
            stage.step("Cylinder", "A tube with three cooling fins, clear so that one can look in.");
        }
        stage.show(name, look, body.clone())?;
        bodies.push(body);
    }

    stage.step("Boards", "Two boards behind the engine for the two drawings.");
    let (low, high) = (Vec2::new(-65.0, -120.0), Vec2::new(65.0, 120.0));
    let [left, right] = [-125.0, 125.0].map(|x| Frame { origin: Vec3::new(x, 90.0, 60.0), ..View::front().place });
    for (name, frame, title) in [("Left board", &left, "EXACT"), ("Right board", &right, "QUICK")] {
        let plate = board(&mut stage.shapes, frame, low, high)?;
        stage.show(name, Look::White, plate)?;
        let written = lettering(&mut stage.shapes, frame, title, Vec2::new(0.0, high.y - 14.0), 9.0)?;
        stage.show(format!("{name}, title"), Look::Black, written)?;
    }
    let view = match values.choice("look")? {
        "from the front" => View::front(),
        _ => View::along(Vec3::new(-0.45, 0.75, -0.5), Vec3::Z)?,
    }
    .at(MIDDLE);
    let shown = values.is_on("hidden")?;

    stage.step("Exact view", "Lines from the exact faces: they are cut where other curves cross them.");
    let all: Vec<&Body> = bodies.iter().collect();
    let lines = hidden_lines(&stage.shapes, &all, &view)?;
    let found = sorted(&lines);
    let seen = ink(&mut stage.shapes, &left, &found.seen, 1.2)?;
    show(stage, "Exact, seen lines", Look::Black, seen)?;
    if shown {
        let dashes = dashed(&found.hidden, 7.0, 3.0)?;
        let hidden = ink(&mut stage.shapes, &left, &dashes, 0.9)?;
        show(stage, "Exact, hidden lines", Look::Blue, hidden)?;
    }
    // Every piece of the two rims of the flywheel, seen or not, has its true length on the part.
    let rims = lines.iter().filter(|l| l.kind == Kind::Sharp && is_circle(&l.curve, WHEEL));
    stage.proof(
        "The two rims of the flywheel, all pieces",
        rims.map(|l| l.curve.length()).sum(),
        "mm",
        2.0 * TAU * WHEEL,
    );

    stage.step("Quick view", "The same view from the triangles of the parts.");
    let rough = values.number("coarse")?;
    let coarse = Coarse { distance: rough, angle: 1.0, normals: 1.0 };
    let quick = bodies.iter().map(|body| QuickBody::from_body(&stage.shapes, body, Some(&coarse)));
    let quick = quick.collect::<Result<Vec<_>>>()?;
    let count: usize = quick.iter().map(|body| body.triangles.len()).sum();
    let lines = quick_lines(&quick, &view, QUICK_TOLERANCE)?;
    // As the exact view does, leave out what lies right under another line.
    let [seen, hidden] = apart(&lines);
    let seen_wires = wires_of(&mut stage.shapes, &right, &seen, 1.2)?;
    show(stage, "Quick, seen lines", Look::Black, seen_wires)?;
    if shown {
        let dashes = super::quick::cut_up(&hidden, 7.0, 3.0);
        let hidden_wires = wires_of(&mut stage.shapes, &right, &dashes, 0.9)?;
        show(stage, "Quick, hidden lines", Look::Blue, hidden_wires)?;
    }
    stage.note("Triangles of the quick view", count as f64, "");
    stage.note("Seen lines, exact", total(&found.seen), "mm");
    stage.note("Seen lines, quick", length(&seen), "mm");
    stage.note("Hidden lines, exact", total(&found.hidden), "mm");
    stage.note("Hidden lines, quick", length(&hidden), "mm");
    Ok(())
}
