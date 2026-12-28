// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! New curves in a drawing, hung on points that neighbours share.

use super::near::way_at;
use super::sweep::Origin;
use crate::{Curve, CurveKind, Drawing};
use geom::{Curve as Shape, Frame, Segment};
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::TAU;

/// Points closer than this, in millimetres, are the same one that was worked out twice.
const SAME: f64 = 1e-9;

/// The curves that were given for an offset, in walking order.
pub(super) struct Given {
    pub curves: Vec<OldCurve>,
    /// The plane in which they lie, as a place in the drawing.
    pub place: Frame,
}

pub(super) struct OldCurve {
    pub number: u32,
    /// The place in the list of the caller.
    pub rank: usize,
    /// Whether the walk goes against the direction in which the curve was drawn.
    pub backwards: bool,
    /// As the walk goes, in the coordinates of their plane.
    pub segment: Segment,
}

/// New curves that hang together.
pub(super) struct Chain {
    pub closed: bool,
    pub pieces: Vec<New>,
}

pub(super) struct New {
    pub origin: Origin,
    pub segment: Segment,
    /// Whether it goes the way in which the old curves are walked.
    pub along: bool,
}

impl Given {
    /// Draws all chains and returns the numbers of the new curves: those beside the first given curve, then those beside
    /// the second and so on, each in the direction in which the old one was drawn, then those in the corners and at the
    /// ends.
    pub fn draw(&self, drawing: &mut Drawing, chains: Vec<Chain>) -> Result<Vec<u32>> {
        let mut found = Vec::new();
        for chain in chains {
            let count = chain.pieces.len();
            let alone = chain.closed && count == 1;
            let is_circle = matches!(chain.pieces[0].segment.curve, Shape::Circle { .. }) && self.is_level();
            let points: Vec<u32> = if alone && is_circle {
                Vec::new()
            } else {
                let last = chain.pieces.last().filter(|_| !chain.closed).map(|piece| piece.segment.end_point());
                let places = chain.pieces.iter().map(|piece| piece.segment.start_point()).chain(last);
                places.map(|place| drawing.point(self.lifted(place))).collect()
            };
            for (i, New { origin, segment, along }) in chain.pieces.into_iter().enumerate() {
                let ends = if points.is_empty() { None } else { Some([points[i], points[(i + 1) % points.len()]]) };
                let (old, beside) = match origin {
                    Origin::Beside { piece, .. } => (&self.curves[piece], true),
                    Origin::Corner { after, .. } | Origin::End { after } => (&self.curves[after], false),
                };
                let along = along != (beside && old.backwards);
                let middle = segment.curve.point((segment.start + segment.end) / 2.0);
                let far = old.segment.nearest(middle);
                let order = if beside {
                    (old.rank, if (old.segment.start < old.segment.end) != old.backwards { far } else { -far })
                } else {
                    (self.curves.len() + old.rank, 0.0)
                };
                let kind = self.kind(drawing, (old, beside), segment, ends, along)?;
                let construction = drawing.curves[old.number as usize].construction;
                found.push((order, Curve { kind, construction, reference: false }));
            }
        }
        found.sort_by(|(a, _), (b, _)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let first = drawing.curves.len() as u32;
        drawing.curves.extend(found.into_iter().map(|(_, curve)| curve));
        Ok((first..drawing.curves.len() as u32).collect())
    }

    fn lifted(&self, place: Vec3) -> Vec3 {
        self.place.point(place)
    }

    /// Whether circles and arcs of the plane can be circles and arcs of the drawing.
    fn is_level(&self) -> bool {
        self.place.z == Vec3::Z
    }

    fn kind(
        &self,
        drawing: &mut Drawing,
        (old, beside): (&OldCurve, bool),
        segment: Segment,
        ends: Option<[u32; 2]>,
        along: bool,
    ) -> Result<CurveKind> {
        if let Shape::Circle { frame, radius } = segment.curve
            && self.is_level()
        {
            let place = self.lifted(frame.origin);
            let known = match drawing.curves[old.number as usize].kind {
                CurveKind::Arc { centre, .. } | CurveKind::Circle { centre, .. } if beside => Some(centre),
                _ if beside => None,
                ref kind => last_point(kind, old.backwards),
            };
            let near =
                |point: &u32| (drawing.points[*point as usize] - place).length() <= SAME * (1.0 + place.length());
            let centre = known.filter(near).unwrap_or_else(|| drawing.point(place));
            let width = segment.end - segment.start;
            return Ok(match ends {
                Some([start, end]) if width.abs() < TAU - 1e-9 => {
                    // Arcs run counter-clockwise, whichever way the walk goes.
                    let [start, end] = if (width > 0.0) == (frame.z.z > 0.0) { [start, end] } else { [end, start] };
                    CurveKind::Arc { centre, start, end }
                }
                _ => CurveKind::Circle { centre, radius },
            });
        }
        let Some(ends) = ends else { return Err(Error::broken("a new curve without ends")) };
        let [start, end] = if along { ends } else { [ends[1], ends[0]] };
        if let Shape::Line { .. } = segment.curve {
            return Ok(CurveKind::Line { start, end });
        }
        let segment = if along { segment } else { segment.reversed() };
        let Frame { origin, x, y, z } = self.place;
        let place = Matrix { x, y, z, origin };
        let curve = segment.moved(&place).ok_or_else(|| Error::broken("a plane without a frame"))?;
        Ok(CurveKind::Exact { curve, start, end })
    }
}

/// The point in which the walk along a curve ends.
fn last_point(kind: &CurveKind, backwards: bool) -> Option<u32> {
    let ends = match kind {
        CurveKind::Line { start, end } | CurveKind::Arc { start, end, .. } | CurveKind::Exact { start, end, .. } => {
            [*start, *end]
        }
        CurveKind::Ellipse { ends, .. } => (*ends)?,
        CurveKind::Fitted { points, .. } | CurveKind::Control { points, closed: false, .. } => {
            [*points.first()?, *points.last()?]
        }
        _ => return None,
    };
    Some(ends[usize::from(!backwards)])
}

/// Whether a piece of a border goes the way of the curve that it is a piece of.
pub(super) fn goes_along(piece: &Segment, whole: &Segment) -> bool {
    let t = (piece.start + piece.end) / 2.0;
    let other = whole.nearest(piece.curve.point(t));
    match (way_at(piece, t), way_at(whole, other)) {
        (Some(one), Some(other)) => one.dot(other) > 0.0,
        _ => true,
    }
}
