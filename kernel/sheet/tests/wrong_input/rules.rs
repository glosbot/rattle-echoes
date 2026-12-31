// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The rule of a sheet and its bend tables, and the flat sheet itself.

use crate::common::rectangle;
use crate::table::{Row, run};
use area2d::Border;
use geom::{Curve, Frame, Segment};
use num::{Result, Vec2, Vec3};
use sheet::{Allowance, BendTable, Contour, Relief, ReliefShape, Rule, Sheet, TableKind};
use std::f64::consts::{FRAC_PI_2, TAU};

pub const NAN: f64 = f64::NAN;
pub const INF: f64 = f64::INFINITY;
pub const NO: usize = 4_000_000_000;

pub fn done<T>(result: Result<T>) -> Result<()> {
    result.map(drop)
}

/// An outline whose first side begins at a place that is no number.
pub fn broken() -> Border {
    let mut border = rectangle(0.0, 0.0, 1.0, 1.0);
    let curve = Curve::Line { origin: Vec3::new(NAN, 0.0, 0.0), direction: Vec3::X };
    border[0].1 = Segment { curve, start: 0.0, end: 1.0 };
    border
}

/// A plate of 40 by 30 mm, 1 mm thick.
pub fn plate() -> Sheet {
    Sheet::flat(&Rule::new(1.0), &Frame::WORLD, &[rectangle(0.0, 0.0, 40.0, 30.0)]).unwrap()
}

fn flat(rule: Rule) -> Result<()> {
    done(Sheet::flat(&rule, &Frame::WORLD, &[rectangle(0.0, 0.0, 40.0, 30.0)]))
}

fn with(change: fn(&mut Rule)) -> Rule {
    let mut rule = Rule::new(1.0);
    change(&mut rule);
    rule
}

fn table(kind: TableKind, radii: &[f64], angles: &[f64], value: f64) -> Rule {
    let values = vec![vec![value; angles.len()]; radii.len()];
    let table = BendTable { kind, radii: radii.to_vec(), angles: angles.to_vec(), values };
    Rule { allowance: Allowance::Table(table), ..Rule::new(1.0) }
}

fn width(rule: Rule, angle: f64, radius: f64) -> Result<()> {
    done(rule.width(angle, radius))
}

#[test]
fn rules() {
    let rows: &[Row] = &[
        ("thickness 0", || flat(Rule::new(0.0)), "thickness"),
        ("thickness negative", || flat(Rule::new(-1.0)), "thickness"),
        ("thickness NaN", || flat(Rule::new(NAN)), "thickness"),
        ("thickness huge", || flat(Rule::new(1e300)), "thickness"),
        ("radius negative", || flat(with(|r| r.radius = -1.0)), "below 0"),
        ("gap NaN", || flat(with(|r| r.gap = NAN)), "below 0"),
        ("relief huge", || flat(with(|r| r.relief.width = 1e300)), "below 0"),
        ("K below", || flat(with(|r| r.allowance = Allowance::K(-0.1))), "K factor"),
        ("K above", || flat(with(|r| r.allowance = Allowance::K(1.1))), "K factor"),
        ("K NaN", || flat(with(|r| r.allowance = Allowance::K(NAN))), "K factor"),
        ("width angle 0", || width(Rule::new(1.0), 0.0, 1.0), "a bend by"),
        ("width angle NaN", || width(Rule::new(1.0), NAN, 1.0), "a bend by"),
        ("width angle whole turn", || width(Rule::new(1.0), TAU, 1.0), "a bend by"),
        ("width angle huge", || width(Rule::new(1.0), 1e300, 1.0), "a bend by"),
        ("width radius negative", || width(Rule::new(1.0), 1.0, -1.0), "a bend by"),
        ("width radius huge", || width(Rule::new(1.0), 1.0, 1e300), "a bend by"),
        ("table empty", || width(table(TableKind::K, &[], &[], 0.4), 1.0, 1.0), "rising"),
        ("table unsorted", || width(table(TableKind::K, &[2.0, 1.0], &[1.0], 0.4), 1.0, 1.0), "rising"),
        ("table NaN radius", || width(table(TableKind::K, &[NAN], &[1.0], 0.4), 1.0, 1.0), "no radius"),
        ("table outside", || width(table(TableKind::K, &[1.0], &[1.0], 0.4), 0.5, 1.0), "no angle"),
        ("table value NaN", || width(table(TableKind::K, &[1.0], &[1.0], NAN), 1.0, 1.0), "neutral layer"),
        ("table value huge", || width(table(TableKind::Allowance, &[1.0], &[1.0], 1e300), 1.0, 1.0), "neutral"),
        ("table deduction", || width(table(TableKind::Deduction, &[1.0], &[1.0], INF), 1.0, 1.0), "neutral"),
        (
            "table rows missing",
            || {
                let mut rule = table(TableKind::K, &[1.0, 2.0], &[1.0], 0.4);
                let Allowance::Table(t) = &mut rule.allowance else { return Ok(()) };
                t.values.pop();
                width(rule, 1.0, 1.0)
            },
            "rising",
        ),
    ];
    run(rows);
}

#[test]
fn flat_sheets_and_contours() {
    let rows: &[Row] = &[
        ("flat nothing", || done(Sheet::flat(&Rule::new(1.0), &Frame::WORLD, &[])), "one area"),
        (
            "flat two areas",
            || {
                let two = [rectangle(0.0, 0.0, 1.0, 1.0), rectangle(5.0, 0.0, 6.0, 1.0)];
                done(Sheet::flat(&Rule::new(1.0), &Frame::WORLD, &two))
            },
            "one area",
        ),
        ("flat NaN", || done(Sheet::flat(&Rule::new(1.0), &Frame::WORLD, &[broken()])), ""),
        ("flat huge", || done(Sheet::flat(&Rule::new(1.0), &Frame::WORLD, &[rectangle(0.0, 0.0, 1e300, 1e300)])), ""),
        (
            "flat place",
            || {
                let place = Frame { x: Vec3::ZERO, ..Frame::WORLD };
                done(Sheet::flat(&Rule::new(1.0), &place, &[rectangle(0.0, 0.0, 1.0, 1.0)]))
            },
            "right-handed",
        ),
        (
            "flat place NaN",
            || {
                let place = Frame { origin: Vec3::new(NAN, 0.0, 0.0), ..Frame::WORLD };
                done(Sheet::flat(&Rule::new(1.0), &place, &[rectangle(0.0, 0.0, 1.0, 1.0)]))
            },
            "right-handed",
        ),
        (
            "contour empty",
            || {
                let contour = Contour { line: &[], left: true, reach: [0.0, 10.0], radius: None };
                done(Sheet::contour(&Rule::new(1.0), &Frame::WORLD, &contour))
            },
            "needs a line",
        ),
        (
            "contour reach",
            || {
                let line = rectangle(0.0, 0.0, 10.0, 10.0).into_iter().map(|p| p.1).collect::<Vec<_>>();
                let contour = Contour { line: &line, left: true, reach: [1.0, 1.0], radius: None };
                done(Sheet::contour(&Rule::new(1.0), &Frame::WORLD, &contour))
            },
            "width",
        ),
        (
            "contour closed",
            || {
                let line = rectangle(0.0, 0.0, 10.0, 10.0).into_iter().map(|p| p.1).collect::<Vec<_>>();
                let contour = Contour { line: &line, left: true, reach: [0.0, 10.0], radius: None };
                done(Sheet::contour(&Rule::new(1.0), &Frame::WORLD, &contour))
            },
            "closed",
        ),
        (
            "contour radius",
            || {
                let line = rectangle(0.0, 0.0, 10.0, 10.0).into_iter().map(|p| p.1).take(2).collect::<Vec<_>>();
                let contour = Contour { line: &line, left: true, reach: [0.0, 10.0], radius: Some(-3.0) };
                done(Sheet::contour(&Rule::new(1.0), &Frame::WORLD, &contour))
            },
            "",
        ),
    ];
    run(rows);
}

#[test]
fn relief_shapes_do_not_matter_for_the_rule_of_a_tear() {
    let rule = Rule::new(1.0);
    let torn = Relief { shape: ReliefShape::Tear, width: NAN, depth: NAN };
    let edge = plate().edge_at(Vec2::new(40.0, 15.0)).unwrap();
    let flange = sheet::Flange { relief: Some(torn), extent: sheet::Extent::Middle(10.0), ..sheet::Flange::new(10.0) };
    assert!(Sheet::flange(&plate(), &edge, &flange).is_ok());
    assert!(rule.width(FRAC_PI_2, 1.0).is_ok());
}
