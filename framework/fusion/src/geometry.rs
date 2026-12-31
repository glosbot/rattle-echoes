// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::table::table;
use crate::table::{Class, call, call_class, get, get_set};
use crate::{BASE, Base, Error, Give, Item, Object, Result};
use body::measure::Bounds;
use feature::Axis;
use num::{Matrix, Vec3};
use std::cell::Cell;
use std::rc::Rc;

/// Millimetres in one centimetre: Fusion counts in centimetres, the crates below in millimetres.
pub(crate) const CM: f64 = 10.0;

/// A place in centimetres. Divided, as designs do it: 14 mm are 1.4 cm, but 14 * 0.1 is a little more, and
/// a design that asks for all edges nearer than 1.4 cm then finds others.
pub(crate) fn to_cm(p: Vec3) -> Vec3 {
    Vec3::new(p.x / CM, p.y / CM, p.z / CM)
}

/// A place in millimetres to eight digits after the point. The box of a spline is known to nine.
fn even(p: Vec3) -> Vec3 {
    const STEPS: f64 = 1e8; // in a millimetre
    let round = |x: f64| {
        let even = (x * STEPS).round_ties_even() / STEPS + 0.0; // never -0
        if even.is_finite() { even } else { x }
    };
    Vec3::new(round(p.x), round(p.y), round(p.z))
}

class!(Point2D: Base, POINT_2D);

pub static POINT_2D: Class = table!(
    core,
    "Point2D",
    Some(&BASE),
    &[
        call_class("create", &["x?", "y?"], |_, _, a| Point2D::create(a.or(0, 0.0)?, a.or(1, 0.0)?).give()),
        get("x", |o| Point2D::of(o).x().give()),
        get("y", |o| Point2D::of(o).y().give()),
    ],
);

impl Point2D {
    /// A place in a plane, in centimetres.
    pub fn create(x: f64, y: f64) -> Result<Point2D> {
        Ok(Point2D::of(&Base::free::<Point2D>(Item::point(Vec3::new(x, y, 0.0)))))
    }

    /// The coordinate x in centimetres.
    pub fn x(&self) -> Result<f64> {
        Ok(self.cm()?.x)
    }

    /// The coordinate y in centimetres.
    pub fn y(&self) -> Result<f64> {
        Ok(self.cm()?.y)
    }
}

class!(
    /// Moves, turns or scales things. Changing it changes every copy, as in Python.
    Matrix3D: Base, MATRIX_3D
);

pub static MATRIX_3D: Class = table!(
    core,
    "Matrix3D",
    Some(&BASE),
    &[
        call("asArray", &[], |o, _| Matrix3D::of(o).as_array().give()),
        call("copy", &[], |o, _| Matrix3D::of(o).copy().give()),
        call_class("create", &[], |_, _, _| Matrix3D::create().give()),
        call("getCell", &["row", "column"], |o, a| Matrix3D::of(o).get_cell(a.at(0)?, a.at(1)?).give()),
        call("isEqualTo", &["matrix"], |o, a| Matrix3D::of(o).is_equal_to(&a.at(0)?).give()),
        call("setToRotation", &["angle", "axis", "origin"], |o, a| {
            Matrix3D::of(o).set_to_rotation(a.at(0)?, &a.at(1)?, &a.at(2)?).give()
        }),
        call("setWithArray", &["cells"], |o, a| Matrix3D::of(o).set_with_array(&a.at::<Vec<f64>>(0)?).give()),
        call("setWithCoordinateSystem", &["origin", "xAxis", "yAxis", "zAxis"], |o, a| {
            Matrix3D::of(o).set_with_coordinate_system(&a.at(0)?, &a.at(1)?, &a.at(2)?, &a.at(3)?).give()
        }),
        get_set(
            "translation",
            |o| Matrix3D::of(o).translation().give(),
            |o, a| Matrix3D::of(o).set_translation(&a.at(0)?),
        )
    ],
);

impl Matrix3D {
    pub(crate) fn from_cm(matrix: Matrix) -> Matrix3D {
        Matrix3D::of(&Base::free::<Matrix3D>(Item::Matrix(Rc::new(Cell::new(matrix)))))
    }

    pub(crate) fn from_mm(matrix: Matrix) -> Matrix3D {
        Matrix3D::from_cm(Matrix { origin: to_cm(matrix.origin), ..matrix })
    }

    pub(crate) fn matrix_mm(&self) -> Result<Matrix> {
        let matrix = self.matrix()?;
        Ok(Matrix { origin: matrix.origin * CM, ..matrix })
    }

    /// In centimetres.
    pub(crate) fn matrix(&self) -> Result<Matrix> {
        match self.0.item() {
            Item::Matrix(matrix) => Ok(matrix.get()),
            _ => Err(self.strange()),
        }
    }

    pub(crate) fn set_matrix(&self, matrix: Matrix) -> Result<()> {
        match self.0.item() {
            Item::Matrix(old) => {
                old.set(matrix);
                Ok(())
            }
            _ => Err(self.strange()),
        }
    }

    /// One that moves nothing.
    pub fn create() -> Result<Matrix3D> {
        Ok(Matrix3D::from_cm(Matrix::IDENTITY))
    }

    /// Its 16 numbers row by row. The move stands in the numbers 3, 7 and 11.
    pub fn as_array(&self) -> Result<Vec<f64>> {
        let Matrix { x, y, z, origin: o } = self.matrix()?;
        Ok(vec![x.x, y.x, z.x, o.x, x.y, y.y, z.y, o.y, x.z, y.z, z.z, o.z, 0.0, 0.0, 0.0, 1.0])
    }

    /// The move, the last column.
    pub fn translation(&self) -> Result<Vector3D> {
        Ok(Vector3D::from_cm(self.matrix()?.origin))
    }

    /// Sets how far it moves things, without turning them.
    pub fn set_translation(&self, translation: &Vector3D) -> Result<()> {
        self.set_matrix(Matrix { origin: translation.cm()?, ..self.matrix()? })
    }

    /// Turns around an axis through a point, right-handed. What the matrix did before is forgotten.
    pub fn set_to_rotation(&self, angle: f64, axis: &Vector3D, origin: &Point3D) -> Result<bool> {
        let Some(direction) = axis.cm()?.unit() else {
            return Err(Error::refused("the axis of a rotation has no direction"));
        };
        self.set_matrix(feature::turn(&Axis { origin: origin.cm()?, direction }, angle)?)?;
        Ok(true)
    }

    /// Brings the origin and the axes of the world to these.
    pub fn set_with_coordinate_system(
        &self,
        origin: &Point3D,
        x_axis: &Vector3D,
        y_axis: &Vector3D,
        z_axis: &Vector3D,
    ) -> Result<bool> {
        self.set_matrix(Matrix { x: x_axis.cm()?, y: y_axis.cm()?, z: z_axis.cm()?, origin: origin.cm()? })?;
        Ok(true)
    }
}

class!(
    /// A direction with a length.
    Vector3D: Base, VECTOR_3D
);

pub static VECTOR_3D: Class = table!(
    core,
    "Vector3D",
    Some(&BASE),
    &[
        call("add", &["vector"], |o, a| Vector3D::of(o).add(&a.at(0)?).give()),
        call("asArray", &[], |o, _| Vector3D::of(o).as_array().give()),
        call("asPoint", &[], |o, _| Vector3D::of(o).as_point().give()),
        call_class("create", &["x?", "y?", "z?"], |_, _, a| {
            Vector3D::create(a.or(0, 0.0)?, a.or(1, 0.0)?, a.or(2, 0.0)?).give()
        }),
        call("dotProduct", &["vector"], |o, a| Vector3D::of(o).dot_product(&a.at(0)?).give()),
        get("length", |o| Vector3D::of(o).length().give()),
        call("scaleBy", &["scale"], |o, a| Vector3D::of(o).scale_by(a.at(0)?).give()),
        call("subtract", &["vector"], |o, a| Vector3D::of(o).subtract(&a.at(0)?).give()),
        call("transformBy", &["matrix"], |o, a| Vector3D::of(o).transform_by(&a.at(0)?).give()),
        get_set("x", |o| Vector3D::of(o).x().give(), |o, a| Vector3D::of(o).set_x(a.at(0)?)),
        get_set("y", |o| Vector3D::of(o).y().give(), |o, a| Vector3D::of(o).set_y(a.at(0)?)),
        get_set("z", |o| Vector3D::of(o).z().give(), |o, a| Vector3D::of(o).set_z(a.at(0)?))
    ],
);

impl Vector3D {
    /// A direction with a length.
    pub fn create(x: f64, y: f64, z: f64) -> Result<Vector3D> {
        Ok(Vector3D::from_cm(Vec3::new(x, y, z)))
    }

    /// The coordinate x in centimetres.
    pub fn x(&self) -> Result<f64> {
        Ok(self.cm()?.x)
    }

    /// The coordinate y in centimetres.
    pub fn y(&self) -> Result<f64> {
        Ok(self.cm()?.y)
    }

    /// The coordinate z in centimetres.
    pub fn z(&self) -> Result<f64> {
        Ok(self.cm()?.z)
    }

    /// Sets the coordinate x in centimetres.
    pub fn set_x(&self, x: f64) -> Result<()> {
        self.set_cm(Vec3 { x, ..self.cm()? })
    }

    /// Sets the coordinate y in centimetres.
    pub fn set_y(&self, y: f64) -> Result<()> {
        self.set_cm(Vec3 { y, ..self.cm()? })
    }

    /// Sets the coordinate z in centimetres.
    pub fn set_z(&self, z: f64) -> Result<()> {
        self.set_cm(Vec3 { z, ..self.cm()? })
    }

    /// Its length in centimetres.
    pub fn length(&self) -> Result<f64> {
        Ok(self.cm()?.length())
    }

    /// Turns the direction itself. The move of the matrix plays no part.
    pub fn transform_by(&self, matrix: &Matrix3D) -> Result<bool> {
        self.set_cm(matrix.matrix()?.vector(self.cm()?))?;
        Ok(true)
    }
}

// Points and directions stand for three numbers in centimetres.
impl Base {
    pub(crate) fn cm(&self) -> Result<Vec3> {
        match self.item() {
            Item::Point(p) => Ok(p.get()),
            _ => Err(self.strange()),
        }
    }

    pub(crate) fn mm(&self) -> Result<Vec3> {
        Ok(self.cm()? * CM)
    }

    pub(crate) fn set_cm(&self, value: Vec3) -> Result<()> {
        match self.item() {
            Item::Point(p) => {
                p.set(value);
                Ok(())
            }
            _ => Err(self.strange()),
        }
    }
}

impl Point3D {
    pub(crate) fn from_cm(p: Vec3) -> Point3D {
        Point3D::wrap(Base::free::<Point3D>(Item::point(p)))
    }

    pub(crate) fn from_mm(p: Vec3) -> Point3D {
        Point3D::from_cm(to_cm(p))
    }
}

impl Vector3D {
    /// Also for directions of length 1, which have no unit.
    pub(crate) fn from_cm(v: Vec3) -> Vector3D {
        Vector3D::wrap(Base::free::<Vector3D>(Item::point(v)))
    }
}

class!(
    /// The smallest box along the axes around something.
    BoundingBox3D: Base, BOUNDING_BOX_3D
);

pub static BOUNDING_BOX_3D: Class = table!(
    core,
    "BoundingBox3D",
    Some(&BASE),
    &[
        get_set(
            "maxPoint",
            |o| BoundingBox3D::of(o).max_point().give(),
            |o, a| BoundingBox3D::of(o).set_max_point(&a.at(0)?),
        ),
        get_set(
            "minPoint",
            |o| BoundingBox3D::of(o).min_point().give(),
            |o, a| BoundingBox3D::of(o).set_min_point(&a.at(0)?),
        ),
    ],
);

impl BoundingBox3D {
    /// From the one of some curves or of a face, measured in millimetres.
    ///
    /// Designs choose edges by comparing it with a limit, and a limit is often the very height of an edge. What such a
    /// box has beyond [`even`] is left over from the calculation: with it, chance would choose.
    pub(crate) fn around(bounds: Bounds) -> Result<BoundingBox3D> {
        BoundingBox3D::between(&Point3D::from_mm(even(bounds.min)), &Point3D::from_mm(even(bounds.max)))
    }

    pub(crate) fn between(low: &Point3D, high: &Point3D) -> Result<BoundingBox3D> {
        let new = BoundingBox3D::of(&Base::free::<BoundingBox3D>(Item::no_fields()));
        new.set_min_point(low)?;
        new.set_max_point(high)?;
        Ok(new)
    }

    /// The corner with the smallest coordinates.
    pub fn min_point(&self) -> Result<Point3D> {
        self.field("minPoint")
    }

    /// Sets the corner with the smallest coordinates.
    pub fn set_min_point(&self, min_point: &Point3D) -> Result<()> {
        self.set_field("minPoint", min_point.clone())
    }

    /// The corner with the largest coordinates.
    pub fn max_point(&self) -> Result<Point3D> {
        self.field("maxPoint")
    }

    /// Sets the corner with the largest coordinates.
    pub fn set_max_point(&self, max_point: &Point3D) -> Result<()> {
        self.set_field("maxPoint", max_point.clone())
    }
}

class!(
    /// A box that may stand askew.
    OrientedBoundingBox3D: Base, ORIENTED_BOUNDING_BOX_3D
);

pub static ORIENTED_BOUNDING_BOX_3D: Class = table!(
    core,
    "OrientedBoundingBox3D",
    Some(&BASE),
    &[
        get_set(
            "centerPoint",
            |o| OrientedBoundingBox3D::of(o).center_point().give(),
            |o, a| OrientedBoundingBox3D::of(o).set_center_point(&a.at(0)?),
        ),
        call_class(
            "create",
            &["centerPoint", "lengthDirection", "widthDirection", "length", "width", "height"],
            |_, _, a| {
                OrientedBoundingBox3D::create(&a.at(0)?, &a.at(1)?, &a.at(2)?, a.at(3)?, a.at(4)?, a.at(5)?).give()
            },
        ),
        get_set(
            "height",
            |o| OrientedBoundingBox3D::of(o).height().give(),
            |o, a| OrientedBoundingBox3D::of(o).set_height(a.at(0)?),
        ),
        get_set(
            "length",
            |o| OrientedBoundingBox3D::of(o).length().give(),
            |o, a| OrientedBoundingBox3D::of(o).set_length(a.at(0)?),
        ),
        get("lengthDirection", |o| OrientedBoundingBox3D::of(o).length_direction().give()),
        get_set(
            "width",
            |o| OrientedBoundingBox3D::of(o).width().give(),
            |o, a| OrientedBoundingBox3D::of(o).set_width(a.at(0)?),
        ),
        get("widthDirection", |o| OrientedBoundingBox3D::of(o).width_direction().give()),
    ],
);

impl OrientedBoundingBox3D {
    /// The middle of the box.
    pub fn center_point(&self) -> Result<Point3D> {
        self.field("centerPoint")
    }

    /// Sets the middle of the box.
    pub fn set_center_point(&self, center_point: &Point3D) -> Result<()> {
        self.set_field("centerPoint", center_point.clone())
    }

    /// The direction in which the box is long.
    pub fn length_direction(&self) -> Result<Vector3D> {
        self.field("lengthDirection")
    }

    /// The direction in which the box is wide.
    pub fn width_direction(&self) -> Result<Vector3D> {
        self.field("widthDirection")
    }

    /// How long the box is, in centimetres.
    pub fn length(&self) -> Result<f64> {
        self.field("length")
    }

    /// Sets how long the box is, in centimetres.
    pub fn set_length(&self, length: f64) -> Result<()> {
        self.set_field("length", length)
    }

    /// How wide the box is, in centimetres.
    pub fn width(&self) -> Result<f64> {
        self.field("width")
    }

    /// Sets how wide the box is, in centimetres.
    pub fn set_width(&self, width: f64) -> Result<()> {
        self.set_field("width", width)
    }

    /// How high the box is, in centimetres.
    pub fn height(&self) -> Result<f64> {
        self.field("height")
    }

    /// Sets how high the box is, in centimetres.
    pub fn set_height(&self, height: f64) -> Result<()> {
        self.set_field("height", height)
    }

    /// Around a centre, with its full length and width along the two directions. The height is across both.
    pub fn create(
        center_point: &Point3D,
        length_direction: &Vector3D,
        width_direction: &Vector3D,
        length: f64,
        width: f64,
        height: f64,
    ) -> Result<OrientedBoundingBox3D> {
        let new = OrientedBoundingBox3D::of(&Base::free::<OrientedBoundingBox3D>(Item::no_fields()));
        new.set_center_point(center_point)?;
        new.set_field("lengthDirection", length_direction.clone())?;
        new.set_field("widthDirection", width_direction.clone())?;
        new.set_length(length)?;
        new.set_width(width)?;
        new.set_height(height)?;
        Ok(new)
    }
}

class!(
    /// A place in space. Changing it changes every copy, as in Python.
    Point3D: Base, POINT_3D
);

pub static POINT_3D: Class = table!(
    core,
    "Point3D",
    Some(&BASE),
    &[
        call("asArray", &[], |o, _| Point3D::of(o).as_array().give()),
        call("asVector", &[], |o, _| Point3D::of(o).as_vector().give()),
        call_class("create", &["x?", "y?", "z?"], |_, _, a| {
            Point3D::create(a.or(0, 0.0)?, a.or(1, 0.0)?, a.or(2, 0.0)?).give()
        }),
        call("distanceTo", &["point"], |o, a| Point3D::of(o).distance_to(&a.at(0)?).give()),
        call("isEqualTo", &["point"], |o, a| Point3D::of(o).is_equal_to(&a.at(0)?).give()),
        call("isEqualToByTolerance", &["point", "tolerance"], |o, a| Point3D::of(o)
            .is_equal_to_by_tolerance(&a.at(0)?, a.at(1)?)
            .give()),
        call("vectorTo", &["point"], |o, a| Point3D::of(o).vector_to(&a.at(0)?).give()),
        get_set("x", |o| Point3D::of(o).x().give(), |o, a| Point3D::of(o).set_x(a.at(0)?)),
        get_set("y", |o| Point3D::of(o).y().give(), |o, a| Point3D::of(o).set_y(a.at(0)?)),
        get_set("z", |o| Point3D::of(o).z().give(), |o, a| Point3D::of(o).set_z(a.at(0)?))
    ],
);

impl Point3D {
    /// A place, in centimetres.
    pub fn create(x: f64, y: f64, z: f64) -> Result<Point3D> {
        Ok(Point3D::from_cm(Vec3::new(x, y, z)))
    }

    /// The coordinate x in centimetres.
    pub fn x(&self) -> Result<f64> {
        Ok(self.cm()?.x)
    }

    /// The coordinate y in centimetres.
    pub fn y(&self) -> Result<f64> {
        Ok(self.cm()?.y)
    }

    /// The coordinate z in centimetres.
    pub fn z(&self) -> Result<f64> {
        Ok(self.cm()?.z)
    }

    /// Sets the coordinate x in centimetres.
    pub fn set_x(&self, x: f64) -> Result<()> {
        self.set_cm(Vec3 { x, ..self.cm()? })
    }

    /// Sets the coordinate y in centimetres.
    pub fn set_y(&self, y: f64) -> Result<()> {
        self.set_cm(Vec3 { y, ..self.cm()? })
    }

    /// Sets the coordinate z in centimetres.
    pub fn set_z(&self, z: f64) -> Result<()> {
        self.set_cm(Vec3 { z, ..self.cm()? })
    }

    /// From here to the other point.
    pub fn vector_to(&self, point: &Point3D) -> Result<Vector3D> {
        Ok(Vector3D::from_cm(point.cm()? - self.cm()?))
    }
}
