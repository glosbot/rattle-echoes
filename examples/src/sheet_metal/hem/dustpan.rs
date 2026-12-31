// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A dustpan: a floor with three walls whose rims are turned back, and a lip that is pressed flat.

use crate::draw::{polygon, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::sheet_metal::{Corner, CornerRelief, Extent, Flange, Hem, HemPlace, Rule, Sheet};
use echoes_kernel::{Body, Frame, Result, Vec3, examine};

pub(super) const EXAMPLE: Example = Example {
    key: "dustpan",
    name: "Dustpan",
    about: "A dustpan from one sheet. Its three walls are flanges whose side walls slope down to the front. Every rim that a \
            hand can touch is turned back: a hem along the top of each wall, and a flat hem at the mouth that sweeps up dirt.",
    look_at: "Follow the rims: no raw edge of the sheet is left to cut a finger. Choose an open or a flat hem for the walls, \
              turn it inwards or outwards, and change the height of the walls and the radius.",
    variants: &["flat, open, rolled, teardrop, rope, double"],
    settings: &[
        Setting::choice("rim", "Hem at the rim of the walls", &["open", "flat", "rolled"]),
        Setting::length("radius", "Radius of the open or rolled hem", 2.0, 1.0, 3.0),
        Setting::switch("outwards", "Turn the rim hems outwards", true),
        Setting::length("height", "Height of the back wall", 50.0, 36.0, 65.0),
        Setting::length("thickness", "Thickness of the sheet", 1.2, 0.8, 1.6),
    ],
    build,
};

/// From the back wall to the mouth, and across.
const DEEP: f64 = 150.0;
const WIDE: f64 = 120.0;
/// How high the side walls still are at the mouth.
const LOW: f64 = 14.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (t, height) = (values.number("thickness")?, values.number("height")?);
    let radius = values.number("radius")?;
    let rule = Rule::new(t);

    stage.step("Floor", "A flat rectangle of 150 x 120 mm.");
    let floor =
        polygon(&[Vec3::ZERO, Vec3::new(DEEP, 0.0, 0.0), Vec3::new(DEEP, WIDE, 0.0), Vec3::new(0.0, WIDE, 0.0)])?;
    let flat = Sheet::flat(&rule, &Frame::WORLD, &[floor])?;

    stage.step("Walls", "Flanges at the back and both sides at once, their corners meeting with a gap.");
    let edges = [
        flat.edge_near(Vec3::new(0.0, WIDE / 2.0, 0.0))?,
        flat.edge_near(Vec3::new(DEEP / 2.0, 0.0, 0.0))?,
        flat.edge_near(Vec3::new(DEEP / 2.0, WIDE, 0.0))?,
    ];
    let walls = Flange::new(height);
    let mut pan = flat.flanges(&edges, &walls, Some(Corner::Meet { gap: 0.6 }), CornerRelief::Plain)?;

    stage.step("Slope", "A wedge is cut off the top of each side wall, so that it is low at the mouth.");
    let mut wedges = Vec::new();
    for y in [0.0, WIDE] {
        // The panels of the two side walls are the last two
        let number = if y == 0.0 { pan.panels().len() - 2 } else { pan.panels().len() - 1 };
        let frame = pan.panel_frame(number)?;
        let flat_of = |x: f64, z: f64| {
            let p = frame.local(Vec3::new(x, y, z));
            Vec3::new(p.x, p.y, 0.0)
        };
        let corners = [
            flat_of(-4.0, height),
            flat_of(DEEP + 2.0, LOW),
            flat_of(DEEP + 2.0, height + 5.0),
            flat_of(-4.0, height + 5.0),
        ];
        wedges.push(polygon(&corners)?);
    }
    pan = pan.cut(&wedges)?;

    stage.step("Rims", "A hem along the top of the back wall and along the slope of both sides.");
    let rim = match values.choice("rim")? {
        "flat" => Hem::Flat { length: 6.0, gap: 0.3 },
        "rolled" => Hem::Rolled { radius, angle: 4.5 },
        _ => Hem::Open { radius, length: 5.0 },
    };
    let place = HemPlace { up: !values.is_on("outwards")?, ..HemPlace::default() };
    let tops = [
        Vec3::new(0.0, WIDE / 2.0, height),
        Vec3::new(75.0, 0.0, (height + LOW) / 2.0),
        Vec3::new(75.0, WIDE, (height + LOW) / 2.0),
    ];
    for (number, top) in tops.into_iter().enumerate() {
        let edge = pan.edge_near(top)?;
        // Turned inwards, the side hems stop short of the hem of the back wall
        let mut extent = Extent::Full;
        if number > 0 && !values.is_on("outwards")? {
            let short = 2.0 * radius + 4.0 * t + 6.0;
            let starts_at_back = pan.folded_point(edge.start, 0.0)?.x < pan.folded_point(edge.end, 0.0)?.x;
            extent = if starts_at_back { Extent::Offsets(short, 0.0) } else { Extent::Offsets(0.0, short) };
        }
        pan = pan.hem(&edge, &rim, &HemPlace { extent, ..place })?;
    }

    stage.step(
        "Mouth",
        "A flat hem at the front edge of the floor, turned under, so that the mouth lies close to the ground.",
    );
    let edge = pan.edge_near(Vec3::new(DEEP, WIDE / 2.0, t / 2.0))?;
    let under = HemPlace { up: false, ..HemPlace::default() };
    pan = pan.hem(&edge, &Hem::Flat { length: 9.0, gap: 0.0 }, &under)?;
    let body = pan.body(&mut stage.shapes)?;
    let folded = volume(stage, &body)?;
    stage.show("Dustpan", Look::Blue, body)?;

    stage.step("Flat pattern", "The one sheet that the dustpan is bent from, as it is cut.");
    let pattern = pan.flat_body(&mut stage.shapes)?;
    // Folded, the sheet differs from the flat one only by what the bends stretch: the neutral layer lies at 0.44 t
    let expected = volume(stage, &pattern)? + stretched(&pan) * t * t * (0.5 - 0.44);
    stage.proof("Volume of the folded dustpan", folded, "mm³", expected);
    stage.before("Flat pattern", pattern)?;

    stage.step("Handle", "A wooden handle at the back wall with a ferrule.");
    let back = |out: f64| Vec3::new(-t - out, WIDE / 2.0, height * 0.45 + out * 0.35);
    let ferrule = rod(&mut stage.shapes, back(1.0), back(16.0), 9.0)?;
    stage.show("Ferrule", Look::Steel, ferrule)?;
    let grip = rod(&mut stage.shapes, back(16.0), back(105.0), 8.0)?;
    stage.show("Grip", Look::Wood, grip)
}

/// Over all bends: the length of each strip times its angle.
fn stretched(sheet: &Sheet) -> f64 {
    let area = |loops: &[Vec<(u32, echoes_kernel::curve::Segment)>]| -> f64 {
        let pieces = loops.iter().flatten();
        pieces.map(|(_, p)| (p.start_point().x * p.end_point().y - p.end_point().x * p.start_point().y) / 2.0).sum()
    };
    let each = sheet.bends().iter().map(|bend| {
        let strip: f64 = bend.areas.iter().map(|loops| area(loops)).sum();
        strip / bend.width * bend.angle.abs()
    });
    each.sum()
}

fn volume(stage: &Stage, body: &Body) -> Result<f64> {
    Ok(examine(&stage.shapes, body)?.1?.volume)
}
