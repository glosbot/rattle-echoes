// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A layered model of two hills: every layer is the outline one step further inside.

use super::{OUTSIDE, drawn, nearest, plate};
use crate::draw::{at, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec3,
    sketch::{
        Corners, Drawing, offset_with,
        shapes::{arc, line},
    },
};

pub(super) const EXAMPLE: Example = Example {
    key: "contour_hills",
    name: "Layered model of two hills",
    about: "A model of two hills, glued from thin boards. One outline is drawn, and every board is that outline \
            moved a step further inside. Where the saddle is narrow the outline falls into two, and in the end \
            nothing is left.",
    look_at: "The card behind shows all the curves flat. Watch the saddle: low boards are one piece, higher ones \
              two, then only the big hill is left. Change the step of one layer.",
    variants: &[
        "where the outline falls apart or nothing is left",
        "where a side vanishes beside an arc, in an open run or opposite another",
    ],
    settings: &[
        Setting::length("step", "Step inside for each board", 3.0, 2.0, 3.5),
        Setting::count("boards", "Boards asked for", 9, 3, 9),
        Setting::length("thick", "Thickness of a board", 3.0, 2.0, 4.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (step, asked, thick) = (values.number("step")?, values.count("boards")?, values.number("thick")?);

    stage.step("Outline", "The foot of the two hills: a closed run of lines and arcs, narrow at the saddle.");
    let mut drawing = Drawing::default();
    let foot = outline(&mut drawing)?;
    let lift = f64::from(asked) * thick + 8.0;
    let wire = drawn(&mut stage.shapes, &drawing, &foot, lift, 0.7)?;
    stage.tool("Outline as drawn, above", wire)?;

    stage.step("Curves inside", format!("For every board a curve {step} mm further inside than the one before."));
    let mut layers = vec![foot.clone()];
    for k in 1..asked {
        let distance = f64::from(k) * step;
        let inner = offset_with(&mut drawing, &foot, OUTSIDE, -distance, Corners::Sharp)?;
        // Nothing left is no error: the list is empty, and the boards above do not exist.
        if inner.is_empty() {
            break;
        }
        stage.proof(format!("Distance of curve {k} from the foot"), nearest(&drawing, &foot, &inner)?, "mm", distance);
        layers.push(inner);
    }
    stage.note("Boards that still have something", layers.len() as f64, "");

    stage.step("Boards", format!("Each curve is raised to a board {thick} mm thick, one on the other."));
    let looks = [Look::Green, Look::Wood];
    for (k, curves) in layers.iter().enumerate() {
        let low = k as f64 * thick;
        let board = plate(&mut stage.shapes, &drawing, curves, [low, low + thick])?;
        stage.show(format!("Board {}", k + 1), looks[k % 2], board)?;
    }

    stage.step("Map", "The same curves drawn flat on a card behind the model.");
    let place = echoes_kernel::Frame { origin: Vec3::new(0.0, 40.0, 22.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let paper = raise(&mut stage.shapes, &place, &[rounded_rectangle(at(-62.0, -24.0), at(48.0, 24.0), 4.0)?], -1.5)?;
    stage.show("Card", Look::White, paper)?;
    let stand = echoes_kernel::Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin + place.z * 0.4 };
    let mut pieces = Vec::new();
    for curves in &layers {
        for &curve in curves {
            let lifted = drawing.segment(curve)?.moved(&stand);
            pieces.push(lifted.ok_or_else(|| Error::broken("a card without a plane"))?);
        }
    }
    let map = crate::draw::wires(&mut stage.shapes, &pieces, 0.7)?;
    stage.mark("Curves on the card", map)?;

    stage.step("Flag", "A red flag on a thin pole marks the top of the big hill.");
    let top = layers.len() as f64 * thick;
    let foot_of_pole = at(-36.0, 0.0) + up(top);
    let pole = rod(&mut stage.shapes, foot_of_pole, foot_of_pole + up(12.0), 0.6)?;
    stage.show("Flag pole", Look::Steel, pole)?;
    let side = echoes_kernel::Frame { origin: foot_of_pole + up(8.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let shape = crate::draw::polygon(&[at(0.6, 0.0), at(8.0, 2.0), at(0.6, 4.0)])?;
    let cloth = raise(&mut stage.shapes, &side, &[shape], 0.4)?;
    stage.show("Flag", Look::Red, cloth)
}

/// A dumbbell with a narrow saddle: a big round end to the left, a smaller one to the right.
fn outline(d: &mut Drawing) -> Result<Vec<u32>> {
    let places = [(-36.0, -20.0), (-12.0, -20.0), (-3.0, -8.0), (11.0, -8.0), (17.0, -14.0), (20.0, -14.0)];
    let mut run = Vec::new();
    for pair in places.windows(2) {
        run.push(line(d, at(pair[0].0, pair[0].1), at(pair[1].0, pair[1].1))?);
    }
    run.push(arc(d, at(20.0, -14.0), at(34.0, 0.0), at(20.0, 14.0))?);
    let back = [(20.0, 14.0), (17.0, 14.0), (11.0, 8.0), (-3.0, 8.0), (-12.0, 20.0), (-36.0, 20.0)];
    for pair in back.windows(2) {
        run.push(line(d, at(pair[0].0, pair[0].1), at(pair[1].0, pair[1].1))?);
    }
    run.push(arc(d, at(-36.0, 20.0), at(-56.0, 0.0), at(-36.0, -20.0))?);
    Ok(run)
}

fn up(z: f64) -> Vec3 {
    Vec3::new(0.0, 0.0, z)
}
