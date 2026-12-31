// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Exact curves through the points of an outline.
//!
//! The outline is divided at its corners. Each stretch between two corners becomes as few lines and arcs as pass its
//! points, and splines where neither fits: the cheapest way from point to point is searched, where a line costs 1, an arc
//! 1.5 and a spline 2 and a little for every point that it passes.

use super::Outline;
use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Result, Vec3};
use std::{f64::consts::TAU, sync::Arc};

const LINE: f64 = 1.0;
const ARC: f64 = 1.5;
const SPLINE: f64 = 2.0;
const SPLINE_STEP: f64 = 0.2;
/// Fewer steps than this may be an arc by chance: three points always lie on one.
const ARC_STEPS: usize = 4;
/// A circle larger than this many times the stretch is a line or a free curve.
const FLATTEST: f64 = 200.0;
/// Where two neighbouring curves are meant to run into each other, their directions differ by less than this many times
/// the angle of the stretch there.
const SMOOTH: f64 = 0.75;

/// The outline as lines, arcs, whole circles and splines, one after the other, each beginning exactly where the one
/// before ends. Every point of the outline lies within `within` millimetres of them; between its points a mesh does not
/// say where the skin was. Where the outline turns by `corner` radians or more there is a corner; 0.5 suits meshes with 16
/// and more steps around a circle. `plane` is the plane of the outline.
///
/// For the curves of a sketch, cut with [`Frame::WORLD`] or move them there.
pub fn curves(outline: &Outline, plane: &Frame, within: f64, corner: f64) -> Result<Vec<Segment>> {
    if !(within > 0.0 && within.is_finite() && corner > 0.0 && corner.is_finite()) {
        return Err(Error::refused("curves through an outline need a distance and an angle above 0"));
    }
    if outline.points.len() < 2 || !outline.points.iter().all(|p| p.is_finite()) {
        return Err(Error::argument("an outline needs two points or more, and all of them numbers"));
    }
    let mut points = outline.points.clone();
    let count = points.len();
    let bend = |i: usize| {
        let (before, here, next) = (points[(i + count - 1) % count], points[i], points[(i + 1) % count]);
        let (a, b) = (here - before, next - here);
        a.cross(b).length().atan2(a.dot(b))
    };
    let mut corners: Vec<usize> =
        (0..count).filter(|&i| (outline.closed || (i > 0 && i + 1 < count)) && bend(i) >= corner).collect();
    if outline.closed {
        if corners.is_empty() {
            if let Some(circle) = whole_circle(&points, plane, within) {
                return Ok(vec![circle]);
            }
            // No corner: begin where the longest step begins, which is a straight side when there is one
            let step = |i: usize| (points[(i + 1) % count] - points[i]).length();
            let first = (0..count).fold(0, |best, i| if step(i) > step(best) * (1.0 + 1e-9) { i } else { best });
            if step(first) < 2.0 * step((first + 1) % count).max(step((first + count - 1) % count)) {
                return smooth_loop(&points, plane, within);
            }
            points.rotate_left(first);
            corners = Vec::new();
        } else {
            let first = corners[0];
            points.rotate_left(first);
            corners.iter_mut().for_each(|i| *i -= first);
            corners.remove(0);
        }
        points.push(points[0]);
    }
    let mut made = Vec::new();
    let mut from = 0;
    corners.push(points.len() - 1);
    for to in corners {
        made.extend(stretch(&points[from..=to], plane, within)?);
        from = to;
    }
    Ok(made)
}

/// A closed line without a corner and without a long straight side: arcs when they need few pieces, or one closed spline.
fn smooth_loop(points: &[Vec3], plane: &Frame, within: f64) -> Result<Vec<Segment>> {
    // Begin where the bending changes most, at the end of an arc
    let count = points.len();
    let turn = |i: usize| {
        let (before, here, next) = (points[(i + count - 1) % count], points[i], points[(i + 1) % count]);
        let (a, b) = (here - before, next - here);
        2.0 * a.cross(b).dot(plane.z) / (a.length() * b.length() * (next - before).length())
    };
    let turns: Vec<f64> = (0..count).map(turn).collect();
    let change = |i: usize| (turns[(i + 1) % count] - turns[(i + count - 1) % count]).abs();
    let first = (0..count).fold(0, |best, i| if change(i) > change(best) * (1.0 + 1e-9) { i } else { best });
    let mut ring = points.to_vec();
    ring.rotate_left(first);
    ring.push(ring[0]);
    let steps = way(&ring, plane, within);
    if steps.iter().all(|step| step.kind != Kind::Free) {
        return steps.iter().map(|step| piece(&ring, step, plane, [None, None], within)).collect();
    }
    let fit = Spline::near_points(points, true, [None, None], within)?;
    let (start, end) = fit.curve.domain();
    Ok(vec![Segment { curve: Curve::Spline(Arc::new(fit.curve)), start, end }])
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Line,
    Arc,
    Free,
}

/// What passes the points from one to another.
#[derive(Clone, Copy)]
struct Step {
    from: usize,
    to: usize,
    kind: Kind,
}

/// The curves between two corners.
fn stretch(points: &[Vec3], plane: &Frame, within: f64) -> Result<Vec<Segment>> {
    let steps = way(points, plane, within);
    let mut made: Vec<Option<Segment>> = Vec::with_capacity(steps.len());
    for step in &steps {
        made.push(match step.kind {
            Kind::Free => None,
            _ => Some(piece(points, step, plane, [None, None], within)?),
        });
    }
    for i in 0..steps.len() {
        if steps[i].kind != Kind::Free {
            continue;
        }
        // A spline runs into its neighbours where the points do
        let own = &points[steps[i].from..=steps[i].to];
        let before = i.checked_sub(1).and_then(|j| made[j].as_ref()).and_then(|piece| tangent(piece, true));
        let after = steps.get(i + 1).and_then(|_| made[i + 1].as_ref()).and_then(|piece| tangent(piece, false));
        let ends = [
            before.filter(|way| runs_on(*way, own[1] - own[0], bend_at(own, 1))),
            after.filter(|way| {
                let last = own.len() - 1;
                runs_on(*way, own[last] - own[last - 1], bend_at(own, last - 1))
            }),
        ];
        made[i] = Some(piece(points, &steps[i], plane, ends, within)?);
    }
    Ok(made.into_iter().flatten().collect())
}

fn bend_at(points: &[Vec3], i: usize) -> f64 {
    let (Some(next), true) = (points.get(i + 1), i > 0) else { return 0.0 };
    let (a, b) = (points[i] - points[i - 1], *next - points[i]);
    a.cross(b).length().atan2(a.dot(b))
}

fn runs_on(way: Vec3, step: Vec3, bend: f64) -> bool {
    way.cross(step).length().atan2(way.dot(step)) <= SMOOTH * bend + 0.02
}

/// The direction in which a piece is walked at its end or its beginning.
fn tangent(piece: &Segment, at_end: bool) -> Option<Vec3> {
    let along = piece.curve.tangent(if at_end { piece.end } else { piece.start })?;
    Some(if piece.end >= piece.start { along } else { -along })
}

fn piece(points: &[Vec3], step: &Step, plane: &Frame, ends: [Option<Vec3>; 2], within: f64) -> Result<Segment> {
    let own = &points[step.from..=step.to];
    let (first, last) = (own[0], own[own.len() - 1]);
    match step.kind {
        Kind::Line => {
            let way = (last - first).unit().ok_or_else(|| Error::broken("an outline has two equal points"))?;
            Ok(Segment {
                curve: Curve::Line { origin: first, direction: way },
                start: 0.0,
                end: (last - first).length(),
            })
        }
        Kind::Arc => arc(own, plane, within).ok_or_else(|| Error::broken("an arc of an outline was lost")),
        Kind::Free => {
            let fit = Spline::near_points(own, false, ends, within)?;
            let (start, end) = fit.curve.domain();
            Ok(Segment { curve: Curve::Spline(Arc::new(fit.curve)), start, end })
        }
    }
}

/// The cheapest way from the first to the last point.
fn way(points: &[Vec3], plane: &Frame, within: f64) -> Vec<Step> {
    let last = points.len() - 1;
    let far = |from: usize, least: usize, fits: &dyn Fn(&[Vec3]) -> bool| {
        // Doubling, then halving, as in a search for the end of a list that has none
        let mut good = from;
        let mut step = least;
        while from + step <= last && fits(&points[from..=from + step]) {
            good = from + step;
            step *= 2;
        }
        let mut bad = (from + step).min(last + 1);
        while good > from && bad - good > 1 {
            let middle = good.midpoint(bad);
            if fits(&points[from..=middle]) { good = middle } else { bad = middle }
        }
        good
    };
    let mut best: Vec<(f64, Step)> = vec![(f64::INFINITY, Step { from: 0, to: 0, kind: Kind::Line }); points.len()];
    best[0].0 = 0.0;
    // The cheapest place from which a spline can still go on
    let mut free = (f64::INFINITY, 0);
    for i in 0..points.len() {
        if i > 0 {
            let cost = free.0 + SPLINE + SPLINE_STEP * i as f64;
            if cost < best[i].0 {
                best[i] = (cost, Step { from: free.1, to: i, kind: Kind::Free });
            }
        }
        let here = best[i].0;
        if here - SPLINE_STEP * (i as f64) < free.0 {
            free = (here - SPLINE_STEP * i as f64, i);
        }
        let line = far(i, 1, &|own| is_line(own, within));
        for to in i + 1..=line {
            // Not every part of a stretch that fits does fit itself
            if here + LINE < best[to].0 && is_line(&points[i..=to], within) {
                best[to] = (here + LINE, Step { from: i, to, kind: Kind::Line });
            }
        }
        let bow = far(i, ARC_STEPS, &|own| arc(own, plane, within).is_some());
        for to in i + ARC_STEPS..=bow {
            if here + ARC < best[to].0 && arc(&points[i..=to], plane, within).is_some() {
                best[to] = (here + ARC, Step { from: i, to, kind: Kind::Arc });
            }
        }
    }
    let mut steps = Vec::new();
    let mut at = last;
    while at > 0 {
        steps.push(best[at].1);
        at = best[at].1.from;
    }
    steps.reverse();
    steps
}

fn is_line(points: &[Vec3], within: f64) -> bool {
    let (first, last) = (points[0], points[points.len() - 1]);
    if points.len() == 2 {
        return true;
    }
    let Some(way) = (last - first).unit() else { return false };
    // Points that all lie on one side show a bow, however flat: it has to be flatter than a line may miss
    points.iter().all(|p| (*p - first - way * (*p - first).dot(way)).length() <= within)
}

/// The arc from the first to the last point that passes nearest to those between: its centre lies on the line in the
/// middle between the two, where the squares are least. `None` when a point lies farther away, or steps go backwards.
fn arc(points: &[Vec3], plane: &Frame, within: f64) -> Option<Segment> {
    let (first, last) = (points[0], points[points.len() - 1]);
    let chord = last - first;
    let middle = (first + last) / 2.0;
    let across = plane.z.cross(chord).unit()?;
    let half = chord.dot(chord) / 4.0;
    let (mut above, mut below) = (0.0, 0.0);
    for p in &points[1..points.len() - 1] {
        let from = *p - middle;
        let high = from.dot(across);
        above += high * (from.dot(from) - half);
        below += 2.0 * high * high;
    }
    let shift = above / below;
    if !shift.is_finite() {
        return None;
    }
    let centre = middle + across * shift;
    let radius = (half + shift * shift).sqrt();
    let reach = points.iter().map(|p| (*p - first).length()).fold(0.0, f64::max);
    if radius > FLATTEST * reach || points.iter().any(|p| ((*p - centre).length() - radius).abs() > within) {
        return None;
    }
    let sweep = sweep(points, centre, plane)?;
    let x = (first - centre).unit()?;
    let frame = Frame { origin: centre, x, y: plane.z.cross(x), z: plane.z };
    Some(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: sweep })
}

/// The angle around the centre from the first to the last point, when all steps go the same way and are of a like size.
fn sweep(points: &[Vec3], centre: Vec3, plane: &Frame) -> Option<f64> {
    let mut sum = 0.0;
    let (mut least, mut most) = (f64::INFINITY, 0.0f64);
    for ends in points.windows(2) {
        let (a, b) = (ends[0] - centre, ends[1] - centre);
        let step = a.cross(b).dot(plane.z).atan2(a.dot(b));
        if step == 0.0 || step * sum < 0.0 {
            return None;
        }
        sum += step;
        (least, most) = (least.min(step.abs()), most.max(step.abs()));
    }
    // One long step among short ones is a straight side, not a part of the round
    let even = most <= 4.0 * (sum.abs() / (points.len() - 1) as f64);
    (even && sum.abs() < TAU && least > 0.0).then_some(sum)
}

/// The circle nearest to all points of a closed line (I. Kåsa, "A circle fitting procedure and its error analysis", 1976).
fn whole_circle(points: &[Vec3], plane: &Frame, within: f64) -> Option<Segment> {
    if points.len() < 2 * ARC_STEPS {
        return None;
    }
    let count = points.len() as f64;
    let middle = points.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / count;
    let mut rows = [[0.0; 3]; 3];
    let mut right = [0.0; 3];
    for p in points {
        let from = *p - middle;
        let row = [from.dot(plane.x), from.dot(plane.y), 1.0];
        for i in 0..3 {
            (0..3).for_each(|j| rows[i][j] += row[i] * row[j]);
            right[i] += row[i] * from.dot(from);
        }
    }
    let [x, y, _] = num::solve(rows, right)?;
    let centre = middle + plane.x * (x / 2.0) + plane.y * (y / 2.0);
    let radius = points.iter().map(|p| (*p - centre).length()).sum::<f64>() / count;
    if points.iter().any(|p| ((*p - centre).length() - radius).abs() > within) {
        return None;
    }
    let ring: Vec<Vec3> = points.iter().chain(&points[..1]).copied().collect();
    let mut sum = 0.0;
    for ends in ring.windows(2) {
        let (a, b) = (ends[0] - centre, ends[1] - centre);
        sum += a.cross(b).dot(plane.z).atan2(a.dot(b));
    }
    if (sum.abs() - TAU).abs() > 1e-6 {
        return None;
    }
    let x = (points[0] - centre).unit()?;
    let frame = Frame { origin: centre, x, y: plane.z.cross(x), z: plane.z };
    Some(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU.copysign(sum) })
}
