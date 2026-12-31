// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Ruled surfaces: strips of straight lines that leave the edges of a face, or that join two curves.
//!
//! Where the lines of a strip are a plane, a cylinder or a cone, it becomes that; what a curve covers on a straight way
//! is an exact spline surface, and everything else is a spline surface that lies within `FIT` of the lines.

use super::parts::{Part, part, walks};
use super::stitch::{joined, place};
use super::trim::CLOSE;
use crate::checks::{finite, known, missing};
use body::{Body, Shapes, Topology};
use geom::{Curve, Ends, Frame, Segment, SplineSurface, Surface, Way};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// How far a spline surface may lie beside the lines between the places through which it goes, in millimetres.
const FIT: f64 = 1e-6;
/// Directions that differ by less are one.
const SAME: f64 = 1e-9;
/// Into so many parts a curve is divided to find out how the lines leave it.
const LOOKS: usize = 32;

/// Where the lines of a strip go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lean {
    /// Away from the face without a bend, square to the edge.
    Along,
    /// Square to the face, to its front.
    Square,
    /// All in one direction, whatever the face does.
    Direction(Vec3),
    /// Square to the edge, turned by so many radians from `Along` towards the front, more than -π and up to π:
    /// a quarter turn is `Square`, half a turn leads back over the face.
    Angle(f64),
}

/// What happens where two edges meet in a corner and their strips would leave a gap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bend {
    /// The lines turn around the corner: a part of a disc or of a cone.
    Round,
    /// The strips go on until they meet. Only between straight edges.
    Sharp,
}

/// Which strips `ruled` makes.
#[derive(Clone, Copy, Debug)]
pub struct Ruled<'a> {
    /// The number of the face.
    pub face: u32,
    /// The numbers of the edges, all of them borders of the face.
    pub edges: &'a [u32],
    /// Where the lines go.
    pub lean: Lean,
    /// How long they are, in millimetres.
    pub length: f64,
    /// Strips that would run into each other are always cut where they meet, those that leave a gap obey this.
    pub bend: Bend,
}

/// Strips of straight lines of one length along edges of a face, sewn together where the edges follow each other. The
/// front goes on from that of the face. The bodies come in the order in which the borders of the face run.
///
/// Refused, with the place: a strip that folds over itself because the edge bends more sharply than the strip is wide, a
/// direction along the edge, strips that take away all of each other. Not looked for: strips of edges that do not follow
/// each other and still run into each other. Missing: strips beside a bent edge that run into each other or go on until
/// they meet.
pub fn ruled(shapes: &mut Shapes, body: &Body, topology: &Topology, what: &Ruled) -> Result<Vec<Body>> {
    known(shapes, Some(body), Some(topology))?;
    let Ruled { face, edges, lean, length, bend } = *what;
    let Some(own) = topology.faces.get(face as usize) else {
        return Err(Error::refused(format!("ruled: there is no face {face}, the body has {}", topology.faces.len())));
    };
    if !(length > CLOSE && length.is_finite()) {
        return Err(Error::argument(format!("ruled: the length must be above {CLOSE} mm")));
    }
    let lean = match lean {
        Lean::Direction(way) => Lean::Direction(
            Some(way).filter(|way| finite(*way)).and_then(Vec3::unit).ok_or(Error::argument("ruled: no direction"))?,
        ),
        Lean::Angle(angle) if !(angle.is_finite() && angle.abs() <= TAU / 2.0) => {
            return Err(Error::argument("ruled: the angle must lie between -π and π"));
        }
        lean => lean,
    };
    if edges.is_empty() {
        return Err(Error::refused("ruled: no edge is given"));
    }
    let walks = walks(topology, own);
    if let Some(other) = edges.iter().find(|edge| !walks.iter().flatten().any(|(own, _)| own == *edge)) {
        return Err(Error::refused(format!("ruled: edge {other} is no border of face {face}")));
    }
    let source = part(shapes, body, topology, face as usize);
    let mut parts = Vec::new();
    for (walk, curves) in walks.iter().zip(&source.borders) {
        let chosen: Vec<bool> = walk.iter().map(|(edge, _)| edges.contains(edge)).collect();
        let border = |i: usize| Rim { surface: &source.surface, flipped: source.flipped, curve: &curves[i], lean };
        let count = curves.len();
        // The end of each strip where its edge begins and where it ends, moved when a neighbour cuts it
        let mut tips = Vec::with_capacity(count);
        for i in 0..count {
            tips.push(if chosen[i] { Some(border(i).tips(length)?) } else { None });
        }
        let mut fans = vec![None; count];
        for i in 0..count {
            let next = (i + 1) % count;
            let alone =
                count == 1 && (curves[0].end_point() - curves[0].start_point()).length() < CLOSE && smooth(&curves[0]);
            if !(chosen[i] && chosen[next]) || alone {
                continue;
            }
            fans[i] = corner(&border(i), &border(next), length, bend)?
                .map(|meeting| match meeting {
                    Meeting::Cut(tip) => {
                        if let Some(tips) = &mut tips[i] {
                            tips[1] = tip
                        }
                        if let Some(tips) = &mut tips[next] {
                            tips[0] = tip
                        }
                        None
                    }
                    Meeting::Fan(fan) => Some(*fan),
                })
                .unwrap_or(None);
        }
        for i in 0..count {
            if let Some(tips) = tips[i] {
                parts.push(border(i).strip(tips, length)?);
            }
            parts.extend(fans[i].take());
        }
    }
    Ok(joined(shapes, &parts, CLOSE, false)?.bodies)
}

/// Whether a closed curve has no corner where it begins.
fn smooth(curve: &Segment) -> bool {
    match (curve.curve.tangent(curve.start), curve.curve.tangent(curve.end)) {
        (Some(a), Some(b)) => (a - b).length() < 1e-4,
        _ => false,
    }
}

/// An edge of a face. It is walked with the face on its left, seen against the normal of the surface.
struct Rim<'a> {
    surface: &'a Surface,
    /// The front of the face lies against the normal of the surface.
    flipped: bool,
    curve: &'a Segment,
    lean: Lean,
}

/// How a line leaves its edge.
#[derive(Clone, Copy)]
struct Line {
    from: Vec3,
    /// The way of the edge.
    along: Vec3,
    /// Away from the face, square to the edge.
    out: Vec3,
    /// To the front of the face.
    up: Vec3,
    /// The way of the line, with length 1.
    way: Vec3,
}

enum Meeting {
    /// Both strips end in this point.
    Cut(Vec3),
    /// This lies between them.
    Fan(Box<Part>),
}

impl Rim<'_> {
    fn line(&self, t: f64) -> Result<Line> {
        let from = self.curve.curve.point(t);
        let no = |what: &str| Error::refused(format!("ruled: {what} at {}", place(from)));
        let along = self.curve.curve.tangent(t).ok_or_else(|| no("the edge has no direction"))?;
        let along = if self.curve.end < self.curve.start { -along } else { along };
        let foot = self.surface.nearest(from);
        let normal = self.surface.normal(foot.u, foot.v).ok_or_else(|| no("the face has no normal"))?;
        let out = along.cross(normal).unit().ok_or_else(|| no("the edge leaves the face"))?;
        let up = if self.flipped { -normal } else { normal };
        let way = match self.lean {
            Lean::Along => out,
            Lean::Square => up,
            Lean::Direction(way) => way,
            Lean::Angle(angle) => out * angle.cos() + up * angle.sin(),
        };
        Ok(Line { from, along, out, up, way })
    }

    /// To where the front of the strip looks, as long as the sine between the line and the edge.
    fn front(&self, line: &Line) -> Vec3 {
        line.way.cross(if self.flipped { -line.along } else { line.along })
    }

    fn at(&self, share: f64) -> f64 {
        self.curve.start + (self.curve.end - self.curve.start) * share
    }

    fn tips(&self, length: f64) -> Result<[Vec3; 2]> {
        let tip = |share: f64| self.line(self.at(share)).map(|line| line.from + line.way * length);
        Ok([tip(0.0)?, tip(1.0)?])
    }

    /// The strip, whose far side runs from the first of `tips` to the second one.
    fn strip(&self, tips: [Vec3; 2], length: f64) -> Result<Part> {
        let lines: Vec<Line> =
            (0..=LOOKS).map(|i| self.line(self.at(i as f64 / LOOKS as f64))).collect::<Result<_>>()?;
        let mut fronts = Vec::with_capacity(lines.len());
        for line in &lines {
            let front = self.front(line);
            if front.length() < 1e-6 {
                let text = format!("ruled: the direction runs along the edge at {}", place(line.from));
                return Err(Error::refused(text));
            }
            if fronts.last().is_some_and(|last: &Vec3| last.dot(front) <= 0.0) {
                let text = format!("ruled: the direction runs along the edge near {}", place(line.from));
                return Err(Error::refused(text));
            }
            fronts.push(front.unit().unwrap_or(front));
        }
        let closed = (self.curve.end_point() - self.curve.start_point()).length() < CLOSE && smooth(self.curve);
        let folds = |p: Vec3| {
            Err(Error::refused(format!("ruled: the strip folds over itself beside {}, it is too wide there", place(p))))
        };
        if let Curve::Line { .. } = self.curve.curve
            && lines.iter().all(|line| (line.way - lines[0].way).length() < SAME)
        {
            let frame = Frame::new(lines[0].from, fronts[0], lines[0].along).ok_or(Error::broken("ruled: no plane"))?;
            if (tips[1] - tips[0]).dot(lines[0].along) < CLOSE {
                return Err(Error::refused(format!(
                    "ruled: the neighbours take away all of the strip at {}",
                    place(lines[0].from)
                )));
            }
            return self.between(Surface::Plane { frame }, line_between(tips[0], tips[1]), closed, fronts[0]);
        }
        if let Curve::Circle { frame, radius } = &self.curve.curve
            && let Some([out, up]) = even(frame, &lines)
        {
            let far = radius + out * length;
            if far < -CLOSE {
                return folds(lines[0].from);
            }
            let surface = if out.abs() < SAME {
                Surface::Cylinder { frame: *frame, radius: *radius }
            } else if up.abs() < SAME {
                Surface::Plane { frame: *frame }
            } else {
                Surface::Cone { frame: *frame, radius: *radius, half_angle: (out / up).atan() }
            };
            let origin = frame.origin + frame.z * (up * length);
            let rim = Segment {
                curve: Curve::Circle { frame: Frame { origin, ..*frame }, radius: far },
                start: self.curve.start,
                end: self.curve.end,
            };
            return self.between(surface, (far > CLOSE).then_some(rim), closed, fronts[0]);
        }
        // Every point of the far side has to go on in the way of the edge
        let far = |t: f64| self.line(t).map(|line| line.from + line.way * length);
        for (i, line) in lines.iter().enumerate() {
            let step = 1e-4 / LOOKS as f64;
            let share = (i as f64 / LOOKS as f64).clamp(step, 1.0 - step);
            let way = far(self.at(share + step))? - far(self.at(share - step))?;
            if way.dot(line.along) <= 0.0 {
                return folds(line.from);
            }
        }
        let parallel = lines.iter().all(|line| (line.way - lines[0].way).length() < SAME);
        let surface = if parallel {
            SplineSurface::extruded(&self.forward().to_spline(), lines[0].way * length)
        } else {
            fitted(&|t| self.line(t).map(|line| [line.from, line.from + line.way * length]), self.curve, closed)?
        };
        let (from, to) = surface.domain_u();
        let rim = |v: f64| {
            let whole = Segment { curve: Curve::Spline(Arc::new(surface.line_at_v(v))), start: from, end: to };
            if self.curve.end < self.curve.start { whole.reversed() } else { whole }
        };
        let level = fronts.iter().all(|front| (*front - fronts[0]).length() < SAME);
        if level {
            let frame = Frame::around(lines[0].from, fronts[0]).ok_or(Error::broken("ruled: no plane"))?;
            let rim = if parallel { shifted(self.curve, lines[0].way * length) } else { rim(1.0) };
            return self.between(Surface::Plane { frame }, Some(rim), closed, fronts[0]);
        }
        let (near, far) = if parallel {
            (self.curve.clone(), shifted(self.curve, lines[0].way * length))
        } else {
            (rim(0.0), rim(1.0))
        };
        let own = Rim { curve: &near, ..*self };
        own.between(Surface::Spline(Arc::new(surface.clone())), Some(far), closed, fronts[0])
    }

    /// The edge with rising parameters.
    fn forward(&self) -> Segment {
        if self.curve.end < self.curve.start { self.curve.reversed() } else { self.curve.clone() }
    }

    /// The part of a surface between the edge and the far side, which runs the same way. Without a far side all lines
    /// meet in one point. `front` is where the front of the strip looks where the edge begins.
    fn between(&self, surface: Surface, far: Option<Segment>, closed: bool, front: Vec3) -> Result<Part> {
        let start = self.curve.start_point();
        let foot = surface.nearest(start);
        // Not at the end itself, where a spline surface may have no normal
        let normal = surface.normal(foot.u, foot.v).ok_or(Error::broken("ruled: a strip without a normal"))?;
        let flipped = normal.dot(front) < 0.0;
        // Seen against the normal of the face the strip lies on the right of the edge; its own front goes on from there
        let turned = self.flipped != flipped;
        let tip = far.is_none().then(|| super::parts::tip(&surface)).flatten().filter(|_| closed);
        let mut borders = if closed {
            let mut borders = vec![vec![self.curve.reversed()]];
            borders.extend(far.map(|far| vec![far]));
            borders
        } else {
            let end = self.curve.end_point();
            let sides = match far {
                Some(far) => {
                    let (a, b) = (far.start_point(), far.end_point());
                    [line_between(start, a), Some(far), line_between(b, end)]
                }
                None => {
                    let line = self.line(self.curve.start)?;
                    let radius = match &self.curve.curve {
                        Curve::Circle { frame, radius } => {
                            radius / line.way.dot((start - frame.origin) / *radius).abs()
                        }
                        _ => return Err(Error::broken("ruled: lines that meet beside no circle")),
                    };
                    let tip = start + line.way * radius;
                    [line_between(start, tip), line_between(tip, end), None]
                }
            };
            vec![std::iter::once(self.curve.reversed()).chain(sides.into_iter().flatten()).collect()]
        };
        if turned {
            for border in &mut borders {
                *border = border.iter().rev().map(Segment::reversed).collect();
            }
        }
        Ok(Part { surface, flipped, borders, tip })
    }
}

/// What lies between the strips of two edges that follow each other.
fn corner(one: &Rim, next: &Rim, length: f64, bend: Bend) -> Result<Option<Meeting>> {
    let (before, after) = (one.line(one.curve.end)?, next.line(next.curve.start)?);
    if (before.way - after.way).length() * length < CLOSE / 10.0 {
        return Ok(None);
    }
    let p = before.from;
    let normal = if one.flipped { -before.up } else { before.up };
    // Where the strips lean back over the face, those of an outer corner run into each other
    let leans = before.way.dot(before.out);
    let gap = before.along.cross(after.along).dot(normal) * leans > 0.0;
    let straight = matches!((&one.curve.curve, &next.curve.curve), (Curve::Line { .. }, Curve::Line { .. }));
    if gap && bend == Bend::Round {
        return Ok(Some(Meeting::Fan(Box::new(fan(one, &before, &after, length)?))));
    }
    if !straight {
        let text = if gap {
            "ruled: a sharp corner beside a bent edge"
        } else {
            "ruled: strips beside a bent edge that run into each other"
        };
        return Err(missing(text));
    }
    let both = 1.0 + before.out.dot(after.out);
    if both < 1e-6 {
        return Err(Error::refused(format!("ruled: the strips never meet at the corner {}", place(p))));
    }
    let way = (before.out + after.out) * (leans / both) + before.up * before.way.dot(before.up);
    Ok(Some(Meeting::Cut(p + way * length)))
}

/// The lines that turn around a corner from one strip to the next.
fn fan(rim: &Rim, before: &Line, after: &Line, length: f64) -> Result<Part> {
    let (p, up) = (before.from, before.up);
    let (out, high) = (before.way - up * before.way.dot(up), before.way.dot(up));
    let wide = out.length();
    let x = out.unit().ok_or(Error::broken("ruled: a corner without a gap"))?;
    let other = after.way - up * after.way.dot(up);
    // The turn is shorter than half a circle
    let z = if out.cross(other).dot(up) < 0.0 { -up } else { up };
    let frame = Frame::new(p, z, x).ok_or(Error::broken("ruled: a corner without a frame"))?;
    let angle = other.dot(frame.y).atan2(other.dot(frame.x));
    let lift = up * (high * length);
    let rim_frame = Frame { origin: p + lift, ..frame };
    let arc = Segment { curve: Curve::Circle { frame: rim_frame, radius: wide * length }, start: 0.0, end: angle };
    let surface = if high.abs() < SAME {
        Surface::Plane { frame }
    } else {
        Surface::Cone { frame, radius: 0.0, half_angle: (wide / (high * up.dot(z))).atan() }
    };
    let (a, b) = (arc.start_point(), arc.end_point());
    let middle = surface.nearest(p + (a - p) * 0.25 + (b - p) * 0.25);
    let normal = surface.normal(middle.u, middle.v).ok_or(Error::broken("ruled: a fan without a normal"))?;
    let front = rim.front(before) + rim.front(after);
    let sides = [line_between(p, a), Some(arc), line_between(b, p)];
    let mut border: Vec<Segment> = sides.into_iter().flatten().collect();
    // The border turns around the way in which it is seen from here
    let seen = (a - p).cross(b - p).dot(normal);
    if seen < 0.0 {
        border = border.iter().rev().map(Segment::reversed).collect();
    }
    Ok(Part { surface, flipped: normal.dot(front) < 0.0, borders: vec![border], tip: None })
}

/// The shares of the direction from the axis of a circle and of the direction along it when all lines leave it alike.
fn even(frame: &Frame, lines: &[Line]) -> Option<[f64; 2]> {
    let shares = |line: &Line| -> Option<[f64; 3]> {
        let out = (line.from - frame.origin).unit()?;
        Some([line.way.dot(out), line.way.dot(frame.z), line.way.dot(frame.z.cross(out))])
    };
    let [out, up, _] = shares(&lines[0])?;
    lines
        .iter()
        .all(|line| shares(line).is_some_and(|[a, b, c]| (a - out).abs().max((b - up).abs()).max(c.abs()) < SAME))
        .then_some([out, up])
}

fn line_between(a: Vec3, b: Vec3) -> Option<Segment> {
    let direction = (b - a).unit()?;
    Some(Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() })
}

fn shifted(segment: &Segment, way: Vec3) -> Segment {
    let matrix = num::Matrix { origin: way, ..num::Matrix::IDENTITY };
    let curve = match &segment.curve {
        Curve::Line { origin, direction } => Curve::Line { origin: *origin + way, direction: *direction },
        Curve::Circle { frame, radius } => {
            Curve::Circle { frame: Frame { origin: frame.origin + way, ..*frame }, radius: *radius }
        }
        Curve::Ellipse { frame, major, minor } => {
            Curve::Ellipse { frame: Frame { origin: frame.origin + way, ..*frame }, major: *major, minor: *minor }
        }
        Curve::Spline(spline) => Curve::Spline(Arc::new(spline.moved(&matrix))),
    };
    Segment { curve, start: segment.start, end: segment.end }
}

/// The surface through lines that a function gives by their two ends, for the parameters of a curve.
fn fitted(ends: &dyn Fn(f64) -> Result<[Vec3; 2]>, curve: &Segment, closed: bool) -> Result<SplineSurface> {
    let (from, to) = (curve.start.min(curve.end), curve.start.max(curve.end));
    let across = Way { places: vec![0.0, 1.0], ends: Ends::Open };
    let mut steps = 16;
    while steps <= 2048 {
        let along =
            if closed { Way::even(steps, from, to, Ends::Ring) } else { Way::even(steps + 1, from, to, Ends::Open) };
        let count = if closed { steps } else { steps + 1 };
        let mut points = Vec::with_capacity(2 * count);
        for t in &along.places[..count] {
            points.extend(ends(*t)?);
        }
        let surface = SplineSurface::through_grid(&points, &along, &across).map_err(Error::refused)?;
        let mut off: f64 = 0.0;
        for pair in along.places.windows(2) {
            let t = (pair[0] + pair[1]) / 2.0;
            for (v, p) in [0.0, 1.0].into_iter().zip(ends(t)?) {
                off = off.max((surface.point(t, v) - p).length());
            }
        }
        if off < FIT {
            return Ok(surface);
        }
        steps *= 2;
    }
    Err(Error::refused(format!("ruled: no smooth surface comes closer than {FIT} mm to the lines of a strip")))
}

/// The straight lines from one curve to another. Both are walked in the same direction, and points with the same share of
/// the parameters (of the angle, along an arc) are joined; two closed curves should therefore begin beside each other. Curves in one plane give a
/// plane, arcs around one axis a cylinder or a cone, two lines that lie in no plane a saddle. The front lies on the left
/// of the first curve.
///
/// Refused: one closed curve and an open one, curves that touch, lines that cross each other because the curves run
/// against each other.
pub fn ruled_between(shapes: &mut Shapes, one: &Segment, two: &Segment) -> Result<Body> {
    let round = [one, two].map(|curve| (curve.end_point() - curve.start_point()).length() < CLOSE);
    if round[0] != round[1] {
        return Err(Error::refused("ruled: one curve is closed and the other one is not"));
    }
    if ![one, two].iter().all(|curve| curve.start.is_finite() && curve.end.is_finite() && finite(curve.start_point())) {
        return Err(Error::argument("ruled: a curve is not finite"));
    }
    let closed = round[0];
    let at = |curve: &Segment, share: f64| curve.start + (curve.end - curve.start) * share;
    let place_of = |curve: &Segment, share: f64| curve.curve.point(at(curve, share));
    let mut normals = Vec::with_capacity(2 * LOOKS);
    for i in 0..=LOOKS {
        let share = i as f64 / LOOKS as f64;
        let across = place_of(two, share) - place_of(one, share);
        if across.length() < CLOSE {
            return Err(Error::refused(format!("ruled: the curves touch at {}", place(place_of(one, share)))));
        }
        for curve in [one, two] {
            let way = curve.curve.derivatives(at(curve, share))[1] * (curve.end - curve.start);
            normals.push(way.cross(across).unit().ok_or(Error::refused("ruled: a line runs along its curve"))?);
        }
    }
    // Between both ends of a line the normal is a mean of these two. It vanishes only when they are opposite.
    for pair in normals.chunks(2) {
        if pair[0].dot(pair[1]) < 1e-6 - 1.0 {
            return Err(Error::refused("ruled: the lines cross each other, or the curves run against each other"));
        }
    }
    let level = normals.iter().all(|normal| (*normal - normals[0]).length() < SAME);
    let same_axis = match (&one.curve, &two.curve) {
        (Curve::Circle { frame: a, radius: r }, Curve::Circle { frame: b, radius: q }) if !level => {
            let high = (b.origin - a.origin).dot(a.z);
            let beside = (b.origin - a.origin - a.z * high).length();
            let alike = (0..=LOOKS).all(|i| {
                let share = i as f64 / LOOKS as f64;
                let out =
                    |curve: &Segment, frame: &Frame, radius: f64| (place_of(curve, share) - frame.origin) / radius;
                (out(one, a, *r) - out(two, b, *q)).length() < SAME
            });
            (alike && beside < SAME).then(|| {
                if (r - q).abs() < SAME {
                    Surface::Cylinder { frame: *a, radius: *r }
                } else {
                    Surface::Cone { frame: *a, radius: *r, half_angle: ((q - r) / high).atan() }
                }
            })
        }
        _ => None,
    };
    let (surface, near, far) = if level {
        let frame = Frame::around(one.start_point(), normals[0]).ok_or(Error::broken("ruled: no plane"))?;
        (Surface::Plane { frame }, one.clone(), two.clone())
    } else if let Some(surface) = same_axis {
        (surface, one.clone(), two.clone())
    } else {
        let sweep = |curve: &Segment| match curve.curve {
            Curve::Circle { .. } | Curve::Ellipse { .. } => Some((curve.end - curve.start).abs()),
            _ => None,
        };
        // The parameter of an arc as a spline is not its angle, but arcs of one length have the same one
        let alike = match [one, two].map(sweep) {
            [Some(a), Some(b)] => (a - b).abs() < SAME,
            [a, b] => a.is_none() && b.is_none(),
        };
        let surface = if alike {
            SplineSurface::through(&[one, two].map(Segment::to_spline), true, None, None).map_err(Error::refused)?
        } else {
            let shares = Segment { curve: one.curve.clone(), start: 0.0, end: 1.0 };
            fitted(&|share| Ok([place_of(one, share), place_of(two, share)]), &shares, closed)?
        };
        let (start, end) = surface.domain_u();
        let rim = |v: f64| Segment { curve: Curve::Spline(Arc::new(surface.line_at_v(v))), start, end };
        let (near, far) = (rim(0.0), rim(1.0));
        (Surface::Spline(Arc::new(surface)), near, far)
    };
    let foot = surface.nearest(near.start_point());
    let normal = surface.normal(foot.u, foot.v).ok_or(Error::broken("ruled: a strip without a normal"))?;
    let flipped = normal.dot(normals[0]) < 0.0;
    let mut borders = if closed {
        vec![vec![near], vec![far.reversed()]]
    } else {
        let right = line_between(near.end_point(), far.end_point());
        let left = line_between(far.start_point(), near.start_point());
        vec![[Some(near), right, Some(far.reversed()), left].into_iter().flatten().collect()]
    };
    if flipped {
        for border in &mut borders {
            *border = border.iter().rev().map(Segment::reversed).collect();
        }
    }
    let part = Part { surface, flipped, borders, tip: None };
    joined(shapes, &[part], CLOSE, false)?.bodies.pop().ok_or(Error::broken("ruled: no strip"))
}
