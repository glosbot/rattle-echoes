// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::{class, numbers};
use crate::curve::size;
use crate::geometry::CM;
use crate::table::table;
use crate::table::{Class, call_class, get, number};
use crate::{BASE, Base, Error, Give, Item, Object, Point3D, Result, Take, Value, Vector3D};
use geom::{Frame, SplineSurface};
use std::rc::Rc;
use std::sync::Arc;

/// How far the ends of a closed surface may be apart, in millimetres: only rounding, far below what can be made.
const CLOSED: f64 = 1e-9;

numbers!(
    SurfaceTypes, SURFACE_TYPES, core {
        PlaneSurfaceType = 0,
        CylinderSurfaceType = 1,
        ConeSurfaceType = 2,
        SphereSurfaceType = 3,
        TorusSurfaceType = 4,
        EllipticalCylinderSurfaceType = 5,
        EllipticalConeSurfaceType = 6,
        NurbsSurfaceType = 7,
    }
);

class!(
    /// The exact surface under a face, without its borders.
    Surface: Base, SURFACE
);

pub static SURFACE: Class =
    table!(core, "Surface", Some(&BASE), &[get("surfaceType", |o| Surface::of(o).surface_type().give())]);

impl Surface {
    /// The object of the class that belongs to the kind of the surface.
    pub(crate) fn from_kernel(surface: &geom::Surface) -> Surface {
        let item = Item::Surface(Rc::new(surface.clone()));
        let base = match surface {
            geom::Surface::Plane { .. } => Base::free::<Plane>(item),
            geom::Surface::Cylinder { .. } => Base::free::<Cylinder>(item),
            geom::Surface::Cone { .. } => Base::free::<Cone>(item),
            geom::Surface::Sphere { .. } => Base::free::<Sphere>(item),
            geom::Surface::Torus { .. } => Base::free::<Torus>(item),
            geom::Surface::Spline(_) => Base::free::<NurbsSurface>(item),
        };
        Surface::wrap(base)
    }

    pub(crate) fn exact(&self) -> Result<&geom::Surface> {
        match self.item() {
            Item::Surface(surface) => Ok(surface),
            _ => Err(self.strange()),
        }
    }

    /// Which kind of surface it is.
    pub fn surface_type(&self) -> Result<SurfaceTypes> {
        Ok(match self.exact()? {
            geom::Surface::Plane { .. } => SurfaceTypes::PlaneSurfaceType,
            geom::Surface::Cylinder { .. } => SurfaceTypes::CylinderSurfaceType,
            geom::Surface::Cone { .. } => SurfaceTypes::ConeSurfaceType,
            geom::Surface::Sphere { .. } => SurfaceTypes::SphereSurfaceType,
            geom::Surface::Torus { .. } => SurfaceTypes::TorusSurfaceType,
            geom::Surface::Spline(_) => SurfaceTypes::NurbsSurfaceType,
        })
    }
}

class!(Plane: Surface, PLANE);

pub static PLANE: Class = table!(
    core,
    "Plane",
    Some(&SURFACE),
    &[
        call_class("create", &["origin", "normal"], |_, _, a| Plane::create(&a.at(0)?, &a.at(1)?).give()),
        get("normal", |o| Plane::of(o).normal().give()),
        get("origin", |o| Plane::of(o).origin().give()),
        get("uDirection", |o| Plane::of(o).u_direction().give()),
        get("vDirection", |o| Plane::of(o).v_direction().give())
    ],
);

impl Plane {
    /// The place from which its coordinates count.
    pub fn origin(&self) -> Result<Point3D> {
        match self.exact()? {
            geom::Surface::Plane { frame } => Ok(Point3D::from_mm(frame.origin)),
            _ => Err(self.strange()),
        }
    }

    /// The direction that stands straight on it.
    pub fn normal(&self) -> Result<Vector3D> {
        match self.exact()? {
            geom::Surface::Plane { frame } => Ok(Vector3D::from_cm(frame.z)),
            _ => Err(self.strange()),
        }
    }
}

class!(Cylinder: Surface, CYLINDER);

pub static CYLINDER: Class = table!(
    core,
    "Cylinder",
    Some(&SURFACE),
    &[
        call_class("create", &["origin", "axis", "radius"], |_, _, a| {
            Cylinder::create(&a.at(0)?, &a.at(1)?, a.at(2)?).give()
        }),
        get("origin", |o| Cylinder::of(o).origin().give()),
        get("radius", |o| Cylinder::of(o).radius().give())
    ]
);

impl Cylinder {
    /// The radius is in centimetres. The cylinder has no ends, and its outside is the side away from the axis.
    pub fn create(origin: &Point3D, axis: &Vector3D, radius: f64) -> Result<Cylinder> {
        let refused = |text: &str| Error::refused(format!("Cylinder.create: {text}"));
        let frame = Frame::around(origin.mm()?, axis.cm()?).ok_or_else(|| refused("the axis has no direction"))?;
        let radius = size(radius).ok_or_else(|| refused("a radius is more than 0"))?;
        Ok(Cylinder::of(Surface::from_kernel(&geom::Surface::Cylinder { frame, radius }).base()))
    }

    /// Its radius in centimetres.
    pub fn radius(&self) -> Result<f64> {
        match self.exact()? {
            geom::Surface::Cylinder { radius, .. } => Ok(radius / CM),
            _ => Err(self.strange()),
        }
    }
}

class!(Cone: Surface, CONE);

pub static CONE: Class = table!(core, "Cone", Some(&SURFACE), &[get("origin", |o| Cone::of(o).origin().give())]);

class!(Sphere: Surface, SPHERE);

pub static SPHERE: Class = table!(core, "Sphere", Some(&SURFACE), &[get("origin", |o| Sphere::of(o).origin().give())]);

class!(Torus: Surface, TORUS);

pub static TORUS: Class = table!(core, "Torus", Some(&SURFACE), &[get("origin", |o| Torus::of(o).origin().give())]);

class!(EllipticalCylinder: Surface, ELLIPTICAL_CYLINDER);

pub static ELLIPTICAL_CYLINDER: Class =
    table!(core, "EllipticalCylinder", Some(&SURFACE), &[get("origin", |o| EllipticalCylinder::of(o).origin().give())]);

class!(EllipticalCone: Surface, ELLIPTICAL_CONE);

pub static ELLIPTICAL_CONE: Class =
    table!(core, "EllipticalCone", Some(&SURFACE), &[get("origin", |o| EllipticalCone::of(o).origin().give())]);

numbers!(
    /// How a spline surface runs in one of its two directions.
    NurbsSurfaceProperties, NURBS_SURFACE_PROPERTIES, core {
        OpenNurbsSurface = 1,
        ClosedNurbsSurface = 2,
        PeriodicNurbsSurface = 4,
        RationalNurbsSurface = 8,
    }
);

class!(NurbsSurface: Surface, NURBS_SURFACE);

pub static NURBS_SURFACE: Class = table!(
    core,
    "NurbsSurface",
    Some(&SURFACE),
    &[call_class(
        "create",
        &[
            "degreeU",
            "degreeV",
            "controlPointCountU",
            "controlPointCountV",
            "controlPoints",
            "knotsU",
            "knotsV",
            "weights",
            "propertiesU",
            "propertiesV"
        ],
        |_, _, a| NurbsSurface::create(
            a.at(0)?,
            a.at(1)?,
            a.at(2)?,
            a.at(3)?,
            &a.at::<Vec<Point3D>>(4)?,
            &a.at::<Vec<f64>>(5)?,
            &a.at::<Vec<f64>>(6)?,
            &a.at::<Vec<f64>>(7)?,
            a.at(8)?,
            a.at(9)?,
        )
        .give()
    )],
);

impl NurbsSurface {
    /// The surface with these control points, in centimetres. The point with number i along u and j along v is
    /// `control_points[i * control_point_count_v + j]`. A knot is there as often as it counts, so each direction has as
    /// many knots as points, and its degree and one more. Periodic surfaces and weights are missing: `weights` is empty.
    ///
    /// Fusion's definition files say how long the list of points is and not how it is ordered: this order is assumed.
    #[allow(clippy::too_many_arguments)] // the order and the names are those of Fusion
    pub fn create(
        degree_u: i64,
        degree_v: i64,
        control_point_count_u: i64,
        control_point_count_v: i64,
        control_points: &[Point3D],
        knots_u: &[f64],
        knots_v: &[f64],
        weights: &[f64],
        properties_u: NurbsSurfaceProperties,
        properties_v: NurbsSurfaceProperties,
    ) -> Result<NurbsSurface> {
        let is = |kind| [properties_u == kind, properties_v == kind];
        if is(NurbsSurfaceProperties::PeriodicNurbsSurface).contains(&true) {
            return Err(Error::missing("NurbsSurface.create for a periodic surface", "fusion"));
        }
        if !weights.is_empty() || is(NurbsSurfaceProperties::RationalNurbsSurface).contains(&true) {
            return Err(Error::missing("NurbsSurface.create with weights", "fusion"));
        }
        let surface = SplineSurface {
            degree_u: degree(degree_u),
            degree_v: degree(degree_v),
            knots_u: knots_u.to_vec(),
            knots_v: knots_v.to_vec(),
            points: control_points.iter().map(|point| point.mm()).collect::<Result<_>>()?,
            weights: Vec::new(),
        };
        let refused = |text: &str| Error::refused(format!("NurbsSurface.create: {text}"));
        surface.check().map_err(refused)?;
        let (rows, row) = (surface.count_u(), surface.count_v());
        if [rows, row].map(|count| i64::try_from(count).ok())
            != [control_point_count_u, control_point_count_v].map(Some)
        {
            return Err(refused("the number of knots does not fit the number of points"));
        }
        let meet = |a: usize, b: usize| (surface.points[a] - surface.points[b]).length() <= CLOSED;
        let closed =
            [(0..row).all(|j| meet(j, (rows - 1) * row + j)), (0..rows).all(|i| meet(i * row, i * row + row - 1))];
        let said = is(NurbsSurfaceProperties::ClosedNurbsSurface);
        if said.iter().zip(closed).any(|(said, closed)| *said && !closed) {
            return Err(refused("a surface that is said to be closed does not end where it begins"));
        }
        let item = Item::Surface(Rc::new(geom::Surface::Spline(Arc::new(surface))));
        Ok(NurbsSurface::wrap(Base::free::<NurbsSurface>(item)))
    }
}

/// The kernel refuses 0, and with it all that is no degree.
pub(crate) fn degree(number: i64) -> usize {
    u8::try_from(number).map_or(0, usize::from)
}
