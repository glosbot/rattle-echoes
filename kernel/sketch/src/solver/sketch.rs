// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the solver works on: a sketch as plain data.

use std::sync::Arc;

use geom::Segment;
use num::Vec2;

/// A place in `Sketch::points`.
pub type PointId = usize;
/// A place in `Sketch::curves`.
pub type CurveId = usize;

/// A sketch as plain data: positions in its plane, what holds them together and which sizes they have. Curves share
/// their points, so an outline needs no constraint to stay closed. Construction geometry counts like any other.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sketch {
    /// Named by their place in this list, see `PointId`.
    pub points: Vec<Point>,
    /// Named by their place in this list, see `CurveId`.
    pub curves: Vec<Curve>,
    /// What holds points and curves together.
    pub constraints: Vec<Constraint>,
    /// Which sizes they have.
    pub dimensions: Vec<Dimension>,
}

/// A point of a sketch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// Its position in the plane, in millimetres.
    pub at: Vec2,
    /// The solver never moves it: the origin, projected geometry, and whatever the user has fixed.
    pub fixed: bool,
    /// It lies off the plane, as in a 3D sketch. It never moves, and no constraint can refer to it.
    pub outside: bool,
}

/// A curve of a sketch.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    /// What it is and which points it has.
    pub shape: Shape,
    /// Fixes its points and its sizes as well.
    pub fixed: bool,
}

/// The kinds of curves. Lengths are in millimetres, angles in radians.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// A straight line between two points.
    Line {
        /// Its first point.
        start: PointId,
        /// Its last point.
        end: PointId,
    },
    /// A whole circle.
    Circle {
        /// Its centre.
        centre: PointId,
        /// Above 0.
        radius: f64,
    },
    /// Counter-clockwise from start to end. Its radius follows from its points.
    Arc {
        /// Its centre, equally far from both ends.
        centre: PointId,
        /// Where it begins.
        start: PointId,
        /// Where it ends.
        end: PointId,
    },
    /// A whole ellipse or a piece of one.
    Ellipse {
        /// Its centre.
        centre: PointId,
        /// The angle of the first axis.
        direction: f64,
        /// The radius along the first axis, above 0.
        first: f64,
        /// The radius across it, above 0. It may be the larger one.
        second: f64,
        /// Where a piece begins and ends, counter-clockwise; the solver keeps them on the ellipse. `None` for the whole
        /// ellipse.
        ends: Option<(PointId, PointId)>,
    },
    /// A spline through its points.
    Fitted {
        /// In the order in which it passes them. A closed one does not repeat the first.
        points: Vec<PointId>,
        /// It returns to its first point without a kink.
        closed: bool,
        /// The angle at which it leaves its first point. `None` leaves that to the interpolation; a tangent constraint
        /// there turns `None` into an angle.
        start: Option<f64>,
        /// The angle at which it passes its last point, in the same way.
        end: Option<f64>,
    },
    /// A spline that is pulled by its points. When open it starts and ends in them and its inner knots are evenly
    /// spaced.
    Control {
        /// More than the degree.
        points: Vec<PointId>,
        /// At least 1.
        degree: usize,
        /// It returns to where it began.
        closed: bool,
    },
    /// A curve as it is, such as a projected edge, that lies in the plane. It never moves.
    Exact {
        /// The curve; x and y count.
        piece: Arc<Segment>,
        /// Where it begins.
        start: PointId,
        /// Where it ends.
        end: PointId,
    },
    /// Any other curve through these points. No constraint can refer to it.
    Unknown {
        /// They move like all others.
        points: Vec<PointId>,
    },
}

/// Something in a sketch that a constraint can refer to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entity {
    /// A point.
    Point(PointId),
    /// A curve.
    Curve(CurveId),
}

/// What has to hold. The kinds take what their comments say and refuse anything else.
#[derive(Clone, Debug, PartialEq)]
pub enum Constraint {
    /// A point on a point or on a curve. Lines, arcs and pieces of ellipses go on beyond their ends; splines do not.
    Coincident(PointId, Entity),
    /// The point is held at a place that need not be where it is drawn.
    Place(PointId, Vec2),
    /// A line, or the first axis of an ellipse, runs along the x axis.
    Horizontal(CurveId),
    /// A line, or the first axis of an ellipse, runs along the y axis.
    Vertical(CurveId),
    /// Two points have the same y.
    HorizontalPoints(PointId, PointId),
    /// Two points have the same x.
    VerticalPoints(PointId, PointId),
    /// Two lines or first axes of ellipses, in the same or in opposite directions.
    Parallel(CurveId, CurveId),
    /// Two curves that cross at a right angle: where they meet if they share a point, otherwise anywhere. For two lines
    /// only the directions count.
    Perpendicular(CurveId, CurveId),
    /// Two lines that lie on one.
    Collinear(CurveId, CurveId),
    /// Two circles, arcs or ellipses with the same centre.
    Concentric(CurveId, CurveId),
    /// The middle of a line, an arc, a piece of an ellipse or an open spline: as far from its start as from its end.
    MidPoint(PointId, CurveId),
    /// Two lines of the same length, two circles or arcs of the same radius, or two ellipses with the same radii.
    Equal(CurveId, CurveId),
    /// Two curves of any kind that are equally long.
    SameLength(CurveId, CurveId),
    /// Two curves that touch in the same direction: where they meet if they share a point, otherwise anywhere.
    Tangent(CurveId, CurveId),
    /// Tangent and equally bent where two curves meet; at least one of them is a spline or an ellipse.
    Smooth(CurveId, CurveId),
    /// Two points, or two curves of one kind, mirrored at a line. Lines may differ in length, arcs in their ends.
    Symmetric(Entity, Entity, CurveId),
    /// The corners of a regular polygon, in order.
    Polygon {
        /// Equally far from all corners.
        centre: PointId,
        /// At least three, in either direction.
        corners: Vec<PointId>,
    },
    /// Pairs of a line, a circle or an arc and its offset copy, all at the same distance. The offset of an ellipse or a
    /// spline is no such curve; `Aside` holds points at a distance from it.
    Offset(Vec<(CurveId, CurveId)>),
    /// Points that are all equally far from a curve, each on its side.
    Aside {
        /// Any curve but one the solver does not know.
        curve: CurveId,
        /// The distance is measured to the nearest place on the curve.
        points: Vec<PointId>,
    },
    /// Pairs of a point and its copy, turned around the centre by an angle.
    Turned {
        /// The point that they turn around.
        centre: PointId,
        /// Counter-clockwise, in radians.
        angle: f64,
        /// Each point with its copy.
        copies: Vec<(PointId, PointId)>,
    },
    /// Pairs of a point and its copy, all shifted by the same vector.
    Shifted {
        /// From each point to its copy, in millimetres.
        by: Vec2,
        /// Each point with its copy.
        copies: Vec<(PointId, PointId)>,
    },
    /// Copies in a row, each one step further. The step is free unless a dimension holds `Size::StepOf` or
    /// `Size::SpanOf`. Two of these make a grid.
    Row {
        /// A line that the row runs along, in either direction. `None` leaves the direction free.
        along: Option<CurveId>,
        /// Each a point or a curve with its copies in order. `None` leaves out a copy.
        sets: Vec<Vec<Option<Entity>>>,
    },
    /// Copies around a centre, each turned by one step more. The step is free unless a dimension holds it.
    Ring {
        /// The point that they turn around.
        centre: PointId,
        /// As in `Row`.
        sets: Vec<Vec<Option<Entity>>>,
    },
}

/// A size that a sketch has or shall have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dimension {
    /// What it measures.
    pub size: Size,
    /// In millimetres or radians, never negative. The solver ignores it in a driven dimension; see `Sketch::measure`.
    pub value: f64,
    /// A driving dimension holds its size, a driven one only measures.
    pub driving: bool,
}

/// The direction in which a distance is measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Along {
    /// The straight distance.
    Aligned,
    /// Along the x axis.
    Horizontal,
    /// Along the y axis.
    Vertical,
    /// Along a direction, given by its angle from the x axis in radians.
    Direction(f64),
    /// Along a line.
    Line(CurveId),
}

/// What a dimension can measure. It takes the side on which the sketch is, so no value is negative.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    /// From point to point.
    Distance {
        /// The first point.
        from: PointId,
        /// The second point.
        to: PointId,
        /// In which direction.
        along: Along,
    },
    /// From a line (or its continuation) to a point or to a parallel line.
    Offset {
        /// The line.
        line: CurveId,
        /// The point or the other line.
        to: Entity,
    },
    /// Between the directions of two lines or first axes of ellipses, from 0 to pi.
    Angle {
        /// The first line.
        one: CurveId,
        /// The second line.
        two: CurveId,
        /// Measures the angle beside it: the direction of the second line is reversed. `Sketch::angle_at` finds out which
        /// of the two the position of a text means.
        turned: bool,
    },
    /// Between a line, or the first axis of an ellipse, and the x axis, from 0 to pi.
    Slope(CurveId),
    /// Between the ways from one point to two others, from 0 to pi.
    AngleAt {
        /// Where the ways begin.
        corner: PointId,
        /// Where the first one leads.
        from: PointId,
        /// Where the second one leads.
        to: PointId,
    },
    /// The angle that an arc covers, from more than 0 to less than a whole turn.
    Sweep(CurveId),
    /// How long a curve of any kind is.
    Length(CurveId),
    /// Of a circle or an arc.
    Radius(CurveId),
    /// Of a circle or an arc.
    Diameter(CurveId),
    /// Of an ellipse, along its first axis.
    FirstRadius(CurveId),
    /// Of an ellipse, across its first axis.
    SecondRadius(CurveId),
    /// The gap between two concentric circles.
    Gap(CurveId, CurveId),
    /// The shortest way from a point or a curve to a curve. Lines, arcs and pieces of ellipses go on beyond their ends;
    /// splines do not. To a circle it runs along the line through its centre.
    Reach {
        /// The point or the curve that it starts from.
        from: Entity,
        /// It starts from the side of that curve that is further away.
        from_far: bool,
        /// The curve that it leads to.
        to: CurveId,
        /// It counts to the side of that curve that is further away: the way is then as long as possible.
        far: bool,
    },
    /// Twice the distance from a centre line, as on a turned part.
    AcrossAxis {
        /// The centre line.
        axis: CurveId,
        /// A point or a parallel line.
        to: Entity,
    },
    /// The distance of a `Constraint::Offset` or `Aside`, given by its place in `Sketch::constraints`.
    OffsetOf(usize),
    /// The step of a `Constraint::Row` in millimetres, or of a `Ring` in radians, given in the same way.
    StepOf(usize),
    /// From the first to the last copy of a `Constraint::Row` or `Ring`.
    SpanOf(usize),
}

impl Shape {
    /// All its points, the centre first.
    pub fn points(&self) -> Vec<PointId> {
        match self {
            Shape::Line { start, end } => vec![*start, *end],
            Shape::Circle { centre, .. } => vec![*centre],
            Shape::Arc { centre, start, end } => vec![*centre, *start, *end],
            Shape::Ellipse { centre, ends, .. } => match *ends {
                Some((start, end)) => vec![*centre, start, end],
                None => vec![*centre],
            },
            Shape::Exact { start, end, .. } => vec![*start, *end],
            Shape::Fitted { points, .. } | Shape::Control { points, .. } | Shape::Unknown { points } => points.clone(),
        }
    }
}

impl Sketch {
    /// Adds a point that may move.
    pub fn point(&mut self, x: f64, y: f64) -> PointId {
        self.points.push(Point { at: Vec2::new(x, y), fixed: false, outside: false });
        self.points.len() - 1
    }

    /// Adds a point that never moves.
    pub fn fixed_point(&mut self, x: f64, y: f64) -> PointId {
        self.points.push(Point { at: Vec2::new(x, y), fixed: true, outside: false });
        self.points.len() - 1
    }

    /// Adds a curve that may move. Its points must be there already.
    pub fn curve(&mut self, shape: Shape) -> CurveId {
        self.curves.push(Curve { shape, fixed: false });
        self.curves.len() - 1
    }

    /// Adds a line.
    pub fn line(&mut self, start: PointId, end: PointId) -> CurveId {
        self.curve(Shape::Line { start, end })
    }

    /// Adds a circle.
    pub fn circle(&mut self, centre: PointId, radius: f64) -> CurveId {
        self.curve(Shape::Circle { centre, radius })
    }

    /// Adds an arc, counter-clockwise from start to end.
    pub fn arc(&mut self, centre: PointId, start: PointId, end: PointId) -> CurveId {
        self.curve(Shape::Arc { centre, start, end })
    }

    /// Adds a constraint and gives its place in the list.
    pub fn constrain(&mut self, constraint: Constraint) -> usize {
        self.constraints.push(constraint);
        self.constraints.len() - 1
    }

    /// Adds a driving dimension, in millimetres or radians, and gives its place in the list.
    pub fn dimension(&mut self, size: Size, value: f64) -> usize {
        self.dimensions.push(Dimension { size, value, driving: true });
        self.dimensions.len() - 1
    }
}
