// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The middle line of areas against OpenCascade, OpenSCAD and formulas: the cases
//! `kernel/cases/judged/sketch-offset-axis.txt`. The judges give numbers, and all of ours come from the middle line
//! alone: its curves, the two sides of each and the balls at its nodes.

#[path = "../../cases/judged.rs"]
mod judged;
mod offset_rows;
#[path = "../../cases/ours.rs"]
mod ours;

use geom::{Curve as Shape, Frame, Segment};
use judged::Ours;
use num::{Fault, Result, Vec3};
use offset_rows::{add, centre, drawn, within};
use sketch::{Area, AxisEdge, CurveKind, Drawing, MedialAxis, Side, medial_axis};
use std::f64::consts::TAU;

/// The area of a case: its borders, [border, kind, x, y, ...], or a whole ellipse, [x, y, a, b].
fn given(case: &judged::Case) -> Result<Area> {
    let mut drawing = Drawing::default();
    if case.name == "ellipse" {
        let [x, y, a, b]: [f64; 4] = case.list("ellipse").try_into().expect("four numbers");
        let centre = drawing.point(Vec3::new(x, y, 0.0));
        let kind = CurveKind::Ellipse { centre, major: Vec3::new(a, 0.0, 0.0), minor: b, ends: None };
        let curve = add(&mut drawing, kind);
        return Ok(within(&drawing, &[curve])?.remove(0));
    }
    let mut borders: Vec<Vec<Vec<f64>>> = Vec::new();
    for row in case.rows("rows") {
        let border = row[0] as usize;
        borders.resize(borders.len().max(border + 1), Vec::new());
        borders[border].push(row[1..].to_vec());
    }
    let curves: Vec<Vec<u32>> = borders.iter().map(|rows| drawn(&mut drawing, rows, true)).collect();
    if case.kind == "refused" {
        // As they are: the areas of such a drawing would leave out the slit, or go around the hole.
        let border = |curves: &Vec<u32>| {
            curves.iter().map(|&curve| Ok((curve, drawing.segment(curve)?))).collect::<Result<Vec<_>>>()
        };
        let borders = curves.iter().map(border).collect::<Result<Vec<_>>>()?;
        return Ok(Area { place: Frame::WORLD, borders, size: 0.0, centre: Vec3::new(0.0, 0.0, 0.0) });
    }
    let mut areas = within(&drawing, &curves.concat())?;
    assert_eq!(areas.len(), 1, "{}: one area", case.name);
    Ok(areas.remove(0))
}

/// The places of a piece where the way to a point is shortest among its neighbours, its ends among them: from 256
/// places on, by Newton's method.
fn feet_of(piece: &Segment, from: Vec3) -> Vec<Vec3> {
    let at = |i: i32| piece.start + (piece.end - piece.start) * f64::from(i) / 256.0;
    let far: Vec<f64> = (0..=256).map(|i| (piece.curve.point(at(i)) - from).length()).collect();
    let mut found = Vec::new();
    for i in 0..=256 {
        let k = i as usize;
        if (i > 0 && far[k - 1] < far[k]) || (i < 256 && far[k + 1] < far[k]) {
            continue;
        }
        let ends = [at((i - 1).max(0)), at((i + 1).min(256))];
        let (low, high) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
        let mut t = at(i);
        for _ in 0..30 {
            let [place, way, bend] = piece.curve.derivatives(t);
            let slope = way.dot(way) + bend.dot(place - from);
            if slope <= 0.0 {
                break;
            }
            t = (t - way.dot(place - from) / slope).clamp(low, high);
        }
        found.push(piece.curve.point(t));
    }
    found
}

/// Where the ball around a centre on a line of the middle touches a side. A curve can touch it in several places: its
/// two sides, or three curves where lines fork. Then it is the first place that is met when turning from the direction
/// `way` of the line to the left, or to the right when `left` is -1.
fn foot(area: &Area, side: Side, left: f64, centre: Vec3, way: Vec3) -> Vec3 {
    let (Side::Curve(number) | Side::Corner(number)) = side;
    let mut places = Vec::new();
    for (_, piece) in area.borders.iter().flatten().filter(|piece| piece.0 == number) {
        match side {
            Side::Corner(_) => places.push(piece.end_point()),
            Side::Curve(_) => places.extend(feet_of(piece, centre)),
        }
    }
    let far = |place: &Vec3| (*place - centre).length();
    let nearest = places.iter().map(far).fold(f64::INFINITY, f64::min);
    let turn = |place: &Vec3| {
        let to = *place - centre;
        (left * (to.y.atan2(to.x) - way.y.atan2(way.x))).rem_euclid(TAU)
    };
    let equal = places.iter().filter(|place| far(place) < nearest + 1e-6);
    *equal.min_by(|a, b| turn(a).total_cmp(&turn(b))).expect("a side of the area")
}

/// The parameters where a line of the middle begins, changes from one piece to the next, and ends.
fn spans(edge: &AxisEdge) -> Vec<f64> {
    let (start, end) = (edge.curve.start, edge.curve.end);
    let mut found = vec![start];
    if let Shape::Spline(spline) = &edge.curve.curve {
        let inside = |knot: &f64| *knot > start.min(end) && *knot < start.max(end);
        found.extend(spline.knots.iter().copied().filter(inside));
        found.dedup();
        if end < start {
            found[1..].reverse();
        }
    }
    found.push(end);
    found
}

/// The length of a line of the middle, by the rule of Gauss with five places on each of 256 parts of each piece: a
/// parabola around a corner that lies close to its side turns sharply.
fn length(edge: &AxisEdge) -> f64 {
    let (a, b) = ((5.0 - 2.0 * (10.0f64 / 7.0).sqrt()).sqrt() / 3.0, (5.0 + 2.0 * (10.0f64 / 7.0).sqrt()).sqrt() / 3.0);
    let (u, v) = ((322.0 + 13.0 * 70.0f64.sqrt()) / 900.0, (322.0 - 13.0 * 70.0f64.sqrt()) / 900.0);
    let rule = [(-b, v), (-a, u), (0.0, 128.0 / 225.0), (a, u), (b, v)];
    let mut sum = 0.0;
    for span in spans(edge).windows(2) {
        let half = (span[1] - span[0]) / 512.0;
        for part in 0..256 {
            let middle = span[0] + half * f64::from(2 * part + 1);
            for (place, weight) in rule {
                sum += edge.curve.curve.derivatives(middle + half * place)[1].length() * half.abs() * weight;
            }
        }
    }
    sum
}

/// What lies between a line of the middle and its two sides: the area, and the volume of the mountain over it, whose
/// height grows from 0 on the side to the radius of the ball on the line. Also the largest radius on the way.
fn beside(area: &Area, edge: &AxisEdge, parts: usize, largest: &mut f64) -> [f64; 2] {
    let mut sum = [0.0; 2];
    let turn = |a: Vec3, b: Vec3, c: Vec3| ((b - a).x * (c - a).y - (b - a).y * (c - a).x) / 2.0;
    let at = |t: f64| {
        let [centre, along, _] = edge.curve.curve.derivatives(t);
        // Where the line ends in a fork, the right two places are those met first when turning from the direction in
        // which it leaves that node, which at the far end is against its own.
        let turned = if t == edge.curve.end { -1.0 } else { 1.0 };
        let way = along * (edge.curve.end - edge.curve.start).signum() * turned;
        (centre, [0, 1].map(|side| foot(area, edge.sides[side], (1.0 - 2.0 * side as f64) * turned, centre, way)))
    };
    let spans = spans(edge);
    for span in spans.windows(2) {
        let mut last = at(span[0]);
        for i in 1..=parts {
            let next = at(if i == parts { span[1] } else { span[0] + (span[1] - span[0]) * i as f64 / parts as f64 });
            for side in 0..2 {
                let (c, d, f, g) = (last.0, next.0, last.1[side], next.1[side]);
                let (r, s) = ((c - f).length(), (d - g).length());
                *largest = largest.max(r).max(s);
                // The side on the left of the line counts as it stands, the one on the right the other way round.
                let sign = if side == 0 { 0.5 } else { -0.5 };
                // Both ways to cut the four corners into triangles, so that the error falls evenly.
                for (triangle, heights) in [([c, d, g], r + s), ([c, g, f], r), ([c, d, f], r + s), ([d, g, f], s)] {
                    let size = sign * turn(triangle[0], triangle[1], triangle[2]);
                    sum[0] += size;
                    sum[1] += size * heights / 3.0;
                }
            }
            last = next;
        }
    }
    sum
}

/// What the balls at the nodes cover between the lines that leave them: a sector of the ball up to an arc of the border.
/// Its area is angle r² / 2, and the mountain over it holds angle r³ / 6.
fn at_nodes(area: &Area, axis: &MedialAxis) -> [f64; 2] {
    let mut sum = [0.0; 2];
    for (number, node) in axis.nodes.iter().enumerate() {
        // The direction in which each line leaves, and the two sides to its left and right.
        let mut leaving = Vec::new();
        // A node in a corner of the area covers nothing.
        if node.radius < 1e-9 {
            continue;
        }
        for edge in &axis.edges {
            for (end, &at) in edge.nodes.iter().enumerate() {
                if at as usize == number {
                    let t = if end == 0 { edge.curve.start } else { edge.curve.end };
                    let along = (edge.curve.end - edge.curve.start).signum() * (1.0 - 2.0 * end as f64);
                    let way = edge.curve.curve.derivatives(t)[1] * along;
                    let sides = if end == 0 { edge.sides } else { [edge.sides[1], edge.sides[0]] };
                    let feet = [0, 1].map(|side| foot(area, sides[side], 1.0 - 2.0 * side as f64, node.place, way));
                    leaving.push((way.y.atan2(way.x), feet));
                }
            }
        }
        leaving.sort_by(|a, b| a.0.total_cmp(&b.0));
        let angle_of = |foot: Vec3| (foot.y - node.place.y).atan2(foot.x - node.place.x);
        let mut angle = if leaving.is_empty() { TAU } else { 0.0 };
        for (i, (_, feet)) in leaving.iter().enumerate() {
            let next = leaving[(i + 1) % leaving.len()].1;
            // A little below 0 where both feet are one place.
            angle += (angle_of(next[1]) - angle_of(feet[0]) + 0.1).rem_euclid(TAU) - 0.1;
        }
        sum[0] += angle * node.radius.powi(2) / 2.0;
        sum[1] += angle * node.radius.powi(3) / 6.0;
    }
    sum
}

/// All numbers that a judge may ask for.
fn numbers(area: &Area, axis: &MedialAxis) -> Ours {
    let mut largest = axis.nodes.iter().fold(0.0, |most: f64, node| most.max(node.radius));
    let [mut covered, mut volume] = at_nodes(area, axis);
    for edge in &axis.edges {
        let parts = (1024 / (spans(edge).len() - 1)).max(8);
        let [one, two, four] = [1, 2, 4].map(|k| beside(area, edge, parts * k, &mut largest));
        // The error falls with the square of the number of parts, then with its fourth power.
        let best = |i: usize| (16.0 * (4.0 * four[i] - two[i]) / 3.0 - (4.0 * two[i] - one[i]) / 3.0) / 15.0;
        covered += best(0);
        volume += best(1);
    }
    let degree = |node: usize| axis.edges.iter().flat_map(|edge| edge.nodes).filter(|&at| at as usize == node).count();
    let degrees: Vec<usize> = (0..axis.nodes.len()).map(degree).collect();
    Ours::numbers(&[
        ("volume", volume),
        ("covered", covered),
        ("largest", largest),
        ("length", axis.edges.iter().map(length).sum()),
        ("ends", degrees.iter().filter(|&&n| n == 1).count() as f64),
        ("meets", degrees.iter().filter(|&&n| n >= 3).count() as f64),
    ])
}

#[test]
fn middle_lines() {
    judged::compare("sketch-offset-axis", |case| {
        let area = given(case)?;
        Ok::<_, num::Error>(numbers(&area, &medial_axis(&area)?))
    });
}

/// What no judge refuses: OpenCascade takes a horn for a proper face, and only the documentation of `medial_axis` says
/// that sides which leave a corner in the same direction are refused.
#[test]
fn a_horn_is_refused() {
    let mut drawing = Drawing::default();
    // An arc of radius 40 and a line leave (0, 0) along the x axis; a line closes the horn at x = 20.
    let end = Vec3::new(20.0, 40.0 - 1200.0f64.sqrt(), 0.0);
    let start = drawing.point(Vec3::new(0.0, 0.0, 0.0));
    let tip = drawing.point(end);
    let foot = drawing.point(Vec3::new(20.0, 0.0, 0.0));
    let bulge = (std::f64::consts::PI / 24.0).tan();
    let middle = drawing.point(centre(drawing.points[start as usize], end, bulge));
    let curves = [
        add(&mut drawing, CurveKind::Arc { centre: middle, start, end: tip }),
        add(&mut drawing, CurveKind::Line { start: tip, end: foot }),
        add(&mut drawing, CurveKind::Line { start: foot, end: start }),
    ];
    let areas = within(&drawing, &curves).expect("a horn");
    assert_eq!(areas.len(), 1);
    let error = medial_axis(&areas[0]).expect_err("refused");
    assert_eq!(error.fault, Fault::Refused, "{}", error.text);
}
