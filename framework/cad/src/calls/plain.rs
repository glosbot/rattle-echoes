// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Values that a design makes itself: points, directions, matrices, lengths. They are `fusion`'s own types, and making
//! one asks nobody.

use crate::Result;
use crate::calls::{Answer, Pass, Thing};
use fusion::{Base, Give, Item, Object, Take, Value};
use num::Vec3;

pub use fusion::{
    Arc3D, BooleanTypes, BoundingBox2D, BoundingBox3D, Circle3D, Color, Cone, Curve3D, Cylinder, Ellipse3D,
    EllipticalArc3D, Line3D, Matrix2D, Matrix3D, NurbsCurve3D, NurbsSurface, OrientedBoundingBox3D, Plane, Point2D,
    Point3D, Sphere, Surface, Torus, ValueInput, Vector3D,
};
pub use fusion::{
    CalculationAccuracy, CameraTypes, ChainedCurveOptions, DesignIntentTypes, DesignTypes, DialogResults,
    DimensionOrientations, DistanceUnits, DocumentTypes, ExtentDirections, FeatureHealthStates, FeatureOperations,
    HorizontalAlignments, LogLevels, LogTypes, MeshRefinementSettings, MessageBoxButtonTypes, MessageBoxIconTypes,
    NurbsSurfaceProperties, PatternDistanceType, PointContainment, SurfaceExtendTypes, TextStyles, VerticalAlignments,
};

/// Values and enumerations go to `fusion` and come back as they are.
macro_rules! plain {
    ($($type:ident),* $(,)?) => {$(
        impl Pass for $type {
            fn pass(&self) -> Result<Value> {
                Ok(Give::give(self.clone())?)
            }
        }

        impl Answer for $type {
            fn take(value: Value, _near: &Thing) -> Result<$type> {
                Ok(<$type as Take>::take(&value)?)
            }
        }
    )*};
}

plain!(
    Arc3D,
    BoundingBox2D,
    BoundingBox3D,
    Circle3D,
    Color,
    Cone,
    Curve3D,
    Cylinder,
    Ellipse3D,
    EllipticalArc3D,
    Line3D,
    Matrix2D,
    Matrix3D,
    NurbsCurve3D,
    NurbsSurface,
    OrientedBoundingBox3D,
    Plane,
    Point2D,
    Point3D,
    Sphere,
    Surface,
    Torus,
    ValueInput,
    Vector3D,
);
plain!(
    BooleanTypes,
    CalculationAccuracy,
    CameraTypes,
    ChainedCurveOptions,
    DesignIntentTypes,
    DesignTypes,
    DialogResults,
    DimensionOrientations,
    DistanceUnits,
    DocumentTypes,
    ExtentDirections,
    FeatureHealthStates,
    FeatureOperations,
    HorizontalAlignments,
    LogLevels,
    LogTypes,
    MeshRefinementSettings,
    MessageBoxButtonTypes,
    MessageBoxIconTypes,
    NurbsSurfaceProperties,
    PatternDistanceType,
    PointContainment,
    SurfaceExtendTypes,
    TextStyles,
    VerticalAlignments,
);
plain!(bool, i64, f64, String);

/// Millimetres in centimetres, computed as the original does: `value / 10.0`.
pub fn mm(length: f64) -> f64 {
    length / 10.0
}

/// `Point3D.create`, in centimetres.
pub fn point(x: f64, y: f64, z: f64) -> Point3D {
    Point3D::wrap(Base::free::<Point3D>(Item::point(Vec3::new(x, y, z))))
}

/// `Vector3D.create`, in centimetres where it is a way and not only a direction.
pub fn vector(x: f64, y: f64, z: f64) -> Vector3D {
    Vector3D::wrap(Base::free::<Vector3D>(Item::point(Vec3::new(x, y, z))))
}

/// `Matrix3D.create()`: where a new component stands when it is not moved.
pub fn unmoved() -> Result<Matrix3D> {
    Ok(Matrix3D::create()?)
}

/// `ValueInput.createByReal`: a length in centimetres, an angle in radians or a count.
pub fn real(value: f64) -> Result<ValueInput> {
    Ok(ValueInput::create_by_real(value)?)
}

/// `ValueInput.createByString`: a text that Fusion works out, like `2 mm + depth`. It can name parameters.
pub fn text(expression: &str) -> Result<ValueInput> {
    Ok(ValueInput::create_by_string(expression)?)
}
