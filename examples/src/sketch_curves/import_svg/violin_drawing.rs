// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the violin maker draws: the outline, the sound holes, the groove and the fittings, each in its layer.

use super::dxf_help::{arc_through, document, polyline, spline};
use crate::draw::{at, circle, line};
use echoes_kernel::{
    Result, Vec3,
    curve::Segment,
    file::dxf::{self, Entity, Shape, Units},
};

/// The length of the body in the drawing.
pub(super) const DRAWN: f64 = 356.0;

/// The points of the drawing that both halves of the outline run through, on the right side.
const LOWER: [(f64, f64); 6] = [(0.0, 0.0), (62.0, 9.0), (98.0, 40.0), (104.0, 74.0), (101.0, 112.0), (93.0, 137.0)];
const UPPER: [(f64, f64); 6] =
    [(83.0, 238.0), (80.0, 256.0), (84.0, 288.0), (75.0, 326.0), (46.0, 350.0), (0.0, 356.0)];
/// The corners of the waist: the lower tip, where the arc of the waist begins, its middle and end, the upper tip.
const TIPS: [(f64, f64); 4] = [(89.0, 145.0), (56.0, 191.0), (79.0, 231.0), (83.0, 238.0)];

/// The right half of the outline: splines for the bouts, an arc for the waist, short lines at the tips.
fn half() -> Result<Vec<Segment>> {
    Ok(vec![
        spline(&LOWER, Some((1.0, 0.0)), Some((-4.0, 8.0)))?,
        line(at(93.0, 137.0), at(TIPS[0].0, TIPS[0].1))?,
        arc_through(TIPS[0], TIPS[1], TIPS[2]),
        line(at(TIPS[2].0, TIPS[2].1), at(83.0, 238.0))?,
        spline(&UPPER, None, Some((-1.0, 0.0)))?,
    ])
}

/// The curve on the other side of the middle.
fn mirrored(piece: &Segment) -> Result<Segment> {
    let matrix = echoes_kernel::Matrix { x: -Vec3::X, ..echoes_kernel::Matrix::IDENTITY };
    piece.moved(&matrix).ok_or_else(|| echoes_kernel::Error::broken("a curve cannot be mirrored"))
}

/// A sound hole on the right side: two edges as splines and the round eyes at both ends as arcs.
fn f_hole() -> Result<Vec<Segment>> {
    let eye = |centre: (f64, f64), radius: f64, from: f64, to: f64| {
        let at_angle = |a: f64| (centre.0 + radius * a.to_radians().cos(), centre.1 + radius * a.to_radians().sin());
        arc_through(at_angle(from), at_angle(f64::midpoint(from, to)), at_angle(to))
    };
    let (up, low) = ((33.0, 219.0), (54.0, 154.0));
    let upper = eye(up, 4.6, 330.0, 60.0 + 360.0);
    let lower = eye(low, 6.4, 130.0, -90.0);
    let end = |piece: &Segment, start: bool| {
        let p = if start { piece.start_point() } else { piece.end_point() };
        (p.x, p.y)
    };
    let outer = [
        end(&upper, false),
        (41.0, 222.5),
        (46.0, 214.0),
        (45.5, 200.0),
        (44.0, 184.0),
        (44.5, 169.0),
        end(&lower, true),
    ];
    let inner = [
        end(&upper, true),
        (38.0, 213.0),
        (39.0, 203.0),
        (37.5, 188.0),
        (37.5, 171.0),
        (40.5, 154.0),
        (46.0, 146.0),
        end(&lower, false),
    ];
    Ok(vec![spline(&outer, None, None)?, spline(&inner, None, None)?, upper, lower])
}

/// The groove for the inlay: a band a few millimetres inside the edge, along the two bouts and the waist.
fn groove() -> Result<Vec<Segment>> {
    let mut out = Vec::new();
    for (curve, ends) in [(&half()?[0], (0.03, 0.93)), (&half()?[4], (0.07, 0.97))] {
        let inset = |depth: f64, i: u32| {
            let t = curve.start + (curve.end - curve.start) * (ends.0 + (ends.1 - ends.0) * f64::from(i) / 12.0);
            let way = curve.curve.tangent(t).unwrap_or(Vec3::X);
            // The inside of the body lies to the left of the way up the right side.
            let p = curve.curve.point(t) + Vec3::new(-way.y, way.x, 0.0) * depth;
            (p.x, p.y)
        };
        let outer: Vec<_> = (0..=12).map(|i| inset(4.0, i)).collect();
        let inner: Vec<_> = (0..=12).map(|i| inset(6.4, i)).collect();
        out.push(spline(&outer, None, None)?);
        out.push(spline(&inner, None, None)?);
        for end in [0, 12] {
            out.push(line(at(outer[end].0, outer[end].1), at(inner[end].0, inner[end].1))?);
        }
    }
    // The waist is an arc, so its band is two more arcs around the same centre.
    let waist = &half()?[2];
    let echoes_kernel::curve::Curve::Circle { frame, radius } = waist.curve else {
        return Err(echoes_kernel::Error::broken("the waist is no arc"));
    };
    let mut ends = Vec::new();
    for more in [4.0, 6.4] {
        let sweep = waist.end - waist.start;
        let band = Segment {
            curve: echoes_kernel::curve::Curve::Circle { frame, radius: radius + more },
            start: waist.start + 0.16 * sweep,
            end: waist.end - 0.16 * sweep,
        };
        ends.push((band.start_point(), band.end_point()));
        out.push(band);
    }
    out.push(line(ends[0].0, ends[1].0)?);
    out.push(line(ends[0].1, ends[1].1)?);
    Ok(out)
}

/// What lies on top of the front, one layer each: neck with its head, fingerboard, tailpiece and bridge.
fn raised_parts() -> Result<Vec<Entity>> {
    let neck = polyline(
        &[
            (-12.0, 346.0, 0.0),
            (12.0, 346.0, 0.0),
            (10.0, 424.0, 0.0),
            (15.0, 432.0, 0.0),
            (11.0, 470.0, 0.0),
            (9.0, 476.0, 0.9),
            (-9.0, 476.0, 0.0),
            (-11.0, 470.0, 0.0),
            (-15.0, 432.0, 0.0),
            (-10.0, 424.0, 0.0),
        ],
        true,
    );
    let mut out = vec![Entity::new("NECK", neck)];
    // Four pegs through the head, two on each side.
    for (y, side) in [(436.0, 1.0), (452.0, -1.0), (447.0, 1.0), (463.0, -1.0)] {
        let x = |far: f64| side * far;
        let peg = [(x(10.0), y - 2.0), (x(26.0), y - 2.0), (x(26.0), y + 2.0), (x(10.0), y + 2.0)];
        let peg: Vec<_> = peg.iter().map(|&(x, y)| (x, y, 0.0)).collect();
        out.push(Entity::new("PEGS", polyline(&peg, true)));
        out.push(Entity::new("PEGS", Shape::Curve(circle(at(x(29.0), y), 6.5)[0].1.clone())));
    }
    let board = [(-13.0, 424.0, 0.0), (-19.0, 205.0, 0.35), (19.0, 205.0, 0.0), (13.0, 424.0, 0.0)];
    out.push(Entity::new("BOARD", polyline(&board, true)));
    // The sides leave the round lower end without a corner: across the line from its centre at (0, 24.4).
    let tail = [
        spline(&[(-20.0, 108.0), (-17.0, 66.0), (-7.0, 22.0)], None, Some((2.4, -7.0)))?,
        arc_through((-7.0, 22.0), (0.0, 17.0), (7.0, 22.0)),
        spline(&[(7.0, 22.0), (17.0, 66.0), (20.0, 108.0)], Some((2.4, 7.0)), None)?,
        arc_through((20.0, 108.0), (0.0, 116.0), (-20.0, 108.0)),
    ];
    out.extend(tail.map(|piece| Entity::new("TAIL", Shape::Curve(piece))));
    let bridge = [(-23.0, 176.0, 0.0), (23.0, 176.0, 1.0), (23.0, 184.0, 0.0), (-23.0, 184.0, 1.0)];
    out.push(Entity::new("BRIDGE", polyline(&bridge, true)));
    Ok(out)
}

/// The file that a violin maker would send.
pub(super) fn drawing() -> Result<dxf::Document> {
    let mut entities = Vec::new();
    for piece in half()? {
        entities.push(Entity::new("CUT", Shape::Curve(mirrored(&piece)?)));
        entities.push(Entity::new("CUT", Shape::Curve(piece)));
    }
    for piece in f_hole()? {
        entities.push(Entity::new("CUT", Shape::Curve(mirrored(&piece)?)));
        entities.push(Entity::new("CUT", Shape::Curve(piece)));
    }
    for piece in groove()? {
        entities.push(Entity::new("GROOVE", Shape::Curve(mirrored(&piece)?)));
        entities.push(Entity::new("GROOVE", Shape::Curve(piece)));
    }
    entities.extend(raised_parts()?);
    let layers = [("CUT", 1), ("GROOVE", 5), ("NECK", 3), ("PEGS", 3), ("BOARD", 3), ("TAIL", 3), ("BRIDGE", 3)];
    Ok(document(Units::Millimetres, &layers, entities))
}
