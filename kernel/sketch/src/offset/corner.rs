// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What stands between the new curves in a corner that points to their side.

use super::parallel::Stretch;
use super::{Corners, left};
use crate::plane::{TOUCH, line};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use std::f64::consts::PI;

/// Lines that turn back by more than this angle, in radians, meet more than four hundred times the distance away.
const FOLD: f64 = PI - 0.0045;

/// A new curve where it comes to a corner.
pub(super) struct Edge {
    /// Where it ends at a right angle to the old curve's end.
    pub place: Vec3,
    /// The direction of the walk there, with length 1.
    pub way: Vec3,
    pub shape: Shape,
}

#[derive(Clone, Copy)]
pub(super) enum Shape {
    Line,
    /// `turn` is 1 when the walk goes to the left around the centre and -1 when to the right.
    Arc {
        centre: Vec3,
        radius: f64,
        turn: f64,
    },
    Other,
}

/// What fills a corner between the old corner and the new curves.
pub(super) struct Corner {
    /// How much further the curves before and after it go: millimetres of a line, radians of an arc.
    pub longer: [f64; 2],
    /// Straight pieces that go on where a curve before and after it cannot.
    pub straight: [Option<Segment>; 2],
    /// The new curve of the corner itself.
    pub own: Option<Segment>,
    /// The closed border of what is filled.
    pub fill: Vec<Segment>,
}

impl Edge {
    /// The new curve `beside` an old one, at the end of the walk or at its start. `None` stands for a curve of which
    /// nothing is left there.
    pub fn of(beside: Option<&Stretch>, place: Vec3, way: Vec3, forwards: bool) -> Edge {
        let shape = match beside.map(|stretch| &stretch.segment.curve) {
            Some(Curve::Line { .. }) => Shape::Line,
            Some(Curve::Circle { frame, radius }) => {
                let turn = if forwards == (frame.z.z > 0.0) { 1.0 } else { -1.0 };
                Shape::Arc { centre: Vec3 { z: 0.0, ..frame.origin }, radius: *radius, turn }
            }
            _ => Shape::Other,
        };
        Edge { place, way, shape }
    }

    /// How far the walk goes on from the place to a point, positive to `ahead` (1) or to where it came from (-1).
    fn along(&self, p: Vec3, ahead: f64) -> f64 {
        match self.shape {
            Shape::Arc { centre, turn, .. } => {
                let (from, to) = (self.place - centre, p - centre);
                let angle = from.cross(to).z.atan2(from.dot(to)) * turn * ahead;
                if angle < -1e-9 { angle + 2.0 * PI } else { angle }
            }
            _ => (p - self.place).dot(self.way) * ahead,
        }
    }

    /// The piece that lies between the place and a point that far along.
    fn piece(&self, p: Vec3, along: f64, ahead: f64) -> Result<Option<Segment>> {
        if (p - self.place).length() <= 1e-9 {
            return Ok(None);
        }
        let Shape::Arc { centre, radius, turn } = self.shape else {
            let ends = if ahead > 0.0 { [self.place, p] } else { [p, self.place] };
            return Ok(Some(line(ends[0], ends[1])?));
        };
        let from = self.place - centre;
        let angle = from.y.atan2(from.x);
        let frame = Frame { origin: centre, ..Frame::WORLD };
        let piece = Segment { curve: Curve::Circle { frame, radius }, start: angle, end: angle + along * turn * ahead };
        Ok(Some(if ahead > 0.0 { piece } else { piece.reversed() }))
    }
}

/// Where two new curves meet when they go on as they are: each line straight, each arc on its circle for less than half
/// a turn. The first place that both come to.
fn meeting(before: &Edge, after: &Edge) -> Option<(Vec3, [f64; 2])> {
    let places = match (before.shape, after.shape) {
        (Shape::Line, Shape::Arc { centre, radius, .. }) => on_circle(before.place, before.way, centre, radius),
        (Shape::Arc { centre, radius, .. }, Shape::Line) => on_circle(after.place, after.way, centre, radius),
        (Shape::Arc { centre, radius, .. }, Shape::Arc { centre: other, radius: second, .. }) => {
            let (way, between) = ((other - centre).unit()?, (other - centre).length());
            let along = (between * between + (radius - second) * (radius + second)) / (2.0 * between);
            let half = ((radius - along) * (radius + along)).sqrt();
            let foot = centre + way * along;
            [foot + left(way) * half, foot - left(way) * half]
        }
        _ => return None,
    };
    let length =
        |edge: &Edge, along: f64| if let Shape::Arc { radius, .. } = edge.shape { radius * along } else { along };
    let both = places.into_iter().filter(|p| p.x.is_finite() && p.y.is_finite()).filter_map(|p| {
        let along = [before.along(p, 1.0), after.along(p, -1.0)];
        let fits = |edge: &Edge, along: f64| along >= -1e-9 && (!matches!(edge.shape, Shape::Arc { .. }) || along < PI);
        (fits(before, along[0]) && fits(after, along[1]))
            .then(|| (length(before, along[0]) + length(after, along[1]), p, along))
    });
    both.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, p, along)| (p, along))
}

/// Both places of a line on a circle, not a number where there are none.
fn on_circle(place: Vec3, way: Vec3, centre: Vec3, radius: f64) -> [Vec3; 2] {
    let foot = place + way * (centre - place).dot(way);
    let height = (centre - foot).length();
    let half = ((radius - height) * (radius + height)).sqrt();
    [foot - way * half, foot + way * half]
}

/// `turn` is the angle from the way before the corner to the one after it, positive to the left. The new curves lie on
/// the outer side of the corner, `distance` away.
pub(super) fn corner(at: Vec3, turn: f64, distance: f64, corners: Corners, edges: [Edge; 2]) -> Result<Corner> {
    let [before, after] = &edges;
    let (first, last) = (line(at, before.place)?, line(after.place, at)?);
    if let Corners::Round = corners {
        let from = before.place - at;
        let angle = from.y.atan2(from.x);
        let frame = Frame { origin: at, ..Frame::WORLD };
        let arc = Segment { curve: Curve::Circle { frame, radius: distance }, start: angle, end: angle + turn };
        return Ok(Corner {
            longer: [0.0; 2],
            straight: [None, None],
            own: Some(arc.clone()),
            fill: vec![first, arc, last],
        });
    }
    let sharp = if let Corners::Sharp = corners { meeting(before, after) } else { None };
    let (tips, along, edges) = match sharp {
        Some((tip, along)) => ([tip; 2], along, edges),
        None => {
            let part = if let Corners::Cut = corners { turn.abs() / 4.0 } else { turn.abs() / 2.0 };
            if !matches!(corners, Corners::Cut) && turn.abs() >= FOLD {
                return Err(Error::refused("lines that fold back on each other have no sharp corner at a distance"));
            }
            let along = distance * part.tan();
            let tips = [before.place + before.way * along, after.place - after.way * along];
            // On from the end of an arc it is straight too.
            let shape = |shape| if let Shape::Line = shape { Shape::Line } else { Shape::Other };
            let edges = edges.map(|edge| Edge { shape: shape(edge.shape), ..edge });
            // Sharp corners have one tip, also after rounding.
            let tips = if let Corners::Cut = corners { tips } else { [(tips[0] + tips[1]) / 2.0; 2] };
            (tips, [along; 2], edges)
        }
    };
    let pieces = [edges[0].piece(tips[0], along[0], 1.0)?, edges[1].piece(tips[1], along[1], -1.0)?];
    let own = ((tips[1] - tips[0]).length() > TOUCH).then(|| line(tips[0], tips[1])).transpose()?;
    let mut fill = vec![first];
    fill.extend(pieces[0].clone());
    fill.extend(own.clone());
    fill.extend(pieces[1].clone());
    fill.push(last);
    let goes_on = |edge: &Edge| !matches!(edge.shape, Shape::Other);
    let [one, other] = pieces;
    let on = [goes_on(&edges[0]), goes_on(&edges[1])];
    Ok(Corner {
        longer: [if on[0] { along[0] } else { 0.0 }, if on[1] { along[1] } else { 0.0 }],
        straight: [one.filter(|_| !on[0]), other.filter(|_| !on[1])],
        own,
        fill,
    })
}
