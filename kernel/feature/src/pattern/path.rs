// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Copies along a curve or a chain of edges.
//!
//! Places are measured along the path. A copy that turns with it follows its direction and never turns around it more
//! than the bends ask for: exact along lines and arcs, elsewhere in steps that are halved until nothing changes any
//! more, after Wang, Jüttler, Zheng and Liu, "Computation of Rotation Minimizing Frames", 2008. In a corner a copy
//! already has the direction of the piece that begins there, and the turn is the shortest one.

use super::places::shift;
use super::steps;
use crate::checks::finite;
use crate::outline::SAME;
use geom::{Curve, Segment};
use num::{Error, Matrix, Result, Vec3, root};

/// How exactly a turn is known, as a part of the length of an arm.
const EXACT: f64 = 1e-12;

/// So many steps along one curve mean that it is not smooth.
const MOST: usize = 1 << 16;

/// Copies along a path.
#[derive(Clone, Debug, PartialEq)]
pub struct Along<'a> {
    /// Curves one behind the other, such as the edges of a body. Which way each of them runs does not matter; the path
    /// begins at the free end of the first one, and a single one runs from its start to its end.
    pub path: &'a [Segment],
    /// How many there are together with the original, at least 1.
    pub count: u32,
    /// How they are spread.
    pub distance: Distance,
    /// Where on the path the original belongs, in millimetres from its begin. It need not lie there: it stays where it
    /// is, and every copy gets the way from this place of the path to its own.
    pub start: f64,
    /// Copies go both ways from the original. Of an even number, one more lies ahead of it.
    pub symmetric: bool,
    /// Copies turn with the path. Otherwise they keep their direction.
    pub turns: bool,
}

/// How copies are spread along a path, measured on the path itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Distance {
    /// From one copy to the next, in millimetres. A negative one goes backwards.
    Step(f64),
    /// From the first copy to the last, in millimetres. A negative one goes backwards.
    Total(f64),
    /// From `start` to the end of the path. A closed path is shared evenly, as a full circle is.
    Whole,
}

/// Where the copies go, the original first. Refused: a chain with gaps, a copy beyond the ends of an open path, more
/// than one round on a closed one, and a path that runs back the way it came when the copies turn.
pub fn along(pattern: &Along) -> Result<Vec<Matrix>> {
    let path = Path::new(pattern.path)?;
    let steps: Vec<i64> = steps(pattern.count, pattern.symmetric)?.collect();
    let step = path.step(pattern)?;
    if pattern.count > 1 && step.abs() <= SAME {
        return Err(super::same_place());
    }
    let start = pattern.start;
    let places: Vec<f64> = steps.iter().map(|k| start + step * *k as f64).collect();
    let low = places.iter().copied().fold(start, f64::min);
    let high = places.iter().copied().fold(start, f64::max);
    if path.closed && high - low > path.length - SAME {
        return Err(Error::refused(format!(
            "copies over {} mm would go around a closed path of {} mm more than once",
            high - low,
            path.length
        )));
    }
    if !path.closed && (low < -SAME || high > path.length + SAME) {
        let beyond = if low < -SAME { low } else { high };
        return Err(Error::refused(format!("a copy at {beyond} mm of a path that is {} mm long", path.length)));
    }
    // One walk from the lowest place to the highest.
    let mut order: Vec<usize> = (0..places.len()).collect();
    order.sort_by(|a, b| places[*a].total_cmp(&places[*b]));
    let mut found = vec![(Vec3::ZERO, Matrix::IDENTITY); places.len()];
    let mut now = path.at(low)?;
    let mut turned = Matrix::IDENTITY;
    for number in order {
        let next = path.at(places[number])?;
        if pattern.turns {
            turned = turned.then(&path.turn(&now, &next)?);
        }
        found[number] = (path.pieces[next.piece].curve.point(next.at), turned);
        now = next;
    }
    let own = steps.iter().position(|k| *k == 0).unwrap_or(0);
    let (from, first) = found[own];
    let back = inverse(&first);
    let place = |(point, turned): &(Vec3, Matrix)| {
        let turn = back.then(turned);
        Matrix { origin: *point - turn.vector(from), ..turn }
    };
    let others = found.iter().enumerate().filter(|(number, _)| *number != own);
    let others = others.map(|(_, found)| if pattern.turns { place(found) } else { shift(found.0 - from) });
    Ok(std::iter::once(Matrix::IDENTITY).chain(others).collect())
}

/// The inverse of a turn: its rows are the columns.
fn inverse(turn: &Matrix) -> Matrix {
    let [a, b, c] = [turn.x, turn.y, turn.z];
    Matrix { x: Vec3::new(a.x, b.x, c.x), y: Vec3::new(a.y, b.y, c.y), z: Vec3::new(a.z, b.z, c.z), origin: Vec3::ZERO }
}

struct Path {
    pieces: Vec<Segment>,
    /// Where each piece begins, and the whole length at the end.
    marks: Vec<f64>,
    length: f64,
    closed: bool,
}

/// A place on the path.
struct Place {
    /// Rounds on a closed path count on.
    round: i64,
    piece: usize,
    /// The parameter of its curve.
    at: f64,
}

impl Path {
    fn new(path: &[Segment]) -> Result<Path> {
        let mut pieces: Vec<Segment> = Vec::new();
        for (number, segment) in path.iter().enumerate() {
            let length = segment.length();
            if !(length.is_finite() && finite(segment.start_point()) && finite(segment.end_point())) {
                return Err(Error::argument(format!("curve {number} of the path has no length")));
            }
            if length > SAME {
                pieces.push(segment.clone());
            }
        }
        if pieces.is_empty() {
            return Err(Error::refused("a path without a curve that has a length"));
        }
        let near = |a: Vec3, b: Vec3| (a - b).length() <= 2.0 * SAME;
        if let [first, second, ..] = &pieces[..] {
            let away = |p: Vec3| (second.start_point() - p).length().min((second.end_point() - p).length());
            if away(first.start_point()) + SAME < away(first.end_point()) {
                pieces[0] = pieces[0].reversed();
            }
        }
        for i in 1..pieces.len() {
            let end = pieces[i - 1].end_point();
            if !near(end, pieces[i].start_point()) {
                if !near(end, pieces[i].end_point()) {
                    let gap = (pieces[i].start_point() - end).length().min((pieces[i].end_point() - end).length());
                    return Err(Error::refused(format!("the path has a gap of {gap} mm")));
                }
                pieces[i] = pieces[i].reversed();
            }
        }
        let mut marks = vec![0.0];
        for piece in &pieces {
            marks.push(marks[marks.len() - 1] + piece.length());
        }
        let length = marks[pieces.len()];
        let closed = near(pieces[0].start_point(), pieces[pieces.len() - 1].end_point());
        Ok(Path { pieces, marks, length, closed })
    }

    fn step(&self, pattern: &Along) -> Result<f64> {
        let gaps = f64::from(pattern.count.max(2) - 1);
        if !(pattern.start >= -SAME && pattern.start <= self.length + SAME) {
            let text = format!("the original cannot stand at {} mm of a path of {} mm", pattern.start, self.length);
            return Err(Error::refused(text));
        }
        let step = match pattern.distance {
            Distance::Step(step) => step,
            Distance::Total(total) => total / gaps,
            Distance::Whole if self.closed => self.length / f64::from(pattern.count.max(1)),
            Distance::Whole if pattern.symmetric => {
                return Err(Error::refused("copies over a whole open path begin at its start and have no middle"));
            }
            Distance::Whole => (self.length - pattern.start) / gaps,
        };
        if step.is_finite() { Ok(step) } else { Err(Error::argument("a pattern needs a distance")) }
    }

    /// The place at a length. In a corner it belongs to the piece that begins there.
    fn at(&self, length: f64) -> Result<Place> {
        let mut round = 0;
        let mut rest = length;
        if self.closed {
            round = ((length + SAME) / self.length).floor() as i64;
            rest = length - self.length * round as f64;
        }
        let last = self.pieces.len() - 1;
        let piece = self.marks[1..=last].iter().take_while(|mark| rest >= **mark - SAME).count();
        let rest = (rest - self.marks[piece]).clamp(0.0, self.marks[piece + 1] - self.marks[piece]);
        Ok(Place { round, piece, at: parameter(&self.pieces[piece], rest)? })
    }

    /// The turn that takes directions at one place to directions at a later one.
    fn turn(&self, from: &Place, to: &Place) -> Result<Matrix> {
        let count = self.pieces.len();
        let (first, last) = (from.piece, to.piece + count * (to.round - from.round) as usize);
        let mut turn = Matrix::IDENTITY;
        for number in first..=last {
            let piece = &self.pieces[number % count];
            if number > first {
                let before = &self.pieces[(number - 1) % count];
                turn = turn.then(&corner(way(before, before.end)?, way(piece, piece.start)?)?);
            }
            let start = if number == first { from.at } else { piece.start };
            let end = if number == last { to.at } else { piece.end };
            turn = turn.then(&carried(piece, start, end)?);
        }
        Ok(turn)
    }
}

/// The parameter at a length from the start of a curve.
fn parameter(segment: &Segment, length: f64) -> Result<f64> {
    let forwards = segment.end >= segment.start;
    let put = |by: f64| segment.start + if forwards { by } else { -by };
    let up_to = |t: f64| Segment { end: t, ..segment.clone() }.length();
    let found = match &segment.curve {
        Curve::Line { .. } => Some(put(length)),
        Curve::Circle { radius, .. } => Some(put(length / radius)),
        _ if length <= 0.0 => Some(segment.start),
        _ if length >= up_to(segment.end) => Some(segment.end),
        _ => {
            let speed = |t: f64| segment.curve.derivatives(t)[1].length();
            let off = |t: f64| (up_to(t) - length, if forwards { speed(t) } else { -speed(t) });
            root(off, segment.start, segment.end)
        }
    };
    found.ok_or_else(|| Error::broken(format!("no place at {length} mm of a curve of the path")))
}

/// The direction in which the path runs.
fn way(segment: &Segment, t: f64) -> Result<Vec3> {
    let tangent =
        segment.curve.tangent(t).ok_or_else(|| Error::refused("the path stands still in one of its points"))?;
    Ok(if segment.end >= segment.start { tangent } else { -tangent })
}

fn each(turn: impl Fn(Vec3) -> Vec3) -> Matrix {
    Matrix { x: turn(Vec3::X), y: turn(Vec3::Y), z: turn(Vec3::Z), origin: Vec3::ZERO }
}

/// The shortest turn from one direction to another.
fn corner(one: Vec3, two: Vec3) -> Result<Matrix> {
    let (axis, cos) = (one.cross(two), one.dot(two));
    if cos < -0.999_999 {
        return Err(Error::refused("the path goes back the way it came"));
    }
    // Two exact lines in one direction leave no rounding behind.
    if axis.length() < 1e-14 {
        return Ok(Matrix::IDENTITY);
    }
    Ok(each(|v| v + axis.cross(v) + axis.cross(axis.cross(v)) / (1.0 + cos)))
}

/// How a direction turns along a piece of a curve.
fn carried(segment: &Segment, from: f64, to: f64) -> Result<Matrix> {
    match &segment.curve {
        Curve::Line { .. } => return Ok(Matrix::IDENTITY),
        Curve::Circle { frame, .. } => {
            return crate::turn(&crate::Axis { origin: Vec3::ZERO, direction: frame.z }, to - from);
        }
        _ if from == to => return Ok(Matrix::IDENTITY),
        _ => {}
    }
    let place = |t: f64| Ok::<_, Error>((segment.curve.point(t), way(segment, t)?));
    let mut last: Option<Matrix> = None;
    let mut count = 4;
    while count <= MOST {
        let mut turn = Matrix::IDENTITY;
        let mut here = place(from)?;
        for i in 1..=count {
            let there = place(if i == count { to } else { from + (to - from) * i as f64 / count as f64 })?;
            turn = turn.then(&mirrored_twice(here, there));
            here = there;
        }
        let off =
            |last: Matrix| (last.x - turn.x).length().max((last.y - turn.y).length()).max((last.z - turn.z).length());
        // The error falls to a sixteenth with each halving, so the last one is much better than the difference.
        if last.is_some_and(|last| off(last) <= 16.0 * EXACT) {
            return Ok(turn);
        }
        last = Some(turn);
        count *= 2;
    }
    Err(Error::refused("a curve of the path is too rough for copies that turn with it"))
}

/// Two mirrors take one place of a curve, with its direction, into the next one.
fn mirrored_twice(from: (Vec3, Vec3), to: (Vec3, Vec3)) -> Matrix {
    let mirror = |v: Vec3, normal: Vec3| {
        let square = normal.dot(normal);
        if square > 0.0 { v - normal * (2.0 * normal.dot(v) / square) } else { v }
    };
    let first = to.0 - from.0;
    let second = to.1 - mirror(from.1, first);
    if second.dot(second) == 0.0 {
        return Matrix::IDENTITY;
    }
    each(|v| mirror(mirror(v, first), second))
}
