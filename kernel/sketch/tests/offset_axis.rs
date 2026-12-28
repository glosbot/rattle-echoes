// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The middle line of areas, beside formulas and beside balls that are blown up without knowing how it is made.

use geom::{Curve as Shape, Segment};
use num::{Fault, Vec3};
use sketch::{Area, AxisEdge, Curve, CurveKind, Drawing, MedialAxis, Side, areas, medial_axis};
use std::f64::consts::{FRAC_PI_2, PI, SQRT_2};

fn p(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

fn add(drawing: &mut Drawing, kind: CurveKind) -> u32 {
    drawing.curves.push(Curve { kind, construction: false, reference: false });
    drawing.curves.len() as u32 - 1
}

fn lines(drawing: &mut Drawing, places: &[Vec3]) {
    let points: Vec<u32> = places.iter().map(|&place| drawing.point(place)).collect();
    for i in 0..points.len() {
        add(drawing, CurveKind::Line { start: points[i], end: points[(i + 1) % points.len()] });
    }
}

fn circle(drawing: &mut Drawing, centre: Vec3, radius: f64) {
    let centre = drawing.point(centre);
    add(drawing, CurveKind::Circle { centre, radius });
}

fn polygon(places: &[Vec3]) -> Area {
    let mut drawing = Drawing::default();
    lines(&mut drawing, places);
    areas(&drawing).unwrap().remove(0)
}

/// The largest area of a drawing.
fn largest(drawing: &Drawing) -> Area {
    areas(drawing).unwrap().into_iter().max_by(|a, b| a.borders.len().cmp(&b.borders.len())).unwrap()
}

fn on(edge: &AxisEdge, part: f64) -> Vec3 {
    edge.curve.curve.point(edge.curve.start + (edge.curve.end - edge.curve.start) * part)
}

fn length(edge: &AxisEdge) -> f64 {
    let sum = |count: usize| {
        let at = |i: usize| on(edge, i as f64 / count as f64);
        (0..count).map(|i| (at(i + 1) - at(i)).length()).sum::<f64>()
    };
    let (one, two) = (sum(4000), sum(8000));
    two + (two - one) / 3.0
}

fn distance(area: &Area, p: Vec3) -> f64 {
    let all = area.borders.iter().flatten();
    all.map(|(_, piece)| (piece.curve.point(piece.nearest(p)) - p).length()).fold(f64::INFINITY, f64::min)
}

/// How far the curve or corner of a side lies from a point.
fn from_side(area: &Area, side: Side, p: Vec3) -> f64 {
    let pieces = |number: u32| area.borders.iter().flatten().filter(move |piece| piece.0 == number);
    match side {
        Side::Curve(number) => pieces(number)
            .map(|(_, piece)| (piece.curve.point(piece.nearest(p)) - p).length())
            .fold(f64::INFINITY, f64::min),
        Side::Corner(number) => pieces(number).map(|piece| (piece.1.end_point() - p).length()).fold(f64::MAX, f64::min),
    }
}

/// Every place of the lines is equally far from both sides, and nothing is nearer. Every ball that touches the border and
/// cannot grow has its centre on a line. The lines have as many rounds as the area has holes.
fn check(area: &Area) -> MedialAxis {
    let axis = medial_axis(area).unwrap();
    let mut far: f64 = 0.0;
    for edge in &axis.edges {
        for (end, node) in [(0.0, edge.nodes[0]), (1.0, edge.nodes[1])] {
            far = far.max((on(edge, end) - axis.nodes[node as usize].place).length());
        }
        for i in 1..40 {
            let place = on(edge, i as f64 / 40.0);
            let nearest = distance(area, place);
            for side in edge.sides {
                far = far.max((from_side(area, side, place) - nearest).abs());
            }
        }
    }
    for node in &axis.nodes {
        far = far.max((distance(area, node.place) - node.radius).abs());
    }
    assert!(far < 2e-7, "the middle line lies {far} mm beside the middle");
    assert_eq!(axis.nodes.len() + area.borders.len(), axis.edges.len() + 2, "rounds");
    for (_, piece) in area.borders.iter().flatten() {
        for i in 0..50 {
            let centre = blown_up(area, piece, (f64::from(i) + 0.37) / 50.0);
            let to_edge = |edge: &AxisEdge| (edge.curve.curve.point(edge.curve.nearest(centre)) - centre).length();
            let to_node = axis.nodes.iter().map(|node| (node.place - centre).length());
            let off = axis.edges.iter().map(to_edge).chain(to_node).fold(f64::INFINITY, f64::min);
            assert!(off < 2e-5, "a ball has its centre {off} mm beside the lines, at {centre:?}");
        }
    }
    axis
}

/// The centre of the largest ball that touches a place, by halving.
fn blown_up(area: &Area, piece: &Segment, part: f64) -> Vec3 {
    let t = piece.start + (piece.end - piece.start) * part;
    let way = piece.curve.tangent(t).unwrap() * (piece.end - piece.start).signum();
    let (at, normal) = (piece.curve.point(t), p(-way.y, way.x));
    let (mut low, mut high) = (0.0, 1e4);
    for _ in 0..80 {
        let radius = (low + high) / 2.0;
        if distance(area, at + normal * radius) >= radius - 1e-9 { low = radius } else { high = radius }
    }
    at + normal * low
}

#[test]
fn a_rectangle() {
    let axis = check(&polygon(&[p(0.0, 0.0), p(40.0, 0.0), p(40.0, 30.0), p(0.0, 30.0)]));
    assert_eq!((axis.nodes.len(), axis.edges.len()), (6, 5));
    let sum: f64 = axis.edges.iter().map(length).sum();
    assert!((sum - (4.0 * 15.0 * SQRT_2 + 10.0)).abs() < 1e-9, "{sum}");
    assert!(axis.edges.iter().all(|edge| matches!(edge.curve.curve, Shape::Line { .. })));
    // A square has no line in the middle.
    let axis = check(&polygon(&[p(0.0, 0.0), p(30.0, 0.0), p(30.0, 30.0), p(0.0, 30.0)]));
    assert_eq!((axis.nodes.len(), axis.edges.len()), (5, 4));
}

#[test]
fn a_triangle_meets_in_the_centre_of_its_inner_circle() {
    let axis = check(&polygon(&[p(0.0, 0.0), p(40.0, 0.0), p(0.0, 30.0)]));
    assert_eq!((axis.nodes.len(), axis.edges.len()), (4, 3));
    let node = axis.nodes.iter().find(|node| node.radius > 0.0).unwrap();
    assert!((node.place - p(10.0, 10.0)).length() < 1e-9 && (node.radius - 10.0).abs() < 1e-9);
}

#[test]
fn a_corner_that_points_inwards_has_a_parabola() {
    // An L with arms 20 wide: from (10, 10) a parabola around the corner (20, 20) runs beside each outer side.
    let corners = [p(0.0, 0.0), p(60.0, 0.0), p(60.0, 20.0), p(20.0, 20.0), p(20.0, 60.0), p(0.0, 60.0)];
    let area = polygon(&corners);
    let axis = check(&area);
    let bent: Vec<_> = axis.edges.iter().filter(|e| e.sides.iter().any(|s| matches!(s, Side::Corner(_)))).collect();
    assert_eq!(bent.len(), 2);
    // y = 10 + (x - 20)^2 / 40, from its lowest place, x = 20, to the diagonal, where x = y.
    let x = 40.0 - 20.0 * SQRT_2;
    let u = (20.0 - x) / 20.0;
    let formula = 10.0 * (u * (1.0 + u * u).sqrt() + u.asinh());
    for edge in bent {
        assert!((length(edge) - formula).abs() < 1e-7, "{} instead of {formula}", length(edge));
    }
}

#[test]
fn balls_that_fill_everything() {
    let mut drawing = Drawing::default();
    circle(&mut drawing, p(3.0, 4.0), 5.0);
    let axis = medial_axis(&areas(&drawing).unwrap()[0]).unwrap();
    assert_eq!((axis.nodes.len(), axis.edges.len()), (1, 0));
    assert!((axis.nodes[0].place - p(3.0, 4.0)).length() < 1e-9 && (axis.nodes[0].radius - 5.0).abs() < 1e-9);
}

#[test]
fn rings() {
    let mut drawing = Drawing::default();
    circle(&mut drawing, p(0.0, 0.0), 20.0);
    circle(&mut drawing, p(0.0, 0.0), 10.0);
    let axis = check(&largest(&drawing));
    assert_eq!((axis.nodes.len(), axis.edges.len()), (1, 1));
    assert!((length(&axis.edges[0]) - 30.0 * PI).abs() < 1e-6);
    // A hole beside the middle: an ellipse with the two centres as its foci.
    let mut drawing = Drawing::default();
    circle(&mut drawing, p(0.0, 0.0), 20.0);
    circle(&mut drawing, p(6.0, 0.0), 8.0);
    let axis = check(&largest(&drawing));
    assert_eq!((axis.nodes.len(), axis.edges.len()), (1, 1));
    for i in 0..100 {
        let place = on(&axis.edges[0], f64::from(i) / 100.0);
        assert!((place.length() + (place - p(6.0, 0.0)).length() - 28.0).abs() < 1e-7);
    }
}

#[test]
fn a_slot_has_a_line_between_its_centres() {
    let mut drawing = Drawing::default();
    let at = [p(0.0, -6.0), p(30.0, -6.0), p(30.0, 6.0), p(0.0, 6.0), p(30.0, 0.0), p(0.0, 0.0)];
    let n: Vec<u32> = at.iter().map(|&place| drawing.point(place)).collect();
    add(&mut drawing, CurveKind::Line { start: n[0], end: n[1] });
    add(&mut drawing, CurveKind::Arc { centre: n[4], start: n[1], end: n[2] });
    add(&mut drawing, CurveKind::Line { start: n[2], end: n[3] });
    add(&mut drawing, CurveKind::Arc { centre: n[5], start: n[3], end: n[0] });
    let axis = check(&areas(&drawing).unwrap()[0]);
    assert_eq!((axis.nodes.len(), axis.edges.len()), (2, 1));
    assert!((length(&axis.edges[0]) - 30.0).abs() < 1e-9);
    assert!(axis.nodes.iter().all(|node| (node.radius - 6.0).abs() < 1e-9));
}

#[test]
fn an_ellipse_ends_where_its_tips_bend() {
    let mut drawing = Drawing::default();
    let centre = drawing.point(p(0.0, 0.0));
    add(&mut drawing, CurveKind::Ellipse { centre, major: p(20.0, 0.0), minor: 8.0, ends: None });
    let axis = check(&areas(&drawing).unwrap()[0]);
    assert_eq!(axis.edges.len(), 1);
    // The centre of the bend at a tip lies at a - b^2 / a.
    assert!((length(&axis.edges[0]) - 2.0 * (20.0 - 3.2)).abs() < 1e-6, "{}", length(&axis.edges[0]));
}

#[test]
fn splines_holes_and_many_corners() {
    let mut drawing = Drawing::default();
    let bean = [[45.0, -12.0], [66.0, -8.0], [62.0, 4.0], [72.0, 14.0], [48.0, 16.0], [38.0, 2.0]];
    let points = bean.map(|[x, y]| drawing.point(p(x, y))).to_vec();
    add(&mut drawing, CurveKind::Fitted { points, closed: true, directions: [None, None] });
    check(&areas(&drawing).unwrap()[0]);
    circle(&mut drawing, p(52.0, 3.0), 4.0);
    check(&largest(&drawing));

    let mut drawing = Drawing::default();
    lines(&mut drawing, &[p(0.0, 0.0), p(80.0, 0.0), p(80.0, 50.0), p(45.0, 32.0), p(0.0, 50.0)]);
    circle(&mut drawing, p(20.0, 20.0), 7.0);
    lines(&mut drawing, &[p(50.0, 10.0), p(62.0, 12.0), p(55.0, 24.0)]);
    let axis = check(&largest(&drawing));
    assert_eq!(axis.edges.len(), axis.nodes.len() + 1);
}

#[test]
fn stars_of_every_kind() {
    // A simple outline around a centre, with corners inwards and outwards.
    let mut seed = 7u64;
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f64 / (1u64 << 31) as f64
    };
    for count in 3..40 {
        let at = |i: usize, radius: f64| {
            let (sin, cos) = (i as f64 / count as f64 * 4.0 * FRAC_PI_2).sin_cos();
            p(radius * cos, radius * sin)
        };
        let places: Vec<Vec3> = (0..count).map(|i| at(i, 10.0 + 30.0 * random())).collect();
        check(&polygon(&places));
    }
}

#[test]
fn what_has_no_middle_line() {
    // A hole that touches the border.
    let mut drawing = Drawing::default();
    lines(&mut drawing, &[p(0.0, 0.0), p(40.0, 0.0), p(40.0, 30.0), p(0.0, 30.0)]);
    circle(&mut drawing, p(20.0, 10.0), 10.0);
    // The plate comes as one area whose border runs around the hole too, or as one with a hole.
    let plate = areas(&drawing).unwrap().into_iter().max_by(|a, b| a.size.total_cmp(&b.size)).unwrap();
    assert!(plate.size > 800.0);
    assert_eq!(medial_axis(&plate).unwrap_err().fault, Fault::Refused);
}

/// Plates of squares of a grid, each side of a square a line of its own: sides lie on one line, and much happens at one
/// moment. Those that touch themselves in a corner have no such line, and there are holes.
#[test]
fn plates_of_squares() {
    let mut seed = 5u64;
    let mut random = |below: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % below
    };
    let (mut sound, mut holes) = (0, 0);
    for _ in 0..60 {
        let mut full = [[false; 8]; 8];
        full[3][3] = true;
        for _ in 0..90 {
            let (i, j) = (1 + random(6) as usize, 1 + random(6) as usize);
            let beside =
                [full[i - 1][j], full[i + 1][j], full[i][j - 1], full[i][j + 1]].iter().filter(|is| **is).count();
            full[i][j] |= beside == 1 || (beside > 1 && random(6) == 0);
        }
        let mut drawing = Drawing::default();
        let corner: Vec<u32> =
            (0..64).map(|n| drawing.point(p(10.0 * (n / 8) as f64, 10.0 * (n % 8) as f64))).collect();
        let mut line = |a: usize, b: usize| {
            add(&mut drawing, CurveKind::Line { start: corner[a], end: corner[b] });
        };
        for i in 1..8 {
            for j in 1..8 {
                if full[i][j] != full[i - 1][j] {
                    line(8 * i + j, 8 * i + j + 1);
                }
                if full[i][j] != full[i][j - 1] {
                    line(8 * i + j, 8 * i + 8 + j);
                }
            }
        }
        let size = 100.0 * full.iter().flatten().filter(|is| **is).count() as f64;
        let touches = (1..8).any(|i| {
            (1..8).any(|j| {
                let [a, b, c, d] = [full[i - 1][j - 1], full[i][j], full[i - 1][j], full[i][j - 1]];
                a == b && c == d && a != c
            })
        });
        let found = areas(&drawing).unwrap().into_iter().find(|area| (area.size - size).abs() < 1e-6);
        if touches {
            continue;
        }
        let area = found.unwrap();
        check(&area);
        sound += 1;
        holes += usize::from(area.borders.len() > 1);
    }
    assert!(sound > 6 && holes > 2, "{sound} plates, {holes} with holes");
}
