// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A chair with a moulded shell. T-junctions put more points only where the small of the back needs them.

use super::{CAGE, EXACT, bars};
use crate::draw::{block, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::form::{
    Cut, Faces, Limits, Node, PipeOptions, TCage, Wall, pipe, sheet, smooth_body, thicken, unsharp_points,
};
use echoes_kernel::{Frame, Matrix, Result, Vec3, cut, measure};

pub(super) const EXAMPLE: Example = Example {
    key: "chair",
    name: "Chair with a moulded shell",
    about: "One flat sheet of 10 by 6 faces is bent into seat and back. The support for the small of the back needs finer \
            points, but only there: rows of points that end in the middle of faces, T-junctions, are added without moving \
            the surface, and then pulled forward. A slot as a grip is cut into the exact body.",
    look_at: "The cage of the shell stands beside the chair: its back has finer faces, and their lines end where they are no longer needed. Pull the support \
              to 0 and the shell is what it was before the points were added.",
    variants: &[CAGE, EXACT],
    settings: &[
        Setting::length("support", "Support of the back", 22.0, 0.0, 35.0),
        Setting::length("wings", "Raised sides of the seat", 26.0, 0.0, 45.0),
        Setting::length("width", "Width of the seat", 430.0, 380.0, 480.0),
        Setting::length("wall", "Thickness of the shell", 8.0, 6.0, 12.0),
        Setting::length("slot", "Length of the grip", 120.0, 90.0, 150.0),
    ],
    build,
};

/// The middle line of the shell from the front of the seat to the top of the back, forward and up, and the share of the
/// width there.
const LINE: [[f64; 3]; 11] = [
    [238.0, 418.0, 0.86],
    [205.0, 446.0, 0.96],
    [110.0, 446.0, 1.0],
    [10.0, 438.0, 1.0],
    [-90.0, 436.0, 0.98],
    [-172.0, 442.0, 0.92],
    [-206.0, 505.0, 0.88],
    [-222.0, 590.0, 0.90],
    [-240.0, 680.0, 0.92],
    [-258.0, 765.0, 0.88],
    [-268.0, 822.0, 0.66],
];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (width, wings) = (values.number("width")?, values.number("wings")?);

    stage.step(
        "Bent sheet",
        "A sheet of 10 by 6 faces. Its rows follow the line of seat and back, its sides are raised.",
    );
    let mut cage = sheet(&Frame::WORLD, [1.0, 1.0], [10, 6])?;
    for (number, point) in cage.points.iter_mut().enumerate() {
        let (row, across) = (number % 11, (number / 11) as f64 / 3.0 - 1.0);
        let [x, z, wide] = LINE[row];
        // The sides go up at the seat and forward at the back
        let back = (row as f64 - 4.0).clamp(0.0, 3.0) / 3.0;
        let side = across * across;
        let (up, forward) = (wings * side * (1.0 - back), 58.0 * side * back);
        *point = Vec3::new(x + forward, -across * wide * width / 2.0, z + up);
    }
    let (skin, _) = smooth_body(&mut stage.shapes, &cage, Faces::Large, &Limits::default())?;
    let before = measure(&stage.shapes, &skin)?;
    stage.before("Skin of the sheet", skin)?;

    stage.step("Finer in the back", "Four faces in the small of the back are divided. The surface stays where it is.");
    let faces: Vec<u32> = (0..cage.faces.len() as u32)
        .filter(|f| {
            let middle = cage.middle(*f);
            middle.x < -150.0 && (520.0..660.0).contains(&middle.z) && middle.y.abs() < 0.2 * width
        })
        .collect();
    let fine = TCage::of(&cage)?.divided(&faces, Cut::Both)?;
    let (same, _) = smooth_body(&mut stage.shapes, &fine.to_cage()?, Faces::Large, &Limits::default())?;
    stage.proof("Area of the skin with the new points", measure(&stage.shapes, &same)?.area, "mm²", before.area);
    stage.note("Points before", cage.points.len() as f64, "");
    stage.note("Points with T-junctions", fine.points.len() as f64, "");
    stage.note("Points if all faces were divided", fine.to_cage()?.points.len() as f64, "");

    stage.step("Support", "The points in the middle of the finer patch are pulled forward.");
    let mut pulled = fine;
    for point in &mut pulled.points {
        let (up, side) = ((point.z - 590.0) / 75.0, point.y / (0.24 * width));
        let far = up * up + side * side;
        if point.x < -100.0 && far < 1.0 {
            point.x += values.number("support")? * (1.0 - far) * (1.0 - far) * 1.6;
        }
    }
    let mut lines = pulled.to_cage()?;
    // The cage as the user pulls it: the faces with all points on their sides
    lines.faces = Vec::new();
    lines.points.clone_from(&pulled.points);
    lines.faces.extend(pulled.faces.iter().map(|face| face.sides.concat()));
    // Beside the chair: on the shell itself the bars would sink into it
    let aside = Matrix { origin: Vec3::Y * (1.5 * width), ..Matrix::IDENTITY };
    let wires = bars(&mut stage.shapes, &lines.moved(&aside), 4.0)?;
    stage.mark("Cage with T-junctions", wires)?;

    stage.step("Shell", "The corners are made round, the sheet gets its thickness and becomes an exact body.");
    let round = pulled.to_cage()?;
    let corners: Vec<u32> = round.corners.keys().copied().collect();
    let round = unsharp_points(&round, &corners)?;
    let thick = thicken(&round, -values.number("wall")?, Wall::Smooth)?.cage;
    let (shell, smooth) = smooth_body(&mut stage.shapes, &thick, Faces::Large, &Limits::default())?;
    stage.note("Spline faces of the shell", smooth.faces.faces.len() as f64, "");
    stage.note("Largest distance from the true surface", smooth.gap, "mm");

    stage.step("Grip", "A slot is cut through the top of the back.");
    let half = values.number("slot")? / 2.0;
    let from = Frame { origin: Vec3::new(-400.0, 0.0, 758.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let slot = rounded_rectangle(Vec3::new(-half, -13.0, 0.0), Vec3::new(half, 13.0, 0.0), 12.9)?;
    let slot = raise(&mut stage.shapes, &from, &[slot], 350.0)?;
    let shell = cut(&stage.shapes, &shell, &[&slot])?;
    stage.show("Shell", Look::Red, shell)?;

    stage.step("Legs", "Four legs around a hub below the seat, again a skin around links, cut flat at the floor.");
    let mut nodes = vec![Node { place: Vec3::new(0.0, 0.0, 395.0), radius: 13.0 }];
    let mut links = Vec::new();
    for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        let last = nodes.len() as u32;
        nodes.push(Node { place: Vec3::new(130.0 * x, 125.0 * y, 385.0), radius: 12.0 });
        nodes.push(Node { place: Vec3::new(215.0 * x, 205.0 * y, -25.0), radius: 10.0 });
        links.extend([[0, last], [last, last + 1]]);
    }
    let legs = pipe(&nodes, &links, &PipeOptions { along: 2 })?;
    let (legs, _) = smooth_body(&mut stage.shapes, &legs, Faces::Large, &Limits::default())?;
    let floor = block(&mut stage.shapes, Vec3::new(-400.0, -400.0, -100.0), Vec3::new(400.0, 400.0, 0.0))?;
    let legs = cut(&stage.shapes, &legs, &[&floor])?;
    let plate = rod(&mut stage.shapes, Vec3::Z * 407.0, Vec3::Z * 424.0, 55.0)?;
    stage.show("Legs", Look::Steel, legs)?;
    stage.show("Plate", Look::Steel, plate)
}
