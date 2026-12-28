// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pocket calculator: one key is drawn, the rest of the keypad is its linked rectangular pattern.

use super::{ROWS, dashes, on_face, pieces};
use crate::draw::{at, block, level, raise, rectangle, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec3, cut,
    sketch::{
        self, Curve, CurveKind, Drawing,
        edit::{Row, pattern_rows},
        solver::Entity,
    },
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "calculator",
    name: "Pocket calculator",
    about: "A calculator whose keypad was drawn with one key. That key was repeated in columns and rows. The first \
            draft was a small square key; then only the drawn key got its real size and round corners, and all the \
            others took them over, because they are linked to it.",
    look_at: "The orange squares on the keys are the first draft. The yellow outline is the one key that was changed. \
              Change its width or corners, or the number of keys.",
    variants: &[ROWS],
    settings: &[
        Setting::length("wide", "Width of a key", 12.0, 8.0, 13.0),
        Setting::length("high", "Height of a key", 9.5, 8.0, 10.5),
        Setting::length("round", "Radius of the key corners", 3.0, 1.0, 3.5),
        Setting::count("columns", "Columns of keys", 4, 3, 5),
        Setting::count("rows", "Rows of keys", 5, 3, 6),
    ],
    build,
};

/// From one key to the next, and the height of the case.
const ACROSS: f64 = 16.0;
const UP: f64 = 13.0;
const CASE: f64 = 10.0;

/// Where the twelve points of a key belong: the middle of each round corner, then the eight ends.
fn places(wide: f64, high: f64, round: f64) -> [Vec3; 12] {
    let (x, y, r) = (wide / 2.0, high / 2.0, round);
    [
        at(-x + r, -y + r),
        at(x - r, -y + r),
        at(x - r, y - r),
        at(-x + r, y - r),
        at(-x + r, -y),
        at(x - r, -y),
        at(x, -y + r),
        at(x, y - r),
        at(x - r, y),
        at(-x + r, y),
        at(-x, y - r),
        at(-x, -y + r),
    ]
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wide, high) = (values.number("wide")?, values.number("high")?);
    let round = values.number("round")?;
    let (columns, rows) = (values.count("columns")?, values.count("rows")?);

    stage.step("Draw one key", "Four lines and four arcs, at first a small square.");
    let mut drawing = Drawing::default();
    let points: Vec<u32> = places(7.0, 7.0, 0.6).iter().map(|&p| drawing.point(p)).collect();
    for k in 0..4 {
        let side = CurveKind::Line { start: points[4 + 2 * k], end: points[5 + 2 * k] };
        let corner = CurveKind::Arc {
            centre: points[(k + 1) % 4],
            start: points[5 + 2 * k],
            end: points[4 + 2 * ((k + 1) % 4)],
        };
        for kind in [side, corner] {
            drawing.curves.push(Curve { kind, construction: false, reference: false });
        }
    }

    stage.step("Repeat it", format!("{columns} columns {ACROSS} mm apart and {rows} rows {UP} mm apart, linked."));
    let original: Vec<u32> = (0..8).collect();
    let what: Vec<Entity> = (0..8).map(Entity::Curve).collect();
    let across = Row { direction: Vec3::X, count: columns, spacing: ACROSS, symmetric: false };
    let up = Row { direction: Vec3::Y, count: rows, spacing: UP, symmetric: false };
    let linked = pattern_rows(&mut drawing, &what, &across, Some(&up), &[])?;
    let all: Vec<u32> = original.iter().copied().chain(linked.curves()).collect();
    let draft = pieces(&drawing, &all)?;

    stage.step(
        "Change the drawn key",
        format!("It becomes {wide} x {high} mm with corners of {round} mm; the rest follows."),
    );
    for (&number, p) in points.iter().zip(places(wide, high, round)) {
        drawing.points[number as usize] = p;
    }
    linked.follow(&mut drawing)?;

    let span = at(f64::from(columns - 1) * ACROSS, f64::from(rows - 1) * UP);
    let low = at(-ACROSS / 2.0 - 4.0, -UP / 2.0 - 4.0);
    let top = at(span.x + ACROSS / 2.0 + 4.0, span.y + UP / 2.0 + 30.0);
    stage.step("Case", "A flat case around the keys, with a sunk window for the figures.");
    let case = raise(&mut stage.shapes, &level(0.0), &[rounded_rectangle(low, top, 7.0)?], CASE)?;
    let window = [at(low.x + 6.0, span.y + UP / 2.0 + 5.0), at(top.x - 6.0, top.y - 6.0)];
    let hollow = raise(&mut stage.shapes, &level(CASE - 2.0), &[rectangle(window[0], window[1])?], 4.0)?;
    let case = cut(&stage.shapes, &case, &[&hollow])?;
    stage.show("Case", Look::Blue, case)?;
    let glass = rectangle(window[0] + at(0.2, 0.2), window[1] - at(0.2, 0.2))?;
    let glass = raise(&mut stage.shapes, &level(CASE - 1.95), &[glass], 1.0)?;
    stage.show("Display", Look::Black, glass)?;

    stage.step("Keys", "Every outline of the pattern becomes a key; the right column is for the operations.");
    let found = sketch::areas(&drawing)?;
    let keys = found.iter().filter(|area| area.borders.len() == 1);
    let (mut digits, mut signs, mut total) = (Vec::new(), Vec::new(), 0.0);
    for area in keys {
        total += area.size;
        let key = raise(&mut stage.shapes, &level(CASE + 0.05), &area.borders, 3.0)?;
        if area.centre.x > span.x - 1.0 { signs.push(key) } else { digits.push(key) }
    }
    let one = wide * high - (4.0 - PI) * round * round;
    stage.proof("Area of all keys", total, "mm²", f64::from(columns * rows) * one);
    stage.show("Number keys", Look::White, together(&digits)?)?;
    stage.show("Operation keys", Look::Yellow, together(&signs)?)?;
    let figures = digits_on(&mut stage.shapes, window[1] - at(5.0, 3.0))?;
    stage.show("Figures", Look::Green, figures)?;

    let face = level(CASE + 3.05);
    let old = on_face(&mut stage.shapes, &face, 0.05, &dashes(&draft, 3.5)?, 0.7)?;
    stage.mark("Square first draft of every key", old)?;
    let new = on_face(&mut stage.shapes, &face, 0.05, &pieces(&drawing, &original)?, 1.2)?;
    stage.show("The drawn key after the change", Look::Yellow, new)
}

/// Three figures of bars, as on a small display: "128".
fn digits_on(shapes: &mut echoes_kernel::Shapes, corner: Vec3) -> Result<echoes_kernel::Body> {
    // Which of the seven bars of a figure are lit: top, upper right, lower right, bottom, lower left, upper left, middle.
    const LIT: [&[usize]; 3] = [&[1, 2], &[0, 1, 3, 4, 6], &[0, 1, 2, 3, 4, 5, 6]];
    let bars = [
        [(0.8, 9.0), (4.2, 10.0)],
        [(4.3, 5.3), (5.2, 8.9)],
        [(4.3, 1.1), (5.2, 4.7)],
        [(0.8, 0.0), (4.2, 1.0)],
        [(-0.2, 1.1), (0.7, 4.7)],
        [(-0.2, 5.3), (0.7, 8.9)],
        [(0.8, 4.5), (4.2, 5.5)],
    ];
    let mut solids = Vec::new();
    for (place, lit) in LIT.iter().enumerate() {
        let origin = corner - at(8.0 * (3 - place) as f64, 10.0);
        for &bar in *lit {
            let [a, b] = bars[bar].map(|(x, y)| origin + at(x, y));
            let height = Vec3::Z * (CASE - 0.9);
            solids.push(block(shapes, a + height, b + height + Vec3::Z * 0.4)?);
        }
    }
    if solids.is_empty() {
        return Err(Error::broken("no figures"));
    }
    together(&solids)
}
