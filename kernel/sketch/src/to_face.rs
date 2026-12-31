// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rules and sizes from a flat sketch to the faces of a body.
//!
//! A face crosses the plane of a sketch in lines, circles, ellipses and other curves: its trace. It goes into the sketch as
//! fixed curves, and the rules and sizes that the solver knows hold points and lines to it. The solver itself knows nothing
//! of faces. When the body changes, make the trace again, on the sketch as it was without it.

use crate::plane::TOUCH;
use crate::solver::{Constraint, Curve as Drawn, CurveId, Entity, PointId, Shape, Size, Sketch};
use geom::crossing::{Area, Borders, Touch, surfaces};
use geom::curve_tools::{Shape as Thing, near};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

/// A sine this small is rounding: such planes are parallel, and such lines square.
const LEVEL: f64 = 1e-9;

/// What a face leaves in the plane of a sketch. It holds for as long as the sketch keeps its list of curves.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceTrace {
    /// The curves that were added to the sketch, all of them fixed. None when the face is a plane parallel to the sketch.
    pub curves: Vec<CurveId>,
    /// The whole surface of the face in the coordinates of the sketch, whose own plane is z = 0.
    pub surface: Surface,
    /// The sine of the angle between a flat face and the sketch, 0 when they are parallel; 1 for a face that is not flat.
    pub sine: f64,
    /// As far as it was asked for, in millimetres.
    reach: f64,
}

/// Puts the trace of a face into a sketch that lies on the plane `place`, as fixed curves. The whole surface counts, not
/// only the part that the face covers. Lines and open curves go `reach` millimetres to all sides from the origin of the
/// sketch; choose it larger than the drawing.
///
/// Refused: a round or free face that does not reach the plane of the sketch, with the distance, and one that only touches it
/// in a point.
pub fn face_trace(sketch: &mut Sketch, place: &Frame, surface: &Surface, reach: f64) -> Result<FaceTrace> {
    if !(reach > 0.0 && reach.is_finite()) {
        return Err(Error::argument("the trace of a face needs a reach above 0 mm"));
    }
    let surface = surface.moved(&into(place)).ok_or_else(|| Error::argument("a sketch needs axes of length 1"))?;
    if let Surface::Plane { frame } = &surface {
        let sine = frame.z.x.hypot(frame.z.y);
        if sine < LEVEL {
            return Ok(FaceTrace { curves: Vec::new(), surface, sine: 0.0, reach });
        }
        // The point of the trace that is nearest to the origin of the sketch, and the way of the trace
        let normal = Vec3::new(frame.z.x, frame.z.y, 0.0) / sine;
        let foot = normal * (frame.origin.dot(frame.z) / sine);
        let along = Vec3::new(-normal.y, normal.x, 0.0);
        let far = reach + foot.length();
        let line = fixed_line(sketch, foot - along * far, foot + along * far);
        return Ok(FaceTrace { curves: vec![line], surface, sine, reach });
    }
    let curves = section(&surface, reach)?.into_iter().map(|curve| put(sketch, curve)).collect::<Result<Vec<_>>>()?;
    Ok(FaceTrace { curves, surface, sine: 1.0, reach })
}

impl FaceTrace {
    /// Holds a point on the face. Of several curves of the trace it takes the one that is nearest to the point now. Gives the
    /// place of the new rule in `Sketch::constraints`, or `None` when it holds always, because the sketch lies in the face.
    /// Refused for a face parallel to the sketch, with the distance.
    pub fn point_on(&self, sketch: &mut Sketch, point: PointId) -> Result<Option<usize>> {
        let at = position(sketch, point)?;
        if self.always(0.0)? {
            return Ok(None);
        }
        let curve = nearest(sketch, &self.curves, at)?;
        Ok(Some(sketch.constrain(Constraint::Coincident(point, Entity::Curve(curve)))))
    }

    /// Holds a line in the face: in a plane, or on a straight line of a cylinder or a cone. Gives what `point_on` gives.
    /// Refused where the trace is no straight line.
    pub fn line_on(&self, sketch: &mut Sketch, line: CurveId) -> Result<Option<usize>> {
        let at = middle(sketch, line)?;
        if self.always(0.0)? {
            return Ok(None);
        }
        let straight = lines(sketch, &self.curves);
        if straight.is_empty() {
            return Err(Error::refused("no straight line of the sketch can lie in this face: its trace is bent"));
        }
        let other = nearest(sketch, &straight, at)?;
        Ok(Some(sketch.constrain(Constraint::Collinear(line, other))))
    }

    /// Holds a line parallel to a flat face. `None` when it is so always, because the whole sketch is. Refused for a face that
    /// is not flat.
    pub fn line_parallel(&self, sketch: &mut Sketch, line: CurveId) -> Result<Option<usize>> {
        middle(sketch, line)?;
        self.flat("a line is parallel only to a flat face")?;
        let Some(&trace) = self.curves.first() else { return Ok(None) };
        Ok(Some(sketch.constrain(Constraint::Parallel(line, trace))))
    }

    /// Holds a line square to the face: where the line, or its continuation, meets the trace, it runs along the normal of the
    /// face. Possible only when the normals of the face along the trace lie in the plane of the sketch: for a plane that stands
    /// upright on it, a cylinder whose axis stands upright or lies in it, a ball with its centre in it. Refused for all other
    /// faces, with the angle that is missing.
    pub fn line_square(&self, sketch: &mut Sketch, line: CurveId) -> Result<usize> {
        let at = middle(sketch, line)?;
        if self.curves.is_empty() {
            return Err(Error::refused(
                "the face is parallel to the sketch, and no line of the sketch is square to it",
            ));
        }
        let trace = nearest(sketch, &self.curves, at)?;
        let lean = self.lean(sketch, trace)?;
        if lean > LEVEL {
            let off = lean.min(1.0).asin().to_degrees();
            let text = format!(
                "no line of the sketch is square to the face: its normal leaves the sketch by {} degrees",
                neat(off)
            );
            return Err(Error::refused(text));
        }
        Ok(sketch.constrain(Constraint::Perpendicular(line, trace)))
    }

    /// Gives a point, or a line parallel to it, a distance from a flat face, in millimetres and measured square to the face.
    /// A line counts by its middle, as everywhere in the solver: hold it parallel with `line_parallel` too. The side is the one
    /// on which the sketch has it now. In the plane of the sketch the distance from the trace is larger:
    /// divided by the sine of the angle between both planes. Gives the place of the size in `Sketch::dimensions`, or `None`
    /// when the face is parallel to the sketch and has this distance from all of it. Refused when it has another one.
    ///
    /// To change the size later, set its value to the new distance divided by `sine`.
    pub fn distance(&self, sketch: &mut Sketch, to: Entity, distance: f64) -> Result<Option<usize>> {
        self.flat("a size from a face that is not flat is made by `beside`")?;
        if !(distance >= 0.0 && distance.is_finite()) {
            return Err(Error::argument("a distance from a face is 0 mm or more"));
        }
        match to {
            Entity::Point(point) => position(sketch, point)?,
            Entity::Curve(line) => middle(sketch, line)?,
        };
        if self.always(distance)? {
            return Ok(None);
        }
        let size = Size::Offset { line: self.curves[0], to };
        Ok(Some(sketch.dimension(size, distance / self.sine)))
    }

    /// Holds a point, or a line, at a distance beside any plane, cylinder, cone, ball or ring: above 0 on the side to which the
    /// normal of the surface points, which is outside of a round one, and below 0 on the other side. All places at that
    /// distance make a surface of the same kind. Its own trace is added to the sketch and returned, and the point or line is
    /// held on it. Refused: a round face with no place that far inside, and free surfaces.
    pub fn beside(&self, sketch: &mut Sketch, what: Entity, distance: f64) -> Result<FaceTrace> {
        let other = moved_out(&self.surface, distance)?;
        let mut trial = sketch.clone();
        let trace = face_trace(&mut trial, &Frame::WORLD, &other, self.reach)?;
        match what {
            Entity::Point(point) => trace.point_on(&mut trial, point)?,
            Entity::Curve(line) => trace.line_on(&mut trial, line)?,
        };
        *sketch = trial;
        Ok(trace)
    }

    /// Gives a line an angle to a flat face, in radians from 0 to a quarter turn: 0 when it is parallel to the face. In the
    /// sketch the angle to the trace is another one, whose sine is that of this angle divided by `sine`. Refused for an angle
    /// that is larger than that between the face and the sketch.
    pub fn angle(&self, sketch: &mut Sketch, line: CurveId, angle: f64) -> Result<Option<usize>> {
        self.flat("an angle is measured to a flat face")?;
        let ends = straight(sketch, line)?;
        if !(0.0..=FRAC_PI_2 + LEVEL).contains(&angle) {
            return Err(Error::argument("the angle between a line and a face lies between 0 and 90 degrees"));
        }
        let (wish, most) = (angle.sin(), self.sine);
        if wish > most + LEVEL {
            let most = most.min(1.0).asin().to_degrees();
            let text = format!("lines of this sketch lean at most {} degrees to the face", neat(most));
            return Err(Error::refused(text));
        }
        let Some(&trace) = self.curves.first() else { return Ok(None) };
        let [from, to] = straight(sketch, trace)?;
        // The solver counts between directions: from 0 to half a turn, and stays on the side where the sketch is
        let small = (wish / most).min(1.0).asin();
        let turned = (ends[1] - ends[0]).dot(to - from) < 0.0;
        Ok(Some(sketch.dimension(Size::Angle { one: trace, two: line, turned }, small)))
    }

    /// The true distance of a point of the sketch from the surface, above 0 on the side of its normal, in millimetres.
    pub fn measure(&self, sketch: &Sketch, point: PointId) -> Result<f64> {
        Ok(self.surface.nearest(position(sketch, point)?).distance)
    }

    /// Whether the sketch has this distance from the face everywhere. Refused when it has another one everywhere.
    fn always(&self, distance: f64) -> Result<bool> {
        let Surface::Plane { frame } = &self.surface else { return Ok(false) };
        if self.sine > 0.0 {
            return Ok(false);
        }
        let own = frame.origin.dot(frame.z).abs();
        if (own - distance).abs() <= TOUCH {
            return Ok(true);
        }
        Err(Error::refused(format!(
            "the face is parallel to the sketch: its distance is always {} mm, not {distance} mm",
            neat(own)
        )))
    }

    fn flat(&self, text: &str) -> Result<()> {
        if matches!(self.surface, Surface::Plane { .. }) { Ok(()) } else { Err(Error::refused(text)) }
    }

    /// The largest part of a normal of the face along a curve of its trace that leaves the plane of the sketch.
    fn lean(&self, sketch: &Sketch, trace: CurveId) -> Result<f64> {
        let curve = drawn(sketch, trace)?;
        let mut most = 0.0f64;
        for k in 0..=32 {
            let p = curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(k) / 32.0);
            let foot = self.surface.nearest(p);
            let normal = self.surface.normal(foot.u, foot.v);
            most = most.max(normal.map_or(1.0, |normal| normal.z.abs()));
        }
        Ok(most)
    }
}

/// A length for the text of an error, without the rest that rounding leaves in the last digits.
fn neat(length: f64) -> f64 {
    format!("{length:.11e}").parse().unwrap_or(length)
}

/// The matrix that counts in the coordinates of a frame.
fn into(place: &Frame) -> Matrix {
    let row = |v: Vec3| Vec3::new(v.dot(place.x), v.dot(place.y), v.dot(place.z));
    Matrix { x: row(Vec3::X), y: row(Vec3::Y), z: row(Vec3::Z), origin: place.local(Vec3::ZERO) }
}

/// Where a surface crosses the plane z = 0, or touches it along a line.
fn section(surface: &Surface, reach: f64) -> Result<Vec<Segment>> {
    let window = [-reach, reach, -reach, reach];
    let plane = Surface::Plane { frame: Frame::WORLD };
    let area = Area { surface: plane.clone(), borders: Borders::Window(window) };
    let found = surfaces(&area, &Area::whole(surface.clone()), TOUCH / 10.0).map_err(Error::limit)?;
    if let Some(p) = found.unclear.first() {
        return Err(Error::limit(format!("whether the face crosses the sketch at ({} {}) stays open", p.x, p.y)));
    }
    let mut curves: Vec<Segment> = found.lines.into_iter().map(|line| line.segment).collect();
    let mut point = None;
    for touch in found.touches {
        match touch {
            Touch::Curve { segment, .. } => curves.push(segment),
            Touch::Point(p) => point = Some(p),
            Touch::Area { .. } => return Err(Error::refused("a part of the face lies in the sketch")),
        }
    }
    if !curves.is_empty() {
        return Ok(curves);
    }
    if let Some(p) = point {
        return Err(Error::refused(format!("the face touches the sketch only in the point ({} {})", p.x, p.y)));
    }
    let gap = beyond(surface, &plane, window)?;
    let text = gap.map_or(format!("the face does not come to the sketch within {reach} mm"), |gap| {
        format!("the face stays {} mm away from the sketch", neat(gap))
    });
    Err(Error::refused(text))
}

/// How far a surface without a crossing stays from the plane of the sketch, where that can be said.
fn beyond(surface: &Surface, plane: &Surface, window: [f64; 4]) -> Result<Option<f64>> {
    let around = match surface {
        Surface::Sphere { .. } => [0.0, TAU, -FRAC_PI_2, FRAC_PI_2],
        Surface::Torus { .. } => [0.0, TAU, 0.0, TAU],
        Surface::Spline(spline) => {
            let (u, v) = (spline.domain_u(), spline.domain_v());
            [u.0, u.1, v.0, v.1]
        }
        Surface::Cylinder { frame, radius } => return Ok(Some(frame.origin.z.abs() - radius)),
        Surface::Plane { .. } | Surface::Cone { .. } => return Ok(None),
    };
    let near = near(Thing::Surface(surface, around), Thing::Surface(plane, window))?;
    Ok(near.nearest().map(|spot| spot.distance))
}

/// All points at a distance from a surface.
fn moved_out(surface: &Surface, by: f64) -> Result<Surface> {
    if !by.is_finite() {
        return Err(Error::argument("a distance beside a face that is not finite"));
    }
    let above = |size: f64| {
        if size > TOUCH { Ok(size) } else { Err(Error::refused(format!("no place lies {} mm inside this face", -by))) }
    };
    Ok(match surface {
        Surface::Plane { frame } => Surface::Plane { frame: Frame { origin: frame.origin + frame.z * by, ..*frame } },
        Surface::Cylinder { frame, radius } => Surface::Cylinder { frame: *frame, radius: above(radius + by)? },
        Surface::Sphere { frame, radius } => Surface::Sphere { frame: *frame, radius: above(radius + by)? },
        Surface::Torus { frame, major, minor } => {
            Surface::Torus { frame: *frame, major: *major, minor: above(minor + by)? }
        }
        Surface::Cone { frame, radius, half_angle } => {
            // The tip moves along the axis; from there the wall has the same slope
            let tip = frame.origin - frame.z * (radius / half_angle.tan() + by / half_angle.sin());
            Surface::Cone { frame: Frame { origin: tip, ..*frame }, radius: 0.0, half_angle: *half_angle }
        }
        Surface::Spline(_) => return Err(Error::refused("a free face has no exact surface beside it")),
    })
}

fn fixed_line(sketch: &mut Sketch, from: Vec3, to: Vec3) -> CurveId {
    let (start, end) = (sketch.fixed_point(from.x, from.y), sketch.fixed_point(to.x, to.y));
    fixed(sketch, Shape::Line { start, end })
}

fn fixed(sketch: &mut Sketch, shape: Shape) -> CurveId {
    sketch.curves.push(Drawn { shape, fixed: true });
    sketch.curves.len() - 1
}

/// A curve of the trace as a curve of the sketch.
fn put(sketch: &mut Sketch, piece: Segment) -> Result<CurveId> {
    let whole = (piece.end - piece.start).abs() >= TAU - 1e-9;
    match &piece.curve {
        Curve::Line { .. } => Ok(fixed_line(sketch, piece.start_point(), piece.end_point())),
        Curve::Circle { frame, radius } if whole => {
            let centre = sketch.fixed_point(frame.origin.x, frame.origin.y);
            Ok(fixed(sketch, Shape::Circle { centre, radius: *radius }))
        }
        Curve::Ellipse { frame, major, minor } if whole => {
            let centre = sketch.fixed_point(frame.origin.x, frame.origin.y);
            let direction = frame.x.y.atan2(frame.x.x);
            Ok(fixed(sketch, Shape::Ellipse { centre, direction, first: *major, second: *minor, ends: None }))
        }
        _ => {
            let [start, end] = [piece.start_point(), piece.end_point()].map(|p| sketch.fixed_point(p.x, p.y));
            Ok(fixed(sketch, Shape::Exact { piece: Arc::new(piece), start, end }))
        }
    }
}

fn position(sketch: &Sketch, point: PointId) -> Result<Vec3> {
    let point = sketch.points.get(point).filter(|point| !point.outside);
    let point = point.ok_or_else(|| Error::argument("the sketch has no such point in its plane"))?;
    Ok(Vec3::new(point.at.x, point.at.y, 0.0))
}

/// The ends of a line of the sketch.
fn straight(sketch: &Sketch, line: CurveId) -> Result<[Vec3; 2]> {
    match sketch.curves.get(line).map(|curve| &curve.shape) {
        Some(Shape::Line { start, end }) => Ok([position(sketch, *start)?, position(sketch, *end)?]),
        _ => Err(Error::argument("this rule to a face needs a straight line of the sketch")),
    }
}

fn middle(sketch: &Sketch, line: CurveId) -> Result<Vec3> {
    let [from, to] = straight(sketch, line)?;
    Ok((from + to) * 0.5)
}

fn lines(sketch: &Sketch, curves: &[CurveId]) -> Vec<CurveId> {
    curves.iter().copied().filter(|curve| straight(sketch, *curve).is_ok()).collect()
}

/// One of the curves of a trace as it lies in the sketch.
fn drawn(sketch: &Sketch, curve: CurveId) -> Result<Segment> {
    let whole = |curve: Curve| Segment { curve, start: 0.0, end: TAU };
    match sketch.curves.get(curve).map(|curve| &curve.shape) {
        Some(Shape::Line { start, end }) => crate::plane::line(position(sketch, *start)?, position(sketch, *end)?),
        Some(Shape::Circle { centre, radius }) => {
            let frame = Frame { origin: position(sketch, *centre)?, ..Frame::WORLD };
            Ok(whole(Curve::Circle { frame, radius: *radius }))
        }
        Some(Shape::Ellipse { centre, direction, first, second, .. }) => {
            let (sin, cos) = direction.sin_cos();
            let (x, y) = (Vec3::new(cos, sin, 0.0), Vec3::new(-sin, cos, 0.0));
            let frame = Frame { origin: position(sketch, *centre)?, x, y, z: Vec3::Z };
            Ok(whole(Curve::Ellipse { frame, major: *first, minor: *second }))
        }
        Some(Shape::Exact { piece, .. }) => Ok((**piece).clone()),
        _ => Err(Error::argument("the sketch no longer has the trace of this face")),
    }
}

/// The curve of a trace that is nearest to a point. Lines count beyond their ends.
fn nearest(sketch: &Sketch, curves: &[CurveId], at: Vec3) -> Result<CurveId> {
    let mut best = None;
    for &number in curves {
        let curve = drawn(sketch, number)?;
        let t = if matches!(curve.curve, Curve::Line { .. }) { curve.curve.nearest(at) } else { curve.nearest(at) };
        let far = (curve.curve.point(t) - at).length();
        if best.is_none_or(|(least, _)| far < least) {
            best = Some((far, number));
        }
    }
    best.map(|(_, number)| number).ok_or_else(|| Error::argument("the face has no trace in the sketch"))
}
