// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::collection::pick;
use crate::curve::is_whole;
use crate::geometry::CM;
use crate::loft::assume;
use crate::table::table;
use crate::table::{Class, call, get, get_set};
use crate::{
    BASE, Base, BoundingBox3D, Collection, Error, Give, Item, Object, ObjectCollection, Point3D, Result, Sketch,
    SketchControlPointSpline, SketchEllipse, SketchEllipticalArc, SketchFixedSpline, SketchText, Take,
};
use ::sketch::solver::Entity;
use ::sketch::{Curve, CurveKind, Drawing};
use design::SketchId;
use geom::{Frame, Segment};
use num::Vec3;
use std::f64::consts::TAU;

/// Points of a round curve that are at most this much higher than each other, in millimetres, are level. It is what remains when
/// a place in the model is worked out in the axes of a sketch, and less than the 1e-5 mm up to which the kernel counts two
/// points as one.
pub(crate) const LEVEL: f64 = 1e-6;

class!(SketchCurves: Base, SKETCH_CURVES);

pub static SKETCH_CURVES: Class = table!(
    fusion,
    "SketchCurves",
    Some(&BASE),
    &[
        get("count", |o| SketchCurves::of(o).count().give()),
        call("item", &["index"], |o, a| SketchCurves::of(o).at(a.at(0)?).give()),
        get("sketchArcs", |o| SketchCurves::of(o).sketch_arcs().give()),
        get("sketchCircles", |o| SketchCurves::of(o).sketch_circles().give()),
        get("sketchEllipses", |o| SketchCurves::of(o).sketch_ellipses().give()),
        get("sketchFittedSplines", |o| SketchCurves::of(o).sketch_fitted_splines().give()),
        get("sketchLines", |o| SketchCurves::of(o).sketch_lines().give())
    ],
);

/// The curves of a sketch that are drawn in one way, by their numbers.
pub(crate) fn numbers(sketch: &Base, wanted: fn(&CurveKind) -> bool) -> Result<Vec<u32>> {
    let id = sketch.sketch_id()?;
    sketch.app()?.read(|session| {
        let curves = &session.sketch(id)?.drawing.curves;
        Ok((0..curves.len() as u32).filter(|i| wanted(&curves[*i as usize].kind)).collect())
    })
}

/// Projected curves count with those that look like them.
fn is_line(kind: &CurveKind) -> bool {
    match kind {
        CurveKind::Exact { curve, .. } => matches!(curve.curve, geom::Curve::Line { .. }),
        _ => matches!(kind, CurveKind::Line { .. }),
    }
}

fn is_arc(kind: &CurveKind) -> bool {
    match kind {
        CurveKind::Exact { curve, .. } => matches!(curve.curve, geom::Curve::Circle { .. }) && !is_whole(curve),
        _ => matches!(kind, CurveKind::Arc { .. }),
    }
}

fn is_circle(kind: &CurveKind) -> bool {
    match kind {
        CurveKind::Exact { curve, .. } => matches!(curve.curve, geom::Curve::Circle { .. }) && is_whole(curve),
        _ => matches!(kind, CurveKind::Circle { .. }),
    }
}

fn is_fitted(kind: &CurveKind) -> bool {
    matches!(kind, CurveKind::Fitted { .. })
}

/// False for the empty place of a deleted curve.
fn is_there(kind: &CurveKind) -> bool {
    !matches!(kind, CurveKind::Gone)
}

/// Where a point of a sketch is, in the axes of the sketch. Refused when it was deleted.
pub(crate) fn place_of(drawing: &Drawing, number: u32) -> Result<Vec3> {
    check(drawing, Entity::Point(number as usize))?;
    pick(&drawing.points, number as usize)
}

/// Refused when a curve or a point was deleted.
pub(crate) fn check(drawing: &Drawing, own: Entity) -> Result<()> {
    if drawing.has(own) {
        return Ok(());
    }
    let what = if matches!(own, Entity::Curve(_)) { "curve" } else { "point" };
    Err(Error::refused(format!("the {what} of the sketch is no longer valid")))
}

impl Collection for SketchCurves {
    type Part = SketchCurve;

    fn count(&self) -> Result<usize> {
        Ok(numbers(self, is_there)?.len())
    }

    fn item(&self, index: usize) -> Result<SketchCurve> {
        self.numbered(pick(&numbers(self, is_there)?, index)?)
    }
}

impl SketchCurves {
    /// The curve that has this number in the drawing. Its place in the list is another one once curves were deleted.
    pub(crate) fn numbered(&self, number: u32) -> Result<SketchCurve> {
        let id = self.sketch_id()?;
        let kind = self.app()?.read(|session| pick(&session.sketch(id)?.drawing.curves, number as usize))?.kind;
        let item = Item::SketchCurve(id, number);
        let curve = match &kind {
            kind if is_line(kind) => self.other::<SketchLine>(item)?.base().clone(),
            kind if is_arc(kind) => self.other::<SketchArc>(item)?.base().clone(),
            kind if is_circle(kind) => self.other::<SketchCircle>(item)?.base().clone(),
            CurveKind::Ellipse { ends: None, .. } => self.other::<SketchEllipse>(item)?.base().clone(),
            CurveKind::Ellipse { .. } => self.other::<SketchEllipticalArc>(item)?.base().clone(),
            CurveKind::Fitted { .. } => self.other::<SketchFittedSpline>(item)?.base().clone(),
            CurveKind::Control { .. } => self.other::<SketchControlPointSpline>(item)?.base().clone(),
            _ => self.other::<SketchFixedSpline>(item)?.base().clone(),
        };
        Ok(SketchCurve::of(&curve))
    }

    /// Its straight lines.
    pub fn sketch_lines(&self) -> Result<SketchLines> {
        self.other(Item::Sketch(self.sketch_id()?))
    }

    /// Its arcs.
    pub fn sketch_arcs(&self) -> Result<SketchArcs> {
        self.same()
    }

    /// Its circles.
    pub fn sketch_circles(&self) -> Result<SketchCircles> {
        self.same()
    }

    /// Its splines through points.
    pub fn sketch_fitted_splines(&self) -> Result<SketchFittedSplines> {
        self.same()
    }
}

class!(
    /// A point, a curve or a text of a sketch.
    SketchEntity: Base, SKETCH_ENTITY
);

pub static SKETCH_ENTITY: Class = table!(
    fusion,
    "SketchEntity",
    Some(&BASE),
    &[
        get("boundingBox", |o| SketchEntity::of(o).bounding_box().give()),
        call("deleteMe", &[], |o, _| SketchEntity::of(o).delete_me().give()),
        get("geometricConstraints", |o| SketchEntity::of(o).geometric_constraints().give()),
        get_set(
            "isFixed",
            |o| SketchEntity::of(o).is_fixed().give(),
            |o, a| SketchEntity::of(o).set_is_fixed(a.at(0)?)
        ),
        get("parentSketch", |o| SketchEntity::of(o).parent_sketch().give())
    ],
);

impl SketchEntity {
    /// The sketch that it is in.
    pub fn parent_sketch(&self) -> Result<Sketch> {
        match self.item() {
            Item::SketchCurve(id, _) | Item::SketchPoint(id, _) | Item::SketchText(id, _) => {
                self.other(Item::Sketch(*id))
            }
            _ => Err(self.strange()),
        }
    }

    /// In the axes of the sketch.
    pub fn bounding_box(&self) -> Result<BoundingBox3D> {
        if let Some(point) = SketchPoint::cast(self) {
            let place = point.geometry()?;
            return BoundingBox3D::between(&place, &place);
        }
        if let Some(text) = SketchText::cast(self) {
            return text.bounds();
        }
        let segment = SketchCurve::of(self).segment()?;
        if let geom::Curve::Spline(_) = segment.curve {
            return Err(self.missing("the box around a spline", "body"));
        }
        let (low, high) = segment.bounds();
        BoundingBox3D::between(&Point3D::from_mm(low), &Point3D::from_mm(high))
    }

    /// A curve goes with the points that hang on nothing else, and with the constraints and dimensions of all of them.
    /// The origin, and a point that a curve hangs on, are refused; Fusion may answer false there.
    pub fn delete_me(&self) -> Result<bool> {
        if let Some(text) = SketchText::cast(self) {
            return text.erase();
        }
        let (id, own) = self.of_solver_in_sketch()?;
        self.app()?.change(|session| session.erase(id, own))?;
        Ok(true)
    }
}

class!(SketchCurve: SketchEntity, SKETCH_CURVE);

pub static SKETCH_CURVE: Class = table!(
    fusion,
    "SketchCurve",
    Some(&SKETCH_ENTITY),
    &[
        call("extend", &["endPoint", "createConstraints?"], |o, a| {
            SketchCurve::of(o).extend(&a.at(0)?, a.or(1, true)?).give()
        }),
        get_set(
            "isConstruction",
            |o| SketchCurve::of(o).is_construction().give(),
            |o, a| SketchCurve::of(o).set_is_construction(a.at(0)?),
        ),
        get("length", |o| SketchCurve::of(o).length().give()),
    ],
);

impl SketchCurve {
    pub(crate) fn curve(&self) -> Result<(SketchId, usize)> {
        match self.item() {
            Item::SketchCurve(id, curve) => Ok((*id, *curve as usize)),
            _ => Err(self.strange()),
        }
    }

    /// As the kernel draws it, in the axes of the sketch.
    pub(crate) fn segment(&self) -> Result<Segment> {
        let (id, curve) = self.curve()?;
        self.app()?.read(|session| session.kernel.segment(&session.sketch(id)?.drawing, curve as u32))
    }

    pub(crate) fn drawn(&self) -> Result<Curve> {
        let (id, curve) = self.curve()?;
        self.app()?.read(|session| {
            let drawing = &session.sketch(id)?.drawing;
            check(drawing, Entity::Curve(curve))?;
            pick(&drawing.curves, curve)
        })
    }

    /// Construction curves help to draw. They bound no area.
    pub fn is_construction(&self) -> Result<bool> {
        Ok(self.drawn()?.construction)
    }

    /// Sets whether the curve only helps.
    pub fn set_is_construction(&self, is_construction: bool) -> Result<()> {
        let (id, curve) = self.curve()?;
        self.drawn()?;
        self.app()?.change(|session| session.draw(id, |drawing| drawing.curves[curve].construction = is_construction))
    }

    /// In centimetres, as the curve lies now: a dimension or a constraint that moved its points counts.
    pub fn length(&self) -> Result<f64> {
        self.drawn()?;
        Ok(self.segment()?.length() / CM)
    }

    /// Makes the end nearest to the point longer, up to the next curve.
    pub fn extend(&self, _end_point: &Point3D, _create_constraints: bool) -> Result<ObjectCollection> {
        Err(self.missing("SketchCurve.extend", "fusion"))
    }
}

class!(SketchLine: SketchCurve, SKETCH_LINE);

pub static SKETCH_LINE: Class = table!(
    fusion,
    "SketchLine",
    Some(&SKETCH_CURVE),
    &[
        get("endSketchPoint", |o| SketchLine::of(o).end_sketch_point().give()),
        get("geometry", |o| SketchLine::of(o).geometry().give()),
        get("startSketchPoint", |o| SketchLine::of(o).start_sketch_point().give())
    ],
);

impl SketchLine {
    fn end(&self, end: bool) -> Result<SketchPoint> {
        match self.drawn()?.kind {
            CurveKind::Line { start, end: last } | CurveKind::Exact { start, end: last, .. } => {
                self.other(Item::SketchPoint(self.curve()?.0, if end { last } else { start }))
            }
            _ => Err(self.strange()),
        }
    }

    /// The point where it begins. Another curve that ends there shares it.
    pub fn start_sketch_point(&self) -> Result<SketchPoint> {
        self.end(false)
    }

    /// The point where it ends. Another curve that begins there shares it.
    pub fn end_sketch_point(&self) -> Result<SketchPoint> {
        self.end(true)
    }
}

class!(
    /// The straight lines of a sketch.
    SketchLines: Base, SKETCH_LINES
);

pub static SKETCH_LINES: Class = table!(
    fusion,
    "SketchLines",
    Some(&BASE),
    &[
        call("addByTwoPoints", &["startPoint", "endPoint"], |o, a| {
            SketchLines::of(o).add_by_two_points(&a.at::<Base>(0)?, &a.at::<Base>(1)?).give()
        }),
        call("addTwoPointRectangle", &["pointOne", "pointTwo"], |o, a| {
            SketchLines::of(o).add_two_point_rectangle(&a.at::<Base>(0)?, &a.at::<Base>(1)?).give()
        }),
        get("count", |o| SketchLines::of(o).count().give()),
        call("item", &["index"], |o, a| SketchLines::of(o).at(a.at(0)?).give()),
    ],
);

impl SketchLines {
    /// Each end is a `Point3D` or a `SketchPoint`. A line that starts at a sketch point hangs on it.
    pub fn add_by_two_points(&self, start_point: &impl Object, end_point: &impl Object) -> Result<SketchLine> {
        self.chain(&[Corner::of(start_point)?, Corner::of(end_point)?], false)?.item(0)
    }

    /// The four lines run around from the first corner. They share their corners.
    pub fn add_two_point_rectangle(&self, point_one: &impl Object, point_two: &impl Object) -> Result<SketchLineList> {
        let (one, two) = (Corner::of(point_one)?, Corner::of(point_two)?);
        let (a, b) = (one.place, two.place);
        if a.x == b.x || a.y == b.y {
            return Err(Error::refused("the two corners of the rectangle lie on one line"));
        }
        self.chain(&[one, Corner::new(Vec3 { x: b.x, ..a }), two, Corner::new(Vec3 { x: a.x, ..b })], true)
    }

    /// Lines from point to point, and back to the first one if `closed`.
    fn chain(&self, corners: &[Corner], closed: bool) -> Result<SketchLineList> {
        let count = if closed { corners.len() } else { corners.len() - 1 };
        let lines = draw(self, corners, |drawing, points| {
            let first = drawing.curves.len() as u32;
            for i in 0..count {
                add(drawing, CurveKind::Line { start: points[i], end: points[(i + 1) % points.len()] });
            }
            first..drawing.curves.len() as u32
        })?;
        let id = self.sketch_id()?;
        let lines = lines.map(|line| self.other::<SketchLine>(Item::SketchCurve(id, line))?.give());
        self.other(Item::list(lines.collect::<Result<_>>()?))
    }
}

/// Draws on the points of these corners. Points of the sketch are shared, the others are new.
pub(crate) fn draw<T>(sketch: &Base, corners: &[Corner], change: impl FnOnce(&mut Drawing, &[u32]) -> T) -> Result<T> {
    let id = sketch.sketch_id()?;
    if corners.iter().any(|c| c.shared.is_some_and(|(other, _)| other != id)) {
        return Err(Error::refused("a curve cannot hang on a point of another sketch"));
    }
    sketch.app()?.change(|session| {
        session.draw(id, |drawing| {
            let place = |c: &Corner| c.shared.map_or_else(|| drawing.point(c.place), |(_, number)| number);
            let points: Vec<u32> = corners.iter().map(place).collect();
            change(drawing, &points)
        })
    })
}

pub(crate) fn add(drawing: &mut Drawing, kind: CurveKind) -> u32 {
    drawing.curves.push(Curve { kind, construction: false, reference: false });
    drawing.curves.len() as u32 - 1
}

/// Where a curve begins or ends, or its centre.
#[derive(Clone, Copy)]
pub(crate) struct Corner {
    /// In the axes of the sketch, in millimetres.
    pub(crate) place: Vec3,
    /// The point of a sketch that the curve hangs on.
    shared: Option<(SketchId, u32)>,
}

impl Corner {
    fn new(place: Vec3) -> Corner {
        Corner { place, shared: None }
    }

    pub(crate) fn of(point: &impl Object) -> Result<Corner> {
        if let Some(point) = SketchPoint::cast(point) {
            let Item::SketchPoint(id, number) = *point.item() else {
                return Err(point.strange());
            };
            return Ok(Corner { place: point.geometry()?.mm()?, shared: Some((id, number)) });
        }
        match Point3D::cast(point) {
            Some(point) => Ok(Corner::new(point.mm()?)),
            None => Err(Error::argument(format!("Point3D is needed here, not {}", point.base().class().name))),
        }
    }
}

impl Collection for SketchLines {
    type Part = SketchLine;

    fn count(&self) -> Result<usize> {
        Ok(numbers(self, is_line)?.len())
    }

    fn item(&self, index: usize) -> Result<SketchLine> {
        self.other(Item::SketchCurve(self.sketch_id()?, pick(&numbers(self, is_line)?, index)?))
    }
}

class!(
    /// Several lines that were made together.
    SketchLineList: Base, SKETCH_LINE_LIST
);

pub static SKETCH_LINE_LIST: Class = table!(
    fusion,
    "SketchLineList",
    Some(&BASE),
    &[
        get("count", |o| SketchLineList::of(o).count().give()),
        call("item", &["index"], |o, a| SketchLineList::of(o).at(a.at(0)?).give()),
    ],
);

impl Collection for SketchLineList {
    type Part = SketchLine;

    fn count(&self) -> Result<usize> {
        Ok(self.list()?.borrow().len())
    }

    fn item(&self, index: usize) -> Result<SketchLine> {
        SketchLine::take(&pick(&self.list()?.borrow(), index)?)
    }
}

class!(SketchArcs: Base, SKETCH_ARCS);

pub static SKETCH_ARCS: Class = table!(
    fusion,
    "SketchArcs",
    Some(&BASE),
    &[
        call("addByCenterStartSweep", &["centerPoint", "startPoint", "sweepAngle"], |o, a| {
            SketchArcs::of(o).add_by_center_start_sweep(&a.at::<Base>(0)?, &a.at::<Base>(1)?, a.at(2)?).give()
        }),
        call("addByThreePoints", &["startPoint", "point", "endPoint"], |o, a| {
            SketchArcs::of(o).add_by_three_points(&a.at::<Base>(0)?, &a.at(1)?, &a.at::<Base>(2)?).give()
        }),
        call(
            "addFillet",
            &["firstEntity", "firstEntityPoint", "secondEnitity", "secondEntityPoint", "radius"],
            |o, a| SketchArcs::of(o).add_fillet(&a.at(0)?, &a.at(1)?, &a.at(2)?, &a.at(3)?, a.at(4)?).give(),
        ),
        get("count", |o| SketchArcs::of(o).count().give()),
        call("item", &["index"], |o, a| SketchArcs::of(o).at(a.at(0)?).give()),
    ],
);

impl SketchArcs {
    /// Counter-clockwise for a positive angle, and always level with the plane of the sketch.
    pub fn add_by_center_start_sweep(
        &self,
        center_point: &impl Object,
        start_point: &impl Object,
        sweep_angle: f64,
    ) -> Result<SketchArc> {
        let (centre, start) = (Corner::of(center_point)?, Corner::of(start_point)?);
        let from = start.place - centre.place;
        if sweep_angle.abs() < 1e-12 || !sweep_angle.is_finite() || from.length() < 1e-9 {
            return Err(Error::refused("the arc has no length"));
        }
        if sweep_angle.abs() > TAU - 1e-9 {
            return Err(self.missing("an arc that goes all the way around", "fusion"));
        }
        if from.z.abs() > LEVEL {
            return Err(self.missing("an arc that begins higher or lower than its centre", "fusion"));
        }
        let (sin, cos) = sweep_angle.sin_cos();
        let to = Vec3::new(from.x * cos - from.y * sin, from.x * sin + from.y * cos, 0.0);
        self.add_arc([centre, start, Corner::new(centre.place + to)], sweep_angle < 0.0)
    }

    /// Between a start and an end around a centre. Every arc of a sketch runs counter-clockwise, so one that is drawn
    /// the other way has its ends changed.
    fn add_arc(&self, centre_and_ends: [Corner; 3], clockwise: bool) -> Result<SketchArc> {
        let arc = draw(self, &centre_and_ends, |drawing, points| {
            let (start, end) = if clockwise { (points[2], points[1]) } else { (points[1], points[2]) };
            add(drawing, CurveKind::Arc { centre: points[0], start, end })
        })?;
        self.other(Item::SketchCurve(self.sketch_id()?, arc))
    }

    /// From the first to the last, through the one between. When the three are not level it is an arc in space, which
    /// borders no area.
    pub fn add_by_three_points(
        &self,
        start_point: &impl Object,
        point: &Point3D,
        end_point: &impl Object,
    ) -> Result<SketchArc> {
        let (start, end) = (Corner::of(start_point)?, Corner::of(end_point)?);
        let (u, v) = (point.mm()? - start.place, end.place - start.place);
        if u.z.abs().max(v.z.abs()) > LEVEL {
            return self.add_arc_in_space(start, u, end);
        }
        let turn = u.cross(v).z;
        if turn.abs() <= 1e-12 * u.dot(u).max(v.dot(v)) {
            return Err(Error::refused("the three points of the arc lie on one line"));
        }
        let (uu, vv) = (u.dot(u) / (2.0 * turn), v.dot(v) / (2.0 * turn));
        let centre = Corner::new(start.place + Vec3::new(v.y * uu - u.y * vv, u.x * vv - v.x * uu, 0.0));
        self.add_arc([centre, start, end], turn < 0.0)
    }

    /// `through` leads from the start to another point of the arc. That Fusion too lets it run from the first point to the
    /// last, by the right hand around its normal, is assumed.
    fn add_arc_in_space(&self, start: Corner, through: Vec3, end: Corner) -> Result<SketchArc> {
        let way = end.place - start.place;
        let normal = through.cross(way);
        let square = normal.dot(normal);
        if square.sqrt() <= 1e-12 * through.dot(through).max(way.dot(way)) {
            return Err(Error::refused("the three points of the arc lie on one line"));
        }
        // The point that is equally far from all three
        let out = (way * through.dot(through) - through * way.dot(way)).cross(normal) * (0.5 / square);
        let frame = Frame::new(start.place + out, normal, -out).ok_or_else(|| Error::broken("an arc has no plane"))?;
        let last = frame.local(end.place);
        let curve = geom::Curve::Circle { frame, radius: out.length() };
        let curve = Segment { curve, start: 0.0, end: last.y.atan2(last.x).rem_euclid(TAU) };
        let arc = draw(self, &[start, end], |drawing, points| {
            add(drawing, CurveKind::Exact { curve, start: points[0], end: points[1] })
        })?;
        self.other(Item::SketchCurve(self.sketch_id()?, arc))
    }

    /// Rounds the corner of two lines and trims both. The points lie near the parts that stay, or on the corner where
    /// the lines meet in their ends.
    pub fn add_fillet(
        &self,
        first_entity: &SketchCurve,
        first_entity_point: &Point3D,
        second_entity: &SketchCurve,
        second_entity_point: &Point3D,
        radius: f64,
    ) -> Result<SketchArc> {
        let id = self.sketch_id()?;
        let first = (first_entity.number_in(self)? as u32, first_entity_point.mm()?);
        let second = (second_entity.number_in(self)? as u32, second_entity_point.mm()?);
        let arc = self.app()?.change(|session| session.round_corner(id, first, second, radius * CM))?;
        self.other(Item::SketchCurve(id, arc))
    }
}

impl Collection for SketchArcs {
    type Part = SketchArc;

    fn count(&self) -> Result<usize> {
        Ok(numbers(self, is_arc)?.len())
    }

    fn item(&self, index: usize) -> Result<SketchArc> {
        self.other(Item::SketchCurve(self.sketch_id()?, pick(&numbers(self, is_arc)?, index)?))
    }
}

class!(SketchArc: SketchCurve, SKETCH_ARC);

pub static SKETCH_ARC: Class = table!(
    fusion,
    "SketchArc",
    Some(&SKETCH_CURVE),
    &[
        get("centerSketchPoint", |o| SketchArc::of(o).center_sketch_point().give()),
        get("endSketchPoint", |o| SketchArc::of(o).end_sketch_point().give()),
        get("geometry", |o| SketchArc::of(o).geometry().give()),
        get("startSketchPoint", |o| SketchArc::of(o).start_sketch_point().give())
    ]
);

class!(SketchCircles: Base, SKETCH_CIRCLES);

pub static SKETCH_CIRCLES: Class = table!(
    fusion,
    "SketchCircles",
    Some(&BASE),
    &[
        call("addByCenterRadius", &["centerPoint", "radius"], |o, a| {
            SketchCircles::of(o).add_by_center_radius(&a.at::<Base>(0)?, a.at(1)?).give()
        }),
        get("count", |o| SketchCircles::of(o).count().give()),
        call("item", &["index"], |o, a| SketchCircles::of(o).at(a.at(0)?).give()),
    ],
);

impl SketchCircles {
    /// Draws a circle around a place or a point. The radius is in centimetres.
    pub fn add_by_center_radius(&self, center_point: &impl Object, radius: f64) -> Result<SketchCircle> {
        let radius = radius * CM;
        if radius <= 0.0 || !radius.is_finite() {
            return Err(Error::refused("the circle needs a radius above 0"));
        }
        let circle = draw(self, &[Corner::of(center_point)?], |drawing, points| {
            add(drawing, CurveKind::Circle { centre: points[0], radius })
        })?;
        self.other(Item::SketchCurve(self.sketch_id()?, circle))
    }
}

impl Collection for SketchCircles {
    type Part = SketchCircle;

    fn count(&self) -> Result<usize> {
        Ok(numbers(self, is_circle)?.len())
    }

    fn item(&self, index: usize) -> Result<SketchCircle> {
        self.other(Item::SketchCurve(self.sketch_id()?, pick(&numbers(self, is_circle)?, index)?))
    }
}

class!(SketchCircle: SketchCurve, SKETCH_CIRCLE);

pub static SKETCH_CIRCLE: Class = table!(
    fusion,
    "SketchCircle",
    Some(&SKETCH_CURVE),
    &[
        get("area", |o| SketchCircle::of(o).area().give()),
        get("centerSketchPoint", |o| SketchCircle::of(o).center_sketch_point().give()),
        get("geometry", |o| SketchCircle::of(o).geometry().give()),
        get("radius", |o| SketchCircle::of(o).radius().give())
    ],
);

impl SketchCircle {
    /// The point in its middle. It can be shared with other curves.
    pub fn center_sketch_point(&self) -> Result<SketchPoint> {
        match self.drawn()?.kind {
            CurveKind::Circle { centre, .. } => self.other(Item::SketchPoint(self.curve()?.0, centre)),
            _ => Err(self.strange()),
        }
    }

    /// Its radius in centimetres.
    pub fn radius(&self) -> Result<f64> {
        match self.drawn()?.kind {
            CurveKind::Circle { radius, .. } => Ok(radius / CM),
            CurveKind::Exact { curve: Segment { curve: geom::Curve::Circle { radius, .. }, .. }, .. } => {
                Ok(radius / CM)
            }
            _ => Err(self.strange()),
        }
    }
}

class!(SketchFittedSplines: Base, SKETCH_FITTED_SPLINES);

pub static SKETCH_FITTED_SPLINES: Class = table!(
    fusion,
    "SketchFittedSplines",
    Some(&BASE),
    &[
        call("add", &["fitPoints"], |o, a| SketchFittedSplines::of(o).add(&a.at(0)?).give()),
        get("count", |o| SketchFittedSplines::of(o).count().give()),
        call("item", &["index"], |o, a| SketchFittedSplines::of(o).at(a.at(0)?).give())
    ],
);

/// With how few points a fitted spline was still compared with Fusion.
const MEASURED: usize = 32;

/// Whether all points lie in one plane, whichever that is.
fn in_one_plane(places: &[Vec3]) -> bool {
    let farthest = |away: &dyn Fn(Vec3) -> Vec3| {
        places.iter().map(|&p| away(p)).max_by(|a, b| a.length().total_cmp(&b.length())).and_then(Vec3::unit)
    };
    let from_first = |p: Vec3| p - places[0];
    let Some(along) = farthest(&from_first) else { return true };
    let Some(across) = farthest(&|p| from_first(p).cross(along)) else { return true };
    places.iter().all(|&p| from_first(p).dot(across).abs() < LEVEL)
}

impl SketchFittedSplines {
    /// A smooth curve through all points of the collection, in their order.
    pub fn add(&self, fit_points: &ObjectCollection) -> Result<SketchFittedSpline> {
        let corners = fit_points.all()?.iter().map(Corner::of).collect::<Result<Vec<_>>>()?;
        if corners.len() < 2 {
            return Err(Error::refused("a spline needs at least two points"));
        }
        let id = self.sketch_id()?;
        let spline = draw(self, &corners, |drawing, points| {
            add(drawing, CurveKind::Fitted { points: points.to_vec(), closed: false, directions: [None, None] })
        })?;
        let places: Vec<Vec3> = corners.iter().map(|corner| corner.place).collect();
        self.app()?.change(|session| {
            match places.len() {
                2 => assume(session, "a fitted spline through two points"),
                3..MEASURED => assume(session, "a fitted spline through few points"),
                _ => {}
            }
            if !in_one_plane(&places) {
                assume(session, "a fitted spline whose points do not lie in one plane");
            }
            Ok(())
        })?;
        self.other(Item::SketchCurve(id, spline))
    }
}

impl Collection for SketchFittedSplines {
    type Part = SketchFittedSpline;

    fn count(&self) -> Result<usize> {
        Ok(numbers(self, is_fitted)?.len())
    }

    fn item(&self, index: usize) -> Result<SketchFittedSpline> {
        self.other(Item::SketchCurve(self.sketch_id()?, pick(&numbers(self, is_fitted)?, index)?))
    }
}

class!(SketchFittedSpline: SketchCurve, SKETCH_FITTED_SPLINE);

pub static SKETCH_FITTED_SPLINE: Class = table!(
    fusion,
    "SketchFittedSpline",
    Some(&SKETCH_CURVE),
    &[
        get("geometry", |o| SketchFittedSpline::of(o).geometry().give()),
        get_set(
            "isClosed",
            |o| SketchFittedSpline::of(o).is_closed().give(),
            |o, a| SketchFittedSpline::of(o).set_is_closed(a.at(0)?)
        )
    ]
);

class!(SketchPoints: Base, SKETCH_POINTS);

pub static SKETCH_POINTS: Class = table!(
    fusion,
    "SketchPoints",
    Some(&BASE),
    &[
        call("add", &["point"], |o, a| SketchPoints::of(o).add(&a.at(0)?).give()),
        get("count", |o| SketchPoints::of(o).count().give()),
        call("item", &["index"], |o, a| SketchPoints::of(o).at(a.at(0)?).give())
    ],
);

impl SketchPoints {
    /// Draws a point, in the coordinates of the sketch.
    pub fn add(&self, point: &Point3D) -> Result<SketchPoint> {
        let id = self.sketch_id()?;
        let place = point.mm()?;
        let number = self.app()?.change(|session| session.draw(id, |drawing| drawing.point(place)))?;
        self.other(Item::SketchPoint(id, number))
    }
}

class!(SketchPoint: SketchEntity, SKETCH_POINT);

pub static SKETCH_POINT: Class =
    table!(fusion, "SketchPoint", Some(&SKETCH_ENTITY), &[get("geometry", |o| SketchPoint::of(o).geometry().give())]);

impl SketchPoint {
    /// Where it is, in the coordinates of the sketch.
    pub fn geometry(&self) -> Result<Point3D> {
        let Item::SketchPoint(id, number) = *self.0.item() else {
            return Err(self.strange());
        };
        let place = self.app()?.read(|session| place_of(&session.sketch(id)?.drawing, number))?;
        Ok(Point3D::from_mm(place))
    }
}
