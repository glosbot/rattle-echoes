// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::area::Border;
use crate::plane::{REACH, TOUCH, line, near};
use crate::solver::Entity;
use geom::{Frame, Segment, Spline};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// An arc or a piece of an ellipse whose ends are closer than this, in millimetres, is the whole curve. Far below what
/// anybody draws, and above what is lost when the same place is worked out twice.
const SAME: f64 = 1e-9;

/// The longer radius of an ellipse is at most this many times the shorter one. A thinner one is a line that is walked
/// twice, and looking for the areas in it takes longer than anybody waits.
pub(crate) const THIN: f64 = 1e6;

/// What is drawn on one sketch, in the sketch's own coordinates and in millimetres: x and y in its plane, z off it. A
/// sketch in space has points off the plane; curves that lie in one plane there border areas in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing {
    /// Where the points are now. A curve that starts where another ends shares the point's number with it.
    pub points: Vec<Vec3>,
    /// The curves in the order in which they were drawn. Everywhere in this crate a curve's number is its place here.
    pub curves: Vec<Curve>,
    /// The points that were erased. They keep their numbers and count for nothing. An erased curve is `CurveKind::Gone`.
    pub gone: Vec<u32>,
}

/// One drawn curve.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    /// Its shape, hung on points of the drawing.
    pub kind: CurveKind,
    /// Construction curves help to draw. They border no area.
    pub construction: bool,
    /// Comes from an edge of a body, by projecting it or by drawing on a face. No constraint moves it.
    pub reference: bool,
}

/// The shape of a curve. Points are numbers in [`Drawing::points`]; what the numbers must keep to is checked by
/// [`Drawing::segment`].
#[derive(Clone, Debug, PartialEq)]
pub enum CurveKind {
    /// A straight line between two different points.
    Line {
        /// The point where it begins.
        start: u32,
        /// The point where it ends.
        end: u32,
    },
    /// A whole circle, parallel to the plane of the sketch.
    Circle {
        /// The point in its middle.
        centre: u32,
        /// In millimetres, above zero.
        radius: f64,
    },
    /// Counter-clockwise from start to end, seen from the side to which z points. Parallel to the plane of the sketch.
    /// With start and end in one place it is the whole circle.
    Arc {
        /// The point in the middle of its circle, equally far from both ends.
        centre: u32,
        /// The point where it begins.
        start: u32,
        /// The point where it ends.
        end: u32,
    },
    /// An ellipse or a piece of one, parallel to the plane of the sketch.
    Ellipse {
        /// The point in its middle.
        centre: u32,
        /// From the centre to the end of the longer axis, without a z.
        major: Vec3,
        /// Half of the shorter axis, in millimetres.
        minor: f64,
        /// Start and end of a piece, counter-clockwise. None for the whole ellipse.
        ends: Option<[u32; 2]>,
    },
    /// The curve through its points, as `Spline::fitted` makes it.
    Fitted {
        /// The points in walking order, no two neighbours in one place.
        points: Vec<u32>,
        /// Whether it goes on from the last point to the first one, equally smooth there. It is also closed when its
        /// last point lies on its first one.
        closed: bool,
        /// Where it heads at its first and its last point. None leaves that to the spline.
        directions: [Option<Vec3>; 2],
    },
    /// A spline that is pulled by its points, with evenly spaced knots. An open one begins in its first point and ends
    /// in its last one.
    Control {
        /// The control points in walking order, more of them than the degree.
        points: Vec<u32>,
        /// At least 1.
        degree: usize,
        /// Whether it goes around, equally smooth everywhere. Then it touches none of its points.
        closed: bool,
    },
    /// A curve as it is: a projected edge, or an arc off the sketch plane. A closed one starts and ends in one point.
    Exact {
        /// The curve in the coordinates of the sketch.
        curve: Segment,
        /// The point where it begins.
        start: u32,
        /// The point where it ends.
        end: u32,
    },
    /// No curve any more: [`Drawing::erase`] leaves this in its place, so that the others keep their numbers.
    Gone,
}

impl CurveKind {
    /// The points that it hangs on, once for every time that it does.
    pub(crate) fn points(&self) -> Vec<u32> {
        match self {
            CurveKind::Line { start, end } | CurveKind::Exact { start, end, .. } => vec![*start, *end],
            CurveKind::Circle { centre, .. } | CurveKind::Ellipse { centre, ends: None, .. } => vec![*centre],
            CurveKind::Arc { centre, start, end } | CurveKind::Ellipse { centre, ends: Some([start, end]), .. } => {
                vec![*centre, *start, *end]
            }
            CurveKind::Fitted { points, .. } | CurveKind::Control { points, .. } => points.clone(),
            CurveKind::Gone => Vec::new(),
        }
    }
}

impl Drawing {
    /// Adds a point, also where one is already, and returns its number.
    pub fn point(&mut self, p: Vec3) -> u32 {
        self.points.push(p);
        (self.points.len() - 1) as u32
    }

    /// Draws closed borders as they are, every piece as a reference curve in walking order. Neighbours share a point. A
    /// sketch on a face begins with the borders that [`area_of_face`](crate::area_of_face) gives.
    pub fn trace(&mut self, borders: &[Border]) {
        for border in borders {
            let corners: Vec<u32> = border.iter().map(|(_, piece)| self.point(piece.start_point())).collect();
            for (at, (_, piece)) in border.iter().enumerate() {
                let kind = CurveKind::Exact {
                    curve: piece.clone(),
                    start: corners[at],
                    end: corners[(at + 1) % corners.len()],
                };
                self.curves.push(Curve { kind, construction: false, reference: true });
            }
        }
    }

    /// The numbers of all curves that were not erased.
    pub(crate) fn numbers(&self) -> impl Iterator<Item = u32> {
        (0..self.curves.len()).filter(|&number| self.has(Entity::Curve(number))).map(|number| number as u32)
    }

    /// Moves the start or the end of a line to a place, and gives the number of its point there. The point itself moves
    /// when nothing else hangs on it.
    pub(crate) fn pull(&mut self, line: u32, at_end: bool, place: Vec3) -> Result<u32> {
        let own = self.curves.get(line as usize).map(|curve| &curve.kind);
        let Some(&CurveKind::Line { start, end }) = own else {
            return Err(Error::broken(format!("curve {line} is no line")));
        };
        let old = if at_end { end } else { start };
        if self.uses(old) == 1
            && let Some(point) = self.points.get_mut(old as usize)
        {
            *point = place;
            return Ok(old);
        }
        let new = self.point(place);
        let kind = if at_end { CurveKind::Line { start, end: new } } else { CurveKind::Line { start: new, end } };
        self.curves[line as usize].kind = kind;
        Ok(new)
    }

    fn at(&self, point: u32) -> Result<Vec3> {
        let place = self.points.get(point as usize).filter(|_| !self.gone.contains(&point));
        place.copied().ok_or_else(|| Error::broken(format!("a curve hangs on point {point}, which does not exist")))
    }

    /// The exact curve of one drawn curve, in the coordinates of the sketch. It runs from the start to the end; whole
    /// circles and ellipses run counter-clockwise from their x axis and from their longer axis.
    ///
    /// Refused: a line or a curve without a size, an arc whose ends are not equally far from its centre, a spline with
    /// too few points, a spline of a degree above 25 or with knots that do not fit, a number that is none, anything
    /// farther than 1e9 mm from the origin, and an ellipse whose radii differ more than a million times. A number of a
    /// point or a curve that does not exist is a broken drawing.
    pub fn segment(&self, curve: u32) -> Result<Segment> {
        let Some(drawn) = self.curves.get(curve as usize) else {
            return Err(Error::broken(format!("the sketch has no curve {curve}")));
        };
        sound(curve, self.shape_of(curve, drawn)?)
    }

    fn shape_of(&self, curve: u32, drawn: &Curve) -> Result<Segment> {
        match &drawn.kind {
            CurveKind::Line { start, end } => line(self.at(*start)?, self.at(*end)?),
            CurveKind::Circle { centre, radius } => {
                let frame = Frame { origin: self.at(*centre)?, ..Frame::WORLD };
                Ok(Segment { curve: geom::Curve::Circle { frame, radius: positive(*radius)? }, start: 0.0, end: TAU })
            }
            CurveKind::Arc { centre, start, end } => {
                let ends = [self.at(*start)?, self.at(*end)?];
                let frame = Frame { origin: self.at(*centre)?, ..Frame::WORLD };
                let radius = positive((ends[0] - frame.origin).length())?;
                round(frame, [radius; 2], geom::Curve::Circle { frame, radius }, ends)
            }
            CurveKind::Ellipse { centre, major, minor, ends } => {
                let (first, second) = (positive(major.length())?, positive(*minor)?);
                let Some(frame) = Frame::new(self.at(*centre)?, Vec3::Z, *major).filter(|_| major.z == 0.0) else {
                    return Err(Error::refused("the longer axis of an ellipse leaves the plane of its sketch"));
                };
                let ellipse = geom::Curve::Ellipse { frame, major: first, minor: second };
                match ends {
                    Some([start, end]) => round(frame, [first, second], ellipse, [self.at(*start)?, self.at(*end)?]),
                    None => Ok(Segment { curve: ellipse, start: 0.0, end: TAU }),
                }
            }
            CurveKind::Fitted { points, closed, directions } => {
                let mut places = points.iter().map(|&point| self.at(point)).collect::<Result<Vec<Vec3>>>()?;
                let returns = places.len() > 3 && (places[0] - places[places.len() - 1]).length() < TOUCH;
                if returns {
                    places.pop();
                }
                let closed = *closed || returns;
                if closed && *directions != [None, None] {
                    return Err(Error::missing("sketch: a closed spline with a given direction", "sketch"));
                }
                whole(Spline::fitted(&places, closed, *directions).map_err(Error::refused)?)
            }
            CurveKind::Control { points, degree, closed } => {
                let places = points.iter().map(|&point| self.at(point)).collect::<Result<Vec<Vec3>>>()?;
                whole(pulled(places, *degree, *closed)?)
            }
            CurveKind::Exact { curve, start, end } => {
                self.at(*start)?;
                self.at(*end)?;
                Ok(curve.clone())
            }
            CurveKind::Gone => Err(Error::refused(format!("curve {curve} was erased"))),
        }
    }
}

/// The curve, when every number in it is one and nothing lies beyond [`REACH`].
pub(crate) fn sound(curve: u32, segment: Segment) -> Result<Segment> {
    let size = |r: f64| r > 0.0 && r <= REACH;
    let fits = match &segment.curve {
        geom::Curve::Line { origin, direction } => near(*origin) && near(*direction),
        geom::Curve::Circle { frame, radius } => near(frame.origin) && size(*radius),
        geom::Curve::Ellipse { frame, major, minor } => {
            if size(*major) && size(*minor) && major.max(*minor) > THIN * major.min(*minor) {
                return Err(Error::refused(format!(
                    "curve {curve} is an ellipse of {major} by {minor} mm, thinner than 1 to a million"
                )));
            }
            near(frame.origin) && size(*major) && size(*minor)
        }
        geom::Curve::Spline(spline) => {
            spline.check().map_err(|wrong| Error::refused(format!("curve {curve}: {wrong}")))?;
            spline.points.iter().all(|&p| near(p))
        }
    };
    if fits && segment.start.abs() <= REACH && segment.end.abs() <= REACH {
        Ok(segment)
    } else {
        Err(Error::refused(format!("curve {curve} has a number that is none, or reaches beyond {REACH:e} mm")))
    }
}

fn positive(size: f64) -> Result<f64> {
    if size > 0.0 && size.is_finite() {
        Ok(size)
    } else {
        Err(Error::refused(format!("a curve has the radius {size}")))
    }
}

/// The piece of a circle or an ellipse between two points, counter-clockwise; the whole of it when they are one.
fn round(frame: Frame, radii: [f64; 2], curve: geom::Curve, ends: [Vec3; 2]) -> Result<Segment> {
    let [start, end] = ends.map(|p| {
        let p = frame.local(p);
        (p.y / radii[1]).atan2(p.x / radii[0])
    });
    let turn = if (ends[1] - ends[0]).length() < SAME { TAU } else { (end - start).rem_euclid(TAU) };
    let segment = Segment { curve, start, end: start + turn };
    let gap = (segment.start_point() - ends[0]).length().max((segment.end_point() - ends[1]).length());
    if gap > TOUCH {
        return Err(Error::refused(format!("an arc misses its end point by {gap} mm")));
    }
    Ok(segment)
}

fn whole(spline: Spline) -> Result<Segment> {
    let (start, end) = spline.domain();
    Ok(Segment { curve: geom::Curve::Spline(Arc::new(spline)), start, end })
}

/// The spline that evenly spaced knots make of its control points. An open one begins and ends in a point.
fn pulled(mut points: Vec<Vec3>, degree: usize, closed: bool) -> Result<Spline> {
    if degree == 0 || points.len() <= degree {
        return Err(Error::refused(format!("{} points make no spline of degree {degree}", points.len())));
    }
    if closed {
        points.extend_from_within(..degree);
    }
    let count = points.len() + degree + 1;
    let last = points.len() - degree;
    let knot = |i: usize| if closed { i as f64 } else { i.saturating_sub(degree).min(last) as f64 };
    Ok(Spline { degree, knots: (0..count).map(knot).collect(), points, weights: Vec::new() })
}
