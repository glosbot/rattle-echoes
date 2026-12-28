// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pencil box from plywood: five panels with finger joints, cut flat and put together.

use super::{area, border_of, file_of, read};
use crate::draw::{at, level, polygon, raise, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Matrix, Result, Vec3, moved,
    sketch::Border,
    solid::{End, cone},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "pencil_box",
    name: "Pencil box from plywood",
    about: "A box for a laser cutter. The five panels are drawn flat with their finger joints and written as one DXF \
            file. Everything on the screen is made from the outlines read out of that file, and the area proves that \
            the joints fill the walls without a gap and without overlap.",
    look_at: "The flat sheet on the left is the file. The box on the right is the same five outlines, stood up and \
              pulled a little apart: each colour is one panel. Change the number of fingers, then close the gap to 0.",
    variants: &["write closed outlines with exact arcs"],
    settings: &[
        Setting::length("width", "Width of the box", 100.0, 70.0, 130.0),
        Setting::length("height", "Height of the box", 80.0, 60.0, 110.0),
        Setting::count("fingers", "Fingers on each joint", 3, 1, 5),
        Setting::length("apart", "Panels pulled apart", 9.0, 0.0, 20.0),
    ],
    build,
};

/// The thickness of the plywood, and the depth of the box.
const WOOD: f64 = 4.0;
const DEEP: f64 = 60.0;
const NAMES: [(&str, Look); 5] = [
    ("Bottom", Look::Wood),
    ("Front", Look::Red),
    ("Back", Look::Blue),
    ("Left", Look::Green),
    ("Right", Look::Yellow),
];

/// One edge of a panel: how long each stretch is and how deep it is cut in.
type Edge = Vec<(f64, f64, f64)>;

/// A panel `wide` by `high` from its four edges, counter-clockwise from the bottom one. A corner lies where the depths of
/// the two edges that meet there say.
fn panel(wide: f64, high: f64, edges: [Edge; 4]) -> Vec<Vec3> {
    let mut points: Vec<Vec3> = Vec::new();
    for (side, edge) in edges.iter().enumerate() {
        let length = if side % 2 == 0 { wide } else { high };
        let before = &edges[(side + 3) % 4];
        let after = &edges[(side + 1) % 4];
        let (first, last) = (before[before.len() - 1].2, length - after[0].2);
        for (number, &(from, to, depth)) in edge.iter().enumerate() {
            let from = if number == 0 { first } else { from };
            let to = if number == edge.len() - 1 { last } else { to };
            for s in [from, to] {
                let point = match side {
                    0 => at(s, depth),
                    1 => at(wide - depth, s),
                    2 => at(wide - s, high - depth),
                    _ => at(depth, high - s),
                };
                if points.last().is_none_or(|p| (*p - point).length() > 1e-9) {
                    points.push(point);
                }
            }
        }
    }
    if (points[0] - points[points.len() - 1]).length() < 1e-9 {
        points.pop();
    }
    // Points in the middle of a straight stretch say nothing.
    let n = points.len();
    let turns = |i: usize| (points[i] - points[(i + n - 1) % n]).cross(points[(i + 1) % n] - points[i]).z.abs() > 1e-9;
    (0..n).filter(|&i| turns(i)).map(|i| points[i]).collect()
}

/// The stretches from `WOOD` to `length - WOOD`, cut in turn: `first` says how deep the first one is.
fn fingers(length: f64, count: u32, first: f64) -> Edge {
    let parts = 2 * count - 1;
    let step = (length - 2.0 * WOOD) / f64::from(parts);
    let other = WOOD - first;
    let one = |i: u32| {
        let from = WOOD + step * f64::from(i);
        (from, from + step, if i.is_multiple_of(2) { first } else { other })
    };
    (0..parts).map(one).collect()
}

/// The five outlines, each in its own corner at the origin: bottom, front, back, left, right.
fn panels(wide: f64, high: f64, count: u32) -> [Vec<Vec3>; 5] {
    // The bottom keeps the first stretch of each edge, the walls leave it free.
    let under = |length| fingers(length, count, 0.0);
    let bottom = panel(wide, DEEP, [under(wide), under(DEEP), under(wide), under(DEEP)]);
    let wall = |length: f64, own: f64| {
        let down = fingers(length, count, WOOD);
        let up = fingers(high, count, own);
        let back: Edge = up.iter().rev().map(|&(from, to, depth)| (high - to, high - from, depth)).collect();
        panel(length, high, [down, up, vec![(0.0, length, 0.0)], back])
    };
    let (front, side) = (wall(wide, 0.0), wall(DEEP, WOOD));
    [bottom, front.clone(), front, side.clone(), side]
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wide, high) = (values.number("width")?, values.number("height")?);
    let (count, apart) = (values.count("fingers")?, values.number("apart")?);
    // Where each panel lies on the sheet: unfolded around the bottom.
    let space = 8.0;
    let spots =
        [at(0.0, 0.0), at(0.0, -high - space), at(0.0, DEEP + space), at(-DEEP - space, 0.0), at(wide + space, 0.0)];

    stage.step("Draw the panels", format!("Five outlines for {WOOD} mm plywood, with {count} fingers on each joint."));
    let drawn = panels(wide, high, count);
    let borders = drawn
        .iter()
        .zip(spots)
        .map(|(points, spot)| polygon(&points.iter().map(|p| *p + spot).collect::<Vec<_>>()))
        .collect::<Result<Vec<Border>>>()?;

    stage.step("Write the DXF file", "One layer of closed outlines. Everything after this comes out of its bytes.");
    let file = file_of(&borders)?;
    let outlines = read(&file)?;
    stage.note("Size of the file", file.len() as f64, "bytes");
    stage.proof("Outlines in the file", outlines.len() as f64, "", 5.0);
    let shell = wide * DEEP * high - (wide - 2.0 * WOOD) * (DEEP - 2.0 * WOOD) * (high - WOOD);
    let inside: f64 = outlines.iter().map(area).sum();
    stage.proof("Area in the file times 4 mm", inside * WOOD, "mm³", shell);

    stage.step("The sheet", "The five outlines as the cutter gets them, with the cut lines on top.");
    let left = -(wide + DEEP + 2.0 * space + 40.0);
    let sheet = Vec3::new(left, 0.0, 0.0);
    let mut lines = Vec::new();
    for (outline, (name, look)) in outlines.iter().zip(NAMES) {
        let cut = border_of(outline, sheet)?;
        lines.extend(cut.iter().map(|(_, piece)| piece.clone()));
        let flat = raise(&mut stage.shapes, &level(0.0), &[cut], WOOD)?;
        stage.show(format!("{name} on the sheet"), look, flat)?;
    }
    let up = Matrix { origin: Vec3::Z * (WOOD + 0.3), ..Matrix::IDENTITY };
    let cuts = wires(&mut stage.shapes, &lines, 0.8)?;
    let cuts = moved(&mut stage.shapes, &cuts, &up)?;
    stage.mark("Cut lines", cuts)?;

    stage.step("Put together", "The same outlines again, read back, stood up and pushed together along their fingers.");
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let sideways = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let places = [
        (level(0.0), -Vec3::Z),
        (Frame { origin: at(0.0, WOOD), ..upright }, -Vec3::Y),
        (Frame { origin: at(0.0, DEEP), ..upright }, Vec3::Y),
        (sideways, -Vec3::X),
        (Frame { origin: at(wide - WOOD, 0.0), ..sideways }, Vec3::X),
    ];
    for (((outline, spot), (place, way)), (name, look)) in outlines.iter().zip(spots).zip(places).zip(NAMES) {
        // Back to the corner of the panel itself.
        let own = border_of(outline, -spot)?;
        let place = Frame { origin: place.origin + way * apart + Vec3::Z * apart, ..place };
        let one = raise(&mut stage.shapes, &place, &[own], WOOD)?;
        stage.show(name, look, one)?;
    }

    stage.step("Pencils", "Five pencils stand in the finished box.");
    pencils(stage, wide, apart)
}

fn pencils(stage: &mut Stage, wide: f64, apart: f64) -> Result<()> {
    let looks = [Look::Red, Look::Green, Look::Blue, Look::Yellow, Look::Copper];
    let (mut tips, mut leads) = (Vec::new(), Vec::new());
    for (number, look) in looks.into_iter().enumerate() {
        let spot = at(wide * (0.16 + 0.17 * number as f64), if number % 2 == 0 { 22.0 } else { 38.0 });
        let corner = |k: u32| {
            let angle = TAU * f64::from(k) / 6.0;
            spot + at(angle.cos(), angle.sin()) * 4.0
        };
        let long = 118.0 + 7.0 * f64::from(number as u32 % 3);
        let hexagon = polygon(&(0..6).map(corner).collect::<Vec<_>>())?;
        let base = WOOD + apart;
        let body = raise(&mut stage.shapes, &level(base), &[hexagon], long)?;
        stage.show(format!("Pencil {}", number + 1), look, body)?;
        let end = |z: f64, radius: f64| End { centre: spot + Vec3::Z * z, radius };
        let (top, neck) = (base + long, 9.0);
        tips.push(cone(&mut stage.shapes, end(top + 0.1, 3.4), end(top + neck, 1.0))?);
        leads.push(cone(&mut stage.shapes, end(top + neck + 0.1, 1.0), end(top + neck + 4.0, 0.0))?);
    }
    stage.show("Sharpened wood", Look::Wood, together(&tips)?)?;
    stage.show("Leads", Look::Black, together(&leads)?)
}
