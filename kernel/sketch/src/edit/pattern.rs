// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Copies that stay linked to their originals: mirrored at a line, in rows, around a point.

use super::piece::Run;
use super::place::{Copies, copy, mirroring, turning};
use crate::solver::{Constraint, Entity};
use crate::{CurveKind, Drawing};
use num::{Error, Matrix, Result, Vec2, Vec3};
use std::f64::consts::TAU;

/// Copies in a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    /// Along the row, of any length but 0, in the plane of the sketch.
    pub direction: Vec3,
    /// How many there are together with the original, at least 1.
    pub count: u32,
    /// From one copy to the next, in millimetres. A negative one goes against `direction`.
    pub spacing: f64,
    /// Goes to both sides of the original, which is then in the middle. Refused for an even `count`.
    pub symmetric: bool,
}

/// How copies hang on their originals.
#[derive(Clone, Debug, PartialEq)]
enum How {
    /// At a line, by its number.
    Mirrored(u32),
    /// By a vector.
    Shifted(Vec3),
    /// Around a point, by its number, by an angle.
    Turned(u32, f64),
}

/// Curves and points with their copies, and the rule that ties them.
///
/// There are two ways to keep them together. [`Linked::constraints`] gives rules for the solver, which then moves
/// originals and copies alike, whichever is pulled. [`Linked::follow`] puts all copies where they belong again after the
/// originals, the mirror line or the centre have moved; it works for all kinds of curves.
#[derive(Clone, Debug, PartialEq)]
pub struct Linked {
    how: Vec<(How, Copies)>,
}

/// The most copies that are made at once: a wrong number would fill the memory.
const MOST: u32 = 100_000;

/// Draws copies of curves and points, mirrored at a line of the drawing. Points on the line are not copied: what ends
/// there hangs together with its mirror image. Refused as [`copy`] says, and for a mirror that is no line or is among
/// `what`.
pub fn mirror(drawing: &mut Drawing, what: &[Entity], line: u32) -> Result<Linked> {
    if what.contains(&Entity::Curve(line as usize)) {
        return Err(Error::refused("a line cannot be mirrored at itself"));
    }
    tied(drawing, what, vec![How::Mirrored(line)])
}

/// Draws copies in a row, or in rows and columns when there are two. Without `leave_out` every place but that of the
/// original gets a copy; it names places that stay empty by their steps along both rows, `[0, 0]` for the original.
///
/// Refused as [`copy`] says, for a row without a direction, a distance or a number, and when a place to be left out does
/// not exist or is that of the original.
pub fn pattern_rows(
    drawing: &mut Drawing,
    what: &[Entity],
    first: &Row,
    second: Option<&Row>,
    leave_out: &[[i64; 2]],
) -> Result<Linked> {
    let single = Row { direction: Vec3::X, count: 1, spacing: 1.0, symmetric: false };
    let rows = [first, second.unwrap_or(&single)];
    let mut ways = [Vec3::ZERO; 2];
    for (way, row) in ways.iter_mut().zip(rows) {
        let direction = row.direction.unit().filter(|way| way.z == 0.0 && row.spacing.is_finite());
        let direction =
            direction.ok_or_else(|| Error::refused("a row needs a direction in the plane and a distance"))?;
        if row.count > 1 && row.spacing == 0.0 {
            return Err(Error::refused("the copies of a row would all lie in one place"));
        }
        *way = direction * row.spacing;
    }
    if rows.iter().all(|row| row.count > 1)
        && ways[0].cross(ways[1]).length() <= 1e-9 * ways[0].length() * ways[1].length()
    {
        return Err(Error::refused("two rows in one direction would put copies onto each other"));
    }
    let steps = [steps(rows[0].count, rows[0].symmetric)?, steps(rows[1].count, rows[1].symmetric)?];
    if rows[0].count as u64 * rows[1].count as u64 > MOST as u64 {
        return Err(Error::refused(format!("a pattern has more than {MOST} copies")));
    }
    let there = |place: &[i64; 2]| *place != [0, 0] && steps[0].contains(&place[0]) && steps[1].contains(&place[1]);
    if let Some(wrong) = leave_out.iter().find(|place| !there(place)) {
        return Err(Error::refused(format!("the pattern has no copy at {wrong:?} that could be left out")));
    }
    let places = steps[0].clone().flat_map(|a| steps[1].clone().map(move |b| [a, b]));
    let places = places.filter(|place| *place != [0, 0] && !leave_out.contains(place));
    let how = places.map(|[a, b]| How::Shifted(ways[0] * a as f64 + ways[1] * b as f64)).collect();
    tied(drawing, what, how)
}

/// Draws copies around a point of the drawing, `count` together with the original. `total` is the angle over all of
/// them, in radians, clockwise when below 0: a full turn is shared evenly, a smaller one has a copy at its end.
/// `symmetric` puts the original in the middle of a smaller one. `leave_out` names copies that stay empty by their steps
/// from the original.
///
/// Refused as [`copy`] says, for an angle of 0 or of more than a turn, and as for [`pattern_rows`].
pub fn pattern_around(
    drawing: &mut Drawing,
    what: &[Entity],
    centre: u32,
    count: u32,
    total: f64,
    symmetric: bool,
    leave_out: &[i64],
) -> Result<Linked> {
    let full = (total.abs() - TAU).abs() < 1e-9;
    if !(full || total.abs() < TAU) || total == 0.0 {
        return Err(Error::refused(format!("copies cannot be shared over an angle of {total}")));
    }
    let steps = steps(count, symmetric && !full)?;
    let share = if full { count } else { (count - 1).max(1) } as f64;
    if let Some(wrong) = leave_out.iter().find(|&step| *step == 0 || !steps.contains(step)) {
        return Err(Error::refused(format!("the pattern has no copy {wrong} that could be left out")));
    }
    let steps = steps.filter(|step| *step != 0 && !leave_out.contains(step));
    tied(drawing, what, steps.map(|step| How::Turned(centre, total * step as f64 / share)).collect())
}

fn steps(count: u32, symmetric: bool) -> Result<std::ops::Range<i64>> {
    let all = count as i64;
    match count {
        0 => Err(Error::refused("a pattern without a number of copies")),
        _ if count > MOST => Err(Error::refused(format!("a pattern has more than {MOST} copies"))),
        _ if symmetric && count.is_multiple_of(2) => {
            Err(Error::refused("a pattern to both sides needs an odd number, so that the original is in the middle"))
        }
        _ if symmetric => Ok(-(all / 2)..all / 2 + 1),
        _ => Ok(0..all),
    }
}

/// Draws the copies, all or none.
fn tied(drawing: &mut Drawing, what: &[Entity], how: Vec<How>) -> Result<Linked> {
    let mut trial = drawing.clone();
    let mut all = Vec::new();
    for how in how {
        let by = how.matrix(&trial)?;
        let copies = copy(&mut trial, what, &by)?;
        all.push((how, copies));
    }
    *drawing = trial;
    Ok(Linked { how: all })
}

impl How {
    fn matrix(&self, drawing: &Drawing) -> Result<Matrix> {
        match self {
            How::Shifted(way) => Ok(Matrix { origin: *way, ..Matrix::IDENTITY }),
            How::Turned(centre, angle) => {
                if !drawing.has(Entity::Point(*centre as usize)) {
                    return Err(Error::refused(format!("there is no point {centre} for a pattern to turn around")));
                }
                Ok(turning(drawing.points[*centre as usize], *angle))
            }
            How::Mirrored(line) => {
                let segment = Run::of(drawing, *line)?.segment;
                let geom::Curve::Line { .. } = segment.curve else {
                    return Err(Error::refused("a mirror has to be a straight line"));
                };
                mirroring(segment.start_point(), segment.end_point())
            }
        }
    }
}

impl Linked {
    /// The originals with their copies, one list for each place of the pattern.
    pub fn copies(&self) -> impl Iterator<Item = &Copies> {
        self.how.iter().map(|(_, copies)| copies)
    }

    /// The numbers of all new curves.
    pub fn curves(&self) -> Vec<u32> {
        self.copies().flat_map(|copies| copies.curves.iter().map(|copy| copy.1)).collect()
    }

    /// Puts all copies where they belong, with the shapes that the originals have now. A copy that was changed since
    /// loses that. Refused when an original, a copy, the mirror line or the centre was erased, and when an original got
    /// another kind or other points: then the pattern has to be made anew. Nothing changes then.
    pub fn follow(&self, drawing: &mut Drawing) -> Result<()> {
        let mut trial = drawing.clone();
        for (how, copies) in &self.how {
            let by = how.matrix(&trial)?;
            let old: Vec<Entity> = copies.curves.iter().map(|copy| Entity::Curve(copy.0 as usize)).collect();
            let points = copies.points.iter().map(|copy| Entity::Point(copy.0 as usize));
            let what: Vec<Entity> = old.into_iter().chain(points).collect();
            // Drawn anew beside the drawing, and then taken over by the numbers of the copies.
            let mut fresh = trial.clone();
            let new = copy(&mut fresh, &what, &by)?;
            let known = |own: u32| copies.points.iter().find(|copy| copy.0 == own).map(|copy| copy.1);
            for &(own, place) in &copies.points {
                if !trial.has(Entity::Point(place as usize)) {
                    return Err(Error::refused(format!("point {place} of a pattern was erased")));
                }
                trial.points[place as usize] = by.point(trial.points[own as usize]);
            }
            for (&(own, place), &(_, drawn)) in copies.curves.iter().zip(&new.curves) {
                if !trial.has(Entity::Curve(place as usize)) {
                    return Err(Error::refused(format!("curve {place} of a pattern was erased")));
                }
                let mut kind = fresh.curves[drawn as usize].kind.clone();
                let mut lost = false;
                super::place::renumber(&mut kind, |point| {
                    // From the point that was just drawn over its original to the copy that is there.
                    let original = new.points.iter().find(|copy| copy.1 == point).map_or(point, |copy| copy.0);
                    known(original).unwrap_or(original)
                });
                let points = kind.points();
                let was = trial.curves[place as usize].kind.points();
                lost |=
                    points.len() != was.len() || points.iter().any(|point| !trial.has(Entity::Point(*point as usize)));
                lost |= points.iter().zip(&was).any(|(a, b)| a != b);
                if lost {
                    return Err(Error::refused(format!("curve {own} of a pattern hangs on other points than before")));
                }
                trial.curves[place as usize].kind = kind;
            }
        }
        *drawing = trial;
        Ok(())
    }

    /// The rules that make the solver keep originals and copies together. A radius of its own, as that of a circle, is
    /// held by a rule too. An angle and a distance of the pattern are numbers in these rules. For a copied arc the solver
    /// reports a rule as repeated: that its ends are equally far from its centre follows from the original already.
    ///
    /// Missing: ellipses, splines with a direction and exact curves, whose shapes the solver cannot tie; use
    /// [`Linked::follow`] for them.
    pub fn constraints(&self, drawing: &Drawing) -> Result<Vec<Constraint>> {
        let mut rules = Vec::new();
        for (how, copies) in &self.how {
            let pairs: Vec<(usize, usize)> = copies.points.iter().map(|&(a, b)| (a as usize, b as usize)).collect();
            match how {
                _ if pairs.is_empty() => {}
                How::Mirrored(line) => {
                    let rule = |&(a, b): &(usize, usize)| {
                        Constraint::Symmetric(Entity::Point(a), Entity::Point(b), *line as usize)
                    };
                    rules.extend(pairs.iter().map(rule));
                }
                How::Shifted(way) => rules.push(Constraint::Shifted { by: Vec2::new(way.x, way.y), copies: pairs }),
                How::Turned(centre, angle) => {
                    rules.push(Constraint::Turned { centre: *centre as usize, angle: *angle, copies: pairs });
                }
            }
            for &(own, copy) in &copies.curves {
                match drawing.curves.get(own as usize).map(|curve| &curve.kind) {
                    Some(CurveKind::Line { .. } | CurveKind::Arc { .. } | CurveKind::Control { .. }) => {}
                    Some(CurveKind::Fitted { directions: [None, None], .. }) => {}
                    Some(CurveKind::Circle { .. }) => rules.push(Constraint::Equal(own as usize, copy as usize)),
                    _ => {
                        return Err(Error::missing(
                            "a rule that ties the shape of an ellipse or an exact curve",
                            "sketch",
                        ));
                    }
                }
            }
        }
        Ok(rules)
    }
}
