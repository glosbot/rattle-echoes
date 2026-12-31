// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bicycle saddle: one half is shaped, the mirror gives the other, and later changes on one side are followed there.

use super::{CAGE, EXACT, bars};
use crate::draw::line;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::form::{
    Faces, Limits, Symmetry, Wall, crease_border, mirrored_half, sheet, smooth_body, thicken, unsharp_points,
};
use echoes_kernel::solid::{self, PathCorners, Pipe, PipeSection};
use echoes_kernel::{Frame, Matrix, Result, Vec3, measure, moved};

pub(super) const EXAMPLE: Example = Example {
    key: "saddle",
    name: "Bicycle saddle",
    about: "Only the left half of the saddle is shaped, from a flat sheet of 6 by 3 faces. The mirror adds the right half, \
            so both meet without a seam. The groove and the raised tail are pulled afterwards on one side only, and the \
            other side follows.",
    look_at: "The blue half beside the saddle is all that was shaped by hand. Both sides stay alike whatever you change: the middle of the mass stays at \
              0 across. Turn the crease on for a cut edge below instead of a rounded one.",
    variants: &[CAGE, EXACT],
    settings: &[
        Setting::length("width", "Width at the back", 150.0, 130.0, 180.0),
        Setting::length("groove", "Depth of the groove", 9.0, 0.0, 14.0),
        Setting::length("tail", "Height of the tail", 14.0, 0.0, 25.0),
        Setting::length("thickness", "Thickness", 5.0, 4.0, 7.0),
        Setting::switch("crease", "Sharp edge below", false),
    ],
    build,
};

const LENGTH: f64 = 270.0;
/// Rows across, from the back to the nose: how wide each is as a share of the width, and how high.
const ROWS: [[f64; 2]; 7] =
    [[0.80, -14.0], [1.0, 4.0], [0.92, 1.0], [0.54, -1.0], [0.34, 0.0], [0.29, 0.0], [0.25, -26.0]];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let width = values.number("width")?;

    stage.step("Flat sheet", "A sheet of 6 by 3 faces for one half.");
    let mut half = sheet(&Frame::WORLD, [LENGTH, 1.0], [6, 3])?;
    let corners: Vec<u32> = half.corners.keys().copied().collect();
    half = unsharp_points(&half, &corners)?;

    stage.step("One half shaped", "Each row of points gets its width, and bends down towards the side.");
    for (number, point) in half.points.iter_mut().enumerate() {
        let (row, across) = (number % 7, (number / 7) as f64 / 3.0);
        let [wide, high] = ROWS[row];
        // The nose and the tail are round: their outer points lie nearer to the middle of the saddle
        let back = [16.0, 4.0, 0.0, 0.0, 0.0, -3.0, -12.0][row] * across * across;
        let down = if across > 0.9 { 32.0 + high.min(0.0) } else { 7.0 * across * across };
        *point = Vec3::new(point.x + back, across.powf(0.8) * wide * width / 2.0, high - down);
    }
    let (skin, _) = smooth_body(&mut stage.shapes, &half, Faces::Large, &Limits::default())?;
    let aside = Matrix { origin: Vec3::Y * (1.1 * width), ..Matrix::IDENTITY };
    let skin = moved(&mut stage.shapes, &skin, &aside)?;
    let wires = bars(&mut stage.shapes, &half.moved(&aside), 1.5)?;
    stage.show("Half", Look::Blue, skin)?;
    stage.mark("Cage of the half", wires)?;

    stage.step("Mirror", "The half and its mirror image share the points in the middle.");
    let mirror = Frame::new(Vec3::ZERO, Vec3::Y, Vec3::X).unwrap_or(Frame::WORLD);
    let cage = mirrored_half(&half, &mirror)?;

    stage.step("Groove and tail", "Points are pulled on one side only. The partners on the other side follow.");
    let same = Symmetry::find(&cage, &mirror, 1e-6)?;
    let chosen = |test: &dyn Fn(Vec3) -> bool| -> Vec<u32> {
        (0..cage.points.len() as u32).filter(|i| test(cage.points[*i as usize])).collect()
    };
    let middle = chosen(&|p| p.y.abs() < 1e-6 && p.x.abs() < 0.4 * LENGTH);
    let tail = chosen(&|p| p.y > -1e-6 && p.z > -20.0 && p.x < -0.45 * LENGTH);
    let (groove, high) = (values.number("groove")?, values.number("tail")?);
    let cage = same.follow(&cage, &middle, |p| p - Vec3::Z * groove)?;
    let cage = same.follow(&cage, &tail, |p| p + Vec3::Z * high)?;

    stage.step("Thickness", "A second layer below the first one, and a wall between the two around the rim.");
    let thick = thicken(&cage, -values.number("thickness")?, Wall::Smooth)?;
    let cage =
        if values.is_on("crease")? { crease_border(&thick.cage, &thick.layer, f64::INFINITY)? } else { thick.cage };
    let wires = bars(&mut stage.shapes, &cage, 1.5)?;
    stage.mark("Cage", wires)?;

    stage.step("Exact body", "The smooth surface as a solid of spline faces.");
    let (saddle, smooth) = smooth_body(&mut stage.shapes, &cage, Faces::Large, &Limits::default())?;
    let size = measure(&stage.shapes, &saddle)?;
    stage.show("Saddle", Look::Black, saddle)?;
    stage.proof("Middle of the mass across", size.centre.y, "mm", 0.0);
    stage.note("Spline faces", smooth.faces.faces.len() as f64, "");
    stage.note("Largest distance from the true surface", smooth.gap, "mm");

    stage.step("Rails", "A steel bar of 7 mm in seven straight pieces carries the saddle.");
    let bar = [
        Vec3::new(-92.0, 38.0, -26.0),
        Vec3::new(-45.0, 22.0, -48.0),
        Vec3::new(35.0, 22.0, -48.0),
        Vec3::new(100.0, 9.0, -24.0),
        Vec3::new(100.0, -9.0, -24.0),
        Vec3::new(35.0, -22.0, -48.0),
        Vec3::new(-45.0, -22.0, -48.0),
        Vec3::new(-92.0, -38.0, -26.0),
    ];
    let path = bar.windows(2).map(|ends| line(ends[0], ends[1])).collect::<Result<Vec<_>>>()?;
    let bar = Pipe {
        path: &path,
        section: PipeSection::Round,
        size: 7.0,
        wall: None,
        corners: PathCorners::Rounded,
        part: 1.0,
    };
    let rails = solid::pipe(&mut stage.shapes, &bar)?;
    stage.show("Rails", Look::Steel, rails)
}
