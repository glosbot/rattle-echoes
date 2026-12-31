// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What was taken over as reference curves of a drawing, and how they follow when the body changes.

use super::{Part, Piece, Taken};
use crate::plane::TOUCH;
use crate::solver::Entity;
use crate::{CurveKind, Drawing};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;

/// An arc whose ends are this near to its points hangs on them, in millimetres; else it stays the exact curve beside them.
const SAME: f64 = 1e-9;
/// A circle whose axis leans by less than this sine is level.
const LEVEL: f64 = 1e-12;

/// The curves and points of a drawing that were taken from a body, by their numbers there, each with what it comes from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    /// Reference curves, in the order of [`Taken::curves`].
    pub curves: Vec<Piece<u32>>,
    /// Points, in the order of [`Taken::points`].
    pub points: Vec<Piece<u32>>,
}

/// What a curve is on points with these numbers.
type Kind = Box<dyn Fn(&[u32]) -> CurveKind>;
/// Whether two pieces come from the same.
type Fits = fn(&[Part], &[Part]) -> bool;

/// A curve with places where a drawing has points: first those at its ends, then its centre.
struct Plan {
    places: Vec<Vec3>,
    /// The kind, when the points of these places have these numbers.
    kind: Kind,
    /// The curve itself, for when a point does not lie quite at its place.
    exact: Segment,
}

/// Points of a drawing that curves may share, each with its place.
type Shared = Vec<(Vec3, u32)>;

impl Taken {
    /// Draws the curves and points into a drawing, as reference curves that no constraint moves. Lines, circles, arcs and
    /// ellipses in the plane or level beside it become curves of these kinds, so that they have a centre and ends to draw
    /// from; everything else stays the exact curve. Ends and centres at one place are one point.
    pub fn draw(&self, drawing: &mut Drawing) -> Drawn {
        let mut shared = Shared::new();
        let mut drawn = Drawn::default();
        for piece in &self.curves {
            drawn.curves.push(Piece { shape: add(drawing, &mut shared, &piece.shape), of: piece.of.clone() });
        }
        for piece in &self.points {
            drawn.points.push(Piece { shape: number(drawing, &mut shared, piece.shape), of: piece.of.clone() });
        }
        drawn
    }
}

impl Drawn {
    /// Puts the curves where they are now, after the body or the plane has changed: `taken` is the answer to the same
    /// question for the new body. A curve that comes from the same edge or face keeps its number, and so do its points, so
    /// that what was drawn from them comes along. New ones are drawn, and those that are no longer there are erased; what
    /// was erased is given back, because rules about it have to go too. A curve that somebody erased from the drawing in
    /// the meantime stays away.
    ///
    /// The numbers in [`Part`] have to mean the same as before. The kernel keeps them when the same steps make a body
    /// with other sizes and as many faces; where they mean something else, a curve jumps to another edge. On an error
    /// nothing has changed.
    ///
    /// Refused when the drawing does not have a curve or a point of the old numbers, because it is another one.
    pub fn follow(&mut self, drawing: &mut Drawing, taken: &Taken) -> Result<Vec<Entity>> {
        let foreign = |missing: bool| {
            if missing { Err(Error::refused("these curves were drawn into another drawing")) } else { Ok(()) }
        };
        foreign(self.curves.iter().any(|old| old.shape as usize >= drawing.curves.len()))?;
        foreign(self.points.iter().any(|old| old.shape as usize >= drawing.points.len()))?;
        let curves = pairs(&self.curves, &taken.curves);
        let points = pairs(&self.points, &taken.points);
        let (mut gone, mut shared, mut drawn) = (Vec::new(), Shared::new(), Drawn::default());
        // Points move first, so that whatever follows finds them at their new places
        let mut claim = |drawing: &mut Drawing, point: u32, place: Vec3| {
            let is_free = shared.iter().all(|&(_, own)| own != point) && !drawing.gone.contains(&point);
            if is_free {
                drawing.points[point as usize] = place;
                shared.push((place, point));
            }
        };
        for (old, new) in both(&self.curves, &curves, &taken.curves) {
            let kind = &drawing.curves[old as usize].kind;
            let before = hangs_on(kind);
            let places = plan(new).places;
            for (point, place) in before.into_iter().zip(places) {
                claim(drawing, point, place);
            }
        }
        for (old, &new) in both(&self.points, &points, &taken.points) {
            claim(drawing, old, new);
        }
        for (at, piece) in taken.curves.iter().enumerate() {
            let old = curves.iter().position(|pair| *pair == Some(at)).map(|old| self.curves[old].shape);
            let shape = match old {
                Some(old) if !drawing.has(Entity::Curve(old as usize)) => old,
                Some(old) => {
                    let kind = made(drawing, &mut shared, &piece.shape);
                    drawing.become_kind(old, kind, &mut gone);
                    old
                }
                None => add(drawing, &mut shared, &piece.shape),
            };
            drawn.curves.push(Piece { shape, of: piece.of.clone() });
        }
        for (at, piece) in taken.points.iter().enumerate() {
            let old = points.iter().position(|pair| *pair == Some(at)).map(|old| self.points[old].shape);
            let shape = old.unwrap_or_else(|| number(drawing, &mut shared, piece.shape));
            drawn.points.push(Piece { shape, of: piece.of.clone() });
        }
        let stay: Vec<u32> = drawn.points.iter().map(|piece| piece.shape).collect();
        let lost = self.curves.iter().zip(&curves).filter(|(_, new)| new.is_none());
        for (old, _) in lost {
            let what = Entity::Curve(old.shape as usize);
            if drawing.has(what) {
                gone.extend(drawing.erase(what, &stay)?);
            }
        }
        let lost = self.points.iter().zip(&points).filter(|(_, new)| new.is_none());
        for (old, _) in lost {
            let what = Entity::Point(old.shape as usize);
            if drawing.has(what) && drawing.uses(old.shape) == 0 && !stay.contains(&old.shape) {
                gone.extend(drawing.erase(what, &stay)?);
            }
        }
        gone.retain(|what| !drawing.has(*what));
        *self = drawn;
        Ok(gone)
    }
}

/// For each old piece the new one that comes from the same: first those that come from exactly the same, in their order,
/// then those that share a part.
fn pairs<A, B>(old: &[Piece<A>], new: &[Piece<B>]) -> Vec<Option<usize>> {
    let mut found: Vec<Option<usize>> = vec![None; old.len()];
    let mut is_taken = vec![false; new.len()];
    let fits: [Fits; 2] = [|a, b| a == b, |a, b| a.iter().any(|part| b.contains(part))];
    for fits in fits {
        for (own, piece) in found.iter_mut().zip(old).filter(|(own, _)| own.is_none()) {
            *own = (0..new.len()).find(|&at| !is_taken[at] && fits(&piece.of, &new[at].of));
            if let Some(at) = *own {
                is_taken[at] = true;
            }
        }
    }
    found
}

/// The numbers of old pieces with the new shapes that they get.
fn both<'a, T>(
    old: &'a [Piece<u32>],
    pairs: &'a [Option<usize>],
    new: &'a [Piece<T>],
) -> impl Iterator<Item = (u32, &'a T)> {
    old.iter().zip(pairs).filter_map(|(old, at)| Some((old.shape, &new[(*at)?].shape)))
}

fn add(drawing: &mut Drawing, shared: &mut Shared, shape: &Segment) -> u32 {
    let kind = made(drawing, shared, shape);
    drawing.curves.push(crate::Curve { kind, construction: false, reference: true });
    drawing.curves.len() as u32 - 1
}

/// The kind of a curve, on points that are there or new ones.
fn made(drawing: &mut Drawing, shared: &mut Shared, shape: &Segment) -> CurveKind {
    let Plan { places, kind, exact } = plan(shape);
    let numbers: Vec<u32> = places.iter().map(|&place| number(drawing, shared, place)).collect();
    let far = |(place, number): (&Vec3, &u32)| (drawing.points[*number as usize] - *place).length();
    let is_line = matches!(shape.curve, Curve::Line { .. });
    let is_there =
        if is_line { numbers[0] != numbers[1] } else { places.iter().zip(&numbers).all(|pair| far(pair) <= SAME) };
    if is_there {
        return kind(&numbers);
    }
    let [start, end] = [exact.start_point(), exact.end_point()].map(|place| number(drawing, shared, place));
    CurveKind::Exact { curve: exact, start, end }
}

/// The number of the point at a place.
fn number(drawing: &mut Drawing, shared: &mut Shared, place: Vec3) -> u32 {
    if let Some(&(_, number)) = shared.iter().find(|(own, _)| (*own - place).length() <= TOUCH) {
        return number;
    }
    let number = drawing.point(place);
    shared.push((place, number));
    number
}

/// The points of a kind in the order of [`Plan::places`].
fn hangs_on(kind: &CurveKind) -> Vec<u32> {
    match kind {
        CurveKind::Arc { centre, start, end } | CurveKind::Ellipse { centre, ends: Some([start, end]), .. } => {
            vec![*start, *end, *centre]
        }
        other => other.points(),
    }
}

fn plan(shape: &Segment) -> Plan {
    let exact = shape.clone();
    let is_level = |frame: &Frame| frame.z.x.hypot(frame.z.y) <= LEVEL;
    let is_whole = (shape.end - shape.start).abs() >= TAU - 1e-9;
    let [first, last] = [shape.start_point(), shape.end_point()];
    // Counter-clockwise, seen from above
    let ends = |frame: &Frame| if (shape.end - shape.start) * frame.z.z > 0.0 { [first, last] } else { [last, first] };
    match shape.curve {
        Curve::Line { .. } => {
            Plan { places: vec![first, last], kind: Box::new(|p| CurveKind::Line { start: p[0], end: p[1] }), exact }
        }
        Curve::Circle { frame, radius } if is_level(&frame) && is_whole => Plan {
            places: vec![frame.origin],
            kind: Box::new(move |p| CurveKind::Circle { centre: p[0], radius }),
            exact,
        },
        Curve::Circle { frame, .. } if is_level(&frame) => {
            let [start, end] = ends(&frame);
            Plan {
                places: vec![start, end, frame.origin],
                kind: Box::new(|p| CurveKind::Arc { centre: p[2], start: p[0], end: p[1] }),
                exact,
            }
        }
        Curve::Ellipse { frame, major, minor } if is_level(&frame) => {
            let major = Vec3 { z: 0.0, ..frame.x * major };
            let mut places = if is_whole { Vec::new() } else { ends(&frame).to_vec() };
            places.push(frame.origin);
            let kind = move |p: &[u32]| {
                let ends = (!is_whole).then(|| [p[0], p[1]]);
                CurveKind::Ellipse { centre: p[p.len() - 1], major, minor, ends }
            };
            Plan { places, kind: Box::new(kind), exact }
        }
        _ => {
            let curve = exact.clone();
            let kind = move |p: &[u32]| CurveKind::Exact { curve: curve.clone(), start: p[0], end: p[1] };
            Plan { places: vec![first, last], kind: Box::new(kind), exact }
        }
    }
}
