// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A belt drive: the belt touches both pulleys and an idler presses on its lower run, all held by rules.

use super::{drawing, flat, pt, segment};
use crate::draw::{at, block, border, circle, level, raise, rod, round_hole, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3, curve,
    sketch::{
        self,
        solver::{Along, Constraint, CurveId, Size, Sketch},
    },
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "belt_drive",
    name: "Belt drive with idler",
    about: "A small motor pulley drives a large one by a flat belt, and an idler below the middle of the lower run \
            keeps it tight. The belt is not drawn to size: rules make its straight runs touch the pulleys, offset its \
            back by the thickness and put the idler where it belongs.",
    look_at: "The sheet beside shows the rough drawing: nothing touches anything there. Change the two pulley sizes \
              and the belt stays tangent to both, and the idler follows the middle of the lower run.",
    variants: &[
        "concentric",
        "equal",
        "points level or upright to each other",
        "middle of a line",
        "tangent: line, circle, arc",
        "offset, one or two sides",
        "fixed in place",
        "offset of lines and arcs",
    ],
    settings: &[
        Setting::length("motor", "Radius of the motor pulley", 12.0, 10.0, 18.0),
        Setting::length("driven", "Radius of the driven pulley", 25.0, 22.0, 30.0),
        Setting::length("distance", "Distance between the shafts", 84.0, 70.0, 100.0),
        Setting::length("belt", "Thickness of the belt", 3.0, 2.0, 4.0),
    ],
    build,
};

const IDLER: f64 = 7.0;
const BORE: f64 = 4.0;
const WIDE: f64 = 9.0;

/// The pulleys with their bores, the belt inside and outside, the idler and the place on the belt under which it sits.
struct Drive {
    sketch: Sketch,
    centres: [usize; 3],
    pulleys: [usize; 2],
    bores: [usize; 2],
    idler: usize,
    middle: usize,
    /// Upper run, lower run, motor bend, driven bend; inside and outside.
    inner: [CurveId; 4],
    outer: [CurveId; 4],
}

/// The drawing by eye: two circles that are not level and a belt that touches nothing.
fn rough() -> Drive {
    let mut sketch = Sketch::default();
    let motor = sketch.fixed_point(0.0, 0.0);
    let driven = sketch.point(74.0, 15.0);
    let idler_at = sketch.point(28.0, -36.0);
    let pulleys = [sketch.circle(motor, 17.0), sketch.circle(driven, 18.0)];
    let bores = [sketch.circle(motor, 5.0), sketch.circle(driven, 3.0)];
    let idler = sketch.circle(idler_at, 5.0);
    let middle = sketch.point(40.0, -22.0);
    let mut loops = Vec::new();
    for (grow, shift) in [(0.0, 0.0), (6.0, 1.0)] {
        let [a, b] = [motor, driven];
        let ends = [(-9.0, 19.0 + grow), (64.0, 35.0 + grow), (8.0, -12.0 - grow), (86.0 + shift, -13.0 - grow)]
            .map(|(x, y)| sketch.point(x, y));
        let [top_left, top_right, low_left, low_right] = ends;
        let centres = [a, b].map(|c| {
            let p = sketch.points[c].at;
            sketch.point(p.x + 5.0 - 2.0 * shift, p.y - 4.0)
        });
        let upper = sketch.line(top_left, top_right);
        let lower = sketch.line(low_left, low_right);
        let first = sketch.arc(centres[0], top_left, low_left);
        let second = sketch.arc(centres[1], low_right, top_right);
        loops.push([upper, lower, first, second]);
    }
    let (inner, outer) = (loops[0], loops[1]);
    Drive { sketch, centres: [motor, driven, idler_at], pulleys, bores, idler, middle, inner, outer }
}

/// The belt's rules: each run meets its bends in their direction, the bends sit on the pulleys, the back is offset.
fn rules(drive: &mut Drive) -> usize {
    let sketch = &mut drive.sketch;
    for belt in [drive.inner, drive.outer] {
        let [upper, lower, first, second] = belt;
        for (run, bend) in [(upper, first), (lower, first), (lower, second), (upper, second)] {
            sketch.constrain(Constraint::Tangent(run, bend));
        }
    }
    for (bend, pulley) in [(drive.inner[2], drive.pulleys[0]), (drive.inner[3], drive.pulleys[1])] {
        sketch.constrain(Constraint::Concentric(bend, pulley));
        sketch.constrain(Constraint::Equal(bend, pulley));
    }
    for (bend, pulley) in [(drive.outer[2], drive.pulleys[0]), (drive.outer[3], drive.pulleys[1])] {
        sketch.constrain(Constraint::Concentric(bend, pulley));
    }
    let pairs = drive.inner.iter().copied().zip(drive.outer).collect();
    sketch.constrain(Constraint::Offset(pairs))
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (motor, driven) = (values.number("motor")?, values.number("driven")?);
    let (apart, belt) = (values.number("distance")?, values.number("belt")?);

    stage.step("Rough drawing", "Circles for the pulleys and loose lines and arcs for the belt, drawn by eye.");
    let drawn = rough();
    let beside = Vec3::new(apart + driven + 40.0, -8.0, -6.0);
    let sheet = rounded_rectangle(at(-24.0, -44.0), at(104.0, 40.0), 5.0)?;
    let under = echoes_kernel::Frame { origin: beside - Vec3::Z * 2.0, ..Frame::WORLD };
    let sheet = raise(&mut stage.shapes, &under, &[sheet], 1.2)?;
    stage.show("Sheet with the rough drawing", Look::White, sheet)?;
    let lying = |origin: Vec3| Matrix { origin, ..Matrix::IDENTITY };
    let wires = drawing(stage, &drawn.sketch, &lying(beside), 0.9)?;
    stage.mark("Rough drawing", wires)?;
    let above = drawing(stage, &drawn.sketch, &lying(Vec3::new(0.0, 0.0, WIDE + 8.0)), 0.6)?;
    stage.before("Rough drawing above the drive", above)?;

    stage.step("Rules", "Level shafts, runs that touch the bends, bends on the pulleys, equal bores and an idler.");
    let mut drive = rough();
    let offset = rules(&mut drive);
    let sketch = &mut drive.sketch;
    let [m, d, idler_at] = drive.centres;
    sketch.constrain(Constraint::HorizontalPoints(m, d));
    sketch.constrain(Constraint::Equal(drive.bores[0], drive.bores[1]));
    sketch.constrain(Constraint::MidPoint(drive.middle, drive.inner[1]));
    sketch.constrain(Constraint::VerticalPoints(drive.middle, idler_at));
    sketch.constrain(Constraint::Tangent(drive.idler, drive.outer[1]));
    sketch.dimension(Size::Distance { from: m, to: d, along: Along::Horizontal }, apart);
    for (curve, radius) in [(drive.pulleys[0], motor), (drive.pulleys[1], driven), (drive.bores[0], BORE)] {
        sketch.dimension(Size::Radius(curve), radius);
    }
    sketch.dimension(Size::Radius(drive.idler), IDLER);
    sketch.dimension(Size::OffsetOf(offset), belt);
    let state = sketch.solve().map_err(Error::from)?;

    let lean = ((driven - motor) / apart).asin();
    let run = (apart * apart - (driven - motor).powi(2)).sqrt();
    let length = |curve: CurveId| sketch.measure(&Size::Length(curve)).map_err(Error::refused);
    let whole = length(drive.inner[0])? + length(drive.inner[1])? + length(drive.inner[2])? + length(drive.inner[3])?;
    let formula = 2.0 * run + motor * (PI - 2.0 * lean) + driven * (PI + 2.0 * lean);
    stage.proof("Length of a straight run", length(drive.inner[0])?, "mm", run);
    stage.proof("Length of the belt on the pulleys", whole, "mm", formula);
    let idler = sketch.points[idler_at].at;
    let along = apart / 2.0 - (motor + driven) / 2.0 * lean.sin();
    let below = -(motor + belt + IDLER + along * lean.sin()) / lean.cos();
    stage.proof("Idler below the middle of the lower run", idler.y, "mm", below);
    stage.proof("Directions that can still move", state.free as f64, "", 0.0);

    stage.step("Belt", "The two solved loops as one band.");
    let loop_of = |curves: [CurveId; 4], hole: bool| -> Result<sketch::Border> {
        let [upper, lower, first, second] = curves;
        let mut pieces = vec![segment(sketch, lower)?, segment(sketch, second)?];
        let back = segment(sketch, upper)?;
        pieces.push(curve::Segment { start: back.end, end: back.start, ..back });
        pieces.push(segment(sketch, first)?);
        if hole {
            pieces.reverse();
            pieces = pieces.iter().map(|p| curve::Segment { start: p.end, end: p.start, ..p.clone() }).collect();
        }
        Ok(border(pieces))
    };
    let band = [loop_of(drive.outer, false)?, loop_of(drive.inner, true)?];
    let band = raise(&mut stage.shapes, &level(0.0), &band, WIDE)?;
    stage.show("Belt", Look::Black, band)?;

    stage.step("Pulleys and base", "Pulleys with spoke holes on their shafts, the idler and a base plate.");
    let mut shafts = Vec::new();
    for ((centre, radius), (name, look)) in
        [(m, motor), (d, driven)].into_iter().zip([("Motor pulley", Look::Brass), ("Driven pulley", Look::Aluminium)])
    {
        let c = pt(sketch, centre);
        let mut outline = vec![circle(c, radius - 0.05), round_hole(c, BORE)];
        let spokes = if radius > 20.0 { 6 } else { 4 };
        let hole = (radius - BORE) * 0.2;
        for k in 0..spokes {
            let turn = TAU * f64::from(k) / f64::from(spokes) + 0.4;
            let out = (radius + BORE) / 2.0;
            outline.push(round_hole(c + at(turn.cos() * out, turn.sin() * out), hole));
        }
        let pulley = raise(&mut stage.shapes, &level(0.0), &outline, WIDE)?;
        stage.show(name, look, pulley)?;
        shafts.push(rod(&mut stage.shapes, c - Vec3::Z * 3.0, c + Vec3::Z * (WIDE + 3.0), BORE - 0.1)?);
    }
    let c = flat(idler);
    let wheel = raise(&mut stage.shapes, &level(0.0), &[circle(c, IDLER - 0.05), round_hole(c, 2.5)], WIDE)?;
    stage.show("Idler", Look::Yellow, wheel)?;
    shafts.push(rod(&mut stage.shapes, c - Vec3::Z * 3.0, c + Vec3::Z * (WIDE + 3.0), 2.4)?);
    stage.show("Shafts", Look::Steel, together(&shafts)?)?;
    let low = Vec3::new(-motor - 10.0, idler.y - IDLER - 6.0, -8.0);
    let base = block(&mut stage.shapes, low, Vec3::new(apart + driven + 10.0, driven + belt + 7.0, -3.05))?;
    stage.show("Base", Look::Blue, base)?;
    Ok(())
}
