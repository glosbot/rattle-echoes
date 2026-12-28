// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::{class, numbers};
use crate::loft::assume;
use crate::sketch_curve::check;
use crate::table::table;
use crate::table::{Class, call, get, get_set, number};
use crate::{
    BASE, Base, Error, Give, Item, ModelParameter, Object, Point3D, Result, SketchCurve, SketchEntity, SketchLine,
    SketchPoint, Take, Value,
};
use ::sketch::CurveKind;
use ::sketch::solver::{self, Along, Constraint, Entity, Size};
use design::{SketchDimension as Measured, SketchId};
use num::Vec2;

class!(
    /// The rules that hold the curves of a sketch together. The solver moves the curves until all are met.
    GeometricConstraints: Base, GEOMETRIC_CONSTRAINTS
);

pub static GEOMETRIC_CONSTRAINTS: Class = table!(
    fusion,
    "GeometricConstraints",
    Some(&BASE),
    &[
        call("addCoincident", &["point", "entity"], |o, a| {
            GeometricConstraints::of(o).add_coincident(&a.at(0)?, &a.at(1)?).give()
        }),
        call("addConcentric", &["entityOne", "entityTwo"], |o, a| {
            GeometricConstraints::of(o).add_concentric(&a.at(0)?, &a.at(1)?).give()
        }),
        call("addEqual", &["curveOne", "curveTwo"], |o, a| {
            GeometricConstraints::of(o).add_equal(&a.at(0)?, &a.at(1)?).give()
        }),
        call("addHorizontal", &["line"], |o, a| GeometricConstraints::of(o).add_horizontal(&a.at(0)?).give()),
        call("addHorizontalPoints", &["pointOne", "pointTwo"], |o, a| {
            GeometricConstraints::of(o).add_horizontal_points(&a.at(0)?, &a.at(1)?).give()
        }),
        call("addMidPoint", &["point", "midPointCurve"], |o, a| {
            GeometricConstraints::of(o).add_mid_point(&a.at(0)?, &a.at(1)?).give()
        }),
        call("addOffset", &["curves", "offset", "directionPoint"], |o, a| GeometricConstraints::of(o)
            .add_offset(&a.at::<Vec<SketchCurve>>(0)?, &a.at(1)?, &a.at(2)?)
            .give()),
        call("addParallel", &["lineOne", "lineTwo"], |o, a| {
            GeometricConstraints::of(o).add_parallel(&a.at(0)?, &a.at(1)?).give()
        }),
        call("addPerpendicular", &["lineOne", "lineTwo"], |o, a| GeometricConstraints::of(o)
            .add_perpendicular(&a.at(0)?, &a.at(1)?)
            .give()),
        call("addSymmetry", &["entityOne", "entityTwo", "symmetryLine"], |o, a| {
            GeometricConstraints::of(o).add_symmetry(&a.at(0)?, &a.at(1)?, &a.at(2)?).give()
        }),
        call("addTangent", &["curveOne", "curveTwo"], |o, a| {
            GeometricConstraints::of(o).add_tangent(&a.at(0)?, &a.at(1)?).give()
        }),
        call("addVertical", &["line"], |o, a| GeometricConstraints::of(o).add_vertical(&a.at(0)?).give()),
        call("addVerticalPoints", &["pointOne", "pointTwo"], |o, a| {
            GeometricConstraints::of(o).add_vertical_points(&a.at(0)?, &a.at(1)?).give()
        })
    ],
);

impl SketchEntity {
    /// Its sketch and what the solver calls it. Refused when it was deleted.
    pub(crate) fn of_solver_in_sketch(&self) -> Result<(SketchId, Entity)> {
        let (id, own) = match *self.item() {
            Item::SketchPoint(id, number) => (id, Entity::Point(number as usize)),
            Item::SketchCurve(id, number) => (id, Entity::Curve(number as usize)),
            _ => return Err(self.missing(&format!("a rule for a {}", self.base().class().name), "fusion")),
        };
        self.app()?.read(|session| check(&session.sketch(id)?.drawing, own))?;
        Ok((id, own))
    }

    /// Refused when it does not belong to the sketch of these rules.
    pub(crate) fn of_solver(&self, rules: &Base) -> Result<Entity> {
        let (id, entity) = self.of_solver_in_sketch()?;
        if id != rules.sketch_id()? {
            return Err(Error::refused("a rule cannot hold curves of two sketches together"));
        }
        Ok(entity)
    }

    pub(crate) fn number_in(&self, rules: &Base) -> Result<usize> {
        let (Entity::Point(number) | Entity::Curve(number)) = self.of_solver(rules)?;
        Ok(number)
    }
}

impl GeometricConstraints {
    /// The sketch moves until the new constraint holds too.
    pub(crate) fn hold<T: Object>(&self, constraint: Constraint) -> Result<T> {
        let id = self.sketch_id()?;
        let number = self.app()?.change(|session| {
            session.change_rules(id, |rules| {
                rules.constraints.push(Some(constraint));
                Ok(())
            })?;
            Ok(session.sketch(id)?.rules.constraints.len() as u32 - 1)
        })?;
        self.other(Item::Constraint(id, number))
    }

    /// Keeps a point on a curve or on another point.
    pub fn add_coincident(&self, point: &SketchPoint, entity: &SketchEntity) -> Result<CoincidentConstraint> {
        self.hold(Constraint::Coincident(point.number_in(self)?, entity.of_solver(self)?))
    }

    /// Gives two curves the same middle.
    pub fn add_concentric(&self, entity_one: &SketchCurve, entity_two: &SketchCurve) -> Result<ConcentricConstraint> {
        self.hold(Constraint::Concentric(entity_one.number_in(self)?, entity_two.number_in(self)?))
    }

    /// Makes two curves equally long or equally round.
    pub fn add_equal(&self, curve_one: &SketchCurve, curve_two: &SketchCurve) -> Result<EqualConstraint> {
        self.hold(Constraint::Equal(curve_one.number_in(self)?, curve_two.number_in(self)?))
    }

    /// Keeps a line along x.
    pub fn add_horizontal(&self, line: &SketchLine) -> Result<HorizontalConstraint> {
        self.hold(Constraint::Horizontal(line.number_in(self)?))
    }

    /// Keeps two points at the same y.
    pub fn add_horizontal_points(
        &self,
        point_one: &SketchPoint,
        point_two: &SketchPoint,
    ) -> Result<HorizontalPointsConstraint> {
        self.hold(Constraint::HorizontalPoints(point_one.number_in(self)?, point_two.number_in(self)?))
    }

    /// Keeps a point in the middle of a curve.
    pub fn add_mid_point(&self, point: &SketchPoint, mid_point_curve: &SketchCurve) -> Result<MidPointConstraint> {
        self.hold(Constraint::MidPoint(point.number_in(self)?, mid_point_curve.number_in(self)?))
    }

    /// Keeps two lines parallel.
    pub fn add_parallel(&self, line_one: &SketchLine, line_two: &SketchLine) -> Result<ParallelConstraint> {
        self.hold(Constraint::Parallel(line_one.number_in(self)?, line_two.number_in(self)?))
    }

    /// Keeps two things mirrored on a line.
    pub fn add_symmetry(
        &self,
        entity_one: &SketchEntity,
        entity_two: &SketchEntity,
        symmetry_line: &SketchLine,
    ) -> Result<SymmetryConstraint> {
        self.hold(Constraint::Symmetric(
            entity_one.of_solver(self)?,
            entity_two.of_solver(self)?,
            symmetry_line.number_in(self)?,
        ))
    }

    /// Lets two curves touch without a corner.
    pub fn add_tangent(&self, curve_one: &SketchCurve, curve_two: &SketchCurve) -> Result<TangentConstraint> {
        let tangent = self.hold(Constraint::Tangent(curve_one.number_in(self)?, curve_two.number_in(self)?))?;
        let id = self.sketch_id()?;
        self.app()?.change(|session| {
            let drawing = &session.sketch(id)?.drawing;
            let bound = drawing.curves.iter().any(|curve| match curve.kind {
                CurveKind::Fitted { directions, .. } => directions != [None, None],
                _ => false,
            });
            if bound {
                assume(session, "the speed of a fitted spline at an end that a tangent binds, taken from a single curve of Fusion's");
            }
            Ok(())
        })?;
        Ok(tangent)
    }

    /// Keeps a line along y.
    pub fn add_vertical(&self, line: &SketchLine) -> Result<VerticalConstraint> {
        self.hold(Constraint::Vertical(line.number_in(self)?))
    }

    /// Keeps two points at the same x.
    pub fn add_vertical_points(
        &self,
        point_one: &SketchPoint,
        point_two: &SketchPoint,
    ) -> Result<VerticalPointsConstraint> {
        self.hold(Constraint::VerticalPoints(point_one.number_in(self)?, point_two.number_in(self)?))
    }
}

class!(VerticalPointsConstraint: GeometricConstraint, VERTICAL_POINTS_CONSTRAINT);

pub static VERTICAL_POINTS_CONSTRAINT: Class =
    table!(fusion, "VerticalPointsConstraint", Some(&GEOMETRIC_CONSTRAINT), &[]);

class!(VerticalConstraint: GeometricConstraint, VERTICAL_CONSTRAINT);

pub static VERTICAL_CONSTRAINT: Class = table!(fusion, "VerticalConstraint", Some(&GEOMETRIC_CONSTRAINT), &[]);

class!(TangentConstraint: GeometricConstraint, TANGENT_CONSTRAINT);

pub static TANGENT_CONSTRAINT: Class = table!(fusion, "TangentConstraint", Some(&GEOMETRIC_CONSTRAINT), &[]);

class!(SymmetryConstraint: GeometricConstraint, SYMMETRY_CONSTRAINT);

pub static SYMMETRY_CONSTRAINT: Class = table!(fusion, "SymmetryConstraint", Some(&GEOMETRIC_CONSTRAINT), &[]);

class!(ParallelConstraint: GeometricConstraint, PARALLEL_CONSTRAINT);

pub static PARALLEL_CONSTRAINT: Class = table!(fusion, "ParallelConstraint", Some(&GEOMETRIC_CONSTRAINT), &[]);

class!(MidPointConstraint: GeometricConstraint, MID_POINT_CONSTRAINT);

pub static MID_POINT_CONSTRAINT: Class = table!(fusion, "MidPointConstraint", Some(&GEOMETRIC_CONSTRAINT), &[]);

class!(HorizontalPointsConstraint: GeometricConstraint, HORIZONTAL_POINTS_CONSTRAINT);

pub static HORIZONTAL_POINTS_CONSTRAINT: Class =
    table!(fusion, "HorizontalPointsConstraint", Some(&GEOMETRIC_CONSTRAINT), &[]);

class!(HorizontalConstraint: GeometricConstraint, HORIZONTAL_CONSTRAINT);

pub static HORIZONTAL_CONSTRAINT: Class = table!(fusion, "HorizontalConstraint", Some(&GEOMETRIC_CONSTRAINT), &[]);

class!(EqualConstraint: GeometricConstraint, EQUAL_CONSTRAINT);

pub static EQUAL_CONSTRAINT: Class = table!(fusion, "EqualConstraint", Some(&GEOMETRIC_CONSTRAINT), &[]);

class!(ConcentricConstraint: GeometricConstraint, CONCENTRIC_CONSTRAINT);

pub static CONCENTRIC_CONSTRAINT: Class = table!(fusion, "ConcentricConstraint", Some(&GEOMETRIC_CONSTRAINT), &[]);

class!(CoincidentConstraint: GeometricConstraint, COINCIDENT_CONSTRAINT);

pub static COINCIDENT_CONSTRAINT: Class = table!(fusion, "CoincidentConstraint", Some(&GEOMETRIC_CONSTRAINT), &[]);

class!(GeometricConstraint: Base, GEOMETRIC_CONSTRAINT);

pub static GEOMETRIC_CONSTRAINT: Class = table!(
    fusion,
    "GeometricConstraint",
    Some(&BASE),
    &[call("deleteMe", &[], |o, _| GeometricConstraint::of(o).delete_me().give())]
);

class!(
    /// The measures of a sketch.
    SketchDimensions: Base, SKETCH_DIMENSIONS
);

pub static SKETCH_DIMENSIONS: Class = table!(
    fusion,
    "SketchDimensions",
    Some(&BASE),
    &[
        call("addAngularDimension", &["lineOne", "lineTwo", "textPoint", "isDriving?"], |o, a| {
            SketchDimensions::of(o).add_angular_dimension(&a.at(0)?, &a.at(1)?, &a.at(2)?, a.or(3, true)?).give()
        }),
        call("addDiameterDimension", &["entity", "textPoint", "isDriving?"], |o, a| {
            SketchDimensions::of(o).add_diameter_dimension(&a.at(0)?, &a.at(1)?, a.or(2, true)?).give()
        }),
        call("addDistanceDimension", &["pointOne", "pointTwo", "orientation", "textPoint", "isDriving?"], |o, a| {
            SketchDimensions::of(o)
                .add_distance_dimension(&a.at(0)?, &a.at(1)?, a.at(2)?, &a.at(3)?, a.or(4, true)?)
                .give()
        }),
        call("addRadialDimension", &["entity", "textPoint", "isDriving?"], |o, a| {
            SketchDimensions::of(o).add_radial_dimension(&a.at(0)?, &a.at(1)?, a.or(2, true)?).give()
        }),
    ],
);

impl SketchDimensions {
    fn measure<T: Object>(&self, size: Size, driving: bool) -> Result<T> {
        let id = self.sketch_id()?;
        let number = self.app()?.change(|session| session.add_dimension(id, size, driving))?;
        self.other(Item::Dimension(id, number))
    }

    /// The angle between two lines.
    pub fn add_angular_dimension(
        &self,
        line_one: &SketchLine,
        line_two: &SketchLine,
        text_point: &Point3D,
        is_driving: bool,
    ) -> Result<SketchAngularDimension> {
        let id = self.sketch_id()?;
        let (one, two) = (line_one.number_in(self)?, line_two.number_in(self)?);
        let text = text_point.mm()?;
        let size = self.app()?.read(|session| {
            let sketch = session.sketch(id)?;
            let sketch = solver::Sketch::of(&sketch.drawing, &sketch.rules.links()?)?;
            let size = sketch.angle_at(one, two, Vec2::new(text.x, text.y));
            size.ok_or_else(|| Error::refused("two parallel lines have no angle between them"))
        })?;
        self.measure(size, is_driving)
    }

    /// The diameter of a circle or an arc.
    pub fn add_diameter_dimension(
        &self,
        entity: &SketchCurve,
        _text_point: &Point3D,
        is_driving: bool,
    ) -> Result<SketchDiameterDimension> {
        self.measure(Size::Diameter(entity.number_in(self)?), is_driving)
    }

    /// The distance between two points.
    pub fn add_distance_dimension(
        &self,
        point_one: &SketchPoint,
        point_two: &SketchPoint,
        orientation: DimensionOrientations,
        _text_point: &Point3D,
        is_driving: bool,
    ) -> Result<SketchLinearDimension> {
        let along = match orientation {
            DimensionOrientations::AlignedDimensionOrientation => Along::Aligned,
            DimensionOrientations::HorizontalDimensionOrientation => Along::Horizontal,
            DimensionOrientations::VerticalDimensionOrientation => Along::Vertical,
        };
        let size = Size::Distance { from: point_one.number_in(self)?, to: point_two.number_in(self)?, along };
        self.measure(size, is_driving)
    }

    /// The radius of a circle or an arc.
    pub fn add_radial_dimension(
        &self,
        entity: &SketchCurve,
        _text_point: &Point3D,
        is_driving: bool,
    ) -> Result<SketchRadialDimension> {
        self.measure(Size::Radius(entity.number_in(self)?), is_driving)
    }
}

class!(SketchRadialDimension: SketchDimension, SKETCH_RADIAL_DIMENSION);

pub static SKETCH_RADIAL_DIMENSION: Class = table!(fusion, "SketchRadialDimension", Some(&SKETCH_DIMENSION), &[]);

class!(SketchLinearDimension: SketchDimension, SKETCH_LINEAR_DIMENSION);

pub static SKETCH_LINEAR_DIMENSION: Class = table!(fusion, "SketchLinearDimension", Some(&SKETCH_DIMENSION), &[]);

class!(SketchDiameterDimension: SketchDimension, SKETCH_DIAMETER_DIMENSION);

pub static SKETCH_DIAMETER_DIMENSION: Class = table!(fusion, "SketchDiameterDimension", Some(&SKETCH_DIMENSION), &[]);

class!(SketchAngularDimension: SketchDimension, SKETCH_ANGULAR_DIMENSION);

pub static SKETCH_ANGULAR_DIMENSION: Class = table!(fusion, "SketchAngularDimension", Some(&SKETCH_DIMENSION), &[]);

class!(SketchDimension: Base, SKETCH_DIMENSION);

pub static SKETCH_DIMENSION: Class = table!(
    fusion,
    "SketchDimension",
    Some(&BASE),
    &[
        get_set(
            "isDriving",
            |o| SketchDimension::of(o).is_driving().give(),
            |o, a| SketchDimension::of(o).set_is_driving(a.at(0)?),
        ),
        get("parameter", |o| SketchDimension::of(o).parameter().give()),
    ],
);

impl SketchDimension {
    fn number(&self) -> Result<(SketchId, u32)> {
        match self.item() {
            Item::Dimension(id, number) => Ok((*id, *number)),
            _ => Err(self.strange()),
        }
    }

    fn measured(&self) -> Result<Measured> {
        let (id, number) = self.number()?;
        self.app()?.read(|session| Ok(session.sketch(id)?.rules.dimension(number)?.clone()))
    }

    /// False when it only shows what came out.
    pub fn is_driving(&self) -> Result<bool> {
        Ok(self.measured()?.driving)
    }

    /// Sets whether the dimension decides, or only measures.
    pub fn set_is_driving(&self, is_driving: bool) -> Result<()> {
        let (id, number) = self.number()?;
        self.app()?.change(|session| session.set_driving(id, number, is_driving))
    }

    /// The number behind the dimension.
    pub fn parameter(&self) -> Result<ModelParameter> {
        self.other(Item::Parameter(self.measured()?.parameter))
    }
}

numbers!(
    DimensionOrientations, DIMENSION_ORIENTATIONS, fusion {
        AlignedDimensionOrientation = 0,
        HorizontalDimensionOrientation = 1,
        VerticalDimensionOrientation = 2,
    }
);
