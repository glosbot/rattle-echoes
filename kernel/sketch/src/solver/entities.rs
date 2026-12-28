// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the points and curves of a sketch are as numbers: the slots that hold them, where they meet, and their directions.

use geom::Spline;
use num::Vec3;

use super::equations::{Heading, Leg, Oval, Radius, Slot};
use super::sketch::{Constraint, Curve, CurveId, Entity, PointId, Shape};
use super::system::{Reason, System, broken, missing, slot};
use super::track::{At, Fit, Track, What, way};

impl<'a> System<'a> {
    pub fn point(&self, point: PointId) -> Result<Slot, Reason> {
        match self.sketch.points.get(point) {
            Some(point) if point.outside => missing("it refers to a point off the sketch plane"),
            Some(_) => Ok(slot(point)),
            None => broken("it refers to a point that does not exist"),
        }
    }

    pub fn shape(&self, curve: CurveId) -> Result<&'a Shape, Reason> {
        match self.sketch.curves.get(curve) {
            Some(Curve { shape: Shape::Unknown { .. }, .. }) => {
                missing("it refers to a curve of a kind that the solver does not know")
            }
            Some(curve) => Ok(&curve.shape),
            None => broken("it refers to a curve that does not exist"),
        }
    }

    pub fn line(&self, curve: CurveId) -> Result<Leg, Reason> {
        match *self.shape(curve)? {
            Shape::Line { start, end } => Ok((slot(start), slot(end))),
            _ => Err("it needs a line here".into()),
        }
    }

    /// Center and radius of a circle or an arc.
    pub fn round(&self, curve: CurveId) -> Result<(Slot, Radius), Reason> {
        match *self.shape(curve)? {
            Shape::Circle { centre, .. } => Ok((slot(centre), Radius::Own(self.sizes[curve]))),
            Shape::Arc { centre, start, .. } => Ok((slot(centre), Radius::Span(slot(centre), slot(start)))),
            Shape::Line { .. } => Err("it needs a circle or an arc here".into()),
            _ => Err("it needs a circle or an arc here".into()),
        }
    }

    pub fn oval(&self, curve: CurveId) -> Result<Oval, Reason> {
        match *self.shape(curve)? {
            Shape::Ellipse { centre, .. } => Ok(Oval { centre: slot(centre), sizes: self.sizes[curve] }),
            _ => Err("it needs an ellipse here".into()),
        }
    }

    pub fn is_line(&self, curve: CurveId) -> bool {
        matches!(self.sketch.curves.get(curve), Some(curve) if matches!(curve.shape, Shape::Line { .. }))
    }

    pub fn is_round(&self, curve: CurveId) -> bool {
        self.round(curve).is_ok()
    }

    /// The direction of a line, or of the first axis of an ellipse.
    pub fn axis(&self, curve: CurveId) -> Result<Heading, Reason> {
        match *self.shape(curve)? {
            Shape::Line { start, end } => Ok(Heading::Leg(slot(start), slot(end))),
            Shape::Ellipse { .. } => Ok(Heading::Angle(self.sizes[curve])),
            _ => Err("it needs a line or an ellipse here".into()),
        }
    }

    /// The curve as one that a parameter follows.
    pub fn follow(&mut self, curve: CurveId) -> Result<Track, Reason> {
        let slots = |points: &[PointId]| points.iter().map(|&point| slot(point)).collect::<Vec<Slot>>();
        Ok(match self.shape(curve)? {
            Shape::Line { start, end } => Track::Line((slot(*start), slot(*end))),
            Shape::Circle { .. } | Shape::Arc { .. } => {
                let (centre, radius) = self.round(curve)?;
                Track::Round(centre, radius)
            }
            Shape::Ellipse { .. } => Track::Oval(self.oval(curve)?),
            Shape::Fitted { points, closed, start, end } => {
                if points.len() < if *closed { 3 } else { 2 } {
                    return Err("the curve has too few points".into());
                }
                let first = self.sizes[curve];
                let given = |end: &Option<f64>, slot: Slot| if *closed { None } else { end.map(|_| slot) };
                let ends = [given(start, first), given(end, first + 1)];
                self.known.fits.push(Fit { points: slots(points), closed: *closed, ends });
                Track::Fitted(self.known.fits.len() - 1)
            }
            Shape::Control { points, degree, closed } => {
                let (degree, closed) = (*degree, *closed);
                let count = points.len() + if closed { degree } else { 0 };
                let last = count - degree;
                let knot = |i: usize| if closed { i as f64 } else { i.saturating_sub(degree).min(last) as f64 };
                let spline = Spline {
                    degree,
                    knots: (0..count + degree + 1).map(knot).collect(),
                    points: vec![Vec3::ZERO; count],
                    weights: Vec::new(),
                };
                Track::Pulled { points: slots(points), spline, closed }
            }
            Shape::Exact { piece, .. } => Track::Exact((**piece).clone()),
            Shape::Unknown { .. } => return missing("the solver does not know this curve"),
        })
    }

    /// The points that lie on a curve whatever the values of the dimensions are.
    pub fn points_on(&self, curve: CurveId) -> Result<Vec<PointId>, Reason> {
        let mut on = match self.shape(curve)? {
            Shape::Line { start, end } | Shape::Arc { start, end, .. } => vec![*start, *end],
            Shape::Circle { .. } | Shape::Unknown { .. } => Vec::new(),
            Shape::Ellipse { ends, .. } => ends.map_or(Vec::new(), |(start, end)| vec![start, end]),
            Shape::Exact { start, end, .. } => vec![*start, *end],
            Shape::Fitted { points, closed: true, .. } => points.clone(),
            // The ends first: there a direction can be asked for that the curve then takes.
            Shape::Fitted { points, .. } => {
                let mut on = points.clone();
                if on.len() > 2 {
                    let last = on.pop();
                    on.splice(1..1, last);
                }
                on
            }
            Shape::Control { closed: true, .. } => Vec::new(),
            Shape::Control { points, .. } => vec![points[0], points[points.len() - 1]],
        };
        for constraint in &self.sketch.constraints {
            if let Constraint::Coincident(point, Entity::Curve(other)) = *constraint
                && other == curve
                && point < self.same.len()
            {
                on.push(point);
            }
        }
        Ok(on)
    }

    /// Where two curves meet whatever the values of the dimensions are: the point of each that lies there.
    pub fn meeting(&self, one: CurveId, two: CurveId) -> Result<Option<(PointId, PointId)>, Reason> {
        let others = self.points_on(two)?;
        for a in self.points_on(one)? {
            for &b in &others {
                if self.same[a] == self.same[b] {
                    return Ok(Some((a, b)));
                }
            }
        }
        Ok(None)
    }

    /// The direction of a curve in one of its points.
    pub fn heading(&mut self, curve: CurveId, at: PointId) -> Result<Heading, Reason> {
        Ok(match self.shape(curve)? {
            Shape::Line { start, end } => Heading::Leg(slot(*start), slot(*end)),
            Shape::Circle { centre, .. } | Shape::Arc { centre, .. } => Heading::Around(slot(*centre), slot(at)),
            Shape::Ellipse { .. } => Heading::Oval(self.oval(curve)?, slot(at)),
            Shape::Fitted { points, closed: false, .. } if at == points[0] => Heading::Angle(self.sizes[curve]),
            Shape::Fitted { points, closed: false, .. } if at == points[points.len() - 1] => {
                Heading::Angle(self.sizes[curve] + 1)
            }
            Shape::Control { points, closed: false, .. } if at == points[0] => {
                Heading::Leg(slot(points[0]), slot(points[1]))
            }
            Shape::Control { points, closed: false, .. } if at == points[points.len() - 1] => {
                Heading::Leg(slot(at), slot(points[points.len() - 2]))
            }
            _ => way(self.spot_at(curve, at)?),
        })
    }

    /// The numbers of the place where a curve passes one of its points, as in `What::Spot`.
    pub fn spot_at(&mut self, curve: CurveId, at: PointId) -> Result<Slot, Reason> {
        let own = |points: &[PointId]| points.iter().position(|&point| point == at);
        let track = self.track(curve)?;
        let (from, to, _) = self.known.tracks[track].domain(&self.known).unwrap_or((0.0, 1.0, false));
        let place = match self.shape(curve)? {
            Shape::Ellipse { .. } => Some(At::Under(slot(at))),
            Shape::Fitted { points, closed, .. } => match own(points) {
                Some(0) => Some(At::Fixed(from)),
                Some(i) if i + 1 == points.len() && !closed => Some(At::Fixed(to)),
                Some(i) => Some(At::Through(i)),
                None => None,
            },
            Shape::Control { points, closed: false, .. } => match own(points) {
                Some(0) => Some(At::Fixed(from)),
                Some(i) if i + 1 == points.len() => Some(At::Fixed(to)),
                _ => None,
            },
            Shape::Exact { start, .. } if *start == at => Some(At::Fixed(from)),
            Shape::Exact { end, .. } if *end == at => Some(At::Fixed(to)),
            _ => None,
        };
        if let Some(place) = place {
            return self.derive(curve, What::Spot(place));
        }
        match self.on.iter().find(|(point, other, _)| *point == at && *other == curve) {
            Some(&(_, _, spot)) => Ok(spot),
            None => Err("the point does not lie on the curve".into()),
        }
    }
}
