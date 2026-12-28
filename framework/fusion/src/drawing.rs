// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::collection::pick;
use crate::geometry::CM;
use crate::loft::assume;
use crate::outline::outline;
use crate::sketch_curve::{Corner, LEVEL, SKETCH_CURVE, add, draw, numbers};
use crate::sketch_rule::GEOMETRIC_CONSTRAINT;
use crate::table::table;
use crate::table::{Class, call, get};
use crate::{
    Arc3D, AreaProperties, BASE, Base, BoundingBox3D, Circle3D, CoincidentConstraint, Collection, ConcentricConstraint,
    Curve3D, CurveEvaluator3D, Ellipse3D, EllipticalArc3D, EqualConstraint, Error, GeometricConstraint,
    GeometricConstraints, Give, HorizontalConstraint, HorizontalPointsConstraint, Item, Line3D, Matrix3D,
    MidPointConstraint, NurbsCurve3D, Object, ObjectCollection, ParallelConstraint, Point3D, Profile, Result, Sketch,
    SketchArc, SketchCircle, SketchCurve, SketchCurves, SketchEntity, SketchFittedSpline, SketchLine, SketchPoint,
    SketchPoints, Sketches, SymmetryConstraint, TangentConstraint, ValueInput, Vector3D, VerticalConstraint,
    VerticalPointsConstraint,
};
use ::sketch::solver::{Constraint, Entity};
use ::sketch::{CurveKind, Drawing};
use body::measure::Bounds;
use design::{SketchId, SketchNode};
use geom::Frame;
use num::{Matrix, Vec3};
use std::f64::consts::PI;

impl Sketch {
    /// The box around it, along the axes. Missing here: it ends the build.
    pub fn bounding_box(&self) -> Result<BoundingBox3D> {
        Err(self.missing("Sketch.boundingBox", "fusion"))
    }

    /// Moves curves and points of the sketch together, by a turn in its plane and a shift. `Session::shift_drawn` tells
    /// what is missing; Fusion moves as far as the rules of the sketch allow. A text goes with the lines of its frame.
    pub fn move_(&self, sketch_entities: &ObjectCollection, transform: &Matrix3D) -> Result<bool> {
        let id = self.sketch_id()?;
        let mut own = Vec::new();
        for entity in sketch_entities.all()? {
            if !matches!(entity.item(), Item::SketchCurve(..) | Item::SketchPoint(..)) {
                return Err(self.missing(&format!("moving a {} in a sketch", entity.class().name), "fusion"));
            }
            match SketchEntity::of(&entity).of_solver_in_sketch()? {
                (home, entity) if home == id => own.push(entity),
                _ => return Err(Error::refused("a sketch moves only curves and points of its own")),
            }
        }
        let by = transform.matrix_mm()?;
        self.app()?.change(|session| session.shift_drawn(id, &own, &by))?;
        Ok(true)
    }

    /// New curves at a distance from others that hang together end to end, in the order of the old ones. They lie on
    /// the side of the point, with a negative distance on the other side. Nothing ties them to the old ones: that
    /// Fusion adds no constraint here is assumed. So is what happens to a side of an outline that has no length left at
    /// this distance: it is missing in the list, and the sides beside it meet. A design in which that happens says so.
    /// Not in Fusion's definition files any more.
    pub fn offset(
        &self,
        curves: &ObjectCollection,
        direction_point: &Point3D,
        offset: f64,
    ) -> Result<ObjectCollection> {
        let id = self.sketch_id()?;
        let mut numbers = Vec::new();
        for curve in curves.all()? {
            match *curve.item() {
                Item::SketchCurve(sketch, number) if sketch == id => numbers.push(number),
                _ => return Err(Error::refused("an offset takes curves of its own sketch only")),
            }
        }
        let towards = direction_point.mm()?;
        let new = self.app()?.change(|session| {
            let mut drawing = session.sketch(id)?.drawing.clone();
            let new = session.kernel.offset_curves(&mut drawing, &numbers, towards, offset * CM)?;
            session.draw(id, |own| *own = drawing)?;
            if new.len() < numbers.len() {
                assume(session, "Sketch.offset so far that a side of the outline vanishes: the sides beside it meet");
            }
            Ok(new)
        })?;
        let (all, list) = (self.sketch_curves()?, ObjectCollection::create()?);
        for number in new {
            list.add(&all.numbered(number)?)?;
        }
        Ok(list)
    }

    /// No name of Fusion's. Its Python objects take any unknown name and only give back what was written into it, so
    /// for the design nothing happens.
    pub fn set_is3_d_sketch(&self, _is3_d_sketch: bool) -> Result<()> {
        Ok(())
    }

    /// An error as long as nobody has written into it, and a model that reads it there would stop in Fusion too.
    pub fn is3_d_sketch(&self) -> Result<bool> {
        Err(Error::name("Sketch has no is3DSketch"))
    }

    /// Where a place of the sketch is in the component.
    pub fn sketch_to_model_space(&self, sketch_coordinate: &Point3D) -> Result<Point3D> {
        Ok(Point3D::from_cm(self.transform()?.matrix()?.point(sketch_coordinate.cm()?)))
    }

    /// The direction of its x in the component.
    pub fn x_direction(&self) -> Result<Vector3D> {
        Ok(Vector3D::from_cm(self.transform()?.matrix()?.x))
    }

    /// The direction of its y in the component.
    pub fn y_direction(&self) -> Result<Vector3D> {
        Ok(Vector3D::from_cm(self.transform()?.matrix()?.y))
    }
}

impl AreaProperties {
    /// In the coordinates of the component.
    pub fn centroid(&self) -> Result<Point3D> {
        let profile = Profile::of(self);
        let (sketch, area) = (profile.parent_sketch()?.place()?, profile.area()?);
        Ok(Point3D::from_mm(area.place_in(&sketch).point(area.centre)))
    }
}

impl Profile {
    /// In the axes of the sketch, as the boxes of its curves.
    pub fn bounding_box(&self) -> Result<BoundingBox3D> {
        let borders = if let Item::Area(_) = self.item() {
            self.area()?.borders
        } else {
            let id = self.parent_sketch()?.sketch_id()?;
            self.app()?.change(|session| {
                let home = session.sketch(id)?.component;
                Ok(outline(session, home, self)?.borders)
            })?
        };
        let mut curves: Vec<_> = borders.into_iter().flatten().map(|(_, curve)| curve).collect();
        if let Item::Area(_) = self.item() {
            let Frame { origin, x, y, z } = self.area()?.place;
            let place = Matrix { x, y, z, origin };
            if place != Matrix::IDENTITY {
                let moved = curves.iter().map(|curve| curve.moved(&place)).collect::<Option<_>>();
                curves = moved.ok_or_else(|| Error::broken("an area cannot be moved into its sketch"))?;
            }
        }
        BoundingBox3D::around(Bounds::of_curves(&curves).ok_or_else(|| Error::broken("a profile without curves"))?)
    }
}

class!(
    /// One curve of the border of an area.
    ProfileCurve: Base, PROFILE_CURVE
);

pub static PROFILE_CURVE: Class =
    table!(fusion, "ProfileCurve", Some(&BASE), &[get("boundingBox", |o| ProfileCurve::of(o).bounding_box().give())]);

impl ProfileCurve {
    /// The box around it, along the axes. Missing here: it ends the build.
    pub fn bounding_box(&self) -> Result<BoundingBox3D> {
        Err(self.missing("ProfileCurve.boundingBox", "fusion"))
    }
}

impl Sketches {
    /// The one with this name, if there is one.
    pub fn item_by_name(&self, name: &str) -> Result<Option<Sketch>> {
        for sketch in self.all()? {
            if sketch.name()? == name {
                return Ok(Some(sketch));
            }
        }
        Ok(None)
    }
}

impl SketchCurves {
    /// Its ellipses.
    pub fn sketch_ellipses(&self) -> Result<SketchEllipses> {
        self.same()
    }
}

impl SketchCurve {
    /// Its curve in the axes of the sketch.
    fn exact<T: Object>(&self) -> Result<T> {
        T::cast(&Curve3D::from_kernel(&self.segment()?)).ok_or_else(|| self.strange())
    }
}

impl SketchArc {
    fn ends(&self) -> Result<[u32; 2]> {
        let drawn = self.drawn()?;
        match drawn.kind {
            CurveKind::Arc { start, end, .. } => Ok([start, end]),
            CurveKind::Exact { start, end, .. } if !drawn.reference => Ok([start, end]),
            _ => Err(self.missing("the points of a projected arc", "fusion")),
        }
    }

    fn sketch_point(&self, number: u32) -> Result<SketchPoint> {
        self.other(Item::SketchPoint(self.curve()?.0, number))
    }

    /// The point in its middle. It can be shared with other curves.
    pub fn center_sketch_point(&self) -> Result<SketchPoint> {
        match self.drawn()?.kind {
            CurveKind::Arc { centre, .. } => self.sketch_point(centre),
            _ => Err(self.missing("the centre as a point of an arc that is projected or leaves its plane", "fusion")),
        }
    }

    /// The point where it ends. Another curve that begins there shares it.
    pub fn end_sketch_point(&self) -> Result<SketchPoint> {
        self.sketch_point(self.ends()?[1])
    }

    /// The point where it begins. Another curve that ends there shares it.
    pub fn start_sketch_point(&self) -> Result<SketchPoint> {
        self.sketch_point(self.ends()?[0])
    }

    /// Its shape alone, without the thing itself.
    pub fn geometry(&self) -> Result<Arc3D> {
        self.exact()
    }
}

impl SketchCircle {
    /// Its area in cm².
    pub fn area(&self) -> Result<f64> {
        Ok(PI * self.radius()?.powi(2))
    }

    /// Its shape alone, without the thing itself.
    pub fn geometry(&self) -> Result<Circle3D> {
        self.exact()
    }
}

impl SketchLine {
    /// Its shape alone, without the thing itself.
    pub fn geometry(&self) -> Result<Line3D> {
        self.exact()
    }
}

class!(SketchEllipse: SketchCurve, SKETCH_ELLIPSE);

pub static SKETCH_ELLIPSE: Class = table!(
    fusion,
    "SketchEllipse",
    Some(&SKETCH_CURVE),
    &[
        get("centerSketchPoint", |o| SketchEllipse::of(o).center_sketch_point().give()),
        get("geometry", |o| SketchEllipse::of(o).geometry().give()),
        get("majorAxis", |o| SketchEllipse::of(o).major_axis().give()),
        get("majorAxisRadius", |o| SketchEllipse::of(o).major_axis_radius().give()),
        get("minorAxisRadius", |o| SketchEllipse::of(o).minor_axis_radius().give())
    ]
);

impl SketchEllipse {
    /// The point in its middle. It can be shared with other curves.
    pub fn center_sketch_point(&self) -> Result<SketchPoint> {
        match self.drawn()?.kind {
            CurveKind::Ellipse { centre, .. } => self.other(Item::SketchPoint(self.curve()?.0, centre)),
            _ => Err(self.strange()),
        }
    }

    /// Of length 1, along the longer axis.
    pub fn major_axis(&self) -> Result<Vector3D> {
        self.geometry()?.major_axis()
    }

    /// Half of its longest width, in centimetres.
    pub fn major_axis_radius(&self) -> Result<f64> {
        self.geometry()?.major_radius()
    }

    /// Half of its shortest width, in centimetres.
    pub fn minor_axis_radius(&self) -> Result<f64> {
        self.geometry()?.minor_radius()
    }

    /// Its shape alone, without the thing itself.
    pub fn geometry(&self) -> Result<Ellipse3D> {
        self.exact()
    }
}

class!(SketchEllipses: Base, SKETCH_ELLIPSES);

pub static SKETCH_ELLIPSES: Class = table!(
    fusion,
    "SketchEllipses",
    Some(&BASE),
    &[
        call("add", &["centerPoint", "majorAxisPoint", "point"], |o, a| {
            SketchEllipses::of(o).add(&a.at::<Base>(0)?, &a.at(1)?, &a.at(2)?).give()
        }),
        get("count", |o| SketchEllipses::of(o).count().give()),
        call("item", &["index"], |o, a| SketchEllipses::of(o).at(a.at(0)?).give())
    ]
);

/// An ellipse is drawn whole. An arc of one is another class.
fn is_ellipse(kind: &CurveKind) -> bool {
    matches!(kind, CurveKind::Ellipse { ends: None, .. })
}

impl SketchEllipses {
    /// `major_axis_point` is the end of one axis, and `point` lies anywhere on the ellipse. The other axis may come out
    /// longer; it is the major one then. Refused when no ellipse passes through `point`: it lies on the first axis, or as
    /// far out along it as its end or further.
    ///
    /// Fusion also draws a construction line along each axis. Those are not drawn.
    pub fn add(
        &self,
        center_point: &impl Object,
        major_axis_point: &Point3D,
        point: &Point3D,
    ) -> Result<SketchEllipse> {
        let centre = Corner::of(center_point)?;
        let (first, through) = (major_axis_point.mm()? - centre.place, point.mm()? - centre.place);
        if first.z.abs().max(through.z.abs()) > LEVEL {
            return Err(self.missing("an ellipse whose points are higher or lower than its centre", "fusion"));
        }
        let (major, minor) = axes(Vec3 { z: 0.0, ..first }, Vec3 { z: 0.0, ..through })?;
        let ellipse = draw(self, &[centre], |drawing, points| {
            add(drawing, CurveKind::Ellipse { centre: points[0], major, minor, ends: None })
        })?;
        self.other(Item::SketchCurve(self.sketch_id()?, ellipse))
    }
}

/// The longer half axis and the length of the shorter one, of the ellipse about the origin with one half axis `first` that
/// passes through `through`. All of it lies in the plane of x and y.
fn axes(first: Vec3, through: Vec3) -> Result<(Vec3, f64)> {
    let across = Vec3::new(-first.y, first.x, 0.0);
    let square = first.dot(first);
    // Where the point is, with the first half axis as the unit in both directions
    let (along, aside) = (through.dot(first) / square, through.dot(across) / square);
    let rest = 1.0 - along * along;
    // The comparison is also false for an axis without a length, which gives no number
    if !(rest > 1e-12 && aside.abs() > 1e-12) {
        return Err(Error::refused("no ellipse with this axis passes through the third point"));
    }
    let ratio = aside.abs() / rest.sqrt();
    Ok(if ratio > 1.0 { (across * ratio, square.sqrt()) } else { (first, square.sqrt() * ratio) })
}

impl Collection for SketchEllipses {
    type Part = SketchEllipse;

    fn count(&self) -> Result<usize> {
        Ok(numbers(self, is_ellipse)?.len())
    }

    fn item(&self, index: usize) -> Result<SketchEllipse> {
        self.other(Item::SketchCurve(self.sketch_id()?, pick(&numbers(self, is_ellipse)?, index)?))
    }
}

class!(SketchEllipticalArc: SketchCurve, SKETCH_ELLIPTICAL_ARC);

pub static SKETCH_ELLIPTICAL_ARC: Class = table!(
    fusion,
    "SketchEllipticalArc",
    Some(&SKETCH_CURVE),
    &[get("geometry", |o| SketchEllipticalArc::of(o).geometry().give())]
);

impl SketchEllipticalArc {
    /// Its shape alone, without the thing itself.
    pub fn geometry(&self) -> Result<EllipticalArc3D> {
        self.exact()
    }
}

class!(SketchConicCurve: SketchCurve, SKETCH_CONIC_CURVE);

pub static SKETCH_CONIC_CURVE: Class = table!(
    fusion,
    "SketchConicCurve",
    Some(&SKETCH_CURVE),
    &[
        get("evaluator", |o| SketchConicCurve::of(o).evaluator().give()),
        get("geometry", |o| SketchConicCurve::of(o).geometry().give())
    ]
);

impl SketchConicCurve {
    /// What computes places and directions on it. Missing here: it ends the build.
    pub fn evaluator(&self) -> Result<CurveEvaluator3D> {
        Err(self.missing("SketchConicCurve.evaluator", "fusion"))
    }

    /// Its shape alone, without the thing itself.
    pub fn geometry(&self) -> Result<NurbsCurve3D> {
        self.exact()
    }
}

class!(SketchControlPointSpline: SketchCurve, SKETCH_CONTROL_POINT_SPLINE);

pub static SKETCH_CONTROL_POINT_SPLINE: Class = table!(
    fusion,
    "SketchControlPointSpline",
    Some(&SKETCH_CURVE),
    &[
        get("evaluator", |o| SketchControlPointSpline::of(o).evaluator().give()),
        get("geometry", |o| SketchControlPointSpline::of(o).geometry().give())
    ]
);

impl SketchControlPointSpline {
    /// What computes places and directions on it. Missing here: it ends the build.
    pub fn evaluator(&self) -> Result<CurveEvaluator3D> {
        Err(self.missing("SketchControlPointSpline.evaluator", "fusion"))
    }

    /// Its shape alone, without the thing itself.
    pub fn geometry(&self) -> Result<NurbsCurve3D> {
        self.exact()
    }
}

class!(SketchFixedSpline: SketchCurve, SKETCH_FIXED_SPLINE);

pub static SKETCH_FIXED_SPLINE: Class = table!(
    fusion,
    "SketchFixedSpline",
    Some(&SKETCH_CURVE),
    &[
        get("evaluator", |o| SketchFixedSpline::of(o).evaluator().give()),
        get("geometry", |o| SketchFixedSpline::of(o).geometry().give())
    ]
);

impl SketchFixedSpline {
    /// What computes places and directions on it. Missing here: it ends the build.
    pub fn evaluator(&self) -> Result<CurveEvaluator3D> {
        Err(self.missing("SketchFixedSpline.evaluator", "fusion"))
    }

    /// Its shape alone, without the thing itself.
    pub fn geometry(&self) -> Result<NurbsCurve3D> {
        self.exact()
    }
}

impl SketchFittedSpline {
    /// Its shape alone, without the thing itself.
    pub fn geometry(&self) -> Result<NurbsCurve3D> {
        self.exact()
    }

    /// Whether it ends where it begins.
    pub fn is_closed(&self) -> Result<bool> {
        match self.drawn()?.kind {
            CurveKind::Fitted { closed, .. } => Ok(closed),
            _ => Err(self.strange()),
        }
    }

    /// Sets whether it ends where it begins.
    pub fn set_is_closed(&self, is_closed: bool) -> Result<()> {
        let (id, curve) = self.curve()?;
        self.drawn()?;
        self.app()?.change(|session| {
            session.draw(id, |drawing| {
                if let CurveKind::Fitted { closed, .. } = &mut drawing.curves[curve].kind {
                    *closed = is_closed;
                }
            })
        })
    }
}

impl Collection for SketchPoints {
    type Part = SketchPoint;

    /// The origin is one of them. That it is the first is assumed.
    fn count(&self) -> Result<usize> {
        let id = self.sketch_id()?;
        self.app()?.read(|session| Ok(standing(&session.sketch(id)?.drawing).len()))
    }

    fn item(&self, index: usize) -> Result<SketchPoint> {
        let id = self.sketch_id()?;
        let number = self.app()?.read(|session| pick(&standing(&session.sketch(id)?.drawing), index))?;
        self.other(Item::SketchPoint(id, number))
    }
}

/// The numbers of the points that were not deleted.
fn standing(drawing: &Drawing) -> Vec<u32> {
    (0..drawing.points.len()).filter(|&point| drawing.has(Entity::Point(point))).map(|point| point as u32).collect()
}

impl SketchEntity {
    /// The rules that name it, not those that name only a point of it. They come in the order in which they were added,
    /// which is assumed for Fusion too.
    pub fn geometric_constraints(&self) -> Result<GeometricConstraintList> {
        self.of_solver_in_sketch()?;
        self.same()
    }

    /// Whether it stays where it is.
    pub fn is_fixed(&self) -> Result<bool> {
        let (id, own) = self.of_solver_in_sketch()?;
        self.app()?.read(|session| {
            let sketch = session.sketch(id)?;
            let curve = if let Entity::Curve(number) = own { sketch.drawing.curves.get(number) } else { None };
            let origin = own == Entity::Point(SketchNode::ORIGIN as usize);
            Ok(origin || curve.is_some_and(|curve| curve.reference) || sketch.rules.fixed.contains(&own))
        })
    }

    /// Sets whether it stays where it is.
    pub fn set_is_fixed(&self, is_fixed: bool) -> Result<()> {
        let (id, own) = self.of_solver_in_sketch()?;
        self.app()?.change(|session| {
            session.change_rules(id, |rules| {
                rules.fixed.retain(|entity| *entity != own);
                if is_fixed {
                    rules.fixed.push(own);
                }
                Ok(())
            })
        })
    }
}

impl GeometricConstraint {
    /// Takes it out of the design.
    pub fn delete_me(&self) -> Result<bool> {
        let Item::Constraint(id, number) = *self.item() else {
            return Err(self.strange());
        };
        self.app()?.change(|session| {
            session.change_rules(id, |rules| match rules.constraints.get_mut(number as usize) {
                Some(constraint) if constraint.is_some() => {
                    *constraint = None;
                    Ok(())
                }
                _ => Err(Error::refused("the constraint is no longer valid")),
            })
        })?;
        Ok(true)
    }
}

class!(GeometricConstraintList: Base, GEOMETRIC_CONSTRAINT_LIST);

pub static GEOMETRIC_CONSTRAINT_LIST: Class = table!(
    fusion,
    "GeometricConstraintList",
    Some(&BASE),
    &[
        get("count", |o| GeometricConstraintList::of(o).count().give()),
        call("item", &["index"], |o, a| GeometricConstraintList::of(o).at(a.at(0)?).give())
    ]
);

impl Collection for GeometricConstraintList {
    type Part = GeometricConstraint;

    fn count(&self) -> Result<usize> {
        Ok(self.rules()?.1.len())
    }

    fn item(&self, index: usize) -> Result<GeometricConstraint> {
        let (id, rules) = self.rules()?;
        let (number, rule) = pick(&rules, index)?;
        let item = Item::Constraint(id, number);
        let own = match rule {
            Constraint::Coincident(..) => self.other::<CoincidentConstraint>(item)?.base().clone(),
            Constraint::Concentric(..) => self.other::<ConcentricConstraint>(item)?.base().clone(),
            Constraint::Equal(..) => self.other::<EqualConstraint>(item)?.base().clone(),
            Constraint::Horizontal(_) => self.other::<HorizontalConstraint>(item)?.base().clone(),
            Constraint::HorizontalPoints(..) => self.other::<HorizontalPointsConstraint>(item)?.base().clone(),
            Constraint::MidPoint(..) => self.other::<MidPointConstraint>(item)?.base().clone(),
            Constraint::Parallel(..) => self.other::<ParallelConstraint>(item)?.base().clone(),
            Constraint::Perpendicular(..) => self.other::<PerpendicularConstraint>(item)?.base().clone(),
            Constraint::Symmetric(..) => self.other::<SymmetryConstraint>(item)?.base().clone(),
            Constraint::Tangent(..) => self.other::<TangentConstraint>(item)?.base().clone(),
            Constraint::Vertical(_) => self.other::<VerticalConstraint>(item)?.base().clone(),
            Constraint::VerticalPoints(..) => self.other::<VerticalPointsConstraint>(item)?.base().clone(),
            other => return Err(self.missing(&format!("the class of the rule {other:?}"), "fusion")),
        };
        Ok(GeometricConstraint::of(&own))
    }
}

impl GeometricConstraintList {
    /// The sketch, and the rules with their numbers in it. They are looked up at every call, so the list gets shorter
    /// when one is deleted.
    fn rules(&self) -> Result<(SketchId, Vec<(u32, Constraint)>)> {
        let (id, own) = SketchEntity::of(self).of_solver_in_sketch()?;
        let rules = self.app()?.read(|session| {
            let all = session.sketch(id)?.rules.constraints.iter().zip(0..);
            let named = all.filter_map(|(rule, number)| Some((number, rule.clone()?)));
            Ok(named.filter(|(_, rule)| rule.entities().contains(&own)).collect())
        })?;
        Ok((id, rules))
    }
}

impl GeometricConstraints {
    /// Keeps two lines at a right angle.
    pub fn add_perpendicular(&self, line_one: &SketchLine, line_two: &SketchLine) -> Result<PerpendicularConstraint> {
        self.hold(Constraint::Perpendicular(line_one.number_in(self)?, line_two.number_in(self)?))
    }

    /// Not in Fusion's definition files any more.
    pub fn add_offset(
        &self,
        _curves: &[SketchCurve],
        _offset: &ValueInput,
        _direction_point: &Point3D,
    ) -> Result<OffsetConstraint> {
        Err(self.missing("GeometricConstraints.addOffset", "fusion"))
    }
}

class!(OffsetConstraint: GeometricConstraint, OFFSET_CONSTRAINT);

pub static OFFSET_CONSTRAINT: Class = table!(fusion, "OffsetConstraint", Some(&GEOMETRIC_CONSTRAINT), &[]);

class!(PerpendicularConstraint: GeometricConstraint, PERPENDICULAR_CONSTRAINT);

pub static PERPENDICULAR_CONSTRAINT: Class =
    table!(fusion, "PerpendicularConstraint", Some(&GEOMETRIC_CONSTRAINT), &[]);
