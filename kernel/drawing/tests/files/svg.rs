// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! SVG read back. Arcs are followed as SVG 1.1 defines them (appendix F.6.5), so a wrong flag shows.

use crate::sample::{cubic, ellipse, mirrored_arc, page, quintic, rational_circle, v};
use drawing::{Page, Pen, arc, svg};
use geom::Segment;
use num::{Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let from = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    Some(&tag[from..from + tag[from..].find('"')?])
}

/// The point of an SVG arc at s from 0 to 1.
fn arc_points(from: Vec2, rx: f64, ry: f64, turn: f64, large: bool, sweep: bool, to: Vec2) -> Vec<Vec2> {
    let (sin, cos) = turn.to_radians().sin_cos();
    let half = (from - to) * 0.5;
    let p = v(cos * half.x + sin * half.y, -sin * half.x + cos * half.y);
    let room =
        (rx * rx * ry * ry - rx * rx * p.y * p.y - ry * ry * p.x * p.x) / (rx * rx * p.y * p.y + ry * ry * p.x * p.x);
    let factor = if large != sweep { 1.0 } else { -1.0 } * room.max(0.0).sqrt();
    let c = v(factor * rx * p.y / ry, -factor * ry * p.x / rx);
    let centre = v(cos * c.x - sin * c.y, sin * c.x + cos * c.y) + (from + to) * 0.5;
    let angle = |x: f64, y: f64| y.atan2(x);
    let start = angle((p.x - c.x) / rx, (p.y - c.y) / ry);
    let mut delta = angle((-p.x - c.x) / rx, (-p.y - c.y) / ry) - start;
    if sweep && delta < 0.0 {
        delta += TAU;
    } else if !sweep && delta > 0.0 {
        delta -= TAU;
    }
    (0..=64)
        .map(|i| {
            let t = start + delta * f64::from(i) / 64.0;
            centre + v(cos * rx * t.cos() - sin * ry * t.sin(), sin * rx * t.cos() + cos * ry * t.sin())
        })
        .collect()
}

/// Points along the data of a path, in the coordinates of the page (y up), and the number of each command.
fn follow(data: &str, height: f64) -> (Vec<Vec2>, [usize; 4]) {
    let mut spaced = String::new();
    for c in data.chars() {
        if c.is_ascii_uppercase() {
            spaced.push_str(&format!(" {c} "));
        } else {
            spaced.push(c);
        }
    }
    let mut words = spaced.split_whitespace();
    let (mut at, mut begin, mut command) = (v(0.0, 0.0), v(0.0, 0.0), ' ');
    let (mut points, mut counts) = (Vec::new(), [0; 4]);
    let flip = |p: Vec2| v(p.x, height - p.y);
    while let Some(word) = words.next() {
        let first = if let Some(c) = word.chars().next().filter(char::is_ascii_uppercase) {
            command = c;
            if c == 'Z' {
                points.push(flip(begin));
                continue;
            }
            words.next().unwrap()
        } else {
            word
        };
        let number = |w: Option<&str>| -> f64 { w.unwrap().parse().unwrap() };
        let x = number(Some(first));
        match command {
            'M' | 'L' => {
                let p = v(x, number(words.next()));
                if command == 'M' {
                    begin = p;
                } else {
                    counts[1] += 1;
                    points.extend((0..=64).map(|i| flip(at + (p - at) * (f64::from(i) / 64.0))));
                }
                at = p;
            }
            'A' => {
                let ry = number(words.next());
                let turn = number(words.next());
                let large = number(words.next()) != 0.0;
                let sweep = number(words.next()) != 0.0;
                let to = v(number(words.next()), number(words.next()));
                counts[2] += 1;
                points.extend(arc_points(at, x, ry, turn, large, sweep, to).into_iter().map(flip));
                at = to;
            }
            'C' => {
                let one = v(x, number(words.next()));
                let two = v(number(words.next()), number(words.next()));
                let to = v(number(words.next()), number(words.next()));
                counts[3] += 1;
                points.extend((0..=64).map(|i| {
                    let s = f64::from(i) / 64.0;
                    let r = 1.0 - s;
                    flip(at * (r * r * r) + one * (3.0 * r * r * s) + two * (3.0 * r * s * s) + to * (s * s * s))
                }));
                at = to;
            }
            other => panic!("command {other}"),
        }
    }
    (points, counts)
}

/// Every point of the path lies on the curve, the path begins and ends where the curve does, and it is as long.
fn same(points: &[Vec2], curve: &Segment) {
    let lift = |p: Vec2| Vec3::new(p.x, p.y, 0.0);
    for &p in points {
        let near = curve.curve.point(curve.nearest(lift(p)));
        assert!((near - lift(p)).length() < 0.001, "{p:?} is off by {}", (near - lift(p)).length());
    }
    assert!((lift(points[0]) - curve.start_point()).length() < 1e-5, "start {:?}", points[0]);
    assert!((lift(points[points.len() - 1]) - curve.end_point()).length() < 1e-5);
    let length: f64 = points.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    let steps = 20000;
    let at = |i: i32| curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(i) / f64::from(steps));
    let exact: f64 = (0..steps).map(|i| (at(i + 1) - at(i)).length()).sum();
    // The polyline through 65 places of each command is short by less than 1 in 10,000
    assert!((length - exact).abs() < 1e-4 * exact + 1e-5, "{length} against {exact}");
}

fn one(curve: &Segment) -> (Vec<Vec2>, [usize; 4]) {
    let mut ink = drawing::Ink::default();
    ink.draw(curve.clone(), Pen::Visible);
    let page = Page { size: v(300.0, 200.0), ink, group: 0.5, title: "one".into() };
    let text = String::from_utf8(svg::write(&page).unwrap()).unwrap();
    let tag = text.lines().find(|l| l.starts_with("<path") || l.starts_with("<line")).unwrap();
    if let Some(data) = attribute(tag, "d") {
        follow(data, 200.0)
    } else {
        let n = |name| attribute(tag, name).unwrap().parse::<f64>().unwrap();
        let data = format!("M{} {}L{} {}", n("x1"), n("y1"), n("x2"), n("y2"));
        follow(&data, 200.0)
    }
}

#[test]
fn arcs_and_ellipses_are_followed_whole_reversed_and_mirrored() {
    let curves = [
        arc(v(50.0, 50.0), 25.0, 0.0, TAU),
        arc(v(50.0, 50.0), 25.0, 1.0, 1.0 - TAU),
        arc(v(50.0, 50.0), 25.0, 0.0, PI),
        arc(v(50.0, 50.0), 25.0, 0.3, 0.3 + 1.5 * PI),
        arc(v(50.0, 50.0), 25.0, FRAC_PI_2, -PI),
        arc(v(50.0, 50.0), 25.0, 2.0, 2.1),
        mirrored_arc(50.0, 50.0, 25.0, 0.0, 4.0),
        mirrored_arc(50.0, 50.0, 25.0, 4.0, 0.0),
        ellipse(120.0, 50.0, 30.0, 12.0, 0.5, false, 0.0, TAU),
        ellipse(120.0, 50.0, 30.0, 12.0, 0.5, false, 1.0, 5.5),
        ellipse(120.0, 50.0, 30.0, 12.0, 2.5, true, 5.0, 0.5),
        ellipse(120.0, 50.0, 30.0, 12.0, -1.0, true, 0.0, 2.0),
    ];
    for curve in &curves {
        let (points, counts) = one(curve);
        same(&points, curve);
        assert!(counts[2] >= 1 && counts[1] == 0 && counts[3] == 0, "arcs stay arcs: {counts:?}");
    }
    // A radius stays a radius
    let mut ink = drawing::Ink::default();
    ink.circle(v(50.0, 50.0), 25.0, Pen::Visible);
    let page = Page { size: v(100.0, 100.0), ink, group: 0.5, title: String::new() };
    let text = String::from_utf8(svg::write(&page).unwrap()).unwrap();
    assert_eq!(text.matches("A25 25 0 0 0 ").count(), 3);
}

#[test]
fn splines_are_beziers_and_exact_up_to_degree_3() {
    // Two knot spans: two curves
    let (points, counts) = one(&cubic());
    same(&points, &cubic());
    assert_eq!(counts, [0, 0, 0, 2]);
    // Exact: the places of the Bézier curves are those of the spline at the same parameters
    for (i, p) in points.iter().enumerate() {
        let t = (i / 65) as f64 + (i % 65) as f64 / 64.0;
        let q = cubic().curve.point(t);
        assert!((p.x - q.x).abs() < 1e-5 && (p.y - q.y).abs() < 1e-5);
    }
    // Degree 5, walked backwards, and rational: near
    for curve in [quintic(), rational_circle(100.0, 100.0)] {
        let (points, counts) = one(&curve);
        same(&points, &curve);
        assert!(counts[3] > 1);
    }
    let (points, _) = one(&rational_circle(100.0, 100.0));
    for p in points {
        assert!(((p - v(100.0, 100.0)).length() - 20.0).abs() < 0.001);
    }
    // A part of a spline
    let mut part = cubic();
    (part.start, part.end) = (1.5, 0.25);
    same(&one(&part).0, &part);
}

#[test]
fn the_page_has_its_size_a_group_for_each_pen_and_its_words() {
    let text = String::from_utf8(svg::write(&page()).unwrap()).unwrap();
    assert!(text.contains("version=\"1.1\" width=\"297mm\" height=\"210mm\" viewBox=\"0 0 297 210\""));
    assert!(text.contains("<title>Sample &lt;1&gt; &amp; &quot;two&quot; Ø</title>"));
    let groups: Vec<&str> =
        text.lines().filter(|l| l.starts_with("<g ")).filter_map(|l| attribute(l, "class")).collect();
    let pens: Vec<&str> = Pen::ALL.iter().map(|p| p.name()).collect();
    assert_eq!(&groups[..11], pens.as_slice());
    assert_eq!(groups[11..].iter().filter(|&&g| g == "WORDS").count(), page().ink.words.len());
    let group = |name: &str| text.lines().find(|l| l.contains(&format!("class=\"{name}\""))).unwrap();
    // ISO 128-2 with a group of 0.5: wide 0.5, narrow 0.25; a hidden line has dashes of 12 and gaps of 3 widths, of
    // which round caps add one width to each dash
    assert_eq!(attribute(group("VISIBLE"), "stroke-width"), Some("0.5"));
    assert_eq!(attribute(group("VISIBLE"), "stroke-dasharray"), None);
    assert_eq!(attribute(group("HIDDEN"), "stroke-width"), Some("0.25"));
    assert_eq!(attribute(group("HIDDEN"), "stroke-dasharray"), Some("2.75 1"));
    assert_eq!(attribute(group("CENTRE"), "stroke-dasharray"), Some("5.75 1 0.0025 0.8725"));
    assert_eq!(attribute(group("CUT"), "stroke-width"), Some("0.5"));
    // The words are found as text
    assert!(text.contains("aria-label=\"⌀12,5 H7 ↧8 ⌴ ⌵ ±0.05 90° Ärger &amp; &lt;Öl&gt; 100%\""));
    assert!(text.contains("<title>DRAWING 1:1 ⌖Ⓜ</title>"));
    // A ring is one path of two closed borders; six black areas make five paths
    let fills: Vec<&str> = text.lines().filter(|l| l.contains("class=\"FILL\"")).collect();
    assert_eq!(fills.len(), 5);
    assert_eq!(fills[2].matches('Z').count(), 2);
    // Every line of the frame and of the pens is a line: 4 + 11, and 2 centre lines
    let lines = text.lines().filter(|l| l.starts_with("<line")).count();
    assert!(lines >= 17);
}
