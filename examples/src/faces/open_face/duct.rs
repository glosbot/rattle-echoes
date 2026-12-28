// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A duct from a square opening to a round pipe: both pieces are built as solids and lose their end faces.

use crate::draw::{circle, level, raise, rectangle, round_hole};
use crate::faces::history::pick::{area, chosen, only};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Matrix, Result, Vec3, common,
    curve::{Curve, Segment},
    face::open_face,
    join, measure, moved,
    sketch::Border,
    solid::{End, Extrude, PathCorners, Pipe, PipeSection, cone, extrude, pipe},
    topology,
};
use std::f64::consts::{PI, SQRT_2};

pub(super) const EXAMPLE: Example = Example {
    key: "duct",
    name: "Air duct, square to round",
    about: "An extractor hood blows its air into a round pipe. A square-to-round piece with an elbow on top is first built \
            as a full solid. Then its two end faces are taken away, so that air can go through, and flanges are put on.",
    look_at: "The duct is a skin without thickness: look into the pipe end. The two red faces are those that were taken \
              at the ends, pulled out along the duct. Bend the elbow more or less.",
    variants: &["faces taken away without closing the gap, leaves a surface body"],
    settings: &[
        Setting::length("pipe", "Diameter of the round pipe", 80.0, 60.0, 100.0),
        Setting::length("rise", "Height of the square-to-round piece", 90.0, 60.0, 130.0),
        Setting::angle("bend", "Angle of the elbow", 60.0, 30.0, 90.0),
    ],
    build,
};

/// The side of the square opening, and the radius of the middle line of the elbow.
const SIDE: f64 = 130.0;
const TURN: f64 = 75.0;
/// The thickness of the flanges.
const PLATE: f64 = 6.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (d, rise, bend) = (values.number("pipe")?, values.number("rise")?, values.angle("bend")?);
    let half = SIDE / 2.0;
    let square = || rectangle(Vec3::new(-half, -half, 0.0), Vec3::new(half, half, 0.0));

    stage.step(
        "Solid duct",
        "A tapering square block and a cone keep what both share, and an elbow goes on from the top.",
    );
    // Flat sides lean in from the square; the corners are parts of a cone that ends in the circle of the pipe
    let lean = ((half - d / 2.0 - 4.0) / rise).atan();
    let below = [square()?];
    let block = Extrude { place: level(0.0), borders: &below, start: 0.0, end: rise, taper: [-lean, 0.0], solid: true };
    let block = extrude(&mut stage.shapes, &block)?;
    let foot = End { centre: Vec3::ZERO, radius: half * SQRT_2 + 0.5 };
    let top = End { centre: Vec3::Z * rise, radius: d / 2.0 };
    let funnel = cone(&mut stage.shapes, foot, top)?;
    let piece = common(&stage.shapes, &[&block, &funnel])?;
    // The elbow turns from upright to the right, in the upright plane
    let frame = Frame { origin: Vec3::new(TURN, 0.0, rise), x: -Vec3::X, y: Vec3::Z, z: Vec3::Y };
    let path = Segment { curve: Curve::Circle { frame, radius: TURN }, start: 0.0, end: bend };
    let elbow = Pipe {
        path: std::slice::from_ref(&path),
        section: PipeSection::Round,
        size: d,
        wall: None,
        corners: PathCorners::Cut,
        part: 1.0,
    };
    let elbow = pipe(&mut stage.shapes, &elbow)?;
    let solid = join(&stage.shapes, &[&piece, &elbow])?;
    stage.before("Duct as a solid", solid.clone())?;

    stage.step("Open both ends", "The square face below and the round face at the end of the elbow are taken away.");
    let way = Vec3::new(bend.sin(), 0.0, bend.cos());
    let mouth = path.end_point();
    let own = topology(&stage.shapes, &solid)?;
    let lower = chosen(&stage.shapes, &own, |face| face.looks(-Vec3::Z) && face.centre.z < 0.01)?;
    let upper = chosen(&stage.shapes, &own, |face| face.looks(way) && (face.centre - mouth).length() < 0.01)?;
    let open = open_face(&solid, &own, &[lower.clone(), upper.clone()].concat())?;
    stage.show("Duct", Look::Blue, open.clone())?;
    for (name, faces, by) in
        [("Taken at the hood", &lower, -Vec3::Z * 60.0), ("Taken at the pipe", &upper, way * 110.0)]
    {
        let face = only(&solid, &own, faces)?;
        let face = moved(&mut stage.shapes, &face, &Matrix { origin: by, ..Matrix::IDENTITY })?;
        stage.show(name, Look::Red, face)?;
    }

    stage.step(
        "Flanges",
        "A square frame with four screw holes and a round ring with six, to screw the duct to its neighbours.",
    );
    let wide = half + 16.0;
    let mut borders: Vec<Border> = vec![rectangle(Vec3::new(-wide, -wide, 0.0), Vec3::new(wide, wide, 0.0))?];
    borders.push(square()?.into_iter().rev().map(|(number, side)| (number, side.reversed())).collect());
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        borders.push(round_hole(Vec3::new(x * (half + 8.0), y * (half + 8.0), 0.0), 4.0));
    }
    let frame_below = raise(&mut stage.shapes, &level(0.0), &borders, PLATE)?;
    stage.show("Square flange", Look::Steel, frame_below)?;
    let mut ring = vec![circle(Vec3::ZERO, d / 2.0 + 15.0), round_hole(Vec3::ZERO, d / 2.0)];
    for number in 0..6 {
        let turn = f64::from(number) * PI / 3.0 + PI / 6.0;
        ring.push(round_hole(Vec3::new(turn.cos(), turn.sin(), 0.0) * (d / 2.0 + 8.0), 3.0));
    }
    let across = Vec3::new(way.z, 0.0, -way.x);
    let place = Frame { origin: mouth - way * PLATE, x: across, y: Vec3::Y, z: way };
    let ring = raise(&mut stage.shapes, &place, &ring, PLATE)?;
    stage.show("Round flange", Look::Steel, ring)?;

    let round_area = PI * d * d / 4.0;
    stage.proof("Area of the face taken below", area(&own, &lower), "mm²", SIDE * SIDE);
    stage.proof("Area of the face taken at the pipe", area(&own, &upper), "mm²", round_area);
    let whole = measure(&stage.shapes, &solid)?.area;
    stage.proof("Area of the open duct", measure(&stage.shapes, &open)?.area, "mm²", whole - SIDE * SIDE - round_area);
    stage.note("Volume of a surface body", measure(&stage.shapes, &open)?.volume, "mm³");
    Ok(())
}
