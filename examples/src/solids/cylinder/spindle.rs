// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The spindle of a lathe: steps and cones along one axis, a pointed centre in its nose and a stepped pulley.

use crate::draw::block;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Shapes, Vec3, cut, join, measure, moved,
    solid::{End, cone},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "spindle",
    name: "Lathe spindle with centre and pulley",
    about: "The turning heart of a small lathe. Every step is a cylinder and every slope a cone. The nose holds a pointed \
            centre in a conical seat, and the pulley at the back has V grooves made of two cones each.",
    look_at: "The front copy is cut in half, so you see the seat in the nose and the grooves. Pull the centre out, or \
              give the seat a steeper slope.",
    variants: &["cylinder", "cone, with or without a tip"],
    settings: &[
        Setting::angle("seat", "Slope of the seat in the nose", 7.0, 5.0, 12.0),
        Setting::length("pulled", "How far the centre is pulled out", 30.0, 0.0, 60.0),
        Setting::angle("point", "Angle of the point", 60.0, 45.0, 90.0),
        Setting::count("grooves", "Grooves of the pulley", 3, 1, 3),
    ],
    build,
};

/// The wide radius of the seat and the radius of the bore behind it.
const SEAT: f64 = 20.0;
const BORE: f64 = 10.0;
/// The outline of the spindle: from x to x, with the radius at both.
const STEPS: [(f64, f64, f64, f64); 8] = [
    (-14.0, 0.0, 26.0, 29.0),
    (0.0, 18.0, 46.0, 46.0),
    (18.0, 74.0, 34.0, 34.0),
    (74.0, 86.0, 34.0, 27.0),
    (86.0, 184.0, 27.0, 27.0),
    (184.0, 236.0, 24.0, 24.0),
    (236.0, 310.0, 17.0, 17.0),
    (310.0, 318.0, 17.0, 13.0),
];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let slope = values.angle("seat")?;
    stage.step("Steps and cones", "Eight cylinders and cones along one axis, joined to one blank.");
    let shapes = &mut stage.shapes;
    let mut pieces = Vec::new();
    for (from, to, low, high) in STEPS {
        pieces.push(along(shapes, from, to, low, high)?);
    }
    let blank = join(shapes, &pieces.iter().collect::<Vec<_>>())?;
    stage.before("Spindle without bore", blank.clone())?;

    let long = (SEAT - BORE) / slope.tan();
    stage.step("Bore and seat", "A cylinder of 20 mm goes right through. A cone of 40 to 20 mm widens it in the nose.");
    let shapes = &mut stage.shapes;
    let seat = along(shapes, -14.0, -14.0 + long, SEAT, BORE)?;
    let through = along(shapes, -15.0, 319.0, BORE, BORE)?;
    let spindle = cut(shapes, &blank, &[&seat, &through])?;
    let outside: f64 = STEPS.iter().map(|(a, b, r, s)| frustum(b - a, *r, *s)).sum();
    let inside = frustum(long, SEAT, BORE) + frustum(318.0 + 14.0 - long, BORE, BORE);
    let volume = measure(shapes, &spindle)?.volume;
    stage.proof("Steel in the spindle", volume, "mm³", outside - inside);

    stage.step("Centre", "A cone with a tip holds the work; behind it a cone fits the seat exactly.");
    let shapes = &mut stage.shapes;
    let height = SEAT / (values.angle("point")? / 2.0).tan();
    let pulled = values.number("pulled")?;
    let base = -14.0 - pulled;
    let tip = along(shapes, base - height, base, 0.0, SEAT)?;
    let shank_long = 0.8 * long;
    let shank = along(shapes, base, base + shank_long, SEAT, SEAT - 0.8 * (SEAT - BORE))?;
    let centre = join(shapes, &[&tip, &shank])?;
    let volume = measure(shapes, &centre)?.volume;
    let shank_volume = frustum(shank_long, SEAT, SEAT - 0.8 * (SEAT - BORE));
    stage.proof("Steel in the centre", volume, "mm³", frustum(height, 0.0, SEAT) + shank_volume);

    let grooves = values.count("grooves")?;
    stage.step("Pulley", format!("{grooves} steps of falling size. Each V groove is left between two cones."));
    let shapes = &mut stage.shapes;
    let (pulley, expected) = pulley(shapes, grooves)?;
    let volume = measure(shapes, &pulley)?.volume;
    stage.proof("Metal in the pulley", volume, "mm³", expected);

    stage.step("Lock nut", "A short cylinder with six holes for a hook spanner holds the pulley.");
    let shapes = &mut stage.shapes;
    let disc = along(shapes, 297.0, 309.0, 27.0, 27.0)?;
    let mut tools = vec![along(shapes, 296.0, 310.0, 17.0, 17.0)?];
    for number in 0..6 {
        let angle = PI / 3.0 * f64::from(number) + PI / 6.0;
        let place = Vec3::new(0.0, angle.cos(), angle.sin()) * 22.5;
        let ends = [296.0, 303.0].map(|x| End { centre: Vec3::X * x + place, radius: 2.5 });
        tools.push(cone(shapes, ends[0], ends[1])?);
    }
    let nut = cut(shapes, &disc, &tools.iter().collect::<Vec<_>>())?;

    stage.step("Cut in half", "A second set without the front half, to look inside.");
    let parts = [
        ("Spindle", Look::Steel, spindle),
        ("Centre", Look::Brass, centre),
        ("Pulley", Look::Blue, pulley),
        ("Lock nut", Look::Black, nut),
    ];
    let front = block(&mut stage.shapes, Vec3::new(-200.0, -100.0, -100.0), Vec3::new(400.0, 0.0, 100.0))?;
    let aside = Matrix { origin: Vec3::new(10.0, -150.0, -75.0), ..Matrix::IDENTITY };
    for (name, look, body) in parts {
        let half = cut(&stage.shapes, &body, &[&front])?;
        let half = moved(&mut stage.shapes, &half, &aside)?;
        stage.show(name, look, body)?;
        stage.show(format!("{name}, cut open"), look, half)?;
    }
    Ok(())
}

/// A cylinder or cone on the axis of the spindle, which is the x axis.
fn along(shapes: &mut Shapes, from: f64, to: f64, low: f64, high: f64) -> Result<Body> {
    cone(shapes, End { centre: Vec3::X * from, radius: low }, End { centre: Vec3::X * to, radius: high })
}

/// The volume of a cone that is cut off.
fn frustum(height: f64, low: f64, high: f64) -> f64 {
    PI * height * (low * low + low * high + high * high) / 3.0
}

/// The stepped pulley and the metal that it holds. It begins at the shoulder of the spindle.
fn pulley(shapes: &mut Shapes, grooves: u32) -> Result<(Body, f64)> {
    // Half of the width of a groove at the rim, how deep it is, and the width of one step.
    const HALF: f64 = 6.0;
    const DEPTH: f64 = 10.0;
    const WIDE: f64 = 60.0;
    let (mut pieces, mut volume) = (Vec::new(), 0.0);
    let step = WIDE / f64::from(grooves);
    for number in 0..grooves {
        let outer = 52.0 - 9.0 * f64::from(number);
        let start = 236.0 + step * f64::from(number);
        let middle = start + step / 2.0;
        let ends = [start, middle - HALF, middle, middle + HALF, start + step];
        let radii = [outer, outer, outer - DEPTH, outer, outer];
        for i in 0..4 {
            pieces.push(along(shapes, ends[i], ends[i + 1], radii[i], radii[i + 1])?);
            volume += frustum(ends[i + 1] - ends[i], radii[i], radii[i + 1]);
        }
    }
    let solid = join(shapes, &pieces.iter().collect::<Vec<_>>())?;
    let bore = along(shapes, 235.0, 297.0, 17.0, 17.0)?;
    Ok((cut(shapes, &solid, &[&bore])?, volume - frustum(WIDE, 17.0, 17.0)))
}
