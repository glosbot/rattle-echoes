// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A page with everything that a writer can meet.

use drawing::{Anchor, Fill, Ink, Page, Pen, Words, arc, line};
use geom::{Curve, Frame, Segment, Spline};
use num::{Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

pub fn v(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

fn p(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

/// An ellipse about (x, y) with its long axis turned by `turn`; `mirrored` turns the frame over.
pub fn ellipse(x: f64, y: f64, major: f64, minor: f64, turn: f64, mirrored: bool, from: f64, to: f64) -> Segment {
    let z = if mirrored { -Vec3::Z } else { Vec3::Z };
    let frame = Frame::new(p(x, y), z, p(turn.cos(), turn.sin())).unwrap();
    Segment { curve: Curve::Ellipse { frame, major, minor }, start: from, end: to }
}

/// A circle in a mirrored frame.
pub fn mirrored_arc(x: f64, y: f64, radius: f64, from: f64, to: f64) -> Segment {
    let frame = Frame::new(p(x, y), -Vec3::Z, Vec3::X).unwrap();
    Segment { curve: Curve::Circle { frame, radius }, start: from, end: to }
}

pub fn spline(degree: usize, knots: &[f64], points: &[(f64, f64)], weights: &[f64], from: f64, to: f64) -> Segment {
    let points = points.iter().map(|&(x, y)| p(x, y)).collect();
    let spline = Spline { degree, knots: knots.to_vec(), points, weights: weights.to_vec() };
    Segment { curve: Curve::Spline(Arc::new(spline)), start: from, end: to }
}

/// A whole circle of radius 20 about (x, y) as a rational spline of degree 2, after Piegl and Tiller, "The NURBS Book",
/// chapter 7.
pub fn rational_circle(x: f64, y: f64) -> Segment {
    let corners = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1), (1, 0)];
    let points: Vec<(f64, f64)> =
        corners.iter().map(|&(a, b)| (x + 20.0 * f64::from(a), y + 20.0 * f64::from(b))).collect();
    let half = 0.5f64.sqrt();
    let weights = [1.0, half, 1.0, half, 1.0, half, 1.0, half, 1.0];
    let knots = [0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0, 4.0];
    spline(2, &knots, &points, &weights, 0.0, 4.0)
}

/// A cubic spline of two pieces.
pub fn cubic() -> Segment {
    let knots = [0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 2.0, 2.0, 2.0];
    let points = [(20.0, 100.0), (40.0, 150.0), (70.0, 90.0), (100.0, 150.0), (120.0, 110.0)];
    spline(3, &knots, &points, &[], 0.0, 2.0)
}

/// A spline of degree 5.
pub fn quintic() -> Segment {
    let knots = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];
    let points = [(130.0, 100.0), (140.0, 180.0), (150.0, 60.0), (170.0, 180.0), (185.0, 70.0), (200.0, 140.0)];
    spline(5, &knots, &points, &[], 1.0, 0.0)
}

pub fn page() -> Page {
    let mut ink = Ink::default();
    let frame = [v(10.0, 10.0), v(287.0, 10.0), v(287.0, 200.0), v(10.0, 200.0), v(10.0, 10.0)];
    ink.path(&frame, Pen::Frame);
    // Every pen as a line of 80 mm
    for (i, pen) in Pen::ALL.into_iter().enumerate() {
        let y = 25.0 + 5.0 * i as f64;
        ink.line(v(200.0, y), v(280.0, y), pen);
        ink.write(v(196.0, y - 1.25), 2.5, Anchor::Right, pen.name());
    }
    ink.circle(v(50.0, 50.0), 25.0, Pen::Visible);
    ink.line(v(20.0, 50.0), v(80.0, 50.0), Pen::Centre);
    ink.line(v(50.0, 20.0), v(50.0, 80.0), Pen::Centre);
    ink.draw(arc(v(50.0, 50.0), 18.0, 0.0, 1.5 * PI), Pen::Hidden);
    // Clockwise, more than half a turn
    ink.draw(arc(v(50.0, 50.0), 12.0, FRAC_PI_2, -PI), Pen::Visible);
    // In a mirrored frame the angle runs clockwise: from 3 o'clock down to 6 o'clock
    ink.draw(mirrored_arc(50.0, 50.0, 8.0, 0.0, FRAC_PI_2), Pen::Visible);
    ink.draw(ellipse(120.0, 50.0, 30.0, 12.0, 0.5, false, 0.0, TAU), Pen::Visible);
    ink.draw(ellipse(120.0, 50.0, 24.0, 8.0, 0.5, false, 1.0, 5.0), Pen::Thin);
    ink.draw(ellipse(160.0, 50.0, 20.0, 10.0, FRAC_PI_2, true, 4.0, 1.0), Pen::Phantom);
    ink.draw(cubic(), Pen::Visible);
    ink.draw(quintic(), Pen::Visible);
    ink.draw(rational_circle(240.0, 130.0), Pen::Visible);
    // An arrowhead, a dot, a ring and a half ellipse, black
    ink.fill(&[v(30.0, 170.0), v(20.0, 172.0), v(20.0, 168.0)]);
    ink.dot(v(40.0, 170.0), 3.0);
    let ring = [arc(v(55.0, 170.0), 6.0, 0.0, TAU), arc(v(55.0, 170.0), 3.0, TAU, 0.0)];
    ink.fills.push(Fill { borders: ring.into_iter().map(|c| vec![c]).collect() });
    let half = ellipse(75.0, 166.0, 10.0, 6.0, 0.0, false, 0.0, PI);
    let back = line(v(65.0, 166.0), v(85.0, 166.0)).unwrap();
    ink.fills.push(Fill { borders: vec![vec![half, back]] });
    let cap = arc(v(95.0, 166.0), 6.0, PI, 0.0);
    let base = line(v(101.0, 166.0), v(89.0, 166.0)).unwrap();
    ink.fills.push(Fill { borders: vec![vec![cap, base]] });
    ink.write(v(20.0, 188.0), 5.0, Anchor::Left, "⌀12,5 H7 ↧8 ⌴ ⌵ ±0.05 90° Ärger & <Öl> 100%");
    ink.write(v(148.0, 15.0), 7.0, Anchor::Middle, "DRAWING 1:1 ⌖Ⓜ");
    let angle = FRAC_PI_2;
    ink.words.push(Words {
        at: v(15.0, 100.0),
        height: 3.5,
        angle,
        anchor: Anchor::Middle,
        text: "upwards 123".into(),
    });
    Page { size: v(297.0, 210.0), ink, group: 0.5, title: "Sample <1> & \"two\" Ø".into() }
}
