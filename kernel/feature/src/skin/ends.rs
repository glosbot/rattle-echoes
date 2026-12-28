// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How a loft leaves its first section and reaches its last one, when the caller says so.
//!
//! A condition gives each point of the outline a way: the direction in which the skin passes the section. Beside a
//! face it lies in the tangent plane of that face and stands across the outline; where two faces meet in a corner it
//! is the direction of the edge between them, so that both sides of the skin stay in their planes. Along a piece of
//! the outline the way goes over from the one corner to the other evenly. Its length is that of the mean way between
//! the sections, times the weight. All of this is a choice: Fusion 360 does not say how long its ways are.
//!
//! With equal curvature the skin also bends like the face beside it: seen from the common tangent plane both fall away
//! alike along the way. The lines of the skin then have one more curve of degree 3 in the span beside that section and
//! go on in it with the same second derivative.

use super::along::Pose;
use super::curves::FOLLOW;
use super::matching::{Stop, Track};
use super::ring::{Ring, Side};
use crate::checks::finite;
use crate::loft::LoftEnd;
use body::{Body, Shapes, topology};
use geom::{Spline, Surface};
use num::{Error, Result, Vec3};
use std::f64::consts::FRAC_PI_2;

/// The sine of the angle below which two faces count as one tangent plane.
const FLAT: f64 = 1e-7;

/// A direction, and the second derivative that goes with it.
type Way = (Vec3, Vec3);

pub(super) struct Ends<'a> {
    first: Option<Condition<'a>>,
    last: Option<Condition<'a>>,
}

struct Condition<'a> {
    section: usize,
    /// The length of the way.
    speed: f64,
    kind: Kind<'a>,
}

enum Kind<'a> {
    Along(Vec3),
    /// Around a point: the normal of its plane.
    Round(Vec3),
    Sides(Sides<'a>),
}

/// One tangent plane for each point of an outline.
struct Sides<'a> {
    bends: bool,
    /// What each strip has beside it. None where the strip is a point.
    beside: Vec<Option<Beside<'a>>>,
    /// The ways at both ends of each strip.
    corners: Vec<[Way; 2]>,
}

enum Beside<'a> {
    /// The plane that leans by an angle with this sine and cosine away from a normal. `out` turns the direction of the
    /// outline to the outside.
    Leaning { normal: Vec3, out: f64, sin: f64, cos: f64 },
    /// A face, and 1 or -1 for the side of the outline to which the skin goes on.
    Face { surface: &'a Surface, side: f64 },
}

/// A tangent plane in a point of the outline.
struct Place {
    /// Across the outline, the way the skin goes; length 1.
    across: Vec3,
    /// Along the outline, length 1.
    along: Vec3,
    normal: Vec3,
    point: Vec3,
}

impl<'a> Ends<'a> {
    /// None when nothing is asked. `speed` is the mean way between the sections per unit of v.
    pub fn new(
        ends: &[LoftEnd<'a>; 2],
        track: &Track,
        number: usize,
        shapes: &'a Shapes,
        speed: f64,
        planes: [Vec3; 2],
    ) -> Result<Option<Ends<'a>>> {
        let one = |end: usize| Condition::new(&ends[end], end, track, number, shapes, speed, planes[end]);
        let (first, last) = (one(0)?, one(1)?);
        Ok((first.is_some() || last.is_some()).then_some(Ends { first, last }))
    }

    fn all(&self) -> impl Iterator<Item = &Condition<'a>> {
        self.first.iter().chain(&self.last)
    }

    /// The sections with ways that differ from point to point, and whether there is a bend, too.
    pub fn fields(&self) -> Vec<(usize, bool)> {
        self.all()
            .filter_map(|c| if let Kind::Sides(sides) = &c.kind { Some((c.section, sides.bends)) } else { None })
            .collect()
    }

    /// The way in a point of a strip in one of those sections, and its bend, both per unit of v.
    pub fn way(&self, section: usize, track: &Track, strip: usize, share: f64) -> Way {
        let condition = self.all().find(|condition| condition.section == section);
        condition.map_or((Vec3::ZERO, Vec3::ZERO), |condition| condition.way(track, strip, share))
    }

    /// At which ends there is a condition.
    pub fn given(&self) -> [bool; 2] {
        [self.first.is_some(), self.last.is_some()]
    }

    /// The line of the skin through one point of the outlines. `free` is that line without conditions.
    pub fn pinned(
        &self,
        track: &Track,
        strip: usize,
        share: f64,
        points: &[Vec3],
        places: &[f64],
        free: Vec<Pose>,
    ) -> Vec<Pose> {
        let way = |end: usize| {
            let condition = if end == 0 { &self.first } else { &self.last };
            let condition = condition.as_ref()?;
            self.fixed(end, points, places).or_else(|| Some(condition.way(track, strip, share)))
        };
        self.line(free, places, [way(0), way(1)])
    }

    /// The places at which lines of the skin begin a new curve of degree 3: the sections, and what bends need.
    pub fn stops(&self, places: &[f64]) -> Vec<f64> {
        let mut stops = places.to_vec();
        let bends = |end: &Option<Condition>| {
            matches!(end, Some(Condition { kind: Kind::Sides(Sides { bends: true, .. }), .. }))
        };
        let (first, last) = (bends(&self.first), bends(&self.last));
        let count = places.len();
        if first && last && count == 2 {
            stops.splice(1..1, [1.0, 2.0].map(|k| places[0] + (places[1] - places[0]) * k / 3.0));
            return stops;
        }
        if last {
            stops.insert(count - 1, (places[count - 2] + places[count - 1]) / 2.0);
        }
        if first {
            stops.insert(1, (places[0] + places[1]) / 2.0);
        }
        stops
    }

    /// The way of a line at the first section (0) or the last one (1), where it needs only the points of that line.
    pub fn fixed(&self, end: usize, points: &[Vec3], places: &[f64]) -> Option<Way> {
        let last = points.len() - 1;
        let (one, two) = if end == 0 { (0, 1) } else { (last - 1, last) };
        let condition = if end == 0 { &self.first } else { &self.last };
        condition.as_ref()?.fixed((points[two] - points[one]) / (places[two] - places[one]))
    }

    /// A line of the skin at all its stops. `free` is the line through the sections without conditions, `ways` are
    /// those of the first and the last section where there are conditions.
    pub fn line(&self, free: Vec<Pose>, places: &[f64], ways: [Option<Way>; 2]) -> Vec<Pose> {
        let mut poses = free;
        let last = poses.len() - 1;
        let bends = [&self.first, &self.last]
            .map(|end| matches!(end, Some(Condition { kind: Kind::Sides(Sides { bends: true, .. }), .. })));
        if let Some((way, _)) = ways[0] {
            poses[0].1 = way;
        }
        if let Some((way, _)) = ways[1] {
            poses[last].1 = way;
        }
        if last == 1 {
            // With one end free the line is a parabola, or what the bend says
            let long = places[1] - places[0];
            let slope = (poses[1].0 - poses[0].0) / long;
            match ways {
                [Some((way, bend)), None] => {
                    let half = if bends[0] { bend * (long / 2.0) } else { slope - way };
                    poses[1].1 = slope * 3.0 - way * 2.0 - half;
                }
                [None, Some((way, bend))] => {
                    let half = if bends[1] { -bend * (long / 2.0) } else { slope - way };
                    poses[0].1 = slope * 3.0 - way * 2.0 - half;
                }
                _ => {}
            }
        }
        let bend = |end: usize| if bends[end] { ways[end].map(|(_, bend)| bend) } else { None };
        if last == 1 {
            return if bends == [false, false] {
                poses
            } else {
                bent([poses[0], poses[1]], [places[0], places[1]], [bend(0), bend(1)])
            };
        }
        let mut result = poses.clone();
        if let Some(bend) = bend(1) {
            let span = bent([poses[last - 1], poses[last]], [places[last - 1], places[last]], [None, Some(bend)]);
            result.splice(last - 1.., span);
        }
        if let Some(bend) = bend(0) {
            result.splice(..2, bent([poses[0], poses[1]], [places[0], places[1]], [Some(bend), None]));
        }
        result
    }
}

/// The line between two poses with a given second derivative at one or both ends: as many curves of degree 3, equally
/// long and with equal second derivatives where they meet, as there are such ends, and one more. There is only one such
/// line, so its control points can be written down one by one from both ends.
fn bent([one, two]: [Pose; 2], [from, to]: [f64; 2], bends: [Option<Vec3>; 2]) -> Vec<Pose> {
    let count = 1 + bends.iter().flatten().count();
    let step = (to - from) / count as f64;
    // Of three control points at an end the last one follows from the bend. The second knot behind the end is two
    // steps away, or one when the line ends there
    let second = if count == 1 { step } else { 2.0 * step };
    let third = |(point, way): Pose, bend: Vec3, sign: f64| {
        point + way * (sign * step / 3.0) + (way * sign + bend * (step / 2.0)) * (second / 3.0)
    };
    let mut points = vec![one.0, one.0 + one.1 * (step / 3.0)];
    points.extend(bends[0].map(|bend| third(one, bend, 1.0)));
    points.extend(bends[1].map(|bend| third(two, bend, -1.0)));
    points.extend([two.0 - two.1 * (step / 3.0), two.0]);
    let place = |k: usize| if k == count { to } else { from + step * k as f64 };
    let mut knots = vec![from; 4];
    knots.extend((1..count).map(place));
    knots.extend([to; 4]);
    let line = Spline { degree: 3, knots, points, weights: Vec::new() };
    let pose = |k: usize| {
        let [point, way, _] = line.derivatives(place(k));
        (point, way)
    };
    let mut result = vec![one];
    result.extend((1..count).map(pose));
    result.push(two);
    result
}

impl<'a> Condition<'a> {
    fn new(
        end: &LoftEnd<'a>,
        which: usize,
        track: &Track,
        number: usize,
        shapes: &'a Shapes,
        mean: f64,
        plane: Vec3,
    ) -> Result<Option<Condition<'a>>> {
        let section = if which == 0 { 0 } else { track.stops.len() - 1 };
        let into = if which == 0 { 1.0 } else { -1.0 };
        let name = if which == 0 { "first" } else { "last" };
        let weight = match end {
            LoftEnd::Free => return Ok(None),
            LoftEnd::Along { weight, .. }
            | LoftEnd::Leaning { weight, .. }
            | LoftEnd::Beside { weight, .. }
            | LoftEnd::Round { weight } => *weight,
        };
        if !(weight.is_finite() && weight > 0.0) {
            return Err(Error::refused(format!(
                "the weight at the {name} section has to be above 0, here it is {weight}"
            )));
        }
        let mut speed = mean * weight;
        let ring = if let Stop::Ring(ring) = &track.stops[section] { Some(ring) } else { None };
        let ring = |what: &str| {
            let text = || format!("the {name} section is a point or an edge, so it has no side {what}");
            ring.filter(|ring| !ring.closed || ring.area().abs() > 0.0 && !doubled(ring))
                .ok_or_else(|| Error::refused(text()))
        };
        let kind = match end {
            LoftEnd::Free => return Ok(None),
            LoftEnd::Along { direction, .. } => {
                let way = direction.unit().filter(|_| finite(*direction));
                Kind::Along(way.ok_or_else(|| Error::refused("a direction without length"))?)
            }
            LoftEnd::Round { .. } => {
                if !matches!(track.stops[section], Stop::Point(_)) {
                    return Err(Error::refused(format!(
                        "only a point can become round, and the {name} section is none"
                    )));
                }
                speed = weight;
                Kind::Round(plane)
            }
            LoftEnd::Leaning { angle, .. } => {
                let ring = ring("that could lean")?;
                if !(angle.abs() < FRAC_PI_2) {
                    return Err(Error::refused("the skin has to leave the plane of its section"));
                }
                if !ring.closed {
                    return Err(Error::refused("an open outline has no outside to which the skin could lean"));
                }
                // The normal along the way of the loft
                let other = if which == 0 { 1 } else { section - 1 };
                let way = middle(&track.stops[other]) - ring.middle();
                let normal = ring.place.z * (way.dot(ring.place.z) * into).signum();
                // Around a hole the outside of the area is inside of the ring
                let hole = if number == 0 { 1.0 } else { -1.0 };
                let out = ring.area().signum() * hole * normal.dot(ring.place.z);
                let (sin, cos) = (angle * into).sin_cos();
                let own = |k: usize| (!track.is_shut(section, k)).then_some(Beside::Leaning { normal, out, sin, cos });
                Kind::Sides(Sides::new(track, section, false, (0..track.strips.len()).map(own).collect())?)
            }
            LoftEnd::Beside { body, bends, .. } => {
                let ring = ring("beside a face")?;
                let beside = faces_beside(shapes, body, track, section, ring, into)?;
                Kind::Sides(Sides::new(track, section, *bends, beside)?)
            }
        };
        Ok(Some(Condition { section, speed, kind }))
    }

    /// The way that needs only the points of the line itself.
    fn fixed(&self, slope: Vec3) -> Option<Way> {
        match &self.kind {
            Kind::Along(way) => Some((*way * self.speed, Vec3::ZERO)),
            Kind::Round(normal) => Some(((slope - *normal * slope.dot(*normal)) * self.speed, Vec3::ZERO)),
            Kind::Sides(_) => None,
        }
    }

    fn way(&self, track: &Track, strip: usize, share: f64) -> Way {
        let Kind::Sides(sides) = &self.kind else { return (Vec3::ZERO, Vec3::ZERO) };
        let (way, bend) = sides.at(track, self.section, strip, share);
        (way * self.speed, bend * (self.speed * self.speed))
    }
}

fn middle(stop: &Stop) -> Vec3 {
    match stop {
        Stop::Point(point) => *point,
        Stop::Ring(ring) => ring.middle(),
    }
}

/// Does a closed ring lead there and back again?
fn doubled(ring: &Ring) -> bool {
    (1..8).all(|n| {
        let at = ring.length * f64::from(n) / 16.0;
        let gap = ring.place_at(at, Side::Ahead).0 - ring.place_at(ring.length - at, Side::Ahead).0;
        gap.length() <= FOLLOW
    })
}

impl<'a> Sides<'a> {
    fn new(track: &Track, section: usize, bends: bool, beside: Vec<Option<Beside<'a>>>) -> Result<Sides<'a>> {
        let count = beside.len();
        let mut sides = Sides { bends, beside, corners: vec![[(Vec3::ZERO, Vec3::ZERO); 2]; count] };
        // At each joint the way of both sides, which stand beside it or beyond strips that are a point here
        let mut joints: Vec<Way> = Vec::new();
        for k in 0..count + usize::from(!track.closed) {
            let known = |k: &usize| sides.beside[*k].is_some();
            let before = if track.closed {
                (1..=count).map(|n| (k + count - n) % count).find(known)
            } else {
                (0..k).rev().find(known)
            };
            let behind =
                if track.closed { (0..count).map(|n| (k + n) % count).find(known) } else { (k..count).find(known) };
            let one = before.map(|k| sides.place(track, section, k, 1.0)).transpose()?;
            let two = behind.map(|k| sides.place(track, section, k, 0.0)).transpose()?;
            joints.push(match (one, two) {
                (Some(one), Some(two)) => {
                    let way = common(&one, &two)?;
                    let bend = if bends {
                        let bends = [(before, &one), (behind, &two)].map(|(k, place)| sides.bend(k, place, way));
                        stands(&one, &two, bends)
                    } else {
                        Vec3::ZERO
                    };
                    (way, bend)
                }
                (Some(place), None) | (None, Some(place)) => {
                    let bend = if bends {
                        place.normal * sides.bend(before.or(behind), &place, place.across)
                    } else {
                        Vec3::ZERO
                    };
                    (place.across, bend)
                }
                (None, None) => return Err(Error::broken("an end without an outline")),
            });
        }
        let next = joints.len();
        for k in 0..count {
            sides.corners[k] = [joints[k], joints[(k + 1) % next]];
        }
        Ok(sides)
    }

    fn place(&self, track: &Track, section: usize, strip: usize, share: f64) -> Result<Place> {
        let (point, way) = track.at(section, strip, share);
        let along = way.unit().ok_or_else(|| Error::refused("an outline stands still where the loft begins"))?;
        self.beside[strip].as_ref().map_or_else(
            || Err(Error::broken("a place on a strip without a side")),
            |beside| {
                beside
                    .place(point, along)
                    .ok_or_else(|| Error::refused("the outline of an end does not lie along the face beside it"))
            },
        )
    }

    /// How fast the face beside a strip falls away from its tangent plane on a way: its second derivative along the
    /// normal.
    fn bend(&self, strip: Option<usize>, place: &Place, way: Vec3) -> f64 {
        let Some(Some(Beside::Face { surface, .. })) = strip.map(|strip| &self.beside[strip]) else { return 0.0 };
        let foot = surface.nearest(place.point);
        let d = surface.derivatives(foot.u, foot.v);
        let (uu, uv, vv) = (d.u.dot(d.u), d.u.dot(d.v), d.v.dot(d.v));
        let size = uu * vv - uv * uv;
        if size <= 0.0 {
            return 0.0;
        }
        let (a, b) = (way.dot(d.u), way.dot(d.v));
        let (a, b) = ((a * vv - b * uv) / size, (b * uu - a * uv) / size);
        (d.uu * (a * a) + d.uv * (2.0 * a * b) + d.vv * (b * b)).dot(place.normal)
    }

    fn at(&self, track: &Track, section: usize, strip: usize, share: f64) -> Way {
        let corners = &self.corners[strip];
        let even = |a: Vec3, b: Vec3| a + (b - a) * share;
        let known = [0.0, 1.0, share].map(|share| self.place(track, section, strip, share).ok());
        let [Some(start), Some(end), Some(here)] = known else {
            return (even(corners[0].0, corners[1].0), even(corners[0].1, corners[1].1));
        };
        // The way and the bend as parts of the directions at each end, and between them evenly
        let parts = |v: Vec3, place: &Place| (v.dot(place.across), v.dot(place.along));
        let mixed = |a: Vec3, b: Vec3| {
            let ((a, b), (c, d)) = (parts(a, &start), parts(b, &end));
            here.across * (a + (c - a) * share) + here.along * (b + (d - b) * share)
        };
        let way = mixed(corners[0].0, corners[1].0);
        let bend = if self.bends {
            here.normal * self.bend(Some(strip), &here, way) + mixed(corners[0].1, corners[1].1)
        } else {
            Vec3::ZERO
        };
        (way, bend)
    }
}

impl Beside<'_> {
    fn place(&self, point: Vec3, along: Vec3) -> Option<Place> {
        let across = match self {
            Beside::Leaning { normal, out, sin, cos } => *normal * *cos + along.cross(*normal) * (out * sin),
            Beside::Face { surface, side } => {
                let foot = surface.nearest(point);
                (surface.normal(foot.u, foot.v)?.cross(along) * *side).unit()?
            }
        };
        Some(Place { across, along, normal: across.cross(along).unit()?, point })
    }
}

/// The direction in which two sides that meet in a corner both can go on. Its parts across them are 1 on average.
fn common(one: &Place, two: &Place) -> Result<Vec3> {
    let edge = one.normal.cross(two.normal);
    if edge.length() <= FLAT.sqrt() * 0.1 {
        // One plane: half way between both
        let sum = one.across + two.across;
        let size = 1.0 + one.across.dot(two.across);
        return if size > FLAT {
            Ok(sum / size)
        } else {
            Err(Error::refused("an outline turns back where the loft begins"))
        };
    }
    let edge = if edge.dot(one.across + two.across) < 0.0 { -edge } else { edge };
    let (a, b) = (edge.dot(one.across), edge.dot(two.across));
    if a.min(b) <= FLAT * edge.length() {
        return Err(Error::refused("the faces beside a corner of the outline lead away from each other"));
    }
    Ok(edge * (2.0 / (a + b)))
}

/// The second derivative in a corner that falls away from both tangent planes as it should.
fn stands(one: &Place, two: &Place, [a, b]: [f64; 2]) -> Vec3 {
    let cos = one.normal.dot(two.normal);
    let square = 1.0 - cos * cos;
    if square <= FLAT {
        return (one.normal * a + two.normal * b) / 2.0;
    }
    (one.normal * (a - b * cos) + two.normal * (b - a * cos)) / square
}

/// For each strip the face of a body that ends in it.
fn faces_beside<'a>(
    shapes: &'a Shapes,
    body: &Body,
    track: &Track,
    section: usize,
    ring: &Ring,
    into: f64,
) -> Result<Vec<Option<Beside<'a>>>> {
    let topology = topology(shapes, body)?;
    let mut result = Vec::new();
    for strip in 0..track.strips.len() {
        if track.is_shut(section, strip) {
            result.push(None);
            continue;
        }
        let places = [0.1, 0.5, 0.9].map(|share| track.at(section, strip, share));
        let mut found = Vec::new();
        for face in &topology.faces {
            let Some(surface) = shapes.surfaces.get(face.surface as usize) else {
                return Err(Error::argument("the body beside a loft belongs to another table of surfaces"));
            };
            let own = matches!(surface, Surface::Plane { frame } if frame.z.cross(ring.place.z).length() < 1e-9
                && (frame.origin - ring.place.origin).dot(ring.place.z).abs() < FOLLOW);
            let edges = face.loops.iter().flat_map(|one| &one.edges).map(|(edge, _)| &topology.edges[*edge as usize]);
            let on_edges = |point: Vec3| {
                edges
                    .clone()
                    .any(|edge| (edge.curve.curve.point(edge.curve.nearest(point)) - point).length() <= 10.0 * FOLLOW)
            };
            if (!own || !body.solid) && places.iter().all(|place| on_edges(place.0)) {
                found.push((face, surface));
            }
        }
        let (face, surface) = match found.as_slice() {
            [one] => *one,
            [] => {
                let p = places[1].0;
                let text =
                    format!("no face of the other body ends in the section near {:.3} {:.3} {:.3}", p.x, p.y, p.z);
                return Err(Error::refused(text));
            }
            _ => {
                return Err(Error::refused(
                    "two faces beside the section could go on in the loft: it is no face of the body",
                ));
            }
        };
        // The face lies on the one side of the outline, the loft goes on to the other one
        let (point, way) = places[1];
        let foot = surface.nearest(point);
        let across = surface
            .normal(foot.u, foot.v)
            .and_then(|normal| normal.cross(way).unit())
            .ok_or_else(|| Error::refused("a face beside the section has no direction there"))?;
        let corners = |t: &u32| body.mesh.triangles[*t as usize].map(|i| body.mesh.points[i as usize]);
        let near = |t: &&u32| {
            let [a, b, c] = corners(t);
            let of = |a: Vec3, b: Vec3| {
                let way = b - a;
                let along =
                    if way.dot(way) > 0.0 { ((point - a).dot(way) / way.dot(way)).clamp(0.0, 1.0) } else { 0.0 };
                (a + way * along - point).length()
            };
            of(a, b).min(of(b, c)).min(of(c, a))
        };
        let nearest = face.triangles.iter().min_by(|a, b| near(a).total_cmp(&near(b)));
        let [a, b, c] = nearest.map(corners).ok_or_else(|| Error::broken("a face without triangles"))?;
        let inside = ((a + b + c) / 3.0 - point).dot(across);
        let side = if inside > 0.0 { -into } else { into };
        result.push(Some(Beside::Face { surface, side }));
    }
    Ok(result)
}
