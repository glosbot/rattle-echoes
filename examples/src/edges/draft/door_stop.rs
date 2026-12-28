// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A door stop: the top of a plain block turns around one of its own edges and becomes the slope of a wedge.

use crate::draw::{block, line, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Vec3, cut,
    face::{Around, Draft, Slant, draft},
    measure, moved, topology,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "door_stop",
    name: "Door stop wedge",
    about: "A wedge that holds a door open starts as a block. Here the draft has no plane: the top face turns around \
            one of its own edges, the one at the high end, and the faces beside it follow. The wedge gets a hole to hang \
            it up.",
    look_at: "The drawn line is the edge that stays. The grey block behind is what the wedge was before, and the door \
              on it shows how it grips. Turn the angle: the thin end gets lower, the high end does not move.",
    variants: &["around an edge"],
    settings: &[
        Setting::angle("angle", "Angle of the wedge", 12.0, 6.0, 14.0),
        Setting::length("width", "Width", 40.0, 25.0, 60.0),
        Setting::length("gap", "Gap under the door", 15.0, 10.0, 18.0),
    ],
    build,
};

/// Length and height of the block, and the thickness of the door.
const LONG: f64 = 92.0;
const HIGH: f64 = 25.0;
const DOOR: f64 = 8.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, width) = (values.angle("angle")?, values.number("width")?);
    let gap = values.number("gap")?;

    stage.step("Block", format!("A block of {LONG} x {width} x {HIGH} mm."));
    let raw = block(&mut stage.shapes, Vec3::ZERO, Vec3::new(LONG, width, HIGH))?;
    stage.before("Block", raw.clone())?;

    stage.step(
        "Slant the top",
        format!(
            "The top face turns by {} degrees around its edge at the high end. The pull points to the thin end.",
            angle.to_degrees().round()
        ),
    );
    let parts = topology(&stage.shapes, &raw)?;
    let top: Vec<u32> = (0..).zip(&parts.faces).filter(|(_, f)| f.centre.z > HIGH - 0.1).map(|(n, _)| n).collect();
    let at_high = |edge: &echoes_kernel::Edge| {
        let middle = edge.curve.curve.point((edge.curve.start + edge.curve.end) / 2.0);
        middle.z > HIGH - 0.1 && middle.x > LONG - 0.1
    };
    let hinge: Vec<u32> = (0..).zip(&parts.edges).filter(|(_, edge)| at_high(edge)).map(|(n, _)| n).collect();
    let step = Draft {
        faces: &top,
        pull: -Vec3::X,
        around: Around::Edges(&hinge),
        slant: Slant::Whole(angle),
        tangent: false,
    };
    let wedge = draft(&mut stage.shapes, &raw, &parts, &step)?;

    stage.step("Hole", "A hole of 9 mm through the high end, for a cord.");
    let at = Vec3::new(LONG - 11.0, 0.0, HIGH / 2.0);
    let drill = rod(&mut stage.shapes, at - Vec3::Y, at + Vec3::Y * (width + 2.0), 4.5)?;
    let wedge = cut(&stage.shapes, &wedge, &[&drill])?;
    let lost = width * (LONG * LONG * angle.tan() / 2.0 + PI * 4.5 * 4.5);
    let volume = LONG * width * HIGH - lost;
    stage.proof("Volume of the wedge", measure(&stage.shapes, &wedge)?.volume, "mm³", volume);
    stage.show("Door stop", Look::Blue, wedge)?;
    let edge = line(Vec3::new(LONG, -0.3, HIGH), Vec3::new(LONG, width + 0.3, HIGH))?;
    let edge = wires(&mut stage.shapes, [&edge], 1.8)?;
    stage.mark("Edge that stays", edge)?;

    stage.step("In use", "A floor and the lower part of a door; the wedge is pushed under it until it jams.");
    let shapes = &mut stage.shapes;
    let floor = block(shapes, Vec3::new(-20.0, -16.0, -4.0), Vec3::new(LONG + 12.0, width + 16.0, 0.0))?;
    stage.show("Floor", Look::Wood, floor)?;
    // The door rests with one lower edge on the slope.
    let slope = |x: f64| HIGH - (LONG - x) * angle.tan();
    let from = LONG - (HIGH - gap) / angle.tan();
    let from = from.max(DOOR) - DOOR;
    let low = Vec3::new(from, -8.0, slope(from + DOOR).max(1.0));
    let door = block(&mut stage.shapes, low, Vec3::new(from + DOOR, width + 8.0, 46.0))?;
    stage.show("Door", Look::White, door)?;

    stage.step("Before", "The block once more, behind, to compare.");
    let body = placed(stage, &raw, Vec3::new(0.0, width + 66.0, 0.0))?;
    stage.show("Block before the draft", Look::Grey, body)
}

fn placed(stage: &mut Stage, body: &Body, place: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: place, ..Matrix::IDENTITY })
}
