// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A porch roof with a raked gable and the lining below it, which gets a small step of free border along the ridge.

use crate::draw::{at, polygon, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Vec3, curve::Segment, cut, measure, moved, surface::offset, topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "porch_roof",
    name: "Porch roof and its lining",
    about: "A roof with one steep and one flat slope, and a gable that leans forward. The lining is the two faces of the \
            roof moved inwards. At the ridge both new faces end where they cross; because their gable borders run at \
            different slants, a small piece of free border stays along the ridge: the red step.",
    look_at: "The roofing is lifted off the lining. Look at the front end of the ridge of the lining: the red piece is \
              the step. Make both slopes alike, and it becomes small; rake the gable more, and it grows.",
    variants: &["borders that come to a sharp edge at a slant"],
    settings: &[
        Setting::length("distance", "Distance of the lining", 16.0, 10.0, 18.0),
        Setting::angle("rake", "Lean of the gable", 44.0, 30.0, 45.0),
        Setting::angle("steep", "Pitch of the steep slope", 64.0, 52.0, 65.0),
        Setting::angle("flat", "Pitch of the flat slope", 18.0, 15.0, 30.0),
    ],
    build,
};

/// The length of the ridge, and of both slopes from the ridge down.
const RIDGE: f64 = 100.0;
const SLOPES: [f64; 2] = [65.0, 90.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (by, rake) = (values.number("distance")?, values.angle("rake")?);
    let pitch = [values.angle("steep")?, values.angle("flat")?];
    let lean = rake.tan();
    // Where the two eaves lie, across and down from the ridge
    let [left, right] = [0, 1].map(|i| [SLOPES[i] * pitch[i].cos(), SLOPES[i] * pitch[i].sin()]);

    stage.step("Roof space", "A block with the two slopes on top, cut off in front by a plane that leans forward.");
    let section = polygon(&[at(-left[0], -left[1]), at(right[0], -right[1]), at(0.0, 0.0)])?;
    let along = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let whole = raise(&mut stage.shapes, &along, &[section], RIDGE + 20.0)?;
    let front = [(-200.0, -200.0), (300.0, -200.0), (300.0, 100.0), (100.0, 100.0)];
    let front = front.map(|(x, z)| at(x, z));
    // The knife lies in the plane x = RIDGE + lean z
    let knife = polygon(&[at(RIDGE - 200.0 * lean, -200.0), front[1], front[2], at(RIDGE + 100.0 * lean, 100.0)])?;
    let across = Frame { origin: Vec3::Y * 150.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let knife = raise(&mut stage.shapes, &across, &[knife], 300.0)?;
    let space = cut(&stage.shapes, &whole, &[&knife])?;
    stage.before("Roof space", space.clone())?;

    stage.step("Roofing", "The two sloping faces as a surface body.");
    let parts = topology(&stage.shapes, &space)?;
    let slopes: Vec<u32> = (0..)
        .zip(&parts.faces)
        .filter(|(_, face)| {
            let c = face.centre;
            // A centre of a slope lies on the line from the ridge to its eave
            [left, right].iter().enumerate().any(|(side, eave)| {
                let way = if side == 0 { -1.0 } else { 1.0 };
                c.y * way > 1.0 && (c.z * eave[0] + c.y * way * eave[1]).abs() < 1e-3
            })
        })
        .map(|(number, _)| number)
        .collect();
    let roofing = offset(&mut stage.shapes, &space, &parts, &slopes, 0.0)?;

    stage.step("Lining", format!("The same faces {by} mm inwards: they stay joined at the ridge."));
    let lining = offset(&mut stage.shapes, &space, &parts, &slopes, -by)?;
    // Both faces end at `more` before the old ridge, and their front borders keep their slant
    let more = by * ((pitch[0] + pitch[1]) / 2.0).tan();
    let slant = pitch.map(|angle| -lean * angle.sin());
    let area = (0..2).map(|i| {
        let far = SLOPES[i];
        RIDGE * (far - more) + slant[i] * (far * far - more * more) / 2.0
    });
    stage.proof("Area of the lining", measure(&stage.shapes, &lining)?.area, "mm²", area.sum());

    stage.step("The step", "The short piece of free border at the front of the ridge, drawn red.");
    let parts = topology(&stage.shapes, &lining)?;
    let short = parts
        .edges
        .iter()
        .filter(|edge| edge.faces.len() == 1)
        .min_by(|a, b| a.length.total_cmp(&b.length))
        .ok_or_else(|| echoes_kernel::Error::broken("the lining has no border"))?;
    stage.proof("Length of the step", short.length, "mm", (slant[0] - slant[1]).abs() * more);
    let curve = &short.curve;
    let step = Segment { curve: curve.curve.clone(), start: curve.start, end: curve.end };
    let step = wires(&mut stage.shapes, [&step], 3.5)?;
    stage.mark("Step along the ridge", step)?;
    stage.show("Lining", Look::Wood, lining)?;
    let up = Matrix { origin: Vec3::Z * 85.0, ..Matrix::IDENTITY };
    let roofing = moved(&mut stage.shapes, &roofing, &up)?;
    stage.show("Roofing", Look::Steel, roofing)?;

    stage.step("Posts", "Four posts carry the lining under its eaves.");
    let posts = posts(stage, [left, right], pitch, by, lean)?;
    stage.show("Posts", Look::Black, posts)
}

/// A post under each end of both eaves of the lining.
fn posts(stage: &mut Stage, eaves: [[f64; 2]; 2], pitch: [f64; 2], by: f64, lean: f64) -> Result<Body> {
    let mut posts = Vec::new();
    for (i, way) in [(0, -1.0), (1, 1.0)] {
        // The eave of the lining: the old one moved inwards along the normal of its slope
        let y = way * (eaves[i][0] - by * pitch[i].sin());
        let z = -eaves[i][1] - by * pitch[i].cos();
        for x in [8.0, RIDGE - lean * eaves[i][1] - 8.0] {
            let foot = Vec3::new(x, y, -130.0);
            posts.push(rod(&mut stage.shapes, foot, Vec3::new(x, y, z - 1.5), 3.5)?);
        }
    }
    together(&posts)
}
