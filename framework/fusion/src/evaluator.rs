// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::collection::pick;
use crate::geometry::CM;
use crate::table::table;
use crate::table::{Class, call, get};
use crate::{
    BASE, BRepFace, Base, BoundingBox2D, Cone, Curve3D, Cylinder, EllipticalCone, EllipticalCylinder, Error, Give,
    Item, Line3D, Object, Plane, Point2D, Point3D, Result, Sphere, Surface, Torus, Vector3D,
};
use body::measure::{Patch, SAME};
use geom::{Curve, Frame, Segment};
use num::{Matrix, Vec3, root};

impl Line3D {
    /// The straight line between two places.
    pub fn create(start_point: &Point3D, end_point: &Point3D) -> Result<Line3D> {
        let (start, end) = (start_point.mm()?, end_point.mm()?);
        let direction = (end - start).unit().ok_or_else(|| Error::refused("a line needs two different points"))?;
        let segment =
            Segment { curve: Curve::Line { origin: start, direction }, start: 0.0, end: (end - start).length() };
        Ok(Line3D::of(Curve3D::from_kernel(&segment).base()))
    }
}

impl Surface {
    /// In millimetres.
    fn frame(&self) -> Result<Frame> {
        match self.exact()? {
            geom::Surface::Plane { frame }
            | geom::Surface::Cylinder { frame, .. }
            | geom::Surface::Cone { frame, .. }
            | geom::Surface::Sphere { frame, .. }
            | geom::Surface::Torus { frame, .. } => Ok(*frame),
            geom::Surface::Spline(_) => Err(self.strange()),
        }
    }
}

impl Plane {
    /// The frame is in millimetres.
    pub(crate) fn on(frame: Frame) -> Plane {
        Plane::of(Surface::from_kernel(&geom::Surface::Plane { frame }).base())
    }

    /// The two axes on it are ours: the caller gives none.
    pub fn create(origin: &Point3D, normal: &Vector3D) -> Result<Plane> {
        let frame =
            Frame::around(origin.mm()?, normal.cm()?).ok_or_else(|| Error::refused("a plane needs a normal"))?;
        Ok(Plane::on(frame))
    }

    /// The direction of its first coordinate.
    pub fn u_direction(&self) -> Result<Vector3D> {
        Ok(Vector3D::from_cm(self.frame()?.x))
    }

    /// The direction of its second coordinate.
    pub fn v_direction(&self) -> Result<Vector3D> {
        Ok(Vector3D::from_cm(self.frame()?.y))
    }
}

impl Cylinder {
    /// A place on its axis.
    pub fn origin(&self) -> Result<Point3D> {
        Ok(Point3D::from_mm(self.frame()?.origin))
    }
}

impl Cone {
    /// A point on the axis, the one where our radius is measured. Which one Fusion takes is not known.
    pub fn origin(&self) -> Result<Point3D> {
        Ok(Point3D::from_mm(self.frame()?.origin))
    }
}

impl Sphere {
    /// Its middle.
    pub fn origin(&self) -> Result<Point3D> {
        Ok(Point3D::from_mm(self.frame()?.origin))
    }
}

impl Torus {
    /// Its middle.
    pub fn origin(&self) -> Result<Point3D> {
        Ok(Point3D::from_mm(self.frame()?.origin))
    }
}

impl EllipticalCylinder {
    /// A place on its axis. Missing here: it ends the build.
    pub fn origin(&self) -> Result<Point3D> {
        Err(self.missing("EllipticalCylinder.origin", "body"))
    }
}

impl EllipticalCone {
    /// A place on its axis. Missing here: it ends the build.
    pub fn origin(&self) -> Result<Point3D> {
        Err(self.missing("EllipticalCone.origin", "body"))
    }
}

class!(
    /// Points along a curve. The first part of an answer says whether there was one.
    CurveEvaluator3D: Base, CURVE_EVALUATOR_3D
);

pub static CURVE_EVALUATOR_3D: Class = table!(
    core,
    "CurveEvaluator3D",
    Some(&BASE),
    &[
        call("getCurvature", &["parameter"], |o, a| CurveEvaluator3D::of(o).get_curvature(a.at(0)?).give()),
        call("getEndPoints", &[], |o, _| CurveEvaluator3D::of(o).get_end_points().give()),
        call("getFirstDerivative", &["parameter"], |o, a| CurveEvaluator3D::of(o)
            .get_first_derivative(a.at(0)?)
            .give()),
        call("getLengthAtParameter", &["fromParameter", "toParameter"], |o, a| CurveEvaluator3D::of(o)
            .get_length_at_parameter(a.at(0)?, a.at(1)?)
            .give()),
        call("getParameterAtLength", &["fromParameter", "length"], |o, a| CurveEvaluator3D::of(o)
            .get_parameter_at_length(a.at(0)?, a.at(1)?)
            .give()),
        call("getParameterAtPoint", &["point"], |o, a| CurveEvaluator3D::of(o)
            .get_parameter_at_point(&a.at(0)?)
            .give()),
        call("getParameterExtents", &[], |o, _| CurveEvaluator3D::of(o).get_parameter_extents().give()),
        call("getParametersAtPoints", &["points"], |o, a| CurveEvaluator3D::of(o)
            .get_parameters_at_points(&a.at::<Vec<Point3D>>(0)?)
            .give()),
        call("getPointAtParameter", &["parameter"], |o, a| CurveEvaluator3D::of(o)
            .get_point_at_parameter(a.at(0)?)
            .give()),
        call("getPointsAtParameters", &["parameters"], |o, a| CurveEvaluator3D::of(o)
            .get_points_at_parameters(&a.at::<Vec<f64>>(0)?)
            .give()),
        call("getSecondDerivative", &["parameter"], |o, a| CurveEvaluator3D::of(o)
            .get_second_derivative(a.at(0)?)
            .give()),
        call("getStrokes", &["fromParameter", "toParameter", "tolerance"], |o, a| CurveEvaluator3D::of(o)
            .get_strokes(a.at(0)?, a.at(1)?, a.at(2)?)
            .give()),
        call("getTangent", &["parameter"], |o, a| CurveEvaluator3D::of(o).get_tangent(a.at(0)?).give())
    ]
);

/// The parameters are those of our curves, not Fusion's own, which are not known: centimetres along a line, radians on a
/// circle and an ellipse, the knots of a spline. One beyond the ends of the edge is refused, as in Fusion.
impl CurveEvaluator3D {
    /// Where the edge has its start and its end corner. Both are the same place on a closed one.
    pub fn get_end_points(&self) -> Result<(bool, Point3D, Point3D)> {
        self.look(|edge, place| {
            let [start, end] = [edge.start_point(), edge.end_point()].map(|p| Point3D::from_mm(place.point(p)));
            Ok((true, start, end))
        })
    }

    /// The smallest and the largest parameter.
    pub fn get_parameter_extents(&self) -> Result<(bool, f64, f64)> {
        self.look(|edge, _| {
            let (first, last) = extents(edge);
            Ok((true, first, last))
        })
    }

    /// The place that belongs to a parameter of the curve.
    pub fn get_point_at_parameter(&self, parameter: f64) -> Result<(bool, Point3D)> {
        self.look(|edge, place| Ok((true, Point3D::from_mm(place.point(edge.curve.point(on_edge(edge, parameter)?))))))
    }

    /// The places that belong to these parameters of the curve.
    pub fn get_points_at_parameters(&self, parameters: &[f64]) -> Result<(bool, Vec<Point3D>)> {
        let points = parameters.iter().map(|&parameter| Ok(self.get_point_at_parameter(parameter)?.1));
        Ok((true, points.collect::<Result<_>>()?))
    }

    /// The parameter of the place on the edge that is nearest to the point.
    pub fn get_parameter_at_point(&self, point: &Point3D) -> Result<(bool, f64)> {
        let point = point.mm()?;
        self.look(|edge, place| {
            let (first, last) = extents(edge);
            let t = edge.nearest(design::inverse(place)?.point(point)) / unit(&edge.curve);
            Ok((true, t.clamp(first, last)))
        })
    }

    /// The parameters of the places on the curve that are nearest to these.
    pub fn get_parameters_at_points(&self, points: &[Point3D]) -> Result<(bool, Vec<f64>)> {
        let parameters = points.iter().map(|point| Ok(self.get_parameter_at_point(point)?.1));
        Ok((true, parameters.collect::<Result<_>>()?))
    }

    /// The direction in which the parameter grows, with length 1. The first part is false where the curve stands still.
    pub fn get_tangent(&self, parameter: f64) -> Result<(bool, Vector3D)> {
        self.look(|edge, place| {
            let along = edge.curve.tangent(on_edge(edge, parameter)?);
            Ok(answer(along.map(|along| place.vector(along))))
        })
    }

    /// How many centimetres the place moves per unit of the parameter.
    pub fn get_first_derivative(&self, parameter: f64) -> Result<(bool, Vector3D)> {
        self.look(|edge, place| {
            let [_, first, _] = edge.curve.derivatives(on_edge(edge, parameter)?);
            Ok((true, Vector3D::from_cm(place.vector(first) * unit(&edge.curve) / CM)))
        })
    }

    /// How the first derivative changes per unit of the parameter.
    pub fn get_second_derivative(&self, parameter: f64) -> Result<(bool, Vector3D)> {
        self.look(|edge, place| {
            let ([_, _, second], unit) = (edge.curve.derivatives(on_edge(edge, parameter)?), unit(&edge.curve));
            Ok((true, Vector3D::from_cm(place.vector(second) * unit * unit / CM)))
        })
    }

    /// The direction to the centre of the curve with length 1, and one through its radius in centimetres. Both are 0
    /// where the curve is straight. The first part is false where it stands still.
    pub fn get_curvature(&self, parameter: f64) -> Result<(bool, Vector3D, f64)> {
        self.look(|edge, place| {
            let [_, first, second] = edge.curve.derivatives(on_edge(edge, parameter)?);
            let Some(along) = first.unit() else { return Ok((false, Vector3D::from_cm(Vec3::ZERO), 0.0)) };
            let bent = (second - along * second.dot(along)) / first.dot(first);
            let inwards = place.vector(bent.unit().unwrap_or(Vec3::ZERO));
            Ok((true, Vector3D::from_cm(inwards), bent.length() * CM))
        })
    }

    /// Along the curve, in centimetres, never negative.
    pub fn get_length_at_parameter(&self, from_parameter: f64, to_parameter: f64) -> Result<(bool, f64)> {
        self.look(|edge, _| Ok((true, piece(edge, from_parameter, to_parameter)?.length() / CM)))
    }

    /// The parameter so many centimetres farther along the curve, or back for a negative length. The first part is
    /// false where the edge ends before that.
    pub fn get_parameter_at_length(&self, from_parameter: f64, length: f64) -> Result<(bool, f64)> {
        self.look(|edge, _| {
            let (from, unit) = (on_edge(edge, from_parameter)?, unit(&edge.curve));
            let (first, last) = extents(edge);
            let end = if length < 0.0 { first } else { last } * unit;
            let reach = |t: f64| Segment { curve: edge.curve.clone(), start: from, end: t }.length();
            let (whole, wanted) = (reach(end), length.abs() * CM);
            if (wanted - whole).abs() <= SAME {
                return Ok((true, end / unit));
            }
            let speed = |t: f64| edge.curve.derivatives(t)[1].length() * if t < from { -1.0 } else { 1.0 };
            let found = root(|t| (reach(t) - wanted, speed(t)), from.min(end), from.max(end));
            Ok(found.map_or((false, 0.0), |t| (true, (t / unit).clamp(first, last))))
        })
    }

    /// Points that follow the curve no further away than the tolerance, in centimetres. The first and the last one are
    /// the places at the two parameters. How many Fusion puts between them is not known.
    pub fn get_strokes(&self, from_parameter: f64, to_parameter: f64, tolerance: f64) -> Result<(bool, Vec<Point3D>)> {
        self.look(|edge, place| {
            let Segment { curve, start, end } = piece(edge, from_parameter, to_parameter)?;
            // The kernel lets a whole turn begin where it likes, but not a half one.
            let middle = 0.5 * (start + end);
            let half =
                |start: f64, end: f64| Segment { curve: curve.clone(), start, end }.facets(2.0 * tolerance * CM, &[]);
            let mut stops = half(start, middle)?;
            stops.pop();
            stops.extend(half(middle, end)?);
            Ok((true, stops.into_iter().map(|t| Point3D::from_mm(place.point(curve.point(t)))).collect()))
        })
    }

    /// Asks the edge, in the coordinates of its component, with the matrix from there to those of the asker.
    fn look<T>(&self, ask: impl FnOnce(&Segment, &Matrix) -> Result<T>) -> Result<T> {
        let Item::Edge(_, _, edge) = *self.item() else {
            return Err(self.strange());
        };
        let edge = pick(&self.shape()?.2.edges, edge as usize)?;
        self.app()?.read(|session| ask(&edge.curve, &session.path_matrix(self.through())?))
    }
}

/// How many millimetres or radians one unit of the parameter is.
fn unit(curve: &Curve) -> f64 {
    if let Curve::Line { .. } = curve { CM } else { 1.0 }
}

/// The smallest and the largest parameter of an edge as Fusion's functions count it.
fn extents(edge: &Segment) -> (f64, f64) {
    let unit = unit(&edge.curve);
    (edge.start.min(edge.end) / unit, edge.start.max(edge.end) / unit)
}

/// The parameter of the kernel's curve. Refused beyond the ends, even by the last digit.
fn on_edge(edge: &Segment, parameter: f64) -> Result<f64> {
    let (first, last) = extents(edge);
    if !(first..=last).contains(&parameter) {
        return Err(Error::argument("invalid argument parameter: it lies beyond the end of the edge"));
    }
    Ok((parameter * unit(&edge.curve)).clamp(edge.start.min(edge.end), edge.start.max(edge.end)))
}

fn piece(edge: &Segment, from: f64, to: f64) -> Result<Segment> {
    Ok(Segment { curve: edge.curve.clone(), start: on_edge(edge, from)?, end: on_edge(edge, to)? })
}

class!(
    /// Points and normals of a face. The first part of an answer says whether there was one.
    SurfaceEvaluator: Base, SURFACE_EVALUATOR
);

pub static SURFACE_EVALUATOR: Class = table!(
    core,
    "SurfaceEvaluator",
    Some(&BASE),
    &[
        get("area", |o| SurfaceEvaluator::of(o).area().give()),
        call("getNormalAtParameter", &["parameter"], |o, a| SurfaceEvaluator::of(o)
            .get_normal_at_parameter(&a.at(0)?)
            .give()),
        call("getNormalAtPoint", &["point"], |o, a| SurfaceEvaluator::of(o).get_normal_at_point(&a.at(0)?).give()),
        call("getPointAtParameter", &["parameter"], |o, a| SurfaceEvaluator::of(o)
            .get_point_at_parameter(&a.at(0)?)
            .give()),
        call("isParameterOnFace", &["parameter"], |o, a| SurfaceEvaluator::of(o)
            .is_parameter_on_face(&a.at(0)?)
            .give()),
        call("parametricRange", &[], |o, _| SurfaceEvaluator::of(o).parametric_range().give())
    ]
);

/// The parameters are those of our surfaces, not Fusion's own, which are not known: only what one function of an
/// evaluator says about parameters can be given to another. Lengths among them are in centimetres.
impl SurfaceEvaluator {
    /// Its area in cm².
    pub fn area(&self) -> Result<f64> {
        BRepFace::of(self).area()
    }

    /// Out of the body, at the place of the surface that is nearest to the point. The point may lie beside the face.
    /// The first part is false where there is no normal: in the tip of a cone.
    pub fn get_normal_at_point(&self, point: &Point3D) -> Result<(bool, Vector3D)> {
        let point = point.mm()?;
        self.look(|patch, place| {
            let normal = patch.normal_at(design::inverse(place)?.point(point));
            Ok(answer(normal.map(|normal| place.vector(normal))))
        })
    }

    /// Out of the body. As above, the first part is false where there is no normal.
    pub fn get_normal_at_parameter(&self, parameter: &Point2D) -> Result<(bool, Vector3D)> {
        let parameter = parameter.cm()?;
        self.look(|patch, place| {
            let (u, v) = in_mm(patch.surface(), parameter);
            patch.point(u, v).ok_or_else(beyond)?;
            Ok(answer(patch.normal(u, v).map(|normal| place.vector(normal))))
        })
    }

    /// The place on the surface, on the face or beside it. Refused where the surface has ended.
    pub fn get_point_at_parameter(&self, parameter: &Point2D) -> Result<(bool, Point3D)> {
        let parameter = parameter.cm()?;
        self.look(|patch, place| {
            let (u, v) = in_mm(patch.surface(), parameter);
            Ok((true, Point3D::from_mm(place.point(patch.point(u, v).ok_or_else(beyond)?))))
        })
    }

    /// The border belongs to the face.
    pub fn is_parameter_on_face(&self, parameter: &Point2D) -> Result<bool> {
        let parameter = parameter.cm()?;
        self.look(|patch, _| {
            let (u, v) = in_mm(patch.surface(), parameter);
            Ok(patch.has(u, v))
        })
    }

    /// The smallest box around the face in both parameters. Designs have met in Fusion that this function gives the box
    /// alone, without a first part that says whether there is one.
    pub fn parametric_range(&self) -> Result<BoundingBox2D> {
        let (low, high) = self.look(|patch, _| {
            let ([(low_u, high_u), (low_v, high_v)], [u, v]) = (patch.range()?, units(patch.surface()));
            Ok((Point2D::create(low_u / u, low_v / v)?, Point2D::create(high_u / u, high_v / v)?))
        })?;
        let range = BoundingBox2D::of(&Base::free::<BoundingBox2D>(Item::no_fields()));
        range.set_min_point(&low)?;
        range.set_max_point(&high)?;
        Ok(range)
    }

    /// Asks the face, in the coordinates of its component, with the matrix from there to those of the asker.
    fn look<T>(&self, ask: impl FnOnce(&Patch, &Matrix) -> Result<T>) -> Result<T> {
        let Item::Face(_, _, index) = *self.item() else {
            return Err(self.strange());
        };
        let (id, _, topology) = self.shape()?;
        self.app()?.read(|session| {
            let patch = Patch::new(&session.shapes, &session.body(id)?.shape.mesh, &topology, index as usize)?;
            ask(&patch, &self.outwards(session)?)
        })
    }
}

/// How many millimetres or radians one unit of u and of v is.
fn units(surface: &geom::Surface) -> [f64; 2] {
    match surface {
        geom::Surface::Plane { .. } => [CM, CM],
        geom::Surface::Cylinder { .. } | geom::Surface::Cone { .. } => [1.0, CM],
        geom::Surface::Sphere { .. } | geom::Surface::Torus { .. } | geom::Surface::Spline(_) => [1.0, 1.0],
    }
}

fn in_mm(surface: &geom::Surface, parameter: Vec3) -> (f64, f64) {
    let [u, v] = units(surface);
    (parameter.x * u, parameter.y * v)
}

fn answer(normal: Option<Vec3>) -> (bool, Vector3D) {
    (normal.is_some(), Vector3D::from_cm(normal.unwrap_or(Vec3::ZERO)))
}

fn beyond() -> Error {
    Error::refused("the parameter lies beyond the end of the surface")
}
