// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What is done in the flat pattern: cuts, tabs, punches, pressed forms, rips, notches, the pattern and the lofted flange.

use crate::bends::bent;
use crate::common::{rectangle, round_hole};
use crate::rules::{INF, NAN, NO, broken, done, plate};
use crate::table::{Row, run};
use num::{Result, Vec2};
use sheet::{Form, FormKind, LoftStyle, LoftedFlange, Mark, Punch, Rule, rows};

fn mid() -> Vec2 {
    Vec2::new(20.0, 15.0)
}

fn x() -> Vec2 {
    Vec2::new(1.0, 0.0)
}

fn punch(punch: Punch) -> Result<()> {
    done(plate().punch(&punch, &[mid()], x()))
}

fn press(kind: FormKind) -> Result<()> {
    done(plate().press(&[Form { panel: 0, at: mid(), along: x(), up: true, kind }]))
}

fn loft() -> LoftedFlange {
    let lower = rectangle(0.0, 0.0, 40.0, 40.0);
    LoftedFlange::new(&Rule::new(1.0), lower, rectangle(10.0, 10.0, 30.0, 30.0), 20.0)
}

#[test]
fn cuts_and_punches() {
    let rows_table: &[Row] = &[
        ("cut all", || done(plate().cut(&[rectangle(-1.0, -1.0, 41.0, 31.0)])), "nothing is left"),
        ("cut in two", || done(plate().cut(&[rectangle(10.0, -1.0, 11.0, 31.0)])), "pieces"),
        ("cut NaN", || done(plate().cut(&[broken()])), ""),
        ("cut huge", || done(plate().cut(&[rectangle(-1e300, -1e300, 1e300, 1e300)])), ""),
        ("tab panel", || done(plate().tab(NO, &[rectangle(0.0, 0.0, 1.0, 1.0)])), "no panel"),
        ("tab apart", || done(plate().tab(0, &[rectangle(100.0, 0.0, 101.0, 1.0)])), ""),
        ("tab NaN", || done(plate().tab(0, &[broken()])), ""),
        ("tab huge", || done(plate().tab(0, &[rectangle(0.0, 0.0, 1e300, 1.0)])), ""),
        ("round 0", || punch(Punch::Round { radius: 0.0 }), "above 0"),
        ("round NaN", || punch(Punch::Round { radius: NAN }), "above 0"),
        ("round huge", || punch(Punch::Round { radius: 1e300 }), "above 0"),
        ("slot short", || punch(Punch::Slot { length: 2.0, width: 3.0 }), "longer"),
        ("rectangle corner", || punch(Punch::Rectangle { length: 4.0, width: 2.0, corner: 2.0 }), "meet"),
        ("rectangle corner NaN", || punch(Punch::Rectangle { length: 4.0, width: 2.0, corner: NAN }), "above 0"),
        ("regular 2", || punch(Punch::Regular { sides: 2, radius: 1.0 }), "sides"),
        ("regular 4e9", || punch(Punch::Regular { sides: u32::MAX, radius: 1.0 }), "sides"),
        ("flattened", || punch(Punch::Flattened { radius: 2.0, flat: 3.0 }), "flat side"),
        ("flattened NaN", || punch(Punch::Flattened { radius: 2.0, flat: NAN }), "flat side"),
        ("outline at NaN", || done(Punch::Round { radius: 1.0 }.outline(Vec2::new(NAN, 0.0), x())), "no number"),
        ("outline along 0", || done(Punch::Round { radius: 1.0 }.outline(mid(), Vec2::ZERO)), "direction"),
        ("punch beside", || done(plate().punch(&Punch::Round { radius: 1.0 }, &[Vec2::new(99.0, 0.0)], x())), "beside"),
        ("rows NaN", || done(rows(mid(), x(), [NAN, 1.0], [2, 2], false)), "finite"),
        ("rows too many", || done(rows(mid(), x(), [1.0, 1.0], [NO, NO], false)), "at most"),
        ("rows at NaN", || done(rows(Vec2::new(NAN, 0.0), x(), [1.0; 2], [2, 2], false)), "no number"),
    ];
    run(rows_table);
    // A row without holes, however many rows of them, is no hole
    assert!(rows(mid(), x(), [1.0, 1.0], [0, usize::MAX], true).unwrap().is_empty());
    assert!(rows(mid(), x(), [1.0, 1.0], [usize::MAX, 0], true).unwrap().is_empty());
}

#[test]
fn pressed_forms() {
    let rows_table: &[Row] = &[
        (
            "panel",
            || {
                let kind = FormKind::Bead { length: 8.0, width: 8.0, height: 1.5 };
                done(plate().press(&[Form { panel: NO, at: mid(), along: x(), up: true, kind }]))
            },
            "no panel",
        ),
        ("bead 0", || press(FormKind::Bead { length: 0.0, width: 8.0, height: 1.0 }), "sizes"),
        ("bead NaN", || press(FormKind::Bead { length: 8.0, width: NAN, height: 1.0 }), "sizes"),
        ("bead short", || press(FormKind::Bead { length: 4.0, width: 8.0, height: 1.0 }), "long"),
        ("louvre flat", || press(FormKind::Louvre { length: 20.0, width: 8.0, height: 0.5 }), "does not open"),
        ("louvre huge", || press(FormKind::Louvre { length: 1e300, width: 8.0, height: 3.0 }), "sizes"),
        ("bridge narrow", || press(FormKind::Bridge { length: 3.0, width: 8.0, height: 4.0 }), "wide"),
        ("dimple steep", || press(FormKind::Dimple { radius: 8.0, height: 2.0, angle: 2.0, hole: 0.0 }), "steeper"),
        ("dimple hole", || press(FormKind::Dimple { radius: 8.0, height: 2.0, angle: 1.0, hole: NAN }), "hole"),
        ("collar wall", || press(FormKind::Collar { radius: 3.0, wall: 2.0, height: 3.0 }), "wall"),
        ("collar outside", || press(FormKind::Collar { radius: 30.0, wall: 0.5, height: 3.0 }), "border"),
        (
            "outline NaN",
            || {
                let kind = FormKind::Dimple { radius: NAN, height: 2.0, angle: 1.0, hole: 0.0 };
                done(Form { panel: 0, at: mid(), along: x(), up: true, kind }.outline())
            },
            "sizes",
        ),
        (
            "outline at NaN",
            || {
                let kind = FormKind::Bead { length: 8.0, width: 8.0, height: 1.5 };
                done(Form { panel: 0, at: Vec2::new(INF, 0.0), along: x(), up: true, kind }.outline())
            },
            "no number",
        ),
    ];
    run(rows_table);
}

#[test]
fn rips_notches_and_patterns() {
    let rows_table: &[Row] = &[
        ("rip gap 0", || done(plate().rip(Vec2::ZERO, mid(), 0.0)), "gap"),
        ("rip gap NaN", || done(plate().rip(Vec2::ZERO, mid(), NAN)), "gap"),
        ("rip same point", || done(plate().rip(mid(), mid(), 1.0)), "direction"),
        ("rip NaN", || done(plate().rip(Vec2::new(NAN, 0.0), mid(), 1.0)), ""),
        ("rip huge", || done(plate().rip(Vec2::ZERO, Vec2::new(1e300, 0.0), 1.0)), ""),
        ("rip gap huge", || done(plate().rip(Vec2::ZERO, mid(), 1e300)), ""),
        ("notched NaN", || done(bent().notched(NAN, 1.0)), "notch"),
        ("notched depth", || done(bent().notched(1.0, 1e300)), "notch"),
        ("notched width", || done(bent().notched(1e300, 1.0)), ""),
        ("mark NaN", || done(bent().flat_pattern()?.marks(Mark::Ends(NAN))), "length"),
        ("mark 0", || done(bent().flat_pattern()?.marks(Mark::Across(0.0))), "length"),
        ("mark infinite", || done(bent().flat_pattern()?.marks(Mark::Across(INF))), "length"),
        ("mark huge", || done(bent().flat_pattern()?.marks(Mark::Across(1e300))), "length"),
    ];
    run(rows_table);
}

#[test]
fn lofted_flanges() {
    let rows_table: &[Row] = &[
        ("height 0", || done(LoftedFlange { height: 0.0, ..loft() }.flat_pattern()), "height"),
        ("height NaN", || done(LoftedFlange { height: NAN, ..loft() }.flat_pattern()), "height"),
        ("height huge", || done(LoftedFlange { height: 1e300, ..loft() }.flat_pattern()), "height"),
        ("gap negative", || done(LoftedFlange { gap: -1.0, ..loft() }.flat_pattern()), "gap"),
        ("facets 0", || done(LoftedFlange { style: LoftStyle::Facets(0.0), ..loft() }.flat_pattern()), "facets"),
        ("facets NaN", || done(LoftedFlange { style: LoftStyle::Facets(NAN), ..loft() }.flat_pattern()), "facets"),
        ("lower empty", || done(LoftedFlange { lower: vec![], ..loft() }.flat_pattern()), ""),
        ("upper empty", || done(LoftedFlange { upper: vec![], ..loft() }.flat_pattern()), ""),
        (
            "lower a circle turning the other way",
            || done(LoftedFlange { lower: round_hole(Vec2::ZERO, 20.0), upper: vec![], ..loft() }.flat_pattern()),
            "",
        ),
        ("lower NaN", || done(LoftedFlange { lower: broken(), ..loft() }.flat_pattern()), ""),
        ("lower huge", || done(LoftedFlange { lower: rectangle(0.0, 0.0, 1e300, 1e300), ..loft() }.flat_pattern()), ""),
    ];
    run(rows_table);
}
