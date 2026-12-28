// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bands of equal width around lines and arcs of a plane, and areas that grow and shrink by them.

use crate::checks::{finite, missing};
use crate::extrude::straight;
use crate::outline::{SAME, plain};
use area2d::{Area, Border};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use std::f64::consts::{PI, TAU};

/// Ends closer together than this, in millimetres, meet in one point; as in `area2d`.
const MEET: f64 = 1e-5;
/// Headings that differ by less, in radians, are one.
const SMOOTH: f64 = 1e-6;
/// Outer corners of a band are sharp. One that reaches farther than this many half widths is refused.
const LONGEST: f64 = 10.0;

/// One end of a piece at a point where pieces meet.
struct Arm {
    piece: usize,
    /// The angle of the way out of the point along the piece.
    heading: f64,
}

/// The lines and arcs of a net, each longer than nothing and in the plane z = 0; others are refused or missing.
pub(super) fn checked(net: &[(u32, Segment)]) -> Result<Vec<Segment>> {
    if net.is_empty() {
        return Err(Error::refused("there is no line"));
    }
    let checked = |(_, piece): &(u32, Segment)| {
        if !plain(piece) {
            return Err(missing("a rib, web or lip along ellipses and splines"));
        }
        let places = [piece.start, (piece.start + piece.end) / 2.0, piece.end].map(|t| piece.curve.point(t));
        if places.iter().any(|p| !finite(*p)) {
            return Err(Error::argument("a line without numbers"));
        }
        if places.iter().any(|p| p.z.abs() > SAME) {
            return Err(Error::refused("a line does not lie in the plane of its sketch"));
        }
        if piece.length() <= MEET {
            return Err(Error::refused("a line has no length"));
        }
        Ok(if piece.end < piece.start { piece.reversed() } else { piece.clone() })
    };
    net.iter().map(checked).collect()
}

/// The same pieces, divided where another one ends on them.
fn divided(net: &[Segment]) -> Vec<Segment> {
    let ends: Vec<Vec3> = net.iter().flat_map(|piece| [piece.start_point(), piece.end_point()]).collect();
    let mut parts = Vec::new();
    for piece in net {
        let on_it = |p: &Vec3| {
            let t = piece.nearest(*p);
            let foot = piece.curve.point(t);
            let inside = (foot - piece.start_point()).length() > MEET && (foot - piece.end_point()).length() > MEET;
            (inside && (foot - *p).length() <= MEET).then_some(t)
        };
        let mut stops: Vec<f64> = ends.iter().filter_map(on_it).collect();
        stops.sort_by(f64::total_cmp);
        let mut from = piece.start;
        for stop in stops {
            let part = Segment { curve: piece.curve.clone(), start: from, end: stop };
            if part.length() > MEET {
                parts.push(part);
                from = stop;
            }
        }
        parts.push(Segment { curve: piece.curve.clone(), start: from, end: piece.end });
    }
    parts
}

pub(super) fn heading(piece: &Segment, at_end: bool) -> Result<Vec3> {
    let along = piece.curve.tangent(if at_end { piece.end } else { piece.start });
    let along = along.ok_or_else(|| Error::broken("a line without a direction"))?;
    Ok(if piece.end < piece.start { -along } else { along })
}

fn towards(angle: f64) -> Vec3 {
    let (sin, cos) = angle.sin_cos();
    Vec3::new(cos, sin, 0.0)
}

/// Closed borders that together cover everything beside the pieces up to `half` millimetres away, on both sides. They
/// overlap; `area2d::join` makes areas of them. Free ends are square, and where pieces meet at an angle the outer side
/// goes on to a sharp corner.
pub(super) fn bands(net: &[Segment], half: f64) -> Result<Vec<Border>> {
    let net = divided(net);
    let mut borders = Vec::new();
    for piece in &net {
        borders.extend(band(piece, half)?);
    }
    let mut points: Vec<(Vec3, Vec<Arm>)> = Vec::new();
    for (i, piece) in net.iter().enumerate() {
        for (at_end, p) in [(false, piece.start_point()), (true, piece.end_point())] {
            let out = heading(piece, at_end)? * if at_end { -1.0 } else { 1.0 };
            let arm = Arm { piece: i, heading: out.y.atan2(out.x) };
            match points.iter_mut().find(|(known, _)| (*known - p).length() <= MEET) {
                Some((_, arms)) => arms.push(arm),
                None => points.push((p, vec![arm])),
            }
        }
    }
    for (point, arms) in &mut points {
        arms.sort_by(|a, b| a.heading.total_cmp(&b.heading));
        if arms.len() < 2 {
            continue;
        }
        for i in 0..arms.len() {
            let (one, other) = (&arms[i], &arms[(i + 1) % arms.len()]);
            let gap = (other.heading - one.heading).rem_euclid(TAU);
            // Two arms in one direction leave a gap of a whole turn, or of nothing.
            if gap <= PI + SMOOTH {
                continue;
            }
            let reach = half / ((gap - PI) / 2.0).cos();
            if gap > TAU - SMOOTH || reach > LONGEST * half {
                return Err(Error::refused("two lines meet at so small an angle that their corner has no end"));
            }
            if [one, other].iter().any(|arm| matches!(net[arm.piece].curve, Curve::Circle { .. })) {
                return Err(missing("a band around a sharp corner beside an arc"));
            }
            let ends = [one.heading + PI / 2.0, one.heading + gap - PI / 2.0].map(|a| *point + towards(a) * half);
            let corner = *point + towards(one.heading + gap / 2.0) * reach;
            borders.push(ring(&[*point, ends[0], corner, ends[1]])?);
        }
    }
    Ok(borders)
}

/// Straight lines around, from point to point.
pub(super) fn ring(points: &[Vec3]) -> Result<Border> {
    (0..points.len()).map(|i| Ok((i as u32, straight([points[i], points[(i + 1) % points.len()]])?))).collect()
}

/// The borders of what lies beside one piece, counter-clockwise; that of a hole in it runs clockwise.
fn band(piece: &Segment, half: f64) -> Result<Vec<Border>> {
    let Curve::Circle { frame, radius } = &piece.curve else {
        let aside = Vec3::Z.cross(heading(piece, false)?) * half;
        let [a, b] = [piece.start_point(), piece.end_point()];
        return Ok(vec![ring(&[a - aside, b - aside, b + aside, a + aside])?]);
    };
    let circle =
        |radius: f64, start: f64, end: f64| (0, Segment { curve: Curve::Circle { frame: *frame, radius }, start, end });
    let (start, end, left) = (piece.start, piece.end, radius - half);
    // A circle may look down; then its angles run clockwise.
    let upright = |border: Border| if frame.z.z > 0.0 { border } else { reversed(&border) };
    if end - start > TAU - 1e-9 {
        let outer = upright(vec![circle(radius + half, start, start + TAU)]);
        let inner = (left > SAME).then(|| upright(vec![circle(left, start + TAU, start)]));
        return Ok([Some(outer), inner].into_iter().flatten().collect());
    }
    let wide = circle(radius + half, start, end);
    let [a, b] = [wide.1.end_point(), wide.1.start_point()];
    let border = if left > SAME {
        let inner = circle(left, end, start);
        let ends = [straight([a, inner.1.start_point()])?, straight([inner.1.end_point(), b])?];
        let [there, back] = ends;
        vec![wide, (1, there), inner, (2, back)]
    } else {
        vec![wide, (1, straight([a, frame.origin])?), (2, straight([frame.origin, b])?)]
    };
    Ok(vec![upright(border)])
}

fn reversed(border: &Border) -> Border {
    border.iter().rev().map(|(number, piece)| (*number, piece.reversed())).collect()
}

/// A flat area larger by `by` millimetres on all sides, or smaller when `by` is negative; corners stay sharp. It may fall
/// into several areas or into none.
pub(super) fn grown(borders: &[Border], by: f64) -> Result<Vec<Area>> {
    let net = checked(&borders.concat())?;
    if by == 0.0 {
        return area2d::join(borders);
    }
    let beside = bands(&net, by.abs())?;
    if by > 0.0 { area2d::join(&[borders, &beside].concat()) } else { area2d::cut(borders, &beside) }
}

/// The same for a border that is walked round: only the plane of a circle counts here, not how it looks.
pub(super) fn circle(centre: Vec3, radius: f64) -> Border {
    let frame = Frame { origin: centre, ..Frame::WORLD };
    vec![(0, Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU })]
}
