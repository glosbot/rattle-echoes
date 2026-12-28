// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! DXF: the whole text of a small file, and outlines from exact curves.

use geom::{Curve, Frame, Segment, Spline};
use io::dxf::{Corner, Layer, outline, write};
use num::{Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

fn straight(points: &[[f64; 2]]) -> Vec<Corner> {
    points.iter().map(|p| Corner { point: Vec2::new(p[0], p[1]), bulge: 0.0 }).collect()
}

fn layer(name: &str, outlines: Vec<Vec<Corner>>) -> Layer {
    Layer { name: name.into(), outlines }
}

const FILE: &str = "999
test machining template, millimetre, straight segments (curves as tessellated)
  0
SECTION
  2
HEADER
  9
$ACADVER
  1
AC1009
  9
$INSUNITS
 70
4
  9
$MEASUREMENT
 70
1
  0
ENDSEC
  0
SECTION
  2
TABLES
  0
TABLE
  2
LTYPE
 70
1
  0
LTYPE
  2
CONTINUOUS
 70
0
  3
Solid line
 72
65
 73
0
 40
0.0
  0
ENDTAB
  0
TABLE
  2
LAYER
 70
2
  0
LAYER
  2
CUT_1
 70
0
 62
7
  6
CONTINUOUS
  0
LAYER
  2
none
 70
0
 62
7
  6
CONTINUOUS
  0
ENDTAB
  0
ENDSEC
  0
SECTION
  2
ENTITIES
  0
POLYLINE
  8
CUT_1
 66
1
 10
0.0
 20
0.0
 30
0.0
 70
1
  0
VERTEX
  8
CUT_1
 10
0.0
 20
0.0
 30
0.0
  0
VERTEX
  8
CUT_1
 10
100.25
 20
0.0
 30
0.0
  0
VERTEX
  8
CUT_1
 10
1e-9
 20
0.3333333333333333
 30
0.0
  0
SEQEND
  8
CUT_1
  0
ENDSEC
  0
EOF
";

/// Written down by hand: the codes and names of AutoCAD's DXF reference for release 12.
#[test]
fn a_whole_file() {
    let corners = straight(&[[0.0, 0.0], [100.25, -0.0], [1e-9, 1.0 / 3.0]]);
    let layers = [layer("CUT_1", vec![corners]), layer("none", Vec::new())];
    assert_eq!(String::from_utf8(write("test", &layers).unwrap()).unwrap(), FILE);
}

fn line(from: [f64; 2], to: [f64; 2]) -> Segment {
    let (from, to) = (Vec3::new(from[0], from[1], 0.0), Vec3::new(to[0], to[1], 0.0));
    let way = to - from;
    Segment { curve: Curve::Line { origin: from, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

fn arc(centre: [f64; 2], radius: f64, start: f64, end: f64) -> Segment {
    let frame = Frame { origin: Vec3::new(centre[0], centre[1], 0.0), ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start, end }
}

/// The area inside an outline with its arcs.
fn area(corners: &[Corner]) -> f64 {
    let mut sum = 0.0;
    for (i, a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % corners.len()];
        let angle = 4.0 * a.bulge.atan();
        sum += a.point.cross(b.point) / 2.0;
        if a.bulge != 0.0 {
            let radius = (b.point - a.point).length() / 2.0 / (angle / 2.0).sin();
            sum += radius * radius * (angle - angle.sin()) / 2.0;
        }
    }
    sum
}

#[test]
fn arcs_stay_exact() {
    // A stadium of 10 x 6 mm, walked counter-clockwise
    let stadium = [
        line([0.0, -3.0], [10.0, -3.0]),
        arc([10.0, 0.0], 3.0, -FRAC_PI_2, FRAC_PI_2),
        line([10.0, 3.0], [0.0, 3.0]),
        arc([0.0, 0.0], 3.0, FRAC_PI_2, FRAC_PI_2 + PI),
    ];
    let corners = outline(&stadium).unwrap();
    assert_eq!(corners.len(), 4);
    assert!((area(&corners) - 60.0 - 9.0 * PI).abs() < 1e-12);
    // A whole circle, clockwise as a hole
    let hole = outline(&[arc([5.0, 0.0], 1.5, TAU, 0.0)]).unwrap();
    assert_eq!(hole.len(), 2);
    assert!((area(&hole) + 2.25 * PI).abs() < 1e-12);
    // The same circle seen from below
    let below = Frame { x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z, origin: Vec3::ZERO };
    let turned = Segment { curve: Curve::Circle { frame: below, radius: 1.5 }, start: 0.0, end: TAU };
    assert!((area(&outline(&[turned]).unwrap()) + 2.25 * PI).abs() < 1e-12);

    let layers = [layer("cut", vec![corners, hole])];
    let made = write("test", &layers).unwrap();
    assert_eq!(made, write("test", &layers).unwrap());
    let text = String::from_utf8(made).unwrap();
    assert!(text.starts_with("999\ntest machining template, millimetre, exact arcs\n"));
    assert_eq!(text.matches("\n 42\n").count(), 4);
}

#[test]
fn other_curves_become_lines() {
    let ellipse = Curve::Ellipse { frame: Frame::WORLD, major: 20.0, minor: 10.0 };
    let corners = outline(&[Segment { curve: ellipse, start: 0.0, end: TAU }]).unwrap();
    assert!((area(&corners) / (200.0 * PI) - 1.0).abs() < 3e-4);
    let points = [[0.0, 0.0], [3.0, 5.0], [7.0, 5.0], [10.0, 0.0]].map(|[x, y]| Vec3::new(x, y, 0.0));
    let spline = Arc::new(Spline::through(&points, None, None).unwrap());
    let (low, high) = spline.domain();
    let curve = Curve::Spline(spline);
    let there = Segment { curve, start: low, end: high };
    let corners = outline(&[line([0.0, 0.0], [10.0, 0.0]), there.reversed()]).unwrap();
    assert!(corners.len() > 20 && corners[1].point.x > 9.9 && corners[corners.len() - 1].point.x < 0.5);
}

#[test]
fn faults() {
    let says = |layers: &[Layer], what: &str| {
        let error = write("test", layers).unwrap_err().to_string();
        assert!(error.contains(what), "{error}");
    };
    says(&[], "no layer");
    says(&[layer("two words", Vec::new())], "31 letters");
    says(&[layer("a", Vec::new()), layer("a", Vec::new())], "two layers");
    says(&[layer("a", vec![straight(&[[0.0, 0.0], [f64::NAN, 1.0], [1.0, 1.0]])])], "real numbers");
    assert!(outline(&[line([0.0, 0.0], [1.0, 0.0]), line([1.0, 0.0], [1.0, 1.0])]).is_err());
}
