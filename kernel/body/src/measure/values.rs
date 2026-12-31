// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a person reads off one thing, or off two that they point at.

use super::apart::{Thing, apart, back};
use super::patch::MEET;
use super::{Patch, SAME};
use crate::{Body, measure};
use geom::{Curve, Segment, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::FRAC_PI_2;

/// Areas, volumes and lengths of splines are right to this part of them.
const PART: f64 = 1e-6;
/// Two directions that differ by less, in radians, are the same one. At 1 m that is 0.001 mm.
const PARALLEL: f64 = 1e-6;
/// How far the angle between two exact directions can be wrong, in radians.
const TURN: f64 = 1e-9;

/// What a [`Value`] tells, and in which unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quantity {
    /// The smallest distance, in mm; 0 where the two touch or overlap.
    Distance,
    /// Between the centres of two round things, in mm. A cylinder, a cone and an axis have a whole line of centres: from
    /// this line it is measured at a right angle, or where two lines that are not parallel come nearest to each other.
    CentreDistance,
    /// Between two planes, axes or straight edges, in radians from 0 to π/2. Which way they point makes no difference. A
    /// circle counts as its axis, as the hole does whose rim it is.
    Angle,
    /// Of a cylinder, a sphere, a circle, or of the ring and the tube of a torus, in mm.
    Radius,
    /// Of an edge, or of a cylinder or cone along its axis, in mm.
    Length,
    /// In mm².
    Area,
    /// In mm³.
    Volume,
}

/// Something measured on the exact surfaces and edges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Value {
    /// What was measured.
    pub quantity: Quantity,
    /// How much it is, in the unit of `quantity`.
    pub amount: f64,
    /// How far `amount` can be from that of the exact shape, in the same unit.
    pub within: f64,
    /// Where a drawing can show it: from here to there, in the coordinates to which the things were placed.
    pub points: Option<[Vec3; 2]>,
}

impl Value {
    fn new(quantity: Quantity, amount: f64, points: Option<[Vec3; 2]>) -> Value {
        let within = match quantity {
            Quantity::Angle => TURN,
            Quantity::Area | Quantity::Volume => PART * amount,
            _ => SAME,
        };
        Value { quantity, amount, within, points }
    }

    fn between(quantity: Quantity, points: [Vec3; 2]) -> Value {
        Value::new(quantity, (points[0] - points[1]).length(), Some(points))
    }
}

/// The values of one thing where `place` puts it:
///
/// | Thing | Values |
/// | --- | --- |
/// | solid | volume, area |
/// | surface body | area |
/// | cylinder | radius, length, area |
/// | cone | length, area |
/// | sphere | radius, area |
/// | torus | radius of the ring, radius of the tube, area |
/// | plane, spline surface | area |
/// | circle | radius, length |
/// | other edge | length |
///
/// Refused for a point and an axis, which have no size, and when `place` does more than to move and turn.
pub fn values(thing: &Thing, place: &Matrix) -> Result<Vec<Value>> {
    keeps_size(place)?;
    let mut values = match thing {
        Thing::Body { shapes, mesh, tree, .. } => {
            let whole = measure(shapes, &Body { mesh: (*mesh).clone(), solid: tree.closed })?;
            let volume = tree.closed.then(|| Value::new(Quantity::Volume, whole.volume, None));
            volume.into_iter().chain([Value::new(Quantity::Area, whole.area, None)]).collect()
        }
        Thing::Face { shapes, mesh, topology, face } => of_face(&Patch::new(shapes, mesh, topology, *face)?)?,
        Thing::Edge(edge) => of_edge(edge),
        Thing::Point(_) | Thing::Axis { .. } => return Err(Error::refused("a point and an axis have no size")),
    };
    for value in &mut values {
        value.points = value.points.map(|points| points.map(|p| place.point(p)));
    }
    Ok(values)
}

/// The values between two things, each with the matrix that puts it where it stands: the distance, that of their centres
/// where both are round or one is a point, and the angle where both have a direction.
///
/// Two axes have no distance, only the other two. Refused when a matrix does more than to move and turn.
pub fn values_between([one, two]: [(&Thing, &Matrix); 2]) -> Result<Vec<Value>> {
    keeps_size(one.1)?;
    keeps_size(two.1)?;
    let mut values = Vec::new();
    let mut beside = None;
    if !matches!((one.0, two.0), (Thing::Axis { .. }, Thing::Axis { .. })) {
        let place = if one.1 == two.1 { Matrix::IDENTITY } else { two.1.then(&back(one.1)) };
        let gap = apart(one.0, two.0, &place)?;
        let points = gap.points.map(|p| one.1.point(p));
        let is_rough = is_on_spline(one.0, gap.points[0]) || is_on_spline(two.0, back(&place).point(gap.points[1]));
        let within = if is_rough { MEET } else { SAME };
        values.push(Value { within, ..Value::new(Quantity::Distance, gap.distance, Some(points)) });
        beside = Some(points[0]);
    }
    let cores = [Core::of(one.0)?.at(one.1), Core::of(two.0)?.at(two.1)];
    values.extend(centres(&cores, beside).map(|points| Value::between(Quantity::CentreDistance, points)));
    values.extend(angle(&cores).map(|angle| Value::new(Quantity::Angle, angle, None)));
    Ok(values)
}

fn keeps_size(place: &Matrix) -> Result<()> {
    let refused = || Error::refused("only things that keep their size are measured");
    if place.even_scale() == Some(1.0) && place.origin.is_finite() { Ok(()) } else { Err(refused()) }
}

fn of_face(patch: &Patch) -> Result<Vec<Value>> {
    let area = Value::new(Quantity::Area, patch.face.area, None);
    let mut values = match patch.surface {
        Surface::Plane { .. } | Surface::Spline(_) => Vec::new(),
        Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } => {
            // How far the face goes along the axis.
            let along = Matrix { x: frame.x, y: frame.y, z: frame.z, origin: frame.origin };
            let bounds = patch.bounds(&back(&along))?;
            let [low, middle, high] =
                [bounds.min.z, bounds.middle().z, bounds.max.z].map(|height| frame.origin + frame.z * height);
            // The box is right to twice `SAME`.
            let is_rough = patch.loops.iter().flatten().any(|step| matches!(step.segment.curve, Curve::Spline(_)));
            let within = if is_rough { MEET } else { 2.0 * SAME };
            let length = Value { within, ..Value::between(Quantity::Length, [low, high]) };
            let radius = matches!(patch.surface, Surface::Cylinder { .. }).then(|| {
                let wall = patch.surface.point(patch.somewhere(middle)[0], bounds.middle().z);
                Value::between(Quantity::Radius, [middle, wall])
            });
            radius.into_iter().chain([length]).collect()
        }
        Surface::Sphere { frame, .. } => {
            let [u, v] = patch.somewhere(frame.origin);
            vec![Value::between(Quantity::Radius, [frame.origin, patch.surface.point(u, v)])]
        }
        Surface::Torus { frame, major, .. } => {
            let [u, v] = patch.somewhere(frame.origin);
            let tube = frame.origin + (frame.x * u.cos() + frame.y * u.sin()) * *major;
            let ring = Value::between(Quantity::Radius, [frame.origin, tube]);
            vec![ring, Value::between(Quantity::Radius, [tube, patch.surface.point(u, v)])]
        }
    };
    values.push(area);
    Ok(values)
}

fn of_edge(edge: &Segment) -> Vec<Value> {
    let length = Value::new(Quantity::Length, edge.length(), None);
    match &edge.curve {
        Curve::Line { .. } => vec![Value { points: Some([edge.start_point(), edge.end_point()]), ..length }],
        Curve::Circle { frame, .. } => {
            let middle = edge.curve.point((edge.start + edge.end) / 2.0);
            vec![Value::between(Quantity::Radius, [frame.origin, middle]), length]
        }
        Curve::Ellipse { .. } => vec![length],
        Curve::Spline(_) => vec![Value { within: (PART * length.amount).max(MEET), ..length }],
    }
}

impl Patch<'_> {
    /// The parameters of a place in the middle of that facet which is nearest to a point.
    fn somewhere(&self, p: Vec3) -> [f64; 2] {
        let middle = |[a, b, c]: [u32; 3]| (self.corner(a) + self.corner(b) + self.corner(c)) / 3.0;
        let nearest = self.triangles().map(middle).min_by(|a, b| (*a - p).length().total_cmp(&(*b - p).length()));
        let foot = self.ground().nearest(nearest.unwrap_or(p));
        [foot.u, foot.v]
    }
}

/// Whether a place, in the coordinates of the thing, lies on an edge that is a spline. Such an edge is less exact.
fn is_on_spline(thing: &Thing, p: Vec3) -> bool {
    let is_there = |edge: &Segment| {
        matches!(edge.curve, Curve::Spline(_)) && (edge.curve.point(edge.nearest(p)) - p).length() <= MEET
    };
    match thing {
        Thing::Body { topology, .. } => topology.edges.iter().any(|edge| is_there(&edge.curve)),
        Thing::Face { topology, face, .. } => {
            topology.edges.iter().any(|edge| edge.faces.contains(&(*face as u32)) && is_there(&edge.curve))
        }
        Thing::Edge(edge) => is_there(edge),
        Thing::Point(_) | Thing::Axis { .. } => false,
    }
}

/// What a thing is measured by when its centre or its direction counts.
#[derive(Clone, Copy)]
enum Core {
    /// Of a plane.
    Normal(Vec3),
    /// Of a straight edge.
    Direction(Vec3),
    /// A place on it, and its direction.
    Axis(Vec3, Vec3),
    /// The centre of a circle or a ring, and its axis.
    Ring(Vec3, Vec3),
    Centre(Vec3),
    Point(Vec3),
    None,
}

impl Core {
    fn of(thing: &Thing) -> Result<Core> {
        Ok(match thing {
            Thing::Body { .. } => Core::None,
            Thing::Face { shapes, mesh, topology, face } => match Patch::new(shapes, mesh, topology, *face)?.surface {
                Surface::Plane { frame } => Core::Normal(frame.z),
                Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } => Core::Axis(frame.origin, frame.z),
                Surface::Sphere { frame, .. } => Core::Centre(frame.origin),
                Surface::Torus { frame, .. } => Core::Ring(frame.origin, frame.z),
                Surface::Spline(_) => Core::None,
            },
            Thing::Edge(edge) => match &edge.curve {
                Curve::Line { direction, .. } => Core::Direction(*direction),
                Curve::Circle { frame, .. } | Curve::Ellipse { frame, .. } => Core::Ring(frame.origin, frame.z),
                Curve::Spline(_) => Core::None,
            },
            Thing::Point(p) => Core::Point(*p),
            Thing::Axis { origin, direction } => Core::Axis(*origin, *direction),
        })
    }

    fn at(self, place: &Matrix) -> Core {
        match self {
            Core::Normal(normal) => Core::Normal(place.vector(normal)),
            Core::Direction(along) => Core::Direction(place.vector(along)),
            Core::Axis(origin, along) => Core::Axis(place.point(origin), place.vector(along)),
            Core::Ring(centre, along) => Core::Ring(place.point(centre), place.vector(along)),
            Core::Centre(centre) => Core::Centre(place.point(centre)),
            Core::Point(p) => Core::Point(place.point(p)),
            Core::None => Core::None,
        }
    }

    /// Its centre, with the direction of the line where that is a whole one.
    fn centre(&self) -> Option<(Vec3, Option<Vec3>)> {
        match *self {
            Core::Axis(origin, along) => Some((origin, Some(along))),
            Core::Ring(centre, _) | Core::Centre(centre) | Core::Point(centre) => Some((centre, None)),
            Core::Normal(_) | Core::Direction(_) | Core::None => None,
        }
    }

    /// Its direction, and whether it is a normal.
    fn direction(&self) -> Option<(Vec3, bool)> {
        match *self {
            Core::Normal(normal) => Some((normal, true)),
            Core::Direction(along) | Core::Axis(_, along) | Core::Ring(_, along) => Some((along, false)),
            Core::Centre(_) | Core::Point(_) | Core::None => None,
        }
    }
}

/// The nearest places of the two centres. Two parallel axes are equally near everywhere: there it is the place next to
/// `beside`.
fn centres([one, two]: &[Core; 2], beside: Option<Vec3>) -> Option<[Vec3; 2]> {
    // Between two points it is the distance itself.
    if matches!((one, two), (Core::Point(_), Core::Point(_))) {
        return None;
    }
    let foot = |p: Vec3, origin: Vec3, along: Vec3| origin + along * (p - origin).dot(along);
    let ((p, p_along), (q, q_along)) = (one.centre()?, two.centre()?);
    Some(match (p_along, q_along) {
        (None, None) => [p, q],
        (Some(along), None) => [foot(q, p, along), q],
        (None, Some(along)) => [p, foot(p, q, along)],
        (Some(a), Some(b)) => {
            let across = a.cross(b);
            let from = if across.length() <= PARALLEL {
                foot(beside.unwrap_or(p), p, a)
            } else {
                // Seen along the shortest way between the two lines they cross each other.
                p + a * ((q - p).cross(b).dot(across) / across.dot(across))
            };
            [from, foot(from, q, b)]
        }
    })
}

fn angle([one, two]: &[Core; 2]) -> Option<f64> {
    let ((a, a_is_normal), (b, b_is_normal)) = (one.direction()?, two.direction()?);
    let angle = a.cross(b).length().atan2(a.dot(b).abs());
    // The normal of a plane stands upright on every line in it.
    Some(if a_is_normal == b_is_normal { angle } else { FRAC_PI_2 - angle })
}
