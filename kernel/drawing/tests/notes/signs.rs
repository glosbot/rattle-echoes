// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::sheet::*;
use drawing::notes::*;
use drawing::{Ink, Pen, arc, line};
use feature::hole::{Depth, Fit, ForScrew, Head as ScrewHead, Hole, Mouth, for_pipe, for_screw};
use geom::Curve;
use num::{Fault, Vec2};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn style() -> Style {
    Style::default()
}

#[track_caller]
fn argument<T: std::fmt::Debug>(result: num::Result<T>) {
    assert_eq!(result.unwrap_err().fault, Fault::Argument);
}

fn circles(ink: &Ink) -> Vec<(Vec2, f64, f64, Pen)> {
    let found = ink.strokes.iter().filter_map(|s| match &s.curve.curve {
        Curve::Circle { frame, radius } => {
            Some((v(frame.origin.x, frame.origin.y), *radius, (s.curve.end - s.curve.start).abs(), s.pen))
        }
        _ => None,
    });
    found.collect()
}

#[test]
fn centre_marks_cross_as_dashes() {
    let ink = centre_mark(v(5.0, 5.0), 10.0, 0.0, &style()).unwrap();
    // A dash of 2 each way through the centre, then the arms from 3 to 12 (radius and overshoot)
    assert!(has_line(&ink, v(3.0, 5.0), v(7.0, 5.0), Pen::Centre));
    assert!(has_line(&ink, v(8.0, 5.0), v(17.0, 5.0), Pen::Centre));
    assert!(has_line(&ink, v(5.0, -7.0), v(5.0, 2.0), Pen::Centre));
    assert_eq!(ink.strokes.len(), 6);
    // A small one is two whole strokes
    let small = centre_mark(v(0.0, 0.0), 1.5, 0.0, &style()).unwrap();
    assert_eq!(small.strokes.len(), 2);
    assert!(has_line(&small, v(-3.5, 0.0), v(3.5, 0.0), Pen::Centre));
    argument(centre_mark(v(0.0, 0.0), 0.0, 0.0, &style()));
}

#[test]
fn centre_lines() {
    let ink = centre_line(v(0.0, 0.0), v(30.0, 0.0), &style()).unwrap();
    assert!(has_line(&ink, v(-2.0, 0.0), v(32.0, 0.0), Pen::Centre));
    argument(centre_line(v(1.0, 1.0), v(1.0, 1.0), &style()));
    // Halfway between two parallel lines, over both
    let a = line(v(0.0, 0.0), v(20.0, 0.0)).unwrap();
    let b = line(v(25.0, 10.0), v(5.0, 10.0)).unwrap();
    let ink = centre_between(&a, &b, &style()).unwrap();
    assert!(has_line(&ink, v(-2.0, 5.0), v(27.0, 5.0), Pen::Centre));
    // In the half angle of two lines that open from the origin
    let up = line(v(10.0, 10.0), v(20.0, 20.0)).unwrap();
    let along = line(v(10.0, 0.0), v(20.0, 0.0)).unwrap();
    let ink = centre_between(&along, &up, &style()).unwrap();
    let [from, to] = ends(&ink.strokes[0].curve);
    let half = (PI / 8.0).tan();
    assert!((from.y / from.x - half).abs() < 1e-9 && (to.y / to.x - half).abs() < 1e-9);
    argument(centre_between(&a, &a, &style()));
}

#[test]
fn pitch_circles() {
    let holes: Vec<Vec2> =
        (0..4).map(|i| v(FRAC_PI_2 * f64::from(i), 0.0)).map(|a| v(20.0 * a.x.cos(), 20.0 * a.x.sin())).collect();
    let ink = pitch_circle(v(0.0, 0.0), 20.0, &holes, 3.0, &style()).unwrap();
    // A radial stroke of 3 + 2 to both sides at each hole
    assert!(has_line(&ink, v(15.0, 0.0), v(25.0, 0.0), Pen::Centre));
    assert!(circles(&ink).iter().any(|c| (c.1 - 20.0).abs() < 1e-12 && c.3 == Pen::Centre));
    let off = pitch_circle(v(0.0, 0.0), 20.0, &[v(19.0, 0.0)], 3.0, &style());
    assert_eq!(off.unwrap_err().fault, Fault::Refused);
    argument(pitch_circle(v(0.0, 0.0), 20.0, &[], 3.0, &style()));
}

#[test]
fn centre_marks_found_by_themselves() {
    let mut view = Ink::default();
    view.circle(v(0.0, 0.0), 5.0, Pen::Visible);
    view.circle(v(0.0, 0.0), 8.0, Pen::Visible);
    // A circle in three arcs, one of which crosses the angle zero
    for (from, to) in [(5.0, 7.0), (7.0 - TAU, 1.0 + 2.0), (3.0, 5.0)] {
        view.draw(arc(v(30.0, 0.0), 4.0, from, to), Pen::Visible);
    }
    // Half a circle and a hidden one get none
    view.draw(arc(v(60.0, 0.0), 4.0, 0.0, PI), Pen::Visible);
    view.circle(v(90.0, 0.0), 4.0, Pen::Hidden);
    let marks = centre_marks_of(&view, &style()).unwrap();
    // Two marks: the concentric pair as large as the outer circle (arms to 10), and the one in arcs (two strokes)
    assert!(has_line(&marks, v(3.0, 0.0), v(10.0, 0.0), Pen::Centre));
    assert_eq!(marks.strokes.len(), 6 + 6);
    assert!(centre_marks_of(&Ink::default(), &style()).unwrap().is_empty());
}

#[test]
fn leaders_and_notes() {
    let ink = leader(v(0.0, 0.0), v(10.0, 10.0), &["DEBURR", "ALL EDGES"], Head::Filled, &style()).unwrap();
    assert_eq!(texts(&ink), ["DEBURR", "ALL EDGES"]);
    assert!(near(arrows(&ink)[0].0, v(0.0, 0.0)));
    // The shelf runs to the right; the first line stands on it, the second below
    assert!(word(&ink, "DEBURR").at.y > 10.0 && word(&ink, "ALL EDGES").at.y < 10.0 - 3.5);
    assert_eq!(crossed(&ink), None);
    let left = leader(v(0.0, 0.0), v(-10.0, 10.0), &["X"], Head::Dot, &style()).unwrap();
    assert!(word(&left, "X").at.x < -10.0);
    assert!(left.fills[0].borders[0].len() == 1);
    argument(leader(v(1.0, 1.0), v(1.0, 1.0), &["X"], Head::Filled, &style()));
    argument(leader(v(0.0, 0.0), v(5.0, 5.0), &[""], Head::Filled, &style()));
    argument(leader(v(0.0, 0.0), v(5.0, 5.0), &["\u{4e00}"], Head::Filled, &style()));
    let note = note(v(3.0, 40.0), &["A", "B"], &style()).unwrap();
    assert!((note.words[1].at.y - (40.0 - 5.6)).abs() < 1e-9);
    argument(drawing::notes::note(v(0.0, 0.0), &[], &style()));
}

fn noted(note: &HoleNote) -> Vec<String> {
    let ink = hole_note(v(0.0, 0.0), v(15.0, 15.0), note, &style()).unwrap();
    assert_eq!(crossed(&ink), None);
    texts(&ink)
}

#[test]
fn hole_notes_from_numbers() {
    let through = HoleNote::new(Hole::new(6.6, Depth::Through), 4);
    assert_eq!(noted(&through), ["4x ⌀6.6 THRU"]);
    let bore = Hole { mouth: Mouth::Bore { diameter: 11.0, depth: 6.0 }, ..Hole::new(6.6, Depth::Through) };
    assert_eq!(noted(&HoleNote::new(bore, 1)), ["⌀6.6 THRU", "⌴ ⌀11 ↧ 6"]);
    let sink = Hole {
        mouth: Mouth::Sink { diameter: 12.0, angle: FRAC_PI_2, recess: 0.0 },
        ..Hole::new(6.0, Depth::Shoulder(9.0))
    };
    assert_eq!(noted(&HoleNote::new(sink, 2)), ["2x ⌀6 ↧ 9 FLAT", "⌵ ⌀12 x 90°"]);
    let mut fit = HoleNote::new(Hole::new(8.0, Depth::Through), 2);
    fit.tolerance = Tolerance::Fit("H7".into());
    assert_eq!(noted(&fit), ["2x ⌀8 H7 THRU"]);
}

#[test]
fn hole_notes_from_the_kernel() {
    // M6 socket head: clearance 6.6 (ISO 273), counterbore 11 x 6 (DIN 974-1, ISO 4762)
    let screw = ForScrew { size: "M 6", fit: Fit::Normal, head: Some(ScrewHead::Socket), depth: Depth::Through };
    assert_eq!(noted(&HoleNote::new(for_screw(&screw).unwrap(), 4)), ["4x ⌀6.6 THRU", "⌴ ⌀11 ↧ 6"]);
    // M8: tapping drill 6.8, three pitches of 1.25 past the thread of 16
    assert_eq!(noted(&HoleNote::tapped("M8x1.25", Some(16.0), 1).unwrap()), ["M8x1.25 ↧ 16", "⌀6.8 ↧ 19.75"]);
    assert_eq!(noted(&HoleNote::tapped("M8x1.25", None, 6).unwrap()), ["6x M8x1.25 THRU", "⌀6.8 THRU"]);
    // A tapered pipe thread leans by 1 in 32: the diameter shrinks by 1 in 16
    let pipe = HoleNote::new(for_pipe("Rc 1/4", Depth::Shoulder(15.0)).unwrap(), 1);
    assert!(noted(&pipe)[0].ends_with("TAPER 1:16"), "{:?}", noted(&pipe));
    assert!(HoleNote::tapped("M7.3", None, 1).is_err());
}

#[test]
fn hole_notes_that_cannot_be() {
    let refuse = |hole: Hole| argument(hole_note(v(0.0, 0.0), v(9.0, 9.0), &HoleNote::new(hole, 1), &style()));
    refuse(Hole::new(0.0, Depth::Through));
    refuse(Hole::new(5.0, Depth::Shoulder(0.0)));
    refuse(Hole { mouth: Mouth::Bore { diameter: 5.0, depth: 2.0 }, ..Hole::new(5.0, Depth::Through) });
    let up_to = HoleNote::new(Hole::new(5.0, Depth::Face(3)), 1);
    assert_eq!(noted(&up_to), ["⌀5 UP TO FACE"]);
    assert_eq!(noted(&HoleNote::new(Hole::new(5.0, Depth::Next), 1)), ["⌀5 THRU NEXT"]);
}

#[test]
fn bend_notes() {
    let bend = Bend { up: true, angle: FRAC_PI_2, radius: 1.5 };
    let ink = bend_note(v(0.0, 0.0), v(8.0, 8.0), &bend, &style()).unwrap();
    assert_eq!(texts(&ink), ["UP 90° R 1.5"]);
    let down = Bend { up: false, angle: PI, radius: 0.0 };
    assert_eq!(texts(&bend_note(v(0.0, 0.0), v(8.0, 8.0), &down, &style()).unwrap()), ["DOWN 180° R 0"]);
    argument(bend_note(v(0.0, 0.0), v(8.0, 8.0), &Bend { angle: 0.0, ..bend }, &style()));
    argument(bend_note(v(0.0, 0.0), v(8.0, 8.0), &Bend { radius: -1.0, ..bend }, &style()));
}

#[test]
fn threads_seen_from_the_end() {
    // M10: external minor d3 = 10 - 1.22687 · 1.5 = 8.160; internal D1 = 10 - 1.08253 · 1.5 = 8.376
    let bolt = ThreadSign::of("M10", false, 20.0).unwrap();
    let nut = ThreadSign::of("M10", true, 20.0).unwrap();
    assert!((bolt.major - 10.0).abs() < 1e-9 && (bolt.minor - 8.160).abs() < 0.001, "{bolt:?}");
    assert!((nut.minor - 8.376).abs() < 0.001, "{nut:?}");
    let ink = thread_end(v(0.0, 0.0), &bolt, ThreadView::External, &style()).unwrap();
    let found = circles(&ink);
    assert!(found.iter().any(|c| (c.1 - 5.0).abs() < 1e-9 && c.3 == Pen::Visible && (c.2 - TAU).abs() < 1e-9));
    assert!(found.iter().any(|c| (c.1 - 4.08).abs() < 0.001 && c.3 == Pen::Thin && (c.2 - 1.5 * PI).abs() < 1e-9));
    let hole = thread_end(v(0.0, 0.0), &nut, ThreadView::Internal, &style()).unwrap();
    assert!(circles(&hole).iter().any(|c| (c.1 - 5.0).abs() < 1e-9 && c.3 == Pen::Thin));
    let hidden = thread_end(v(0.0, 0.0), &nut, ThreadView::Hidden, &style()).unwrap();
    assert!(circles(&hidden).iter().all(|c| c.3 == Pen::Hidden));
}

#[test]
fn threads_seen_from_the_side() {
    let sign = ThreadSign { major: 10.0, minor: 8.0, length: 20.0, run_out: true, hole_depth: None };
    let ink = thread_side(v(0.0, 0.0), 0.0, &sign, ThreadView::External, &style()).unwrap();
    // Crests to the end of the run-out, sqrt(3) past the whole thread; the run-out falls at 30 degrees
    let run = 3f64.sqrt();
    assert!(has_line(&ink, v(0.0, 5.0), v(20.0 + run, 5.0), Pen::Visible));
    assert!(has_line(&ink, v(0.0, 4.0), v(20.0, 4.0), Pen::Thin));
    assert!(has_line(&ink, v(20.0, 4.0), v(20.0 + run, 5.0), Pen::Thin));
    assert!(has_line(&ink, v(20.0, -5.0), v(20.0, 5.0), Pen::Visible));
    // At twice the scale everything is twice as large
    let double = thread_side(v(0.0, 0.0), 0.0, &sign, ThreadView::External, &style().scaled(2.0)).unwrap();
    assert!(has_line(&double, v(0.0, 8.0), v(40.0, 8.0), Pen::Thin));
    // A blind hole: crest lines at the minor radius, a flat end of the drill and its point of 118 degrees
    let blind = ThreadSign { run_out: false, hole_depth: Some(25.0), ..sign };
    let ink = thread_side(v(0.0, 0.0), 0.0, &blind, ThreadView::Internal, &style()).unwrap();
    assert!(has_line(&ink, v(0.0, 4.0), v(25.0, 4.0), Pen::Visible));
    assert!(has_line(&ink, v(25.0, 4.0), v(25.0 + 4.0 / 59f64.to_radians().tan(), 0.0), Pen::Visible));
    let hidden = thread_side(v(0.0, 0.0), 0.0, &blind, ThreadView::Hidden, &style()).unwrap();
    assert!(hidden.strokes.iter().all(|s| s.pen == Pen::Hidden || s.pen == Pen::Centre));
}

#[test]
fn threads_that_cannot_be() {
    let sign = ThreadSign { major: 10.0, minor: 8.0, length: 20.0, run_out: false, hole_depth: None };
    let bad = [
        ThreadSign { minor: 10.0, ..sign },
        ThreadSign { length: 0.0, ..sign },
        ThreadSign { hole_depth: Some(10.0), ..sign },
        ThreadSign { minor: -1.0, ..sign },
    ];
    for sign in bad {
        argument(thread_side(v(0.0, 0.0), 0.0, &sign, ThreadView::Internal, &style()));
    }
    argument(thread_end(v(f64::NAN, 0.0), &sign, ThreadView::External, &style()));
    argument(thread_side(v(0.0, 0.0), f64::NAN, &sign, ThreadView::External, &style()));
    assert!(ThreadSign::of("M10.7x9", false, 5.0).is_err());
}

fn texture() -> Surface {
    Surface { first: "Ra 1.6".into(), ..Surface::default() }
}

#[test]
fn surface_signs_of_the_three_kinds() {
    let strokes = |removal| {
        let surface = Surface { removal, ..Surface::default() };
        surface_sign(v(0.0, 0.0), v(0.0, 1.0), &surface, &style()).unwrap()
    };
    assert_eq!(strokes(Removal::Any).strokes.len(), 2);
    assert_eq!(strokes(Removal::Required).strokes.len(), 3);
    assert_eq!(circles(&strokes(Removal::Prohibited)).len(), 1);
    // The legs stand at 60 degrees: 4.9 high on the left, 10.5 on the right
    let ink = strokes(Removal::Required);
    let s = 1.0 / 3f64.sqrt();
    assert!(has_line(&ink, v(0.0, 0.0), v(10.5 * s, 10.5), Pen::Thin));
    assert!(has_line(&ink, v(-4.9 * s, 4.9), v(4.9 * s, 4.9), Pen::Thin));
}

#[test]
fn surface_signs_on_a_line() {
    let full = Surface {
        removal: Removal::Required,
        all_around: true,
        second: "Rz 6.3".into(),
        process: "ground".into(),
        lay: "⟂".into(),
        allowance: "0.5".into(),
        ..texture()
    };
    let ink = surface_sign(v(0.0, 0.0), v(0.0, 1.0), &full, &style()).unwrap();
    assert_eq!(texts(&ink), ["Ra 1.6", "Rz 6.3", "ground", "⟂", "0.5"]);
    assert_eq!(crossed(&ink), None);
    // A wall to the left: turned by a quarter, read from the right
    let ink = surface_sign(v(0.0, 0.0), v(-1.0, 0.0), &texture(), &style()).unwrap();
    assert!((word(&ink, "Ra 1.6").angle - FRAC_PI_2).abs() < 1e-9);
    assert!(ink.strokes.iter().all(|s| ends(&s.curve).iter().all(|p| p.x <= 1e-9)));
    // A face that looks down: the sign stands upright on a leader, clear of the part above y = 0
    let ink = surface_sign(v(0.0, 0.0), v(0.0, -1.0), &texture(), &style()).unwrap();
    assert!(word(&ink, "Ra 1.6").angle.abs() < 1e-12);
    assert!(ink.strokes.iter().all(|s| ends(&s.curve).iter().all(|p| p.y <= 1e-9)));
    assert!(near(arrows(&ink)[0].0, v(0.0, 0.0)));
    assert_eq!(crossed(&ink), None);
    argument(surface_sign(v(0.0, 0.0), v(0.0, 0.0), &texture(), &style()));
}

fn feature_of(control: Control) -> Feature {
    Feature::new(control, 0.1)
}

#[test]
fn tolerance_frames() {
    let mut position = feature_of(Control::Position);
    position.diameter = true;
    position.modifiers = "Ⓜ".into();
    position.datums = vec!["A".into(), "B".into(), "C".into()];
    let ink = tolerance_frame(v(0.0, 0.0), &position, &style()).unwrap();
    assert_eq!(texts(&ink), ["⌖", "⌀0.1Ⓜ", "A", "B", "C"]);
    assert_eq!(crossed(&ink), None);
    // The frame is 7 high
    assert!(ink.bounds().unwrap().unwrap()[1].y <= 7.0 + 1e-9);
    let flat = tolerance_frame(v(0.0, 0.0), &feature_of(Control::Flatness), &style()).unwrap();
    assert_eq!(texts(&flat), ["⏥", "0.1"]);
    // All fourteen signs are in the letters
    use Control::*;
    for control in [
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
    ] {
        let mut feature = feature_of(control);
        if !matches!(control, Straightness | Flatness | Roundness | Cylindricity) {
            feature.datums = vec!["A-B".into()];
        }
        let ink = tolerance_frame(v(0.0, 0.0), &feature, &style()).unwrap();
        assert!(ink.bounds().unwrap().is_some(), "{control:?}");
    }
}

#[test]
fn tolerance_frames_with_leaders() {
    let flat = feature_of(Control::Flatness);
    // Under the frame: straight down to the tip
    let ink = tolerance_leader(v(3.0, -10.0), v(0.0, 0.0), &flat, &style()).unwrap();
    assert!(has_line(&ink, v(3.0, 0.0), v(3.0, -10.0), Pen::Thin));
    assert!(near(arrows(&ink)[0].0, v(3.0, -10.0)));
    let side = tolerance_leader(v(-20.0, -10.0), v(0.0, 0.0), &flat, &style()).unwrap();
    assert!(has_line(&side, v(0.0, 3.5), v(-3.5, 3.5), Pen::Thin));
    argument(tolerance_leader(v(3.0, 3.0), v(0.0, 0.0), &flat, &style()));
}

#[test]
fn frames_that_cannot_be() {
    let refuse = |f: &Feature| argument(tolerance_frame(v(0.0, 0.0), f, &style()));
    let mut form = feature_of(Control::Flatness);
    form.datums = vec!["A".into()];
    refuse(&form);
    refuse(&feature_of(Control::Perpendicularity));
    refuse(&Feature::new(Control::Flatness, 0.0));
    let mut four = feature_of(Control::Position);
    four.datums = vec!["A".into(), "B".into(), "C".into(), "D".into()];
    refuse(&four);
    four.datums = vec!["I".into()];
    refuse(&four);
    four.datums = vec!["a".into()];
    refuse(&four);
    let mut odd = feature_of(Control::Position);
    odd.modifiers = "X".into();
    refuse(&odd);
    odd.modifiers.clear();
    odd.ball = true;
    refuse(&odd);
}

#[test]
fn datums_and_targets() {
    let ink = datum(v(0.0, 0.0), v(0.0, -1.0), "A", 12.0, &style()).unwrap();
    assert_eq!(texts(&ink), ["A"]);
    // An equilateral triangle of side 4.025 with its base on the line
    let corners: Vec<Vec2> = ink.fills[0].borders[0].iter().map(|s| ends(s)[0]).collect();
    assert!(corners.iter().filter(|c| c.y.abs() < 1e-9).count() == 2);
    assert!(corners.iter().any(|c| (c.y + 4.025 * 3f64.sqrt() / 2.0).abs() < 1e-9));
    // The box is 7 by 7 about (0, -12)
    assert!(has_line(&ink, v(-3.5, -15.5), v(3.5, -15.5), Pen::Thin));
    assert_eq!(crossed(&ink), None);
    argument(datum(v(0.0, 0.0), v(0.0, 1.0), "O", 12.0, &style()));
    argument(datum(v(0.0, 0.0), v(0.0, 1.0), "A", 5.0, &style()));
    argument(datum(v(0.0, 0.0), v(0.0, 0.0), "A", 12.0, &style()));

    let ink = datum_target(v(0.0, 0.0), v(20.0, 15.0), "A12", Some("⌀6"), &style()).unwrap();
    assert_eq!(texts(&ink), ["A12", "⌀6"]);
    assert_eq!(crossed(&ink), None);
    assert!(circles(&ink).iter().any(|c| (c.1 - 5.6).abs() < 1e-9));
    argument(datum_target(v(0.0, 0.0), v(20.0, 15.0), "A", None, &style()));
    argument(datum_target(v(0.0, 0.0), v(2.0, 0.0), "A12", None, &style()));
}

#[test]
fn edges_after_iso_13715() {
    let ink = edge_sign(v(0.0, 0.0), v(10.0, 10.0), &[-0.5], &style()).unwrap();
    assert_eq!(texts(&ink), ["-0.5"]);
    assert_eq!(crossed(&ink), None);
    let two = edge_sign(v(0.0, 0.0), v(10.0, 10.0), &[0.1, 0.5], &style()).unwrap();
    assert_eq!(texts(&two), ["+0.5", "+0.1"]);
    assert_eq!(crossed(&two), None);
    argument(edge_sign(v(0.0, 0.0), v(10.0, 10.0), &[0.0], &style()));
    argument(edge_sign(v(0.0, 0.0), v(10.0, 10.0), &[], &style()));
    argument(edge_sign(v(0.0, 0.0), v(10.0, 10.0), &[1.0, 2.0, 3.0], &style()));
}

fn seam(kind: WeldKind, size: &str, length: &str) -> Bead {
    Bead { kind, size: size.into(), length: length.into() }
}

#[test]
fn weld_signs_on_both_sides() {
    let weld = Weld { arrow: Some(seam(WeldKind::Fillet, "a5", "3 x 50 (100)")), ..Weld::default() };
    let ink = weld_sign(v(0.0, 0.0), v(15.0, 15.0), &weld, &style()).unwrap();
    assert_eq!(texts(&ink), ["a5", "3 x 50 (100)"]);
    // The dashed line says that this is the arrow side
    assert!(ink.strokes.iter().any(|s| s.pen == Pen::Hidden));
    assert!(word(&ink, "a5").at.y > 15.0);
    assert_eq!(crossed(&ink), None);
    let other = Weld { other: weld.arrow.clone(), ..Weld::default() };
    let ink = weld_sign(v(0.0, 0.0), v(15.0, 15.0), &other, &style()).unwrap();
    assert!(word(&ink, "a5").at.y < 15.0 - 1.2);
    assert_eq!(crossed(&ink), None);
    // The same on both sides needs no dashed line
    let both = Weld { arrow: weld.arrow.clone(), other: weld.arrow.clone(), ..Weld::default() };
    let ink = weld_sign(v(0.0, 0.0), v(15.0, 15.0), &both, &style()).unwrap();
    assert!(ink.strokes.iter().all(|s| s.pen != Pen::Hidden));
    assert_eq!(crossed(&ink), None);
}

#[test]
fn weld_kinds_flags_and_tails() {
    use WeldKind::*;
    for kind in [Fillet, Square, V, Bevel, U, Spot, Plug, Seam] {
        let weld = Weld { arrow: Some(seam(kind, "s4", "")), ..Weld::default() };
        let ink = weld_sign(v(30.0, 0.0), v(0.0, 15.0), &weld, &style()).unwrap();
        assert_eq!(crossed(&ink), None, "{kind:?}");
        // The elbow is left of the tip: the line runs to the left
        assert!(ink.strokes.iter().all(|s| ends(&s.curve)[0].x <= 30.0));
    }
    let field =
        Weld { arrow: Some(seam(V, "", "")), all_around: true, field: true, tail: "111".into(), ..Weld::default() };
    let ink = weld_sign(v(0.0, 0.0), v(15.0, 15.0), &field, &style()).unwrap();
    assert_eq!(texts(&ink), ["111"]);
    assert_eq!(circles(&ink).len(), 1);
    assert_eq!(ink.fills.len(), 2);
    assert_eq!(crossed(&ink), None);
    argument(weld_sign(v(0.0, 0.0), v(15.0, 15.0), &Weld::default(), &style()));
    argument(weld_sign(v(1.0, 1.0), v(1.0, 1.0), &field, &style()));
}
