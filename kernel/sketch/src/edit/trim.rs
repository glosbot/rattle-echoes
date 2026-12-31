// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Trim, extend, break and split.

use super::join::seamless;
use super::piece::{Run, WHOLE, nearest_on};
use crate::Drawing;
use crate::plane::{TOUCH, given};
use crate::solver::Entity;
use geom::crossing::curve_and_curve;
use geom::{Curve, Segment};
use num::{Error, Result, Vec3};

/// What a cut has made of a curve.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cut {
    /// What is there now, in walking order. The first piece has the number of the curve; it is not in the list when
    /// nothing was left of the curve.
    pub pieces: Vec<u32>,
    /// What went: points that nothing hangs on any more, and the curve itself when nothing was left of it. Rules about
    /// them have to go as well.
    pub gone: Vec<Entity>,
}

/// Takes out the part of a curve that is nearest to `near`, up to its neighbours: to where other curves cross it, touch
/// it or end on it, or where it crosses itself, on both sides. Without such a place on one side the curve is cut back to
/// there, without any it goes altogether. All curves of the drawing count, construction and reference curves too.
///
/// Refused: a reference curve, and a place where two parts meet, because it does not say which of them goes.
pub fn trim(drawing: &mut Drawing, curve: u32, near: Vec3) -> Result<Cut> {
    given(near)?;
    let run = Run::to_change(drawing, curve)?;
    let cuts = cuts(drawing, &run)?;
    let own = nearest_on(&run.segment, near);
    let place = run.point(own);
    if cuts.iter().any(|&cut| (run.point(cut) - place).length() <= TOUCH) {
        return Err(Error::refused("two parts of the curve meet there, and the place does not say which one goes"));
    }
    let mut gone = Vec::new();
    let (start, end) = (run.segment.start, run.segment.end);
    let piece = |from: f64, to: f64| Segment { curve: run.segment.curve.clone(), start: from, end: to };
    if run.closed {
        // Around: what stays goes from the cut behind the place to the one before it.
        let after = cuts.iter().copied().find(|&cut| cut > own).or(cuts.first().copied());
        let before = cuts.iter().copied().rfind(|&cut| cut < own).or(cuts.last().copied());
        let (Some(from), Some(to)) = (after, before) else { return erased(drawing, curve) };
        if cuts.len() < 2 {
            return erased(drawing, curve);
        }
        let rest = around(&run, from, to)?;
        let ends = [drawing.point(rest.start_point()), drawing.point(rest.end_point())];
        drawing.reshape(curve, rest, ends, &mut gone);
        return Ok(Cut { pieces: vec![curve], gone });
    }
    let before = cuts.iter().copied().rfind(|&cut| cut < own);
    let after = cuts.iter().copied().find(|&cut| cut > own);
    let mut pieces = vec![curve];
    match (before, after) {
        (None, None) => return erased(drawing, curve),
        (Some(cut), None) => _ = drawing.move_end(&run, &piece(start, cut), true, &mut gone)?,
        (None, Some(cut)) => _ = drawing.move_end(&run, &piece(cut, end), false, &mut gone)?,
        (Some(one), Some(two)) => {
            let Some(ends) = run.ends else { return Err(Error::broken("an open curve has no ends")) };
            let (first, second) = (piece(start, one), piece(two, end));
            let new = [drawing.point(first.end_point()), drawing.point(second.start_point())];
            pieces.push(drawing.draw_piece(curve, second, [new[1], ends[1]]));
            drawing.reshape(curve, first, [ends[0], new[0]], &mut gone);
        }
    }
    Ok(Cut { pieces, gone })
}

fn erased(drawing: &mut Drawing, curve: u32) -> Result<Cut> {
    Ok(Cut { pieces: Vec::new(), gone: drawing.erase(Entity::Curve(curve as usize), &[])? })
}

/// Breaks a curve wherever another one crosses it, touches it or ends on it, and where it crosses itself. Neighbours
/// among the pieces share their point. A closed curve with one such place becomes an open one that begins and ends there.
/// Without any it stays as it is.
pub fn break_up(drawing: &mut Drawing, curve: u32) -> Result<Cut> {
    let run = Run::to_change(drawing, curve)?;
    let cuts = cuts(drawing, &run)?;
    if cuts.is_empty() {
        return Ok(Cut { pieces: vec![curve], gone: Vec::new() });
    }
    broken(drawing, &run, &cuts)
}

/// Breaks a curve at the place that is nearest to `at`. A closed one becomes an open one that begins and ends there.
/// Refused at the ends of a curve.
pub fn split(drawing: &mut Drawing, curve: u32, at: Vec3) -> Result<Cut> {
    given(at)?;
    let run = Run::to_change(drawing, curve)?;
    let t = nearest_on(&run.segment, at);
    let place = run.point(t);
    let ends = [run.segment.start_point(), run.segment.end_point()];
    if !run.closed && ends.iter().any(|end| (*end - place).length() <= TOUCH) {
        return Err(Error::refused("a curve cannot be broken at its end"));
    }
    broken(drawing, &run, &[t])
}

fn broken(drawing: &mut Drawing, run: &Run, cuts: &[f64]) -> Result<Cut> {
    let mut gone = Vec::new();
    let points: Vec<u32> = cuts.iter().map(|&cut| drawing.point(run.point(cut))).collect();
    let segment = &run.segment;
    let piece = |from: f64, to: f64| Segment { curve: segment.curve.clone(), start: from, end: to };
    let mut pieces: Vec<(Segment, [u32; 2])> = Vec::new();
    for i in 1..cuts.len() {
        pieces.push((piece(cuts[i - 1], cuts[i]), [points[i - 1], points[i]]));
    }
    let last = cuts.len() - 1;
    match run.ends.filter(|_| !run.closed) {
        Some([start, end]) => {
            pieces.insert(0, (piece(segment.start, cuts[0]), [start, points[0]]));
            pieces.push((piece(cuts[last], segment.end), [points[last], end]));
        }
        None => pieces.push((around(run, cuts[last], cuts[0])?, [points[last], points[0]])),
    }
    let mut numbers = vec![run.number];
    let rest = pieces.split_off(1);
    numbers.extend(rest.into_iter().map(|(piece, ends)| drawing.draw_piece(run.number, piece, ends)));
    for (piece, ends) in pieces {
        drawing.reshape(run.number, piece, ends, &mut gone);
    }
    Ok(Cut { pieces: numbers, gone })
}

/// The piece of a closed curve from one parameter over its start to another, or once around when they are the same.
fn around(run: &Run, from: f64, to: f64) -> Result<Segment> {
    let Segment { curve, start, end } = &run.segment;
    if curve.period().is_some() {
        return Ok(Segment { curve: curve.clone(), start: from, end: if to > from { to } else { to + WHOLE } });
    }
    let piece = |from: f64, to: f64| Segment { curve: curve.clone(), start: from, end: to };
    let whole = |t: f64| (run.point(t) - run.point(*start)).length() <= TOUCH;
    if to > from {
        return Ok(piece(from, to));
    }
    match (whole(from), whole(to)) {
        (true, true) => Ok(piece(*start, *end)),
        (true, false) => Ok(piece(*start, to)),
        (false, true) => Ok(piece(from, *end)),
        (false, false) => seamless(&piece(from, *end), &piece(*start, to)),
    }
}

/// The parameters inside a run at which something meets it, rising. Those at its ends are left out, but for a closed one,
/// where the start may be such a place too.
fn cuts(drawing: &Drawing, run: &Run) -> Result<Vec<f64>> {
    let mut found = Vec::new();
    for number in drawing.numbers().filter(|&number| number != run.number) {
        found.extend(meetings(&run.segment, &drawing.segment(number)?)?);
    }
    found.extend(own_crossings(&run.segment)?);
    let (start, end) = (run.segment.start, run.segment.end);
    if run.closed {
        // The end is the start again.
        let seam = run.segment.start_point();
        for t in &mut found {
            if (run.point(*t) - seam).length() <= TOUCH && *t > (start + end) / 2.0 {
                *t = start;
            }
        }
    } else {
        let ends = [run.segment.start_point(), run.segment.end_point()];
        found.retain(|&t| {
            let nearer = ends[usize::from(t > (start + end) / 2.0)];
            (run.point(t) - nearer).length() > TOUCH
        });
    }
    found.sort_by(f64::total_cmp);
    found.dedup_by(|b, a| (run.point(*a) - run.point(*b)).length() <= TOUCH && run.between(*a, *b) <= 10.0 * TOUCH);
    Ok(found)
}

/// Where a curve meets a piece, as parameters of the piece. Where they lie on each other the ends of that part count.
pub(super) fn meetings(piece: &Segment, other: &Segment) -> Result<Vec<f64>> {
    let common = curve_and_curve(piece, other).map_err(Error::refused)?;
    let single = common.places.iter().map(|place| place.t);
    Ok(single.chain(common.along.iter().flat_map(|&(from, to)| [from, to])).collect())
}

/// Where a spline crosses itself, both parameters of each place. The spline falls into pieces that turn too little to
/// come back to themselves.
fn own_crossings(segment: &Segment) -> Result<Vec<f64>> {
    let Curve::Spline(spline) = &segment.curve else { return Ok(Vec::new()) };
    let inside = spline.knots.iter().copied().filter(|&knot| segment.start < knot && knot < segment.end);
    let mut knots: Vec<f64> = [segment.start].into_iter().chain(inside).chain([segment.end]).collect();
    knots.dedup();
    let steps = 32.max(4 * knots.len()) / (knots.len() - 1);
    let mut places = vec![segment.start];
    let mut turned = 0.0;
    let direction = |t: f64| segment.curve.tangent(t).unwrap_or(Vec3::X);
    let mut last = segment.start;
    for pair in knots.windows(2) {
        for step in 1..=steps {
            let t = if step == steps { pair[1] } else { pair[0] + (pair[1] - pair[0]) * step as f64 / steps as f64 };
            let (a, b) = (direction(last), direction(t));
            turned += a.cross(b).length().atan2(a.dot(b));
            if turned > 1.0 && t < segment.end {
                places.push(t);
                turned = 0.0;
            }
            last = t;
        }
    }
    places.push(segment.end);
    let piece = |i: usize| Segment { curve: segment.curve.clone(), start: places[i], end: places[i + 1] };
    let mut found = Vec::new();
    for i in 0..places.len() - 1 {
        for k in i + 1..places.len() - 1 {
            let common = curve_and_curve(&piece(i), &piece(k)).map_err(Error::refused)?;
            for meeting in common.places {
                // Neighbours meet in their common end, and a closed curve at its seam.
                let joint = k == i + 1 && (meeting.point - segment.curve.point(places[k])).length() <= 10.0 * TOUCH;
                let seam = i == 0 && k + 2 == places.len() && (meeting.point - segment.start_point()).length() <= TOUCH;
                if !joint && !(seam && (segment.end_point() - segment.start_point()).length() <= TOUCH) {
                    found.extend([meeting.t, meeting.other_t]);
                }
            }
        }
    }
    Ok(found)
}

/// Lets a curve go on beyond its end nearer to `near` until it meets the next other curve, and gives the number of its
/// point there. A line goes straight on, an arc and a piece of an ellipse around their centre. A spline of one piece, such
/// as a conic, goes on as what it is, over at most as much of its parameter as it has; one of several pieces as a
/// parabola that has its vertex in the end, with the same direction and curvature.
///
/// Refused: a closed or a reference curve, and an end with nothing in its way.
pub fn extend(drawing: &mut Drawing, curve: u32, near: Vec3) -> Result<u32> {
    let (run, last) = open(drawing, curve, near)?;
    let from = run.point(if last { run.segment.end } else { run.segment.start });
    let others: Vec<Segment> = drawing
        .numbers()
        .filter(|&number| number != curve)
        .map(|number| drawing.segment(number))
        .collect::<Result<_>>()?;
    // A line goes as far as the farthest corner of a box around another curve.
    let reach = others.iter().flat_map(|other| <[Vec3; 2]>::from(other.bounds())).map(|p| (p - from).length());
    let (beyond, whole) = run.beyond(last, 2.0 * reach.fold(1.0, f64::max))?;
    let mut found = Vec::new();
    for other in &others {
        found.extend(meetings(&beyond, other)?);
    }
    found.retain(|&t| (beyond.curve.point(t) - from).length() > TOUCH);
    let next = found.into_iter().reduce(|a, b| if last { a.min(b) } else { a.max(b) });
    let next = next.ok_or_else(|| Error::refused("no other curve lies in the way of this end"))?;
    moved_to(drawing, &run, whole, last, next)
}

/// Lets a curve go on beyond its end nearer to `to` up to the place that is nearest to `to`, and gives the number of its
/// point there. It goes on as [`extend`] says. Refused when that would not make it longer.
pub fn extend_to(drawing: &mut Drawing, curve: u32, to: Vec3) -> Result<u32> {
    let (run, last) = open(drawing, curve, to)?;
    let from = run.point(if last { run.segment.end } else { run.segment.start });
    let (beyond, whole) = run.beyond(last, 2.0 * (to - from).length() + 1.0)?;
    let t = nearest_on(&beyond, to);
    if (beyond.curve.point(t) - from).length() <= TOUCH {
        return Err(Error::refused("the curve does not get longer towards this place"));
    }
    moved_to(drawing, &run, whole, last, t)
}

fn open(drawing: &Drawing, curve: u32, near: Vec3) -> Result<(Run, bool)> {
    given(near)?;
    let run = Run::to_change(drawing, curve)?;
    if run.closed || run.ends.is_none() {
        return Err(Error::refused("a curve that goes around has no end that could go on"));
    }
    let [first, last] = [run.segment.start_point(), run.segment.end_point()].map(|end| (end - near).length());
    Ok((run, last <= first))
}

fn moved_to(drawing: &mut Drawing, run: &Run, curve: Curve, last: bool, t: f64) -> Result<u32> {
    let Segment { start, end, .. } = run.segment;
    let segment = if last { Segment { curve, start, end: t } } else { Segment { curve, start: t, end } };
    drawing.move_end(run, &segment, last, &mut Vec::new())
}
