// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sample sheets with every kind, written as SVG when `DRAWING_SHEETS` names a folder, to be looked at. Each sheet is
//! also checked to have no line through its words.

use super::sheet::*;
use drawing::notes::*;
use drawing::{Ink, Pen, arc, line};
use feature::hole::{Depth, Fit, ForScrew, Head as ScrewHead, for_screw};
use num::Vec2;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn keep(name: &str, size: Vec2, ink: &Ink) {
    if let Ok(folder) = std::env::var("DRAWING_SHEETS") {
        std::fs::write(format!("{folder}/{name}.svg"), svg(ink, size)).unwrap();
    }
}

fn plate(ink: &mut Ink, x: f64, y: f64, w: f64, h: f64) {
    ink.path(&[v(x, y), v(x + w, y), v(x + w, y + h), v(x, y + h), v(x, y)], Pen::Visible);
}

#[test]
fn sheet_of_linear_dimensions() {
    let style = Style::default();
    let none = Label::default();
    let mut ink = Ink::default();
    plate(&mut ink, 20.0, 40.0, 70.0, 30.0);
    let points = [v(20.0, 70.0), v(35.0, 70.0), v(38.0, 70.0), v(41.0, 70.0), v(60.0, 70.0), v(90.0, 70.0)];
    ink.add(chain(&points, Direction::Horizontal, v(20.0, 80.0), &none, &style).unwrap());
    let below = [v(35.0, 40.0), v(60.0, 40.0), v(90.0, 40.0)];
    ink.add(baseline(v(20.0, 40.0), &below, Direction::Horizontal, v(20.0, 30.0), &none, &style).unwrap());
    ink.add(linear(v(20.0, 40.0), v(20.0, 70.0), Direction::Vertical, v(10.0, 40.0), &none, &style).unwrap());
    ink.add(linear(v(90.0, 40.0), v(90.0, 43.0), Direction::Vertical, v(100.0, 40.0), &none, &style).unwrap());
    let fit = Label { tolerance: Tolerance::FitDeviations("H7".into()), ..Label::default() };
    ink.add(linear(v(90.0, 50.0), v(90.0, 70.0), Direction::Vertical, v(112.0, 40.0), &fit, &style).unwrap());

    plate(&mut ink, 140.0, 40.0, 60.0, 30.0);
    let across = [v(148.0, 70.0), v(150.0, 70.0), v(153.0, 70.0), v(175.0, 70.0), v(200.0, 70.0)];
    ink.add(ordinate(v(140.0, 70.0), &across, Direction::Horizontal, v(140.0, 82.0), &style).unwrap());
    let limits = Label { tolerance: Tolerance::Limits(0.05, -0.05), ..Label::default() };
    ink.add(linear(v(140.0, 40.0), v(200.0, 40.0), Direction::Horizontal, v(140.0, 30.0), &limits, &style).unwrap());
    let deviations = Label { tolerance: Tolerance::Deviations(0.2, -0.1), reference: true, ..Label::default() };
    ink.add(linear(v(200.0, 40.0), v(200.0, 70.0), Direction::Vertical, v(212.0, 40.0), &deviations, &style).unwrap());
    let basic = Label { basic: true, count: 3, ..Label::default() };
    ink.add(linear(v(140.0, 40.0), v(200.0, 40.0), Direction::Horizontal, v(140.0, 16.0), &basic, &style).unwrap());

    ink.line(v(30.0, 100.0), v(70.0, 130.0), Pen::Visible);
    ink.add(linear(v(30.0, 100.0), v(70.0, 130.0), Direction::Aligned, v(25.0, 112.0), &none, &style).unwrap());
    ink.line(v(120.0, 100.0), v(120.0, 140.0), Pen::Centre);
    ink.path(&[v(120.0, 105.0), v(100.0, 105.0), v(100.0, 130.0), v(120.0, 130.0)], Pen::Visible);
    let diameter = Label { prefix: "⌀".into(), ..Label::default() };
    ink.add(
        symmetrical(v(100.0, 130.0), [v(120.0, 100.0), v(120.0, 140.0)], v(120.0, 136.0), &diameter, &style).unwrap(),
    );
    ink.add(symmetry_mark(v(120.0, 100.0), FRAC_PI_2, &style).unwrap());
    for (i, head) in [Head::Open, Head::Dot, Head::Oblique].into_iter().enumerate() {
        let style = Style { head, ..style };
        let y = 100.0 + 14.0 * i as f64;
        ink.add(linear(v(150.0, y), v(180.0, y), Direction::Horizontal, v(150.0, y + 4.0), &none, &style).unwrap());
    }
    keep("linear", v(230.0, 150.0), &ink);
    assert_eq!(crossed(&ink), None);
}

#[test]
fn sheet_of_round_dimensions() {
    let style = Style::default();
    let none = Label::default();
    let mut ink = Ink::default();
    let big = arc(v(40.0, 100.0), 25.0, 0.0, TAU);
    ink.draw(big.clone(), Pen::Visible);
    ink.add(diameter(&big, v(50.0, 108.0), &none, &style).unwrap());
    ink.add(centre_mark(v(40.0, 100.0), 25.0, 0.0, &style).unwrap());
    ink.add(diameter_linear(&big, Direction::Horizontal, v(40.0, 135.0), &none, &style).unwrap());
    let small = arc(v(100.0, 110.0), 5.0, 0.0, TAU);
    ink.draw(small.clone(), Pen::Visible);
    ink.add(diameter(&small, v(115.0, 125.0), &Label { count: 4, ..none.clone() }, &style).unwrap());
    ink.add(centre_mark(v(100.0, 110.0), 5.0, 0.0, &style).unwrap());
    let round = arc(v(160.0, 90.0), 30.0, 0.3, 2.5);
    ink.draw(round.clone(), Pen::Visible);
    ink.add(radius(&round, v(165.0, 105.0), &none, &style).unwrap());
    ink.add(arc_length(&round, v(160.0, 130.0), &none, &style).unwrap());
    let fillet = arc(v(210.0, 100.0), 3.0, 0.0, FRAC_PI_2);
    ink.draw(fillet.clone(), Pen::Visible);
    ink.add(radius(&fillet, v(220.0, 112.0), &none, &style).unwrap());

    ink.line(v(20.0, 20.0), v(70.0, 20.0), Pen::Visible);
    ink.line(v(20.0, 20.0), v(55.0, 50.0), Pen::Visible);
    ink.add(angular(v(20.0, 20.0), v(70.0, 20.0), v(55.0, 50.0), v(55.0, 30.0), &none, &style).unwrap());
    ink.add(angular(v(20.0, 20.0), v(70.0, 20.0), v(55.0, 50.0), v(5.0, 14.0), &none, &style).unwrap());
    let flat = line(v(95.0, 30.0), v(145.0, 30.0)).unwrap();
    let up = line(v(105.0, 12.0), v(135.0, 58.0)).unwrap();
    ink.draw(flat.clone(), Pen::Visible);
    ink.draw(up.clone(), Pen::Visible);
    for at in [v(135.0, 40.0), v(105.0, 45.0), v(105.0, 20.0)] {
        ink.add(angle_between(&flat, &up, at, &none, &style).unwrap());
    }
    ink.path(&[v(170.0, 20.0), v(200.0, 20.0), v(204.0, 24.0), v(204.0, 45.0)], Pen::Visible);
    ink.add(chamfer(v(200.0, 20.0), v(204.0, 24.0), 0.0, true, v(212.0, 14.0), &none, &style).unwrap());
    ink.line(v(160.0, 50.0), v(185.0, 50.0), Pen::Visible);
    ink.line(v(185.0, 50.0), v(190.2, 53.0), Pen::Visible);
    ink.add(chamfer(v(185.0, 50.0), v(190.2, 53.0), 0.0, false, v(195.0, 65.0), &none, &style).unwrap());
    ink.add(angular(v(220.0, 40.0), v(250.0, 40.0), v(250.0, 41.0), v(245.0, 40.4), &none, &style).unwrap());
    keep("round", v(270.0, 145.0), &ink);
    assert_eq!(crossed(&ink), None);
}

#[test]
fn sheet_of_holes_threads_and_centres() {
    let style = Style::default();
    let mut ink = Ink::default();
    plate(&mut ink, 10.0, 80.0, 80.0, 50.0);
    let holes: Vec<Vec2> = (0..6)
        .map(|i| {
            let a = f64::from(i) * PI / 3.0;
            v(50.0 + 18.0 * a.cos(), 105.0 + 18.0 * a.sin())
        })
        .collect();
    for &hole in &holes {
        ink.circle(hole, 3.3, Pen::Visible);
    }
    ink.add(pitch_circle(v(50.0, 105.0), 18.0, &holes, 3.3, &style).unwrap());
    let screw = ForScrew { size: "M 6", fit: Fit::Normal, head: Some(ScrewHead::Socket), depth: Depth::Through };
    let note = HoleNote::new(for_screw(&screw).unwrap(), 6);
    ink.add(hole_note(holes[1] + v(1.65, 2.86), v(75.0, 137.0), &note, &style).unwrap());
    let tapped = HoleNote::tapped("M8x1.25", Some(16.0), 2).unwrap();
    ink.add(hole_note(v(20.0, 90.0), v(30.0, 70.0), &tapped, &style).unwrap());
    let bend = Bend { up: true, angle: FRAC_PI_2, radius: 1.5 };
    ink.line(v(100.0, 80.0), v(100.0, 130.0), Pen::Centre);
    ink.add(bend_note(v(100.0, 90.0), v(108.0, 74.0), &bend, &style).unwrap());

    let style2 = style.scaled(2.0);
    let bolt = ThreadSign { run_out: true, ..ThreadSign::of("M10", false, 18.0).unwrap() };
    ink.add(thread_side(v(120.0, 110.0), 0.0, &bolt, ThreadView::External, &style2).unwrap());
    ink.add(thread_end(v(190.0, 110.0), &bolt, ThreadView::External, &style2).unwrap());
    ink.add(centre_mark(v(190.0, 110.0), 10.0, 0.0, &style).unwrap());
    let nut = ThreadSign { hole_depth: Some(22.0), ..ThreadSign::of("M10", true, 16.0).unwrap() };
    ink.add(thread_side(v(120.0, 70.0), 0.0, &nut, ThreadView::Internal, &style2).unwrap());
    ink.add(thread_end(v(190.0, 70.0), &nut, ThreadView::Internal, &style2).unwrap());
    ink.add(centre_mark(v(190.0, 70.0), 10.0, 0.0, &style).unwrap());
    ink.add(thread_side(v(120.0, 35.0), 0.0, &nut, ThreadView::Hidden, &style2).unwrap());
    ink.add(thread_end(v(190.0, 35.0), &nut, ThreadView::Hidden, &style2).unwrap());

    let a = line(v(20.0, 20.0), v(70.0, 20.0)).unwrap();
    let b = line(v(20.0, 35.0), v(70.0, 35.0)).unwrap();
    ink.draw(a.clone(), Pen::Visible);
    ink.draw(b.clone(), Pen::Visible);
    ink.add(centre_between(&a, &b, &style).unwrap());
    ink.add(
        leader(v(45.0, 35.0), v(55.0, 48.0), &["DEBURR ALL EDGES", "BREAK 0.2 MAX"], Head::Filled, &style).unwrap(),
    );
    ink.add(leader(v(30.0, 27.0), v(20.0, 50.0), &["PAINT"], Head::Dot, &style).unwrap());
    ink.add(drawing::notes::note(v(10.0, 10.0), &["MATERIAL: AlMg3", "ALL DIMENSIONS IN mm"], &style).unwrap());
    keep("holes", v(220.0, 145.0), &ink);
    assert_eq!(crossed(&ink), None);
}

#[test]
fn sheet_of_signs() {
    let style = Style::default();
    let mut ink = Ink::default();
    plate(&mut ink, 20.0, 100.0, 80.0, 30.0);
    let full = Surface {
        removal: Removal::Required,
        all_around: true,
        first: "Ra 1.6".into(),
        second: "Rz 6.3".into(),
        process: "ground".into(),
        lay: "⟂".into(),
        allowance: "0.5".into(),
    };
    ink.add(surface_sign(v(35.0, 130.0), v(0.0, 1.0), &full, &style).unwrap());
    let ra = Surface { removal: Removal::Any, first: "Ra 3.2".into(), ..Surface::default() };
    ink.add(surface_sign(v(20.0, 112.0), v(-1.0, 0.0), &ra, &style).unwrap());
    let free = Surface { removal: Removal::Prohibited, first: "Rz 25".into(), ..Surface::default() };
    ink.add(surface_sign(v(100.0, 115.0), v(1.0, 0.0), &free, &style).unwrap());
    ink.add(surface_sign(v(60.0, 100.0), v(0.0, -1.0), &ra, &style).unwrap());

    let mut position = Feature::new(Control::Position, 0.1);
    position.diameter = true;
    position.modifiers = "Ⓜ".into();
    position.datums = vec!["A".into(), "B".into(), "CⓂ".into()];
    ink.add(tolerance_leader(v(150.0, 120.0), v(165.0, 126.0), &position, &style).unwrap());
    ink.add(tolerance_leader(v(150.0, 95.0), v(140.0, 105.0), &Feature::new(Control::Flatness, 0.05), &style).unwrap());
    use Control::*;
    let all = [
        Straightness,
        Flatness,
        Roundness,
        Cylindricity,
        LineProfile,
        SurfaceProfile,
        Parallelism,
        Perpendicularity,
        Angularity,
        Position,
        Coaxiality,
        Symmetry,
        Runout,
        TotalRunout,
    ];
    for (i, control) in all.into_iter().enumerate() {
        let mut feature = Feature::new(control, 0.02);
        if !matches!(control, Straightness | Flatness | Roundness | Cylindricity) {
            feature.datums = vec!["A".into()];
        }
        let (column, row) = (i % 7, i / 7);
        ink.add(tolerance_frame(v(20.0 + 33.0 * column as f64, 75.0 - 10.0 * row as f64), &feature, &style).unwrap());
    }
    ink.add(datum(v(45.0, 100.0), v(0.0, -1.0), "A", 14.0, &style).unwrap());
    ink.add(datum(v(100.0, 105.0), v(1.0, 0.0), "B", 30.0, &style).unwrap());
    ink.add(datum_target(v(30.0, 118.0), v(12.0, 140.0), "A12", Some("⌀6"), &style).unwrap());
    ink.add(edge_sign(v(100.0, 130.0), v(108.0, 142.0), &[-0.5], &style).unwrap());
    ink.add(edge_sign(v(20.0, 100.0), v(8.0, 88.0), &[0.3, 0.1], &style).unwrap());

    let seam = |kind, size: &str, length: &str| Bead { kind, size: size.into(), length: length.into() };
    use WeldKind::*;
    for (i, kind) in [Fillet, Square, V, Bevel, U, Spot, Plug, Seam].into_iter().enumerate() {
        let x = 15.0 + 48.0 * (i % 5) as f64;
        let y = 35.0 - 25.0 * (i / 5) as f64;
        let weld = Weld { arrow: Some(seam(kind, "s4", "")), ..Weld::default() };
        ink.add(weld_sign(v(x, y), v(x + 8.0, y + 10.0), &weld, &style).unwrap());
    }
    let both = Weld {
        arrow: Some(seam(Fillet, "a5", "3 x 50 (100)")),
        other: Some(seam(V, "s3", "")),
        all_around: true,
        field: true,
        tail: "111".into(),
    };
    ink.add(weld_sign(v(160.0, 8.0), v(172.0, 20.0), &both, &style).unwrap());
    keep("signs", v(260.0, 160.0), &ink);
    assert_eq!(crossed(&ink), None);
}
