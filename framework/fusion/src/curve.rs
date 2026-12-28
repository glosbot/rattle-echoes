// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::{class, numbers};
use crate::geometry::CM;
use crate::table::table;
use crate::table::{Class, call_class, get, number};
use crate::{BASE, Base, Error, Give, Item, Object, Point3D, Result, Take, Value, Vector3D};
use geom::{Curve, Frame, Segment, Spline};
use std::f64::consts::TAU;
use std::rc::Rc;
use std::sync::Arc;

numbers!(
    Curve3DTypes, CURVE_3D_TYPES, core {
        Line3DCurveType = 0,
        Arc3DCurveType = 1,
        Circle3DCurveType = 2,
        Ellipse3DCurveType = 3,
        EllipticalArc3DCurveType = 4,
        InfiniteLine3DCurveType = 5,
        NurbsCurve3DCurveType = 6,
        Polyline3DCurveType = 7,
    }
);

class!(
    /// A curve in space, exact.
    Curve3D: Base, CURVE_3D
);

pub static CURVE_3D: Class =
    table!(core, "Curve3D", Some(&BASE), &[get("curveType", |o| Curve3D::of(o).curve_type().give())]);

/// The largest cosine between two directions that count as perpendicular: far above rounding, and at a radius of 1 m
/// still less than the 0.002 mm of the kernel.
const UPRIGHT: f64 = 1e-6;

/// A radius in millimetres. `None` if there is no such radius.
pub(crate) fn size(radius: f64) -> Option<f64> {
    (radius > 0.0 && radius.is_finite()).then_some(radius * CM)
}

/// Whether a piece of a circle or an ellipse goes all the way around.
pub(crate) fn is_whole(segment: &Segment) -> bool {
    (segment.end - segment.start).abs() > TAU - 1e-9
}

impl Curve3D {
    /// The object of the class that belongs to the kind of the curve.
    pub(crate) fn from_kernel(segment: &Segment) -> Curve3D {
        let whole = is_whole(segment);
        let item = Item::Curve(Rc::new(segment.clone()));
        Curve3D::of(&match &segment.curve {
            Curve::Line { .. } => Base::free::<Line3D>(item),
            Curve::Circle { .. } if whole => Base::free::<Circle3D>(item),
            Curve::Circle { .. } => Base::free::<Arc3D>(item),
            Curve::Ellipse { .. } if whole => Base::free::<Ellipse3D>(item),
            Curve::Ellipse { .. } => Base::free::<EllipticalArc3D>(item),
            Curve::Spline(_) => Base::free::<NurbsCurve3D>(item),
        })
    }

    pub(crate) fn segment(&self) -> Result<&Segment> {
        match self.0.item() {
            Item::Curve(segment) => Ok(segment),
            _ => Err(self.strange()),
        }
    }

    /// The frame and the (major) radius of a circle or an ellipse, in millimetres.
    fn round(&self) -> Result<(Frame, f64)> {
        match self.segment()?.curve {
            Curve::Circle { frame, radius } => Ok((frame, radius)),
            Curve::Ellipse { frame, major, .. } => Ok((frame, major)),
            _ => Err(self.strange()),
        }
    }

    /// Which kind of curve it is.
    pub fn curve_type(&self) -> Result<Curve3DTypes> {
        let class = self.0.class();
        let kinds = [
            (&LINE_3D, Curve3DTypes::Line3DCurveType),
            (&ARC_3D, Curve3DTypes::Arc3DCurveType),
            (&CIRCLE_3D, Curve3DTypes::Circle3DCurveType),
            (&ELLIPSE_3D, Curve3DTypes::Ellipse3DCurveType),
            (&ELLIPTICAL_ARC_3D, Curve3DTypes::EllipticalArc3DCurveType),
            (&NURBS_CURVE_3D, Curve3DTypes::NurbsCurve3DCurveType),
        ];
        let found = kinds.iter().find(|(kind, _)| *kind == class);
        found.map(|(_, number)| *number).ok_or_else(|| self.strange())
    }
}

class!(Line3D: Curve3D, LINE_3D);

pub static LINE_3D: Class = table!(
    core,
    "Line3D",
    Some(&CURVE_3D),
    &[
        call_class("create", &["startPoint", "endPoint"], |_, _, a| Line3D::create(&a.at(0)?, &a.at(1)?).give()),
        get("endPoint", |o| Line3D::of(o).end_point().give()),
        get("startPoint", |o| Line3D::of(o).start_point().give())
    ],
);

impl Line3D {
    /// Where it begins.
    pub fn start_point(&self) -> Result<Point3D> {
        Ok(Point3D::from_mm(self.segment()?.start_point()))
    }

    /// Where it ends.
    pub fn end_point(&self) -> Result<Point3D> {
        Ok(Point3D::from_mm(self.segment()?.end_point()))
    }
}

class!(Arc3D: Curve3D, ARC_3D);

pub static ARC_3D: Class = table!(
    core,
    "Arc3D",
    Some(&CURVE_3D),
    &[
        call_class(
            "createByCenter",
            &["center", "normal", "referenceVector", "radius", "startAngle", "endAngle"],
            |_, _, a| { Arc3D::create_by_center(&a.at(0)?, &a.at(1)?, &a.at(2)?, a.at(3)?, a.at(4)?, a.at(5)?).give() }
        ),
        get("center", |o| Arc3D::of(o).center().give()),
        get("endAngle", |o| Arc3D::of(o).end_angle().give()),
        get("endPoint", |o| Arc3D::of(o).end_point().give()),
        get("normal", |o| Arc3D::of(o).normal().give()),
        get("radius", |o| Arc3D::of(o).radius().give()),
        get("referenceVector", |o| Arc3D::of(o).reference_vector().give()),
        get("startAngle", |o| Arc3D::of(o).start_angle().give()),
        get("startPoint", |o| Arc3D::of(o).start_point().give()),
    ],
);

/// An arc goes from its start to its end by the right hand around its normal. An arc of a sketch or an edge that runs the
/// other way has the opposite normal here, so its end angle is above its start angle too. Which of its possible
/// reference vectors Fusion gives is not known: use the angles only together with the vector.
impl Arc3D {
    /// The angles are in radians and count from the reference vector, by the right hand around the normal; the radius is
    /// in centimetres. The arc is refused when the vector does not stand upright on the normal, and when the end angle
    /// is not above the start angle by less than a whole turn: what Fusion makes of those is not known.
    pub fn create_by_center(
        center: &Point3D,
        normal: &Vector3D,
        reference_vector: &Vector3D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
    ) -> Result<Arc3D> {
        let refused = |text: &str| Error::refused(format!("Arc3D.createByCenter: {text}"));
        let (z, x) = (normal.cm()?, reference_vector.cm()?);
        let frame = Frame::new(center.mm()?, z, x).ok_or_else(|| refused("the two vectors give no plane"))?;
        if (z.dot(x) / (z.length() * x.length())).abs() > UPRIGHT {
            return Err(refused("the reference vector is not perpendicular to the normal"));
        }
        let segment = Segment {
            curve: Curve::Circle { frame, radius: size(radius).ok_or_else(|| refused("a radius is more than 0"))? },
            start: start_angle,
            end: end_angle,
        };
        if !(end_angle > start_angle && start_angle.is_finite() && !is_whole(&segment)) {
            return Err(refused("the end angle is not above the start angle by less than a whole turn"));
        }
        Ok(Arc3D::of(Curve3D::from_kernel(&segment).base()))
    }

    /// Of length 1.
    pub fn normal(&self) -> Result<Vector3D> {
        Ok(Vector3D::from_cm(self.round()?.0.z * self.way()?))
    }

    /// From here the angles are measured. Of length 1, in the plane of the arc.
    pub fn reference_vector(&self) -> Result<Vector3D> {
        Ok(Vector3D::from_cm(self.round()?.0.x))
    }

    /// In radians.
    pub fn start_angle(&self) -> Result<f64> {
        Ok(self.segment()?.start * self.way()?)
    }

    /// In radians. It is less than a whole turn above the start angle.
    pub fn end_angle(&self) -> Result<f64> {
        Ok(self.segment()?.end * self.way()?)
    }

    /// -1 for an arc that runs against the direction of its circle.
    fn way(&self) -> Result<f64> {
        let segment = self.segment()?;
        Ok(if segment.end < segment.start { -1.0 } else { 1.0 })
    }

    /// Its middle.
    pub fn center(&self) -> Result<Point3D> {
        Ok(Point3D::from_mm(self.round()?.0.origin))
    }

    /// Its radius in centimetres.
    pub fn radius(&self) -> Result<f64> {
        Ok(self.round()?.1 / CM)
    }

    /// Where it begins.
    pub fn start_point(&self) -> Result<Point3D> {
        Ok(Point3D::from_mm(self.segment()?.start_point()))
    }

    /// Where it ends.
    pub fn end_point(&self) -> Result<Point3D> {
        Ok(Point3D::from_mm(self.segment()?.end_point()))
    }
}

class!(Circle3D: Curve3D, CIRCLE_3D);

pub static CIRCLE_3D: Class = table!(
    core,
    "Circle3D",
    Some(&CURVE_3D),
    &[
        call_class("createByCenter", &["center", "normal", "radius"], |_, _, a| {
            Circle3D::create_by_center(&a.at(0)?, &a.at(1)?, a.at(2)?).give()
        }),
        get("center", |o| Circle3D::of(o).center().give()),
        get("normal", |o| Circle3D::of(o).normal().give()),
        get("radius", |o| Circle3D::of(o).radius().give()),
    ],
);

impl Circle3D {
    /// The radius is in centimetres. The circle runs by the right hand around the normal. Where it begins is ours; as the
    /// edge of a body it begins at the vertex of the edge.
    pub fn create_by_center(center: &Point3D, normal: &Vector3D, radius: f64) -> Result<Circle3D> {
        let refused = |text: &str| Error::refused(format!("Circle3D.createByCenter: {text}"));
        let frame = Frame::around(center.mm()?, normal.cm()?).ok_or_else(|| refused("the normal has no direction"))?;
        let radius = size(radius).ok_or_else(|| refused("a radius is more than 0"))?;
        let segment = Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU };
        Ok(Circle3D::of(Curve3D::from_kernel(&segment).base()))
    }

    /// Of length 1. Which of the two directions Fusion gives for the edge of a body is not known.
    pub fn normal(&self) -> Result<Vector3D> {
        Ok(Vector3D::from_cm(self.round()?.0.z))
    }

    /// Its middle.
    pub fn center(&self) -> Result<Point3D> {
        Ok(Point3D::from_mm(self.round()?.0.origin))
    }

    /// Its radius in centimetres.
    pub fn radius(&self) -> Result<f64> {
        Ok(self.round()?.1 / CM)
    }
}

class!(Ellipse3D: Curve3D, ELLIPSE_3D);

pub static ELLIPSE_3D: Class = table!(
    core,
    "Ellipse3D",
    Some(&CURVE_3D),
    &[
        get("center", |o| Ellipse3D::of(o).center().give()),
        get("majorAxis", |o| Ellipse3D::of(o).major_axis().give()),
        get("majorRadius", |o| Ellipse3D::of(o).major_radius().give()),
        get("minorRadius", |o| Ellipse3D::of(o).minor_radius().give()),
    ],
);

impl Ellipse3D {
    /// Its middle.
    pub fn center(&self) -> Result<Point3D> {
        Ok(Point3D::from_mm(self.round()?.0.origin))
    }

    /// Of length 1. Which end of the axis Fusion points to is not known.
    pub fn major_axis(&self) -> Result<Vector3D> {
        Ok(Vector3D::from_cm(self.round()?.0.x))
    }

    /// Half of its longest width, in centimetres.
    pub fn major_radius(&self) -> Result<f64> {
        Ok(self.round()?.1 / CM)
    }

    /// Half of its shortest width, in centimetres.
    pub fn minor_radius(&self) -> Result<f64> {
        match self.segment()?.curve {
            Curve::Ellipse { minor, .. } => Ok(minor / CM),
            _ => Err(self.strange()),
        }
    }
}

class!(EllipticalArc3D: Curve3D, ELLIPTICAL_ARC_3D);

pub static ELLIPTICAL_ARC_3D: Class =
    table!(core, "EllipticalArc3D", Some(&CURVE_3D), &[get("center", |o| EllipticalArc3D::of(o).center().give())]);

impl EllipticalArc3D {
    /// Its middle.
    pub fn center(&self) -> Result<Point3D> {
        Ok(Point3D::from_mm(self.round()?.0.origin))
    }
}

class!(NurbsCurve3D: Curve3D, NURBS_CURVE_3D);

pub static NURBS_CURVE_3D: Class = table!(
    core,
    "NurbsCurve3D",
    Some(&CURVE_3D),
    &[call_class("createNonRational", &["controlPoints", "degree", "knots", "isPeriodic"], |_, _, a| {
        NurbsCurve3D::create_non_rational(&a.at::<Vec<Point3D>>(0)?, a.at(1)?, &a.at::<Vec<f64>>(2)?, a.at(3)?).give()
    })],
);

impl NurbsCurve3D {
    /// The curve with these control points, in centimetres. A knot is there as often as it counts, so there are as many
    /// knots as points, and the degree and one more. A periodic curve is missing. One that only ends where it begins is
    /// not periodic.
    pub fn create_non_rational(
        control_points: &[Point3D],
        degree: i64,
        knots: &[f64],
        is_periodic: bool,
    ) -> Result<NurbsCurve3D> {
        if is_periodic {
            return Err(Error::missing("NurbsCurve3D.createNonRational for a periodic curve", "fusion"));
        }
        let spline = Spline {
            degree: crate::surface::degree(degree),
            knots: knots.to_vec(),
            points: control_points.iter().map(|point| point.mm()).collect::<Result<_>>()?,
            weights: Vec::new(),
        };
        spline.check().map_err(|text| Error::refused(format!("NurbsCurve3D.createNonRational: {text}")))?;
        let (start, end) = spline.domain();
        let item = Item::Curve(Rc::new(Segment { curve: Curve::Spline(Arc::new(spline)), start, end }));
        Ok(NurbsCurve3D::wrap(Base::free::<NurbsCurve3D>(item)))
    }
}
