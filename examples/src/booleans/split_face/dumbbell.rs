// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A dumbbell, divided along the line where the two halves of its mould will meet.

use super::edges;
use crate::draw::{arrow, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Matrix, Result, Vec3, join, mould::split_silhouette, moved, solid::sphere,
    split::partition::faces_alone, topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "dumbbell",
    name: "Dumbbell and its parting line",
    about: "A dumbbell of two balls and a bar is moulded in two halves. Seen along the way the mould opens, every face has \
            an outline: there it stops looking towards one half and starts looking towards the other. The faces are \
            divided along that line, and the line is where the halves of the mould must meet.",
    look_at: "The lines on the grey dumbbell are its new edges. On the right the faces of one half of the mould, yellow, \
              and of the other, blue, are pulled apart along the arrow. Turn the direction of the mould, and watch the line move over balls and bar.",
    variants: &["along the silhouette seen from a direction"],
    settings: &[
        Setting::angle("tilt", "Direction of the mould, away from upright", 30.0, 0.0, 50.0),
        Setting::length("bead", "Radius of the balls", 13.0, 11.0, 15.0),
        Setting::length("gap", "How far the halves are apart", 30.0, 20.0, 44.0),
    ],
    build,
};

/// Half the distance of the two balls, and the radius of the bar between them.
const HALF: f64 = 22.0;
const BAR: f64 = 5.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (tilt, bead) = (values.angle("tilt")?, values.number("bead")?);
    let gap = values.number("gap")?;
    let lean = Vec3::new(tilt.sin(), -0.3, tilt.cos());
    let pull = lean.unit().ok_or_else(|| Error::argument("no direction"))?;

    stage.step("Bar and balls", "A round bar with a ball at each end.");
    let shapes = &mut stage.shapes;
    let ends = [Vec3::X * -HALF, Vec3::X * HALF];
    let rod = rod(shapes, ends[0], ends[1], BAR)?;
    let beads = [sphere(shapes, ends[0], bead)?, sphere(shapes, ends[1], bead)?];
    let whole = join(shapes, &[&rod, &beads[0], &beads[1]])?;
    stage.before("Dumbbell with whole faces", whole.clone())?;

    stage.step(
        "Divide along the outline",
        format!(
            "Seen {} degrees away from upright, every face is divided along its outline.",
            tilt.to_degrees().round()
        ),
    );
    let parts = topology(&stage.shapes, &whole)?;
    let all: Vec<u32> = (0..parts.faces.len() as u32).collect();
    let area: f64 = parts.faces.iter().map(|face| face.area).sum();
    let divided = split_silhouette(&mut stage.shapes, &whole, &parts, &all, pull)?;

    let parts = topology(&stage.shapes, &divided)?;
    // Which way a face looks, taken at the triangle that it looks most to one side with.
    let looks_along = |face: &echoes_kernel::Face| {
        let lean = |&t: &u32| {
            let [a, b, c] = divided.mesh.triangles[t as usize].map(|i| divided.mesh.points[i as usize]);
            (b - a).cross(c - a).dot(pull)
        };
        face.triangles.iter().map(lean).sum::<f64>() > 0.0
    };
    let front: Vec<u32> = (0..).zip(&parts.faces).filter(|(_, f)| looks_along(f)).map(|(n, _)| n).collect();
    let back: Vec<u32> = (0..parts.faces.len() as u32).filter(|number| !front.contains(number)).collect();
    // The body is the same when turned half a turn around any of its axes, so each half has half of the area.
    let found: f64 = front.iter().map(|&n| parts.faces[n as usize].area).sum();
    stage.proof("Area of the faces that look along the mould", found, "mm²", area / 2.0);

    let lines = edges(&mut stage.shapes, &divided, 0.6)?;
    stage.show("Dumbbell with divided faces", Look::Grey, divided.clone())?;
    stage.mark("Edges of the dumbbell", lines)?;

    stage.step("Mould halves", "Each set of faces in its colour, pulled apart along the way of the mould.");
    let aside = 2.0 * (HALF + bead) + 8.0;
    for (name, look, faces, way) in [("Upper half", Look::Yellow, front, 1.0), ("Lower half", Look::Blue, back, -1.0)] {
        let sheet = faces_alone(&mut stage.shapes, &divided, &parts, &faces)?;
        let apart = Vec3::X * aside + pull * (way * gap / 2.0);
        let copy = placed(stage, &sheet, apart)?;
        stage.show(name, look, copy)?;
    }
    let from = Vec3::X * (aside + HALF + bead + 8.0);
    let mark = arrow(&mut stage.shapes, from - pull * 18.0, from + pull * 18.0, 1.5)?;
    stage.mark("Way of the mould", mark)
}

fn placed(stage: &mut Stage, body: &Body, place: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: place, ..Matrix::IDENTITY })
}
