// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! DXF read back as its pairs of group codes and values.

use crate::sample::{cubic, ellipse, mirrored_arc, page, rational_circle, v};
use drawing::{Ink, Page, Pen, arc, dxf};
use geom::{Curve, Segment};
use num::Vec2;
use std::collections::HashSet;
use std::f64::consts::{PI, TAU};

type Entity = (String, Vec<(u16, String)>);

fn pairs(file: &[u8]) -> Vec<(u16, String)> {
    let text = std::str::from_utf8(file).unwrap();
    assert!(text.is_ascii());
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len() % 2, 0);
    lines.chunks(2).map(|two| (two[0].trim().parse().unwrap(), two[1].to_string())).collect()
}

/// The entities of the section ENTITIES, each with its pairs.
fn entities(file: &[u8]) -> Vec<Entity> {
    let all = pairs(file);
    let from = all.iter().position(|p| p == &(2, "ENTITIES".into())).unwrap();
    let mut found: Vec<Entity> = Vec::new();
    for (code, value) in &all[from + 1..] {
        match code {
            0 if value == "ENDSEC" => break,
            0 => found.push((value.clone(), Vec::new())),
            _ => found.last_mut().unwrap().1.push((*code, value.clone())),
        }
    }
    found
}

fn value(entity: &Entity, code: u16) -> f64 {
    all(entity, code)[0]
}

fn all(entity: &Entity, code: u16) -> Vec<f64> {
    entity.1.iter().filter(|p| p.0 == code).map(|p| p.1.parse().unwrap()).collect()
}

fn one(curve: &Segment) -> Entity {
    let mut ink = Ink::default();
    ink.draw(curve.clone(), Pen::Visible);
    let page = Page { size: v(300.0, 200.0), ink, group: 0.5, title: "one".into() };
    let mut found = entities(&dxf::write(&page).unwrap());
    assert_eq!(found.len(), 1);
    found.remove(0)
}

fn point(curve: &Segment, share: f64) -> Vec2 {
    let p = curve.curve.point(curve.start + (curve.end - curve.start) * share);
    v(p.x, p.y)
}

/// The curve goes counter-clockwise from `a` over `middle` to `b`, or the other way round: its ends and its middle.
fn follows(curve: &Segment, at: impl Fn(f64) -> Vec2, from: f64, to: f64) {
    let (a, m, b) = (at(from), at((from + to) / 2.0), at(to));
    let (start, middle, end) = (point(curve, 0.0), point(curve, 0.5), point(curve, 1.0));
    assert!((m - middle).length() < 1e-5, "middle {m:?} {middle:?}");
    let forward = (a - start).length() < 1e-5 && (b - end).length() < 1e-5;
    let backward = (a - end).length() < 1e-5 && (b - start).length() < 1e-5;
    assert!(forward || backward, "{a:?} {b:?} against {start:?} {end:?}");
}

#[test]
fn arcs_run_counter_clockwise_between_their_angles() {
    for curve in [
        arc(v(50.0, 50.0), 25.0, 0.3, 4.0),
        arc(v(50.0, 50.0), 25.0, 1.5, -PI),
        mirrored_arc(50.0, 50.0, 25.0, 0.0, 4.0),
        mirrored_arc(50.0, 50.0, 25.0, 5.0, -0.5),
    ] {
        let found = one(&curve);
        assert_eq!(found.0, "ARC");
        let centre = v(value(&found, 10), value(&found, 20));
        let radius = value(&found, 40);
        let (from, mut to) = (value(&found, 50), value(&found, 51));
        if to <= from {
            to += 360.0;
        }
        let at = |a: f64| centre + v(a.to_radians().cos(), a.to_radians().sin()) * radius;
        follows(&curve, at, from, to);
    }
    let circle = one(&arc(v(1.0, 2.0), 3.0, 1.0, 1.0 + TAU));
    assert_eq!((circle.0.as_str(), value(&circle, 40)), ("CIRCLE", 3.0));
}

#[test]
fn ellipses_keep_their_axes_and_parameters() {
    for curve in [
        ellipse(120.0, 50.0, 30.0, 12.0, 0.5, false, 1.0, 5.0),
        ellipse(120.0, 50.0, 30.0, 12.0, 0.5, false, 5.0, 1.0),
        ellipse(120.0, 50.0, 30.0, 12.0, 2.5, true, 0.0, 2.0),
        ellipse(120.0, 50.0, 30.0, 12.0, -1.0, true, 6.0, 1.0),
        // The longer axis second
        ellipse(120.0, 50.0, 12.0, 30.0, 0.3, false, 1.0, 4.0),
    ] {
        let found = one(&curve);
        assert_eq!(found.0, "ELLIPSE");
        let centre = v(value(&found, 10), value(&found, 20));
        let major = v(value(&found, 11), value(&found, 21));
        let ratio = value(&found, 40);
        assert!(ratio > 0.0 && ratio <= 1.0);
        let minor = v(-major.y, major.x) * ratio;
        let at = |t: f64| centre + major * t.cos() + minor * t.sin();
        follows(&curve, at, value(&found, 41), value(&found, 42));
    }
    let whole = one(&ellipse(120.0, 50.0, 30.0, 12.0, 0.5, true, 1.0, 1.0 - TAU));
    assert_eq!((value(&whole, 41), value(&whole, 42)), (0.0, 6.283185307180));
}

#[test]
fn splines_keep_their_knots_weights_and_points() {
    for curve in [cubic(), rational_circle(100.0, 100.0)] {
        let found = one(&curve);
        let Curve::Spline(spline) = &curve.curve else { panic!() };
        assert_eq!(found.0, "SPLINE");
        assert_eq!(value(&found, 71), spline.degree as f64);
        assert_eq!(all(&found, 40), spline.knots);
        assert_eq!(all(&found, 41), spline.weights);
        assert_eq!(all(&found, 10), spline.points.iter().map(|p| p.x).collect::<Vec<_>>());
        assert_eq!(all(&found, 20), spline.points.iter().map(|p| p.y).collect::<Vec<_>>());
        assert_eq!(value(&found, 70), if spline.weights.is_empty() { 8.0 } else { 12.0 });
    }
}

#[test]
fn the_file_has_its_tables_layers_handles_and_words() {
    let file = dxf::write(&page()).unwrap();
    let all = pairs(&file);
    let has = |code: u16, value: &str| all.iter().any(|p| p.0 == code && p.1 == value);
    let header = |name: &str, code: u16, value: &str| {
        let i = all.iter().position(|p| p == &(9, name.into())).unwrap();
        assert_eq!(all[i + 1], (code, value.into()), "{name}");
    };
    header("$ACADVER", 1, "AC1015");
    header("$INSUNITS", 70, "4");
    for table in ["VPORT", "LTYPE", "LAYER", "STYLE", "VIEW", "UCS", "APPID", "DIMSTYLE", "BLOCK_RECORD"] {
        assert!(has(2, table), "{table}");
    }
    for name in ["*Model_Space", "*Paper_Space"] {
        assert!(has(2, name));
    }
    for pen in Pen::ALL {
        assert!(has(2, pen.name()), "a layer {}", pen.name());
    }
    // Hidden: narrow, 12 and 3 widths of 0.25 mm; visible: 0.50 mm, visible lines are whole
    let at = all.iter().position(|p| p == &(100, "AcDbLinetypeTableRecord".into()));
    assert!(at.is_some());
    let kind = |name: &str| {
        let i = all
            .windows(3)
            .position(|w| w[0] == (100, "AcDbLinetypeTableRecord".into()) && w[1] == (2, name.into()))
            .unwrap();
        all[i + 3..].iter().take_while(|p| p.0 != 0).filter(|p| p.0 == 49).map(|p| p.1.clone()).collect::<Vec<_>>()
    };
    assert_eq!(kind("HIDDEN"), ["3", "-0.75"]);
    assert_eq!(kind("CENTRE"), ["6", "-0.75", "0", "-0.75"]);
    // Every handle once, and all below the seed
    let mut seen = HashSet::new();
    let ends = all.iter().position(|p| p == &(2, "CLASSES".into())).unwrap();
    for p in all[ends..].iter().filter(|p| p.0 == 5 || p.0 == 105) {
        assert!(seen.insert(p.1.clone()), "handle {} twice", p.1);
        assert!(u32::from_str_radix(&p.1, 16).unwrap() < 0xFFFF_0000);
    }
    let found = entities(&file);
    let count = |kind: &str| found.iter().filter(|e| e.0 == kind).count();
    let ink = page().ink;
    assert_eq!(count("TEXT"), ink.words.len());
    assert_eq!(count("HATCH"), ink.fills.len());
    let curves = ["LINE", "ARC", "CIRCLE", "ELLIPSE", "SPLINE"].map(count);
    assert_eq!(curves.iter().sum::<usize>(), ink.strokes.len());
    assert_eq!(curves, [17, 3, 1, 3, 3]);
    let texts: Vec<&Entity> = found.iter().filter(|e| e.0 == "TEXT").collect();
    let special = texts.iter().find(|e| value(e, 40) == 5.0).unwrap();
    let string = |e: &Entity| e.1.iter().find(|p| p.0 == 1).unwrap().1.clone();
    assert_eq!(
        string(special),
        "%%c12,5 H7 \\U+21A78 \\U+2334 \\U+2335 %%p0.05 90%%d \\U+00C4rger & <\\U+00D6l> 100%%%"
    );
    let middle = texts.iter().find(|e| value(e, 40) == 7.0).unwrap();
    assert_eq!((value(middle, 72), value(middle, 11), value(middle, 21)), (1.0, 148.0, 15.0));
    let up = texts.iter().find(|e| value(e, 40) == 3.5).unwrap();
    assert_eq!(value(up, 50), 90.0);
}

#[test]
fn a_clockwise_edge_of_a_hatch_counts_its_angles_clockwise() {
    // From 180 degrees over the top to 0, then back along the diameter
    let mut ink = Ink::default();
    let cap = arc(v(95.0, 166.0), 6.0, PI, 0.0);
    let base = drawing::line(v(101.0, 166.0), v(89.0, 166.0)).unwrap();
    ink.fills.push(drawing::Fill { borders: vec![vec![cap, base]] });
    let page = Page { size: v(300.0, 200.0), ink, group: 0.5, title: "one".into() };
    let found = entities(&dxf::write(&page).unwrap());
    assert_eq!((found.len(), found[0].0.as_str()), (1, "HATCH"));
    assert_eq!(all(&found[0], 72), [2.0, 1.0]);
    assert_eq!(value(&found[0], 73), 0.0);
    // Measured clockwise, the start at 180 degrees is at 180, and half a turn follows
    assert_eq!((value(&found[0], 50), value(&found[0], 51)), (180.0, 360.0));
}
