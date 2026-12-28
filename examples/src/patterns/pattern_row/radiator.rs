// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! One section, many times: a column radiator whose length is given for the whole row.

use crate::draw::{arrow, block, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3, cut, join, measure, moved,
    pattern::{self, Row, copies, joined, rows},
    solid::{self, End, cone},
};

pub(super) const EXAMPLE: Example = Example {
    key: "radiator",
    name: "Column radiator",
    about: "A heating radiator is one cast section, repeated until the wall below the window is filled. Only the blue \
            section on the right is drawn: a row behind each other makes its tubes, and a second row makes the \
            radiator. The second row is given by its total length, so the gap follows from the number of sections.",
    look_at: "Change the number of sections: the arrow below, from the first middle to the last one, keeps its length. \
              With 3 tubes the original is the middle one; with 2 or 4 there is no middle, and one copy more lies on \
              the far side.",
    variants: &["one direction", "symmetric, odd number", "symmetric, even number", "by total length"],
    settings: &[
        Setting::count("sections", "Sections", 11, 6, 14),
        Setting::length("length", "From the first section to the last", 520.0, 480.0, 700.0),
        Setting::count("tubes", "Tubes behind each other", 3, 2, 4),
        Setting::length("height", "Height", 420.0, 250.0, 600.0),
    ],
    build,
};

/// Radius of a tube, and from one tube to the one behind it.
const TUBE: f64 = 12.5;
const DEEP: f64 = 36.0;
/// Height and thickness of the hollow heads that join the tubes of a section, and the radius of the necks between two.
const HEAD: f64 = 42.0;
const THICK: f64 = 31.0;
const NECK: f64 = 15.0;
/// How high the radiator hangs above the floor.
const FLOOR: f64 = 90.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (sections, tubes) = (values.count("sections")?, values.count("tubes")?);
    let (length, height) = (values.number("length")?, values.number("height")?);
    let (low, high) = (FLOOR + HEAD / 2.0, FLOOR + height - HEAD / 2.0);

    stage.step("One tube", "A round tube of 25 mm. It is the original of the first row.");
    let tube = rod(&mut stage.shapes, Vec3::Z * low, Vec3::Z * high, TUBE)?;
    stage.before("One tube", tube.clone())?;

    stage.step(
        "Tubes behind each other",
        format!("{tubes} tubes, one every {DEEP} mm, to both sides of the original: the pattern is symmetric."),
    );
    let deep = Row { direction: Vec3::Y, count: tubes, spacing: DEEP, symmetric: true };
    let places = rows(&deep, None)?;
    let tubes_joined = joined(&mut stage.shapes, &[&tube], &places)?;

    stage.step("Heads", "Two round boxes join the tubes, and short necks reach to the next section.");
    // An even number has one more on the far side, so the middle of the row is not the original.
    let middle = if tubes % 2 == 0 { DEEP / 2.0 } else { 0.0 };
    let half = DEEP * f64::from(tubes - 1) / 2.0 + HEAD / 2.0 - 2.0;
    let spacing = length / f64::from(sections - 1);
    let mut section = tubes_joined;
    for z in [low, high] {
        let head = head(&mut stage.shapes, middle, half, z)?;
        let reach = Vec3::X * (spacing / 2.0);
        let at = Vec3::new(0.0, middle, z);
        let neck = rod(&mut stage.shapes, at - reach, at + reach, NECK)?;
        section = join(&stage.shapes, &[&section, &head, &neck])?;
    }
    let one = measure(&stage.shapes, &section)?.volume;

    stage.step(
        "Row of sections",
        format!("{sections} sections over {length} mm, so one every {spacing:.1} mm. They touch and become one body."),
    );
    let row = Row::over(Vec3::X, sections, length, false)?;
    let whole = joined(&mut stage.shapes, &[&section], &rows(&row, None)?)?;
    // The necks only touch, so nothing is lost where two sections meet.
    let volume = measure(&stage.shapes, &whole)?.volume;
    stage.proof("Volume of the radiator", volume, "mm³", one * f64::from(sections));
    stage.note("From section to section", spacing, "mm");
    stage.show("Radiator", Look::White, whole)?;
    let aside = Matrix { origin: Vec3::X * (length + 190.0), ..Matrix::IDENTITY };
    let single = moved(&mut stage.shapes, &section, &aside)?;
    stage.show("The section that is repeated", Look::Blue, single)?;

    stage.step("Fittings", "Valve, vent, pipes and feet, so that it looks like one that is in use.");
    let ends = [-spacing / 2.0, length + spacing / 2.0];
    fittings(stage, ends, middle, [low, high])?;
    feet(stage, length, middle, half)?;

    stage.step(
        "Total length",
        "The arrow is as long as the row: from the middle of the first section to that of the last.",
    );
    let (y, z) = (middle - half - 25.0, 8.0);
    let (from, to) = (Vec3::new(0.0, y, z), Vec3::new(length, y, z));
    let centre = (from + to) * 0.5;
    let there = arrow(&mut stage.shapes, centre + Vec3::X, to, 5.0)?;
    let back = arrow(&mut stage.shapes, centre - Vec3::X, from, 5.0)?;
    stage.mark("Total length", together(&[there, back])?)
}

/// A box with round ends, lying behind the front.
fn head(shapes: &mut Shapes, middle: f64, half: f64, z: f64) -> Result<Body> {
    let side = Frame { origin: Vec3::new(-THICK / 2.0, middle, z), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let (corner, radius) = (Vec3::new(half, HEAD / 2.0, 0.0), HEAD / 2.0 - 1.0);
    raise(shapes, &side, &[rounded_rectangle(-corner, corner, radius)?], THICK)
}

fn fittings(stage: &mut Stage, ends: [f64; 2], y: f64, [low, high]: [f64; 2]) -> Result<()> {
    let at = |x: f64, z: f64| Vec3::new(x, y, z);
    let shapes = &mut stage.shapes;
    let [left, right] = ends;
    // Both pipes come out of the floor and turn into the lower head.
    let mut pipes = Vec::new();
    for (end, out) in [(left, left - 36.0), (right, right + 36.0)] {
        let up = rod(shapes, at(out, 0.0), at(out, low), 8.0)?;
        let across = rod(shapes, at(out, low), at(end, low), 8.0)?;
        let nut = rod(shapes, at(out * 0.6 + end * 0.4, low), at(end, low), 13.0)?;
        let elbow = solid::sphere(shapes, at(out, low), 14.0)?;
        pipes.push(join(shapes, &[&up, &across, &nut, &elbow])?);
    }
    let vent = rod(shapes, at(right, high), at(right + 14.0, high), 9.0)?;
    let cap = rod(shapes, at(left - 8.0, high), at(left, high), 13.0)?;
    pipes.extend([vent, cap]);

    // The knob has grips: a row would not do here, so its cuts are written by hand as a turn.
    let (from, to) = (at(left - 52.0, low), at(left - 104.0, low));
    let knob = cone(shapes, End { centre: from, radius: 21.0 }, End { centre: to, radius: 18.0 })?;
    let grip = rod(shapes, from + Vec3::Z * 23.0 + Vec3::X * 20.0, to + Vec3::Z * 21.0 - Vec3::X * 20.0, 4.0)?;
    let turn = echoes_kernel::Axis { origin: from, direction: Vec3::X };
    let grips = copies(shapes, &grip, &pattern::circle(&turn, 12, std::f64::consts::TAU, false)?)?;
    let knob = cut(shapes, &knob, &grips.iter().collect::<Vec<_>>())?;
    stage.show("Pipes and plugs", Look::Brass, together(&pipes)?)?;
    stage.show("Valve knob", Look::Red, knob)
}

/// Two feet below the second and the last but one third of the row.
fn feet(stage: &mut Stage, length: f64, y: f64, half: f64) -> Result<()> {
    let mut feet = Vec::new();
    for x in [length * 0.2, length * 0.8] {
        let shapes = &mut stage.shapes;
        let (low, high) = (Vec3::new(x - 14.0, y - half, 0.0), Vec3::new(x + 14.0, y + half, 6.0));
        let sole = block(shapes, low, high)?;
        let leg = rod(shapes, Vec3::new(x, y, 0.0), Vec3::new(x, y, FLOOR - 9.0), 9.0)?;
        let tray = block(shapes, low + Vec3::Z * (FLOOR - 9.0), high + Vec3::Z * (FLOOR - 7.0))?;
        feet.push(join(shapes, &[&sole, &leg, &tray])?);
    }
    stage.show("Feet", Look::Black, together(&feet)?)
}
