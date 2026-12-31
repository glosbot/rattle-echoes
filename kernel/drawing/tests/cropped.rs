// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cutting ink at outlines, details and broken views. Lengths are chords and widths worked out by hand.

use drawing::sheet::scale_text;
use drawing::{Along, BreakLine, Broken, Ink, Outline, Pen, Strip, arc, broken, clipped, detail};
use geom::Segment;
use num::{Fault, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

fn v(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

fn close(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} instead of {b}");
}

fn length(ink: &Ink, pen: Pen) -> f64 {
    ink.strokes.iter().filter(|s| s.pen == pen).map(|s| s.curve.length()).sum()
}

fn rectangle(w: f64, h: f64) -> Ink {
    let mut ink = Ink::default();
    ink.path(&[v(0.0, 0.0), v(w, 0.0), v(w, h), v(0.0, h), v(0.0, 0.0)], Pen::Visible);
    ink
}

#[test]
fn a_circle_cuts_lines_exactly() {
    let mut ink = Ink::default();
    ink.line(v(-20.0, 6.0), v(20.0, 6.0), Pen::Visible);
    ink.circle(v(0.0, 0.0), 8.0, Pen::Thin);
    let border = [arc(v(0.0, 0.0), 10.0, 0.0, TAU)];
    let inside = clipped(&ink, &border, true).unwrap();
    // The chord at 6 from the middle of a circle of radius 10 is 16
    close(length(&inside, Pen::Visible), 16.0, 1e-9);
    close(length(&inside, Pen::Thin), 16.0 * PI, 1e-9);
    let outside = clipped(&ink, &border, false).unwrap();
    close(length(&outside, Pen::Visible), 24.0, 1e-9);
    close(length(&outside, Pen::Thin), 0.0, 1e-9);
    // Tangent: the line at 10 from the middle touches the circle only
    let mut tangent = Ink::default();
    tangent.line(v(-20.0, 10.0), v(20.0, 10.0), Pen::Visible);
    close(length(&clipped(&tangent, &border, true).unwrap(), Pen::Visible), 0.0, 1e-6);
    close(length(&clipped(&tangent, &border, false).unwrap(), Pen::Visible), 40.0, 1e-6);
}

#[test]
fn black_areas_are_cut() {
    let mut ink = Ink::default();
    ink.fill(&[v(0.0, 0.0), v(10.0, 0.0), v(10.0, 10.0), v(0.0, 10.0)]);
    let border: Vec<Segment> = Outline::Box { low: v(5.0, -1.0), high: v(20.0, 20.0) }.border().unwrap();
    for (inside, area) in [(true, 50.0), (false, 50.0)] {
        let cut = clipped(&ink, &border, inside).unwrap();
        assert_eq!(cut.fills.len(), 1);
        let got: f64 = cut.fills[0].borders.iter().flatten().map(|s| s.start_point().cross(s.end_point()).z).sum();
        close(got / 2.0, area, 1e-6);
    }
}

#[test]
fn words_stay_where_their_anchor_is() {
    let mut ink = Ink::default();
    ink.write(v(1.0, 1.0), 2.5, drawing::Anchor::Left, "in");
    ink.write(v(30.0, 1.0), 2.5, drawing::Anchor::Left, "out");
    let border = Outline::Circle { centre: v(0.0, 0.0), radius: 10.0 }.border().unwrap();
    assert_eq!(clipped(&ink, &border, true).unwrap().words[0].text, "in");
    assert_eq!(clipped(&ink, &border, false).unwrap().words[0].text, "out");
}

#[test]
fn a_detail_is_larger() {
    let ink = rectangle(100.0, 40.0);
    let outline = Outline::Circle { centre: v(100.0, 40.0), radius: 8.0 };
    let made = detail(&ink, &outline, 5.0, "B", v(200.0, 100.0)).unwrap();
    // Of the corner: two straight pieces of 8 mm, five times as long, and the circle of radius 40
    close(length(&made.view, Pen::Visible), 80.0, 1e-9);
    close(length(&made.view, Pen::Thin), TAU * 40.0, 1e-9);
    assert_eq!(made.view.words[0].text, "B (5:1)");
    close(made.view.words[0].height, 5.0, 1e-9);
    // The corner of the rectangle comes to the middle of the detail
    let corner = made.view.strokes[0].curve.clone();
    let ends = [corner.start_point(), corner.end_point()];
    assert!(ends.iter().any(|p| (*p - Vec3::new(200.0, 100.0, 0.0)).length() < 1e-9));
    close(length(&made.sign, Pen::Thin), TAU * 8.0 + 4.0, 1e-9);
    assert_eq!(made.sign.words[0].text, "B");
    assert_eq!([5.0, 1.0, 0.5, 2.5].map(|scale| scale_text(scale).expect("a scale")), ["5:1", "1:1", "1:2", "2.5:1"]);
}

#[test]
fn a_detail_refuses() {
    let ink = rectangle(10.0, 10.0);
    let empty = Outline::Circle { centre: v(50.0, 50.0), radius: 3.0 };
    assert_eq!(detail(&ink, &empty, 2.0, "A", v(0.0, 0.0)).unwrap_err().fault, Fault::Refused);
    let good = Outline::Circle { centre: v(0.0, 0.0), radius: 3.0 };
    for bad in [
        detail(&ink, &good, 0.0, "A", v(0.0, 0.0)),
        detail(&ink, &good, 2.0, "", v(0.0, 0.0)),
        detail(&ink, &Outline::Circle { centre: v(0.0, 0.0), radius: 0.0 }, 2.0, "A", v(0.0, 0.0)),
        detail(&ink, &Outline::Box { low: v(1.0, 1.0), high: v(1.0, 3.0) }, 2.0, "A", v(0.0, 0.0)),
    ] {
        assert_eq!(bad.unwrap_err().fault, Fault::Argument);
    }
}

fn shortened(style: BreakLine) -> Broken {
    let strips = [Strip { along: Along::X, from: 30.0, to: 70.0 }];
    broken(&rectangle(100.0, 10.0), &strips, 4.0, style).unwrap()
}

#[test]
fn a_long_part_is_shortened() {
    let made = shortened(BreakLine::Zigzag);
    // The two long sides lose 40 mm each
    close(length(&made.ink, Pen::Visible), 2.0 * 60.0 + 2.0 * 10.0, 1e-9);
    let bounds = made.ink.strokes.iter().filter(|s| s.pen == Pen::Visible).map(|s| s.curve.end_point().x);
    close(bounds.fold(0.0, f64::max), 64.0, 1e-9);
    assert!(length(&made.ink, Pen::Break) > 2.0 * 10.0);
    close(made.point(v(10.0, 3.0)).unwrap().x, 10.0, 1e-12);
    close(made.point(v(90.0, 3.0)).unwrap().x, 54.0, 1e-12);
    close(made.point(v(70.0, 3.0)).unwrap().x, 34.0, 1e-12);
    assert_eq!(made.point(v(50.0, 0.0)).unwrap_err().fault, Fault::Argument);
    // The true length stays: two points of the full view, 80 mm apart
    let (a, b) = (v(10.0, 0.0), v(90.0, 0.0));
    close((made.point(b).unwrap() - made.point(a).unwrap()).length(), 44.0, 1e-12);
}

#[test]
fn freehand_is_the_same_each_time() {
    let one = shortened(BreakLine::Freehand);
    assert_eq!(one, shortened(BreakLine::Freehand));
    assert!(one.ink.strokes.iter().filter(|s| s.pen == Pen::Break).count() == 2);
    // The line runs over the edges of the view, 1.5 mm past each
    for s in one.ink.strokes.iter().filter(|s| s.pen == Pen::Break) {
        close(s.curve.start_point().y, -1.5, 1e-9);
        close(s.curve.end_point().y, 11.5, 1e-9);
    }
}

#[test]
fn both_directions_and_several() {
    let strips = [
        Strip { along: Along::X, from: 20.0, to: 30.0 },
        Strip { along: Along::X, from: 60.0, to: 80.0 },
        Strip { along: Along::Y, from: 10.0, to: 40.0 },
    ];
    let made = broken(&rectangle(100.0, 50.0), &strips, 2.0, BreakLine::Zigzag).unwrap();
    let p = made.point(v(100.0, 50.0)).unwrap();
    close(p.x, 100.0 - 8.0 - 18.0, 1e-12);
    close(p.y, 50.0 - 28.0, 1e-12);
}

#[test]
fn broken_refuses() {
    let ink = rectangle(100.0, 10.0);
    let strip = |from, to| Strip { along: Along::X, from, to };
    let try_one = |strips: &[Strip], gap| broken(&ink, strips, gap, BreakLine::Zigzag).unwrap_err().fault;
    assert_eq!(try_one(&[strip(110.0, 120.0)], 1.0), Fault::Refused);
    assert_eq!(try_one(&[strip(-20.0, 20.0)], 1.0), Fault::Refused);
    assert_eq!(try_one(&[strip(10.0, 40.0), strip(30.0, 60.0)], 1.0), Fault::Refused);
    assert_eq!(try_one(&[strip(40.0, 40.0)], 1.0), Fault::Argument);
    assert_eq!(try_one(&[strip(10.0, 40.0)], -1.0), Fault::Argument);
    assert_eq!(try_one(&[], 1.0), Fault::Argument);
    let nothing = broken(&Ink::default(), &[strip(1.0, 2.0)], 1.0, BreakLine::Zigzag);
    assert_eq!(nothing.unwrap_err().fault, Fault::Refused);
}
