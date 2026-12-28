// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Ribs from an open line to the body, straight ones and such that run around an axis, and grooves of the same shape.

use super::bands::{checked, heading, ring};
use super::fill::{Fill, ON, added, filled, least, raised, removed, solid};
use crate::checks::finite;
use crate::extrude::straight;
use crate::outline::SAME;
use crate::{Axis, Revolve, revolve};
use area2d::Area;
use body::measure::bounds;
use body::{Body, Shapes};
use geom::{Curve, Frame, Segment};
use num::{Error, Matrix, Result, Vec3};
use sketch::Border;
use std::f64::consts::TAU;

/// How far a tool reaches beyond the body, in millimetres.
const BEYOND: f64 = 1.0;
/// A round rib that has to meet the body before the axis begins at this distance from it, in millimetres. A rib with a point
/// there has missed the body; the axis itself would carry no point of a disc.
const CORE: f64 = 0.01;

/// A flat plate between an open line and the body.
#[derive(Clone, Debug, PartialEq)]
pub struct Rib<'a> {
    /// The plane of the line, along the rib.
    pub place: Frame,
    /// Lines and arcs in walking order, open, in the coordinates of `place`: the free edge of the rib.
    pub line: &'a [(u32, Segment)],
    /// From the line to the body, in the coordinates of `place`; only its x and y count, not its length. Seen this way the
    /// line may not go back over itself.
    pub towards: Vec3,
    /// How thick it is beside the plane, in millimetres: to the side of its normal, and to the other one. One of them may
    /// be 0.
    pub sides: [f64; 2],
    /// How wide the rib is along `towards`, in millimetres; it ends sooner where it meets the body. None goes up to the
    /// body everywhere.
    pub depth: Option<f64>,
    /// Both ends of the line go on straight until they are inside the body. Otherwise the rib ends there, square to its
    /// plane and along `towards`.
    pub extend: bool,
}

/// The same around an axis: a collar on a shaft, a ring in a bore.
#[derive(Clone, Debug, PartialEq)]
pub struct RoundRib<'a> {
    /// A plane through the axis.
    pub place: Frame,
    /// Lines and arcs in walking order, open, in the coordinates of `place`, on one side of the axis.
    pub line: &'a [(u32, Segment)],
    /// In the coordinates of the body, in the plane of the line.
    pub axis: Axis,
    /// The body lies between the line and the axis, as a shaft does; otherwise outside, as around a bore.
    pub inwards: bool,
    /// How far the rib or groove reaches away from the line, in millimetres. None goes up to the body, and a groove
    /// through all.
    pub depth: Option<f64>,
    /// Two angles in radians around the axis, right-handed, from the plane of the line on. None is a full turn.
    pub angles: Option<[f64; 2]>,
    /// As in `Rib`.
    pub extend: bool,
}

/// A line that sweeps over a plane.
struct Swept {
    line: Vec<Segment>,
    given: Vec<Area>,
    whole: Vec<Area>,
    /// The way and how far, in millimetres.
    along: Vec3,
    far: f64,
    /// The new ends of the line, where they went on.
    ends: Vec<Vec3>,
}

impl Swept {
    /// `room` is longer than all distances in the body.
    fn new(line: &[(u32, Segment)], along: Vec3, depth: Option<f64>, extend: bool, room: f64) -> Result<Swept> {
        let along = Vec3 { z: 0.0, ..along }.unit().filter(|v| finite(*v));
        let along = along.ok_or_else(|| Error::argument("a rib needs a direction in the plane of its line"))?;
        checked(line)?;
        let line: Vec<Segment> = line.iter().map(|(_, piece)| piece.clone()).collect();
        if line.windows(2).any(|two| (two[0].end_point() - two[1].start_point()).length() > area2d::OPEN) {
            return Err(Error::refused("the pieces of the line do not follow each other"));
        }
        let ends = [line[0].start_point(), line[line.len() - 1].end_point()];
        if (ends[0] - ends[1]).length() <= area2d::OPEN {
            return Err(Error::refused("the line is closed and has no side on which the body could lie"));
        }
        let mut longer = line.clone();
        let mut new = Vec::new();
        if extend {
            // An end that runs along the way sweeps over nothing.
            let ways = [-heading(&line[0], false)?, heading(&line[line.len() - 1], true)?];
            if ways[0].cross(along).length() > 1e-9 {
                new.push(ends[0] + ways[0] * room);
                longer.insert(0, straight([new[0], ends[0]])?);
            }
            if ways[1].cross(along).length() > 1e-9 {
                new.push(ends[1] + ways[1] * room);
                longer.push(straight([ends[1], new[new.len() - 1]])?);
            }
        }
        // With the longer line the far side has to lie beyond the body everywhere.
        let far = depth.unwrap_or(3.0 * room);
        let [given, whole] = [swept(&line, along * far)?, swept(&longer, along * far)?];
        Ok(Swept { line: longer, given, whole, along, far, ends: new })
    }

    fn begins(&self, p: Vec3) -> bool {
        let p = Vec3 { z: 0.0, ..p };
        self.line.iter().any(|piece| (piece.curve.point(piece.nearest(p)) - p).length() <= ON)
    }

    /// Where the line ends that went on. That is far outside of the body.
    fn sideways(&self, p: Vec3) -> bool {
        let p = Vec3 { z: 0.0, ..p };
        let beside = |end: &Vec3| ((p - *end).cross(self.along).length() <= ON) && (p - *end).dot(self.along) >= -ON;
        self.ends.iter().any(beside)
    }

    fn ends(&self, p: Vec3) -> bool {
        self.begins(p - self.along * self.far)
    }
}

/// The areas over which a line goes when it is pushed by a vector. Pieces that run along the way sweep over nothing.
fn swept(line: &[Segment], by: Vec3) -> Result<Vec<Area>> {
    let back = || Error::refused("the line goes back over itself, seen along the way to the body");
    let matrix = Matrix { origin: by, ..Matrix::IDENTITY };
    let mut borders: Vec<Border> = Vec::new();
    let mut side = 0.0;
    for piece in line {
        let mut stops = vec![piece.start, piece.end];
        if let Curve::Circle { .. } = piece.curve {
            // Where the arc runs along the way it turns back.
            let aside = Vec3::Z.cross(by).unit().ok_or_else(|| Error::broken("a way without a length"))?;
            for sign in [-1.0, 1.0] {
                let t = piece.nearest(piece.start_point() + aside * (sign * 1e9));
                if ((t - piece.start) * (piece.end - t)) > 1e-18 {
                    stops.insert(1, t);
                }
            }
            stops.sort_by(f64::total_cmp);
        }
        for two in stops.windows(2) {
            let part = Segment { curve: piece.curve.clone(), start: two[0], end: two[1] };
            let part = if piece.end < piece.start { part_back(&part) } else { part };
            let [first, last] = [part.start_point(), part.end_point()];
            let turn = (last - first).cross(by).z / by.length();
            if turn.abs() <= 1e-9 {
                continue;
            }
            if side * turn < 0.0 {
                return Err(back());
            }
            side = turn;
            let moved = part.moved(&matrix).ok_or_else(|| Error::broken("a line does not follow"))?;
            let ring = [part, straight([last, last + by])?, moved.reversed(), straight([first + by, first])?];
            borders.push((0..).zip(ring).collect());
        }
    }
    if borders.is_empty() {
        return Err(Error::refused("the whole line runs along the way to the body"));
    }
    area2d::join(&borders)
}

fn part_back(part: &Segment) -> Segment {
    Segment { curve: part.curve.clone(), start: part.start.max(part.end), end: part.start.min(part.end) }
}

/// Longer than every distance between the body and the line.
fn room(body: &Body, place: &Frame, line: &[(u32, Segment)]) -> Result<f64> {
    let own = bounds(&body.mesh, place)?;
    let mut far = own.size().length() + BEYOND;
    for (_, piece) in line {
        far += piece.length() + (piece.start_point() - own.middle()).length();
    }
    if far.is_finite() { Ok(far) } else { Err(Error::argument("a line without numbers")) }
}

fn thick(sides: [f64; 2]) -> Result<[f64; 2]> {
    let [above, below] = [least("one side of a rib", sides[0])?, least("one side of a rib", sides[1])?];
    if above + below <= SAME {
        return Err(Error::refused("a rib without thickness"));
    }
    Ok([-below, above])
}

fn depth(depth: Option<f64>) -> Result<Option<f64>> {
    depth.map(|depth| super::fill::size("the depth of a rib", depth)).transpose()
}

fn plates(shapes: &mut Shapes, rib: &Rib, areas: &[Area], levels: [f64; 2]) -> Result<Vec<Body>> {
    areas.iter().map(|area| raised(shapes, &rib.place, &area.borders, levels, [0.0; 2])).collect()
}

/// The body with a rib from an open line down to it.
///
/// Material fills everything between the line and the body behind it, also around corners and in undercuts, but only
/// where it begins at the given line: behind a wall at which the line ends nothing appears. Refused: a rib that misses
/// the body on its way or beside it, one that does not touch it, a line that is closed or goes back over itself.
/// Missing: lines with ellipses and splines.
pub fn rib(shapes: &mut Shapes, body: &Body, rib: &Rib) -> Result<Body> {
    solid("rib", body)?;
    let (levels, depth) = (thick(rib.sides)?, depth(rib.depth)?);
    let line = Swept::new(rib.line, rib.towards, depth, rib.extend, room(body, &rib.place, rib.line)?)?;
    let (whole, given) = (plates(shapes, rib, &line.whole, levels)?, plates(shapes, rib, &line.given, levels)?);
    let local = |p: Vec3| rib.place.local(p);
    let open = |p: Vec3| {
        let p = local(p);
        if line.sideways(p) {
            Some("beside the ends of its line")
        } else if depth.is_none() && line.ends(p) {
            Some("on its way")
        } else {
            None
        }
    };
    let fill = Fill { what: "rib", whole, given, begins: &|p| line.begins(local(p)), open: &open };
    let parts = filled(shapes, body, &fill)?;
    added(shapes, body, "rib", &parts)
}

/// The body with a groove of the shape of a rib: everything between the line and its copy `depth` further is taken away,
/// or all behind the line. Refused when it takes nothing or everything.
pub fn slot(shapes: &mut Shapes, body: &Body, rib: &Rib) -> Result<Body> {
    solid("groove", body)?;
    let (levels, depth) = (thick(rib.sides)?, depth(rib.depth)?);
    let line = Swept::new(rib.line, rib.towards, depth, rib.extend, room(body, &rib.place, rib.line)?)?;
    let tools = plates(shapes, rib, &line.whole, levels)?;
    removed(shapes, body, "groove", &tools)
}

/// The axis of a round rib in the plane of its line.
struct Around {
    place: Frame,
    /// On the axis, along it, and away from it to the side of the line.
    origin: Vec3,
    up: Vec3,
    out: Vec3,
}

impl Around {
    fn new(rib: &RoundRib) -> Result<Around> {
        let place = rib.place;
        let along = |v: Vec3| Vec3::new(v.dot(place.x), v.dot(place.y), v.dot(place.z));
        let (origin, up) = (place.local(rib.axis.origin), along(rib.axis.direction).unit());
        let up = up.filter(|up| finite(origin) && up.z.abs() < 1e-9 && origin.z.abs() <= SAME);
        let up = up.ok_or_else(|| Error::refused("the axis does not lie in the plane of the line"))?;
        let beside = Vec3::new(up.y, -up.x, 0.0);
        checked(rib.line)?;
        let middle = |(_, piece): &(u32, Segment)| piece.curve.point((piece.start + piece.end) / 2.0);
        let side: f64 = rib.line.iter().map(|piece| (middle(piece) - origin).dot(beside)).sum();
        let around = Around { place, origin, up, out: if side < 0.0 { -beside } else { beside } };
        let (low, _) = around.reach(rib.line);
        if low < -SAME {
            return Err(Error::refused("the line crosses the axis"));
        }
        Ok(around)
    }

    /// The smallest and the largest distance of a line from the axis.
    fn reach(&self, line: &[(u32, Segment)]) -> (f64, f64) {
        let ends = line.iter().flat_map(|(_, piece)| {
            // Where an arc runs along the axis it is nearest or farthest.
            let mut stops = vec![piece.start, piece.end];
            for side in [-1.0, 1.0] {
                stops.push(piece.nearest(piece.start_point() + self.out * (side * 1e6)));
            }
            stops.into_iter().map(|t| (piece.curve.point(t) - self.origin).dot(self.out)).collect::<Vec<_>>()
        });
        ends.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), r| (low.min(r), high.max(r)))
    }

    /// A point of the body turned into the plane of the line.
    fn flat(&self, p: Vec3) -> Vec3 {
        let from = self.place.local(p) - self.origin;
        let height = from.dot(self.up);
        self.origin + self.up * height + self.out * (from - self.up * height).length()
    }

    fn distance(&self, p: Vec3) -> f64 {
        (self.flat(p) - self.origin).dot(self.out)
    }

    /// The parts of an area on the right side of the axis, turned around it.
    fn turned(&self, shapes: &mut Shapes, rib: &RoundRib, areas: &[Area], far: f64) -> Result<Vec<Body>> {
        let core = if rib.inwards && rib.depth.is_none() { CORE } else { 0.0 };
        let corner = |up: f64, out: f64| self.origin + self.up * up + self.out * out;
        let half = ring(&[corner(-far, core), corner(-far, far), corner(far, far), corner(far, core)])?;
        let half = if self.up.cross(self.out).z < 0.0 {
            half.iter().map(|(i, piece)| (*i, piece.reversed())).rev().collect()
        } else {
            half
        };
        let all: Vec<Border> = areas.iter().flat_map(|area| area.borders.clone()).collect();
        let [start, end] = rib.angles.unwrap_or([0.0, TAU]);
        let mut bodies = Vec::new();
        for area in area2d::common(&all, &[half])? {
            let step = Revolve { place: self.place, borders: &area.borders, axis: rib.axis, start, end, solid: true };
            bodies.push(revolve(shapes, &step)?);
        }
        Ok(bodies)
    }
}

fn around(shapes: &mut Shapes, body: &Body, rib: &RoundRib) -> Result<(Around, Swept, [Vec<Body>; 2])> {
    let axis = Around::new(rib)?;
    let room = room(body, &rib.place, rib.line)? + (rib.place.local(rib.axis.origin)).length();
    let towards = if rib.inwards { -axis.out } else { axis.out };
    let line = Swept::new(rib.line, towards, depth(rib.depth)?, rib.extend, room)?;
    let whole = axis.turned(shapes, rib, &line.whole, 10.0 * room)?;
    let given = axis.turned(shapes, rib, &line.given, 10.0 * room)?;
    Ok((axis, line, [whole, given]))
}

/// The body with a rib around an axis: an open line, turned, and everything between it and the body behind. The rules
/// are those of [`rib`]; a rib that reaches the axis without meeting the body is refused, too.
pub fn round_rib(shapes: &mut Shapes, body: &Body, rib: &RoundRib) -> Result<Body> {
    solid("rib", body)?;
    let (axis, line, [whole, given]) = around(shapes, body, rib)?;
    let open = |p: Vec3| {
        if line.sideways(axis.flat(p)) {
            Some("beside the ends of its line")
        } else if rib.depth.is_none() && ((rib.inwards && axis.distance(p) <= CORE + ON) || line.ends(axis.flat(p))) {
            Some("on its way")
        } else {
            None
        }
    };
    let fill = Fill { what: "rib", whole, given, begins: &|p| line.begins(axis.flat(p)), open: &open };
    let parts = filled(shapes, body, &fill)?;
    added(shapes, body, "rib", &parts)
}

/// The body with a groove around an axis, of the shape of a [`round_rib`].
pub fn round_slot(shapes: &mut Shapes, body: &Body, rib: &RoundRib) -> Result<Body> {
    solid("groove", body)?;
    let (_, _, [whole, _]) = around(shapes, body, rib)?;
    removed(shapes, body, "groove", &whole)
}
