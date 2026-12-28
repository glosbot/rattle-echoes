// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bell is cast between a mould and a core. Then both are taken out, and the bell is what is left.

use crate::draw::{at, block, border, line, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    cut, join, measure, moved,
    solid::{Revolve, revolve},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "bell_casting",
    name: "Table bell from a mould with a core",
    about: "Bronze runs into the room between a mould of two halves and a core of clay. The design makes the three helpers \
            first and gets the bell as the room that they leave. After that the step takes them out one after another, \
            as in the foundry: first the halves, then the core.",
    look_at: "Choose how far the work has gone. With everything still there, only the mould is seen; without the front half \
              the bell shows up, and at the end it stands alone.",
    variants: &["body or component"],
    settings: &[
        Setting::choice(
            "until",
            "How far",
            &["Bell alone", "Everything still there", "Front half taken out", "Core still inside"],
        ),
        Setting::length("height", "Height of the bell", 30.0, 22.0, 40.0),
        Setting::length("rim", "Radius of the rim", 19.0, 15.0, 23.0),
        Setting::length("wall", "Thickness of the bronze", 2.0, 1.5, 3.0),
    ],
    build,
};

/// How much material the mould has around the bell.
const AROUND: f64 = 7.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let bell = Bell { height: values.number("height")?, rim: values.number("rim")? };
    let wall = values.number("wall")?;
    let taken = match values.choice("until")? {
        "Everything still there" => 0,
        "Front half taken out" => 1,
        "Core still inside" => 2,
        _ => 3,
    };

    stage.step("Core", format!("The inside of the bell in clay, {wall} mm smaller than its outside, on a foot."));
    let core = bell.body(&mut stage.shapes, wall)?;
    let foot = rod(&mut stage.shapes, Vec3::Z * -5.0, Vec3::ZERO, bell.rim - wall)?;
    let core = join(&stage.shapes, &[&core, &foot])?;
    stage.show("Core", Look::Red, core.clone())?;

    stage.step("Mould", "A block with the outside of the bell in it, a hole above to pour, and parted in the middle.");
    let outside = bell.body(&mut stage.shapes, 0.0)?;
    let funnel = rod(&mut stage.shapes, Vec3::Z * (bell.height - 1.0), Vec3::Z * (bell.height + AROUND), 2.2)?;
    let filled = join(&stage.shapes, &[&outside, &funnel])?;
    let wide = bell.rim + AROUND;
    for (name, low, high) in [("Front half", -wide, 0.0), ("Back half", 0.0, wide)] {
        let (low, high) = (Vec3::new(-wide, low, 0.0), Vec3::new(wide, high, bell.height + AROUND));
        let half = block(&mut stage.shapes, low, high)?;
        let half = cut(&stage.shapes, &half, &[&filled])?;
        stage.show(name, Look::Yellow, half)?;
    }

    stage.step("Pour", "The bronze takes all the room between mould and core, also in the hole above.");
    let bronze = cut(&stage.shapes, &filled, &[&core])?;
    stage.note("Bronze in the mould", measure(&stage.shapes, &bronze)?.volume, "mm³");
    stage.show("Bell", Look::Brass, bronze.clone())?;

    for (number, (name, about)) in [
        ("Front half", "The front half goes first."),
        ("Back half", "Then the back half: the bell stands on its core."),
        ("Core", "The clay is knocked out."),
    ]
    .into_iter()
    .enumerate()
    {
        if number < taken {
            stage.step(format!("Take out: {}", name.to_lowercase()), about);
            stage.remove(name)?;
        }
    }
    if taken < 3 {
        return Ok(());
    }

    stage.step("Saw off", "What stood in the funnel is sawn off above the crown.");
    let top = Vec3::new(10.0, 10.0, 20.0);
    let above = block(&mut stage.shapes, Vec3::new(-10.0, -10.0, bell.height + 3.0), Vec3::Z * bell.height + top)?;
    let sawn = cut(&stage.shapes, &bronze, &[&above])?;
    stage.change("Bell", sawn.clone())?;

    stage.step("Look inside", "The same bell without its front half, moved aside.");
    let front = block(&mut stage.shapes, Vec3::new(-wide, -wide, -1.0), Vec3::new(wide, 0.0, bell.height + AROUND))?;
    let half = cut(&stage.shapes, &sawn, &[&front])?;
    let aside = Matrix { origin: Vec3::X * (2.0 * wide), ..Matrix::IDENTITY };
    let half = moved(&mut stage.shapes, &half, &aside)?;
    stage.show("Bell, cut open", Look::Copper, half)
}

struct Bell {
    height: f64,
    rim: f64,
}

impl Bell {
    /// The bell as a full body with its axis upright, all around smaller by a length: its outside, or its inside.
    fn body(&self, shapes: &mut Shapes, smaller: f64) -> Result<Body> {
        let (h, r) = (self.height - smaller, self.rim - smaller);
        // From the rim up to the crown, by eye.
        let points = [(1.0, 0.0), (0.8, 0.16), (0.64, 0.42), (0.56, 0.7), (0.44, 0.9)].map(|(x, y)| at(r * x, h * y));
        let end = at(0.0, h);
        let mut all = points.to_vec();
        all.push(end);
        let side = Spline::through(&all, None, Some(-Vec3::X)).map_err(Error::refused)?;
        let (from, to) = side.domain();
        let side = Segment { curve: Curve::Spline(side.into()), start: from, end: to };
        let outline = border([line(Vec3::ZERO, points[0])?, side, line(end, Vec3::ZERO)?]);
        let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
        revolve(shapes, &Revolve { place, borders: &[outline], axis, start: 0.0, end: TAU, solid: true })
    }
}
