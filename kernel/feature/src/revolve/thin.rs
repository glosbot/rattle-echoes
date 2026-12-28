// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Thin walls along a turned outline.

use super::profile::{Profile, profile};
use crate::Revolve;
use crate::checks::missing;
use crate::outline::SAME;
use crate::turned::turned;
use area2d::{common, enclosed};
use body::{Body, Shapes, join};
use geom::{Curve, Segment};
use num::{Error, Result, Vec3};
use sketch::{Border, CurveKind, Drawing, offset};
use std::f64::consts::{FRAC_PI_2, TAU};

/// A wall along each outline of `step`, open or closed, turned around the axis. `sides` are its thicknesses in
/// millimetres to the left and to the right of the way along the outline, seen from the side to which z of `place`
/// points; one of them may be 0. Around an area whose border runs counter-clockwise, left is inside.
///
/// Corners stay sharp on both sides. An open wall ends square to its outline, and where the outline ends on the axis
/// the wall goes on to the axis. What runs along the axis gets no wall. `step.solid` has no meaning here.
///
/// Missing: walls along ellipses and splines, whose parallel curves are no such curves, and what `sketch::offset`
/// cannot do: an arc at a sharp corner, and walls that are thicker than there is room.
pub fn revolve_thin(shapes: &mut Shapes, step: &Revolve, sides: [f64; 2]) -> Result<Body> {
    let (low, high) = (step.start.min(step.end), step.start.max(step.end));
    if !(high > low && high - low < TAU + 1e-9) {
        return Err(Error::refused(format!("nothing can be revolved from {} to {} radians", step.start, step.end)));
    }
    let Profile { around, borders, own } = profile(&step.place, step.borders, &step.axis, false)?;
    let angles = (high - low < TAU - 1e-9).then_some((own + low, own + high));
    let mut bodies = Vec::new();
    for area in walls(&borders, sides)? {
        bodies.push(turned(shapes, &around, &area, angles, true)?);
    }
    joined(shapes, bodies)
}

/// The areas of the walls along all outlines.
pub(super) fn walls(borders: &[Border], sides: [f64; 2]) -> Result<Vec<Vec<Border>>> {
    if !(sides.iter().all(|side| side.is_finite() && *side >= 0.0) && sides[0] + sides[1] > SAME) {
        return Err(Error::refused(format!("a wall of {} mm and {} mm", sides[0], sides[1])));
    }
    let mut areas = Vec::new();
    for run in borders.iter().flat_map(runs) {
        areas.extend(wall(&run, sides)?);
    }
    if areas.is_empty() {
        return Err(Error::refused("the outline lies on the axis and leaves nothing behind"));
    }
    Ok(areas)
}

pub(super) fn joined(shapes: &Shapes, mut bodies: Vec<Body>) -> Result<Body> {
    match bodies.len() {
        1 => Ok(bodies.remove(0)),
        _ => join(shapes, &bodies.iter().collect::<Vec<_>>()),
    }
}

/// An outline without its pieces on the axis, which divide it.
fn runs(border: &Border) -> Vec<Border> {
    let on_axis = |piece: &Segment| {
        let line = matches!(piece.curve, Curve::Line { .. });
        line && piece.start_point().x.abs() < SAME && piece.end_point().x.abs() < SAME
    };
    let mut whole = border.clone();
    // Of a closed outline the run that goes on over its first point begins behind the axis.
    if is_closed(&whole)
        && let Some(gap) = whole.iter().position(|(_, piece)| on_axis(piece))
    {
        whole.rotate_left(gap);
    }
    whole.split(|(_, piece)| on_axis(piece)).filter(|run| !run.is_empty()).map(<[_]>::to_vec).collect()
}

fn is_closed(border: &Border) -> bool {
    match (border.first(), border.last()) {
        (Some((_, first)), Some((_, last))) => (last.end_point() - first.start_point()).length() < area2d::OPEN,
        _ => false,
    }
}

/// The areas of the wall along one outline, right of the axis.
fn wall(run: &Border, sides: [f64; 2]) -> Result<Vec<Vec<Border>>> {
    if run.iter().any(|(_, piece)| matches!(piece.curve, Curve::Ellipse { .. } | Curve::Spline(_))) {
        return Err(missing("a wall along an ellipse or a spline"));
    }
    let closed = is_closed(run);
    let mut line = run.clone();
    let mut over = false;
    if !closed {
        // An end on the axis goes on beyond it, and the axis cuts the wall there.
        let far = 2.0 * (sides[0] + sides[1]);
        if let Some((_, first)) = line.first_mut()
            && first.start_point().x < SAME
        {
            *first = longer(&first.reversed(), far)?.reversed();
            over = true;
        }
        if let Some((_, last)) = line.last_mut()
            && last.end_point().x < SAME
        {
            *last = longer(last, far)?;
            over = true;
        }
    }
    let (left, right) = (beside(&line, sides[0])?, beside(&line, -sides[1])?);
    let mut curves: Border = left.iter().chain(&right).cloned().collect();
    if !closed {
        for at_end in [false, true] {
            let tip = |line: &Border| tip(line, at_end);
            if let (Some(a), Some(b)) = (tip(&left), tip(&right)) {
                let direction = (b - a).unit().ok_or_else(|| Error::broken("a wall without a thickness"))?;
                let curve = Curve::Line { origin: a, direction };
                curves.push((0, Segment { curve, start: 0.0, end: (b - a).length() }));
            }
        }
    }
    let mut areas: Vec<Vec<Border>> = enclosed(&curves)?.into_iter().map(|area| area.borders).collect();
    // Around a closed outline the wall is the area with a hole, and the hole is an area too.
    areas.retain(|area| area.len() == if closed { 2 } else { 1 });
    let [area] = &areas[..] else {
        return Err(missing("a wall that meets itself"));
    };
    if !over {
        if let Some(x) = area.iter().flatten().map(|(_, piece)| piece.bounds().0.x).find(|x| *x < -SAME) {
            return Err(Error::refused(format!("the wall crosses the axis by {} mm", -x)));
        }
        return Ok(areas);
    }
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut wide = 0f64;
    for (_, piece) in area.iter().flatten() {
        let (least, most) = piece.bounds();
        (low, high, wide) = (low.min(least.y - 1.0), high.max(most.y + 1.0), wide.max(most.x + 1.0));
    }
    let right = crate::primitive::polygon(&[(0.0, low), (wide, low), (wide, high), (0.0, high)]);
    Ok(common(area, &[right])?.into_iter().map(|area| area.borders).collect())
}

/// The first or the last point of an outline.
fn tip(line: &Border, at_end: bool) -> Option<Vec3> {
    if at_end {
        line.last().map(|(_, piece)| piece.end_point())
    } else {
        line.first().map(|(_, piece)| piece.start_point())
    }
}

/// A piece that ends on the axis, longer by so much that a wall of half the thickness `far` ends beyond the axis.
fn longer(piece: &Segment, far: f64) -> Result<Segment> {
    let way = piece.end - piece.start;
    let longer = match &piece.curve {
        Curve::Line { direction, .. } => {
            // The flatter it meets the axis, the farther its wall reaches along it.
            let steep = direction.x.abs();
            if steep < 1e-3 {
                return Err(missing("a wall along a line that meets the axis nearly along it"));
            }
            Segment { end: piece.end + (far / steep).copysign(way), ..piece.clone() }
        }
        Curve::Circle { radius, .. } => {
            let across = piece.curve.tangent(piece.end).map_or(0.0, |t| t.x.abs());
            let more = far / radius / across;
            if more.is_nan() || more > FRAC_PI_2 {
                return Err(missing("a wall along an arc that is small beside its thickness and meets the axis"));
            }
            Segment { end: piece.end + more.copysign(way), ..piece.clone() }
        }
        _ => return Err(missing("a wall along an ellipse or a spline")),
    };
    Ok(longer)
}

/// The outline as a drawing in which neighbours share their points.
fn drawn(line: &Border) -> Result<Drawing> {
    let mut drawing = Drawing::default();
    let mut corners: Vec<u32> = line.iter().map(|(_, piece)| drawing.point(piece.start_point())).collect();
    corners.push(match (is_closed(line), line.last()) {
        (false, Some((_, last))) => drawing.point(last.end_point()),
        _ => corners[0],
    });
    for ((_, piece), ends) in line.iter().zip(corners.windows(2)) {
        let kind = match &piece.curve {
            Curve::Line { .. } => CurveKind::Line { start: ends[0], end: ends[1] },
            Curve::Circle { frame, radius } => {
                let centre = drawing.point(frame.origin);
                let forwards = (piece.end > piece.start) == (frame.z.z > 0.0);
                let [start, end] = if forwards { [ends[0], ends[1]] } else { [ends[1], ends[0]] };
                if line.len() == 1 && is_closed(line) {
                    CurveKind::Circle { centre, radius: *radius }
                } else {
                    CurveKind::Arc { centre, start, end }
                }
            }
            _ => return Err(missing("a wall along an ellipse or a spline")),
        };
        drawing.curves.push(sketch::Curve { kind, construction: false, reference: false });
    }
    Ok(drawing)
}

/// The outline at a distance to its left, in the same order and direction.
fn beside(line: &Border, distance: f64) -> Result<Border> {
    if distance == 0.0 {
        return Ok(line.clone());
    }
    let Some((_, first)) = line.first() else {
        return Ok(Border::new());
    };
    let middle = (first.start + first.end) / 2.0;
    let along = first.curve.tangent(middle).ok_or_else(|| Error::broken("a piece without a direction"))?;
    let along = if first.end < first.start { -along } else { along };
    let left = first.curve.point(middle) + Vec3::new(-along.y, along.x, 0.0) * distance.abs().min(1e-3);
    let mut drawing = drawn(line)?;
    let curves: Vec<u32> = (0..drawing.curves.len() as u32).collect();
    let mut found = Border::new();
    for curve in offset(&mut drawing, &curves, left, distance)? {
        found.push((0, drawing.segment(curve)?));
    }
    // A drawing has its arcs counter-clockwise.
    for i in 0..found.len() {
        let next = found.get(i + 1).or_else(|| found.first()).map(|(_, piece)| piece.clone());
        if let Some(next) = next.filter(|_| found.len() > 1) {
            let own = &found[i].1;
            let far = |p: Vec3| (p - next.start_point()).length().min((p - next.end_point()).length());
            let last = i + 1 == found.len() && !is_closed(line);
            let turned = if last {
                (own.start_point() - found[i - 1].1.end_point()).length()
                    > (own.end_point() - found[i - 1].1.end_point()).length()
            } else {
                far(own.start_point()) < far(own.end_point())
            };
            if turned {
                found[i].1 = own.reversed();
            }
        }
    }
    Ok(found)
}
