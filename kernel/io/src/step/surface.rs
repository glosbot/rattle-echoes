// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces of every kind that a file can have, and how their parameters there become those here.

use super::curve::{self, DEPTH, Kind};
use super::spline;
use super::text::{Part, Record, number, reference};
use super::unit::Units;
use super::{FAR, Reader};
use crate::Error;
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface, patches};
use num::Vec3;
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

/// Two directions this close are the same, as the length of their cross product.
const ALIKE: f64 = 1e-9;
/// A surface beside a spline surface has no exact form here. It may be this far beside the true one, in millimetres.
const BESIDE: f64 = 1e-4;
/// How much farther than its borders the surface of a face reaches, as a part of its size: they may lie on its end.
const ROOM: f64 = 0.01;

/// A point of a border is on a ring when it is no farther from it than this, in millimetres.
const ON: f64 = 1e-4;

/// How one parameter of the file becomes one here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// `shift + scale * t`
    Even { shift: f64, scale: f64 },
    /// The angle `shift + scale * t` on an ellipse or a turn that is written as a spline here: only its quarters have the
    /// same parameter.
    Quarters { shift: f64, scale: f64 },
}

impl Way {
    pub fn at(&self, t: f64) -> f64 {
        match self {
            Way::Even { shift, scale } => shift + scale * t,
            Way::Quarters { shift, scale } => {
                let angle = shift + scale * t;
                let quarter = (angle / FRAC_PI_2).floor();
                let rest = angle - quarter * FRAC_PI_2;
                // On a quarter with the weights 1, cos 45°, 1 the two ends count like the sines of half the angles to them
                let (a, b) = ((rest / 2.0).sin(), ((FRAC_PI_2 - rest) / 2.0).sin());
                (quarter + a / (a + b)) * FRAC_PI_2
            }
        }
    }
}

/// A surface as a file has it.
#[derive(Clone, Debug)]
pub struct Ground {
    pub surface: Surface,
    /// Its normal in the file points to the other side.
    pub turned: bool,
    /// How u and v of the file become those here. `None` where they do not go each by itself.
    pub ways: Option<[Way; 2]>,
}

const SAME: Way = Way::Even { shift: 0.0, scale: 1.0 };

/// The surface of a record. `around` are points whose hull holds the borders of the face: a surface without end that has to
/// be written as a spline reaches as far as they do.
pub fn surface(reader: &mut Reader, id: u64, units: &Units, around: &[Vec3], depth: usize) -> Result<Ground, Error> {
    let record = reader.record(id)?;
    if depth > DEPTH {
        return Err(record.error("surfaces are made from each other too often"));
    }
    let part = &record.parts[0];
    let angle = Way::Even { shift: 0.0, scale: units.angle.unwrap_or(1.0) };
    let long = Way::Even { shift: 0.0, scale: units.length };
    let plain = |surface: Surface, ways: [Way; 2]| Ground { surface, turned: false, ways: Some(ways) };
    if record.parts.len() > 1 {
        return Ok(plain(Surface::Spline(Arc::new(b_spline(reader, &record, units)?)), [SAME; 2]));
    }
    Ok(match part.kind {
        "PLANE" => plain(Surface::Plane { frame: reader.frame(part.reference(1)?, units)? }, [long; 2]),
        "CYLINDRICAL_SURFACE" => {
            let frame = reader.frame(part.reference(1)?, units)?;
            plain(Surface::Cylinder { frame, radius: units.size(part, 2)? }, [angle, long])
        }
        "CONICAL_SURFACE" => {
            let radius = part.number(2)? * units.length;
            let half_angle =
                part.number(3)? * units.angle.ok_or_else(|| part.error("the file has no unit for angles"))?;
            if !(0.0..FAR).contains(&radius) || !(half_angle.abs() > 0.0 && half_angle.abs() < FRAC_PI_2) {
                return Err(part.error("this cone has no possible size"));
            }
            plain(Surface::Cone { frame: reader.frame(part.reference(1)?, units)?, radius, half_angle }, [angle, long])
        }
        "SPHERICAL_SURFACE" => {
            let frame = reader.frame(part.reference(1)?, units)?;
            plain(Surface::Sphere { frame, radius: units.size(part, 2)? }, [angle; 2])
        }
        "TOROIDAL_SURFACE" => {
            let (major, minor) = (units.size(part, 2)?, units.size(part, 3)?);
            plain(Surface::Torus { frame: reader.frame(part.reference(1)?, units)?, major, minor }, [angle; 2])
        }
        "DEGENERATE_TOROIDAL_SURFACE" => {
            let (major, minor) = (units.size(part, 2)?, units.size(part, 3)?);
            half_ring(reader.frame(part.reference(1)?, units)?, major, minor, part)?
        }
        "SURFACE_OF_LINEAR_EXTRUSION" => pushed(reader, part, units, around, depth)?,
        "SURFACE_OF_REVOLUTION" => turned(reader, part, units, around, depth)?,
        "RECTANGULAR_TRIMMED_SURFACE" => {
            // The borders of the face say where it ends
            let basis = surface(reader, part.reference(1)?, units, around, depth + 1)?;
            let (u, v) = (part.flag(6)?, part.flag(7)?);
            Ground { turned: basis.turned != (u != v), ways: basis.ways.filter(|_| u && v), ..basis }
        }
        "CURVE_BOUNDED_SURFACE" => surface(reader, part.reference(1)?, units, around, depth + 1)?,
        "ORIENTED_SURFACE" => {
            // The name, the surface and whether it stays as it is. Some write `*` before the surface, as for a shell
            let at =
                part.count().checked_sub(2).ok_or_else(|| part.error("an ORIENTED_SURFACE without its surface"))?;
            let basis = surface(reader, part.reference(at)?, units, around, depth + 1)?;
            // Turned round with `.F.`, on top of what its own surface is
            Ground { turned: basis.turned == part.flag(at + 1)?, ..basis }
        }
        "SURFACE_REPLICA" => {
            let place = curve::operator(reader, part.reference(2)?, units)?;
            let basis = surface(reader, part.reference(1)?, units, &back(&place, around), depth + 1)?;
            let moved = basis.surface.moved(&place).ok_or_else(|| part.error("this copy of a surface is stretched"))?;
            // A mirror moves the normal along with the surface, but not the product of its two directions
            let mirrored = place.determinant() < 0.0;
            Ground { surface: moved, turned: basis.turned != mirrored, ways: None }
        }
        "OFFSET_SURFACE" => {
            let basis = surface(reader, part.reference(1)?, units, around, depth + 1)?;
            let distance = part.number(2)? * units.length * if basis.turned { -1.0 } else { 1.0 };
            let beside = patches::offset(&basis.surface, distance, BESIDE).map_err(|error| part.error(error.text))?;
            Ground { surface: beside.surface, ..basis }
        }
        kind if B_SPLINES.contains(&kind) => {
            plain(Surface::Spline(Arc::new(b_spline(reader, &record, units)?)), [SAME; 2])
        }
        kind => return Err(record.error(format!("surfaces of the kind {kind} cannot be read"))),
    })
}

const B_SPLINES: [&str; 4] =
    ["B_SPLINE_SURFACE_WITH_KNOTS", "BEZIER_SURFACE", "UNIFORM_SURFACE", "QUASI_UNIFORM_SURFACE"];

/// Points as they lie before a move.
fn back(place: &num::Matrix, points: &[Vec3]) -> Vec<Vec3> {
    let square = place.x.dot(place.x);
    let before = |p: &Vec3| {
        let way = *p - place.origin;
        Vec3::new(way.dot(place.x), way.dot(place.y), way.dot(place.z)) / square
    };
    points.iter().map(before).collect()
}

/// The least and the most of a value over some points, with a little room on both sides.
fn range(around: &[Vec3], value: impl Fn(Vec3) -> f64) -> Option<(f64, f64)> {
    let ends = (f64::INFINITY, f64::NEG_INFINITY);
    let (low, high) = around.iter().map(|p| value(*p)).fold(ends, |(a, b), v| (a.min(v), b.max(v)));
    let room = ROOM * (high - low).max(curve::SAME);
    (low.is_finite() && high.is_finite()).then_some((low - room, high + room))
}

/// The apple or the lemon of a ring whose tube is thicker than its middle: a turned arc, which ends in the axis.
fn half_ring(frame: Frame, major: f64, minor: f64, part: &Part) -> Result<Ground, Error> {
    if minor <= major {
        return Err(part.error("the tube of this ring is not thick enough to reach its axis"));
    }
    // Where the tube meets the axis, as an angle around the tube
    let tip = (-major / minor).acos();
    let (low, high) = if part.flag(4)? { (-tip, tip) } else { (tip, TAU - tip) };
    let tube = Frame { origin: frame.origin + frame.x * major, x: frame.x, y: frame.z, z: -frame.y };
    let arc = Segment { curve: Curve::Circle { frame: tube, radius: minor }, start: low, end: high };
    let mut arc = arc.to_spline();
    for end in [0, arc.points.len() - 1] {
        let height = (arc.points[end] - frame.origin).dot(frame.z);
        arc.points[end] = frame.origin + frame.z * height;
    }
    let surface = spline::revolution(&arc, frame.origin, frame.z);
    Ok(Ground { surface: Surface::Spline(Arc::new(surface)), turned: false, ways: None })
}

/// A curve as a spline that has ends, for a surface that is swept by it, and how its parameter of the file becomes that of
/// the spline.
fn swept(whole: &curve::Whole, part: &Part, hull: &[Vec3], units: &Units) -> Result<(Spline, Option<Way>), Error> {
    let same = Way::Even { shift: whole.shift, scale: whole.scale };
    if let (Kind::Plain(curve @ (Curve::Circle { .. } | Curve::Ellipse { .. })), Some((start, end))) =
        (&whole.kind, whole.ends)
    {
        // Only this piece is meant: the rest of the circle can cross the axis or the piece itself
        return Ok((Segment { curve: curve.clone(), start: start.min(end), end: start.max(end) }.to_spline(), None));
    }
    Ok(match &whole.kind {
        Kind::Plain(Curve::Spline(spline)) => ((**spline).clone(), Some(same)),
        Kind::Plain(Curve::Circle { frame, radius }) => (
            spline::ellipse(frame, *radius, *radius),
            units.angle.map(|scale| Way::Quarters { shift: whole.shift, scale }),
        ),
        Kind::Plain(Curve::Ellipse { frame, major, minor }) => (
            spline::ellipse(frame, *major, *minor),
            units.angle.map(|scale| Way::Quarters { shift: whole.shift, scale }),
        ),
        _ => {
            // `hull` are points near the piece that is needed
            let (low, high) =
                range_on(whole, hull).ok_or_else(|| part.error("a face on this surface has no border"))?;
            let piece = whole.piece(low, high).map_err(|text| part.error(text))?;
            let way = if matches!(whole.kind, Kind::Hyperbola(_)) { None } else { Some(same) };
            (piece.to_spline(), way)
        }
    })
}

/// The parameters between which a curve without ends passes all these points.
fn range_on(whole: &curve::Whole, hull: &[Vec3]) -> Option<(f64, f64)> {
    let ends = (f64::INFINITY, f64::NEG_INFINITY);
    let at = hull.iter().map(|p| whole.nearest(*p));
    let (low, high) = at.fold(ends, |(a, b), t| (a.min(t), b.max(t)));
    let room = ROOM * (high - low);
    (low < high && low.is_finite() && high.is_finite()).then_some((low - room, high + room))
}

fn pushed(reader: &mut Reader, part: &Part, units: &Units, around: &[Vec3], depth: usize) -> Result<Ground, Error> {
    let whole = curve::whole(reader, part.reference(1)?, units, depth + 1)?;
    let (direction, size) = curve::vector(reader, part.reference(2)?, units)?;
    // A curve that runs backwards turns the normal, too
    let turned = whole.back;
    let along = Way::Even { shift: whole.shift, scale: whole.scale };
    let known = |ways: [Way; 2]| (!whole.back).then_some(ways);
    match &whole.kind {
        Kind::Plain(Curve::Line { origin, direction: x }) => {
            let z = x.cross(direction).unit().filter(|_| x.cross(direction).length() > ALIKE);
            let z = z.ok_or_else(|| part.error("a line that is pushed along itself is no surface"))?;
            let frame = Frame { origin: *origin, x: *x, y: z.cross(*x), z };
            // On a slanted one u grows with v
            let is_square = x.dot(direction).abs() < ALIKE;
            let ways = [along, Way::Even { shift: 0.0, scale: size }];
            return Ok(Ground { surface: Surface::Plane { frame }, turned, ways: known(ways).filter(|_| is_square) });
        }
        Kind::Plain(Curve::Circle { frame, radius }) if frame.z.cross(direction).length() < ALIKE => {
            let up = frame.z.dot(direction).signum();
            let ways = known([along, Way::Even { shift: 0.0, scale: size * up }]).filter(|_| units.angle.is_some());
            let surface = Surface::Cylinder { frame: *frame, radius: *radius };
            return Ok(Ground { surface, turned: turned != (up < 0.0), ways });
        }
        _ => {}
    }
    // A conic without ends is seen along the direction: there its piece lies behind the borders
    let flat = flattened(&whole, direction, around);
    let (curve, way) = swept(&whole, part, &flat, units)?;
    let reach = |points: &[Vec3]| {
        let at = points.iter().map(|p| p.dot(direction));
        at.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)))
    };
    let ((least, most), (from, to)) = (reach(&curve.points), reach(around));
    let (low, high) = (from - most, to - least);
    if !(low.is_finite() && high.is_finite() && low < high) {
        return Err(part.error("a face on this surface has no border"));
    }
    let surface = Surface::Spline(Arc::new(spline::extrusion(&curve, direction, low, high)));
    Ok(Ground { surface, turned, ways: way.and_then(|way| known([way, Way::Even { shift: 0.0, scale: size }])) })
}

/// Points moved along a direction into the plane of a conic.
fn flattened(whole: &curve::Whole, direction: Vec3, around: &[Vec3]) -> Vec<Vec3> {
    let frame = match &whole.kind {
        Kind::Hyperbola(curve) => curve.frame,
        Kind::Parabola(curve) => curve.frame,
        Kind::Plain(_) => return Vec::new(),
    };
    let steep = direction.dot(frame.z);
    around.iter().map(|p| *p - direction * ((*p - frame.origin).dot(frame.z) / steep)).collect()
}

/// The part of a circle that a face on the ring turned from it uses, when the circle crosses the axis beside its middle:
/// the ring then goes through itself, and is an apple with a lemon in it. The points of the borders tell which of the two
/// it is. Where they do not, because the face is all of it, the circle begins with the part that is meant. That is how
/// OpenCascade writes it; the second value is true, since the file does not say it.
fn half_circle(whole: &curve::Whole, origin: Vec3, z: Vec3, around: &[Vec3]) -> Option<((f64, f64), bool)> {
    let (Kind::Plain(Curve::Circle { frame, radius }), None) = (&whole.kind, whole.ends) else { return None };
    let foot = |p: Vec3| origin + z * (p - origin).dot(z);
    let (middle, beside) = (foot(frame.origin), frame.origin - foot(frame.origin));
    let far = beside.length();
    let is_flat = frame.z.dot(z).abs() < ALIKE && (frame.origin - origin).dot(frame.z).abs() < curve::SAME;
    if !is_flat || far < curve::SAME || far >= *radius - curve::SAME {
        return None;
    }
    let mut votes = 0;
    for &p in around {
        let (out, up) = ((p - foot(p)).length(), (p - middle).dot(z));
        let [apple, lemon] = [out - far, out + far].map(|out| (out.hypot(up) - radius).abs() < ON);
        votes += i32::from(apple) - i32::from(lemon);
    }
    let x = beside / far;
    let begins = whole.point(whole.shift + 1e-3 * whole.scale.signum());
    let is_apple = if votes == 0 { (begins - middle).dot(x) > 0.0 } else { votes > 0 };
    // The angle that leads away from the axis, and how far from there the circle meets the axis
    let (away, tip) = (frame.y.dot(x).atan2(frame.x.dot(x)), (-far / radius).acos());
    let (low, high) = if is_apple { (away - tip, away + tip) } else { (away + tip, away + TAU - tip) };
    Some(((low, high), votes == 0))
}

fn turned(reader: &mut Reader, part: &Part, units: &Units, around: &[Vec3], depth: usize) -> Result<Ground, Error> {
    let mut whole = curve::whole(reader, part.reference(1)?, units, depth + 1)?;
    let axis = reader.record(part.reference(2)?)?;
    let Some(axis) = axis.part("AXIS1_PLACEMENT") else {
        return Err(axis.error("this should be an AXIS1_PLACEMENT"));
    };
    let origin = reader.point(axis.reference(1)?, units)?;
    let z = if let Some(id) = reference(axis.value(2)) { reader.direction(id)? } else { Vec3::Z };
    if let Some((ends, is_guess)) = half_circle(&whole, origin, z, around) {
        whole.ends = Some(ends);
        if is_guess {
            let text = "this ring goes through itself, and no border says whether the face is its inner or its outer part: \
                        it was read as the one with which the circle begins";
            reader.repairs.push(part.error(text));
        }
    }
    let foot = |p: Vec3| origin + z * (p - origin).dot(z);
    let arm = |p: Vec3| p - foot(p);
    let turn = units.angle.map(|scale| Way::Even { shift: 0.0, scale });
    // u of the file is 0 where the curve lies, and its v is the parameter of the curve
    let ground = |surface: Surface, v: Option<Way>, sample: f64| {
        let ways = turn.zip(v).map(|(u, v)| [u, v]).filter(|_| !whole.back);
        let p = whole.point(sample);
        let step = 1e-4 * whole.scale.abs().max(1e-9);
        let along = (whole.point(sample + step) - whole.point(sample - step)) * if whole.back { -1.0 } else { 1.0 };
        let normal = z.cross(p - origin).cross(along);
        let foot = surface.nearest(p);
        let own = surface.normal(foot.u, foot.v).unwrap_or(normal);
        Ground { surface, turned: own.dot(normal) < 0.0, ways }
    };
    match &whole.kind {
        Kind::Plain(Curve::Line { origin: start, direction }) => {
            let rise = direction.dot(z);
            // The place where the line comes nearest to the axis
            let across = *direction - z * rise;
            let near = if across.length() > ALIKE { -arm(*start).dot(across) / across.dot(across) } else { 0.0 };
            let close = whole.point(near);
            // On the side where the face lies: behind the tip of a cone the normal turns round
            let middle = around.iter().map(|p| (*p - close).dot(z)).sum::<f64>() / around.len().max(1) as f64;
            let sample =
                if rise.abs() < ALIKE || middle.abs() < curve::SAME { near + 1.0 } else { near + middle / rise };
            if rise.abs() < ALIKE {
                let out = arm(whole.point(sample)).unit().unwrap_or(across);
                let frame = Frame { origin: foot(*start), x: out, y: z.cross(out), z };
                return Ok(ground(Surface::Plane { frame }, None, sample));
            }
            let height = |t: f64| (whole.point(t) - origin).dot(z);
            let v = Way::Even { shift: height(whole.shift), scale: rise * whole.scale };
            if across.length() <= ALIKE {
                let out = arm(*start);
                let x = out.unit().filter(|_| out.length() > curve::SAME);
                let x = x.ok_or_else(|| part.error("a line that is turned around itself is no surface"))?;
                let frame = Frame { origin, x, y: z.cross(x), z };
                return Ok(ground(Surface::Cylinder { frame, radius: out.length() }, Some(v), sample));
            }
            if arm(close).length() < curve::SAME {
                // The axis points from the tip to the face
                let slope = across.length() / rise.abs();
                let z = if middle < 0.0 { -z } else { z };
                let x = across / across.length();
                let frame = Frame { origin: foot(close), x, y: z.cross(x), z };
                let surface = Surface::Cone { frame, radius: 0.0, half_angle: slope.atan() };
                return Ok(ground(surface, None, sample));
            }
        }
        Kind::Plain(Curve::Circle { frame, radius }) => {
            let (middle, beside) = (foot(frame.origin), arm(frame.origin));
            // The axis lies in the plane of the circle
            let is_flat = frame.z.dot(z).abs() < ALIKE && (frame.origin - origin).dot(frame.z).abs() < curve::SAME;
            if is_flat && beside.length() < curve::SAME {
                // Beyond the poles the normal turns round. Without ends the side counts on which the circle begins
                let sample = whole.ends.map_or(whole.shift + 0.1, |(start, end)| (start + end) / 2.0);
                let x = z.cross(frame.z);
                let frame = Frame { origin: middle, x, y: z.cross(x), z };
                return Ok(ground(Surface::Sphere { frame, radius: *radius }, None, sample));
            }
            if is_flat && beside.length() > *radius {
                let x = beside / beside.length();
                let own = Frame { origin: middle, x, y: z.cross(x), z };
                // Where the circle begins, and whether it rises from the outside
                let start = frame.x.dot(z).atan2(frame.x.dot(x));
                let way = if frame.y.dot(x * -start.sin() + z * start.cos()) > 0.0 { 1.0 } else { -1.0 };
                let v = Way::Even { shift: start + way * whole.shift, scale: way * whole.scale };
                let surface = Surface::Torus { frame: own, major: beside.length(), minor: *radius };
                return Ok(ground(surface, Some(v), 0.3));
            }
        }
        _ => {}
    }
    // Of a curve without ends the piece as high as the borders is needed
    let hull = match (&whole.kind, range(around, |p| (p - origin).dot(z))) {
        (Kind::Plain(Curve::Line { origin: start, direction }), Some((low, high))) => {
            let at = |height: f64| {
                let t = (height - (*start - origin).dot(z)) / direction.dot(z);
                *start + *direction * t
            };
            vec![at(low), at(high)]
        }
        (Kind::Hyperbola(_) | Kind::Parabola(_), Some((low, high))) => as_high(&whole, origin, z, low, high, around)
            .ok_or_else(|| part.error("the borders of a face on this surface do not lie on it"))?,
        _ => Vec::new(),
    };
    let (mut curve, way) = swept(&whole, part, &hull, units)?;
    for end in [0, curve.points.len() - 1] {
        // What ends in the axis does so exactly
        if arm(curve.points[end]).length() < curve::SAME {
            curve.points[end] = foot(curve.points[end]);
        }
    }
    let surface = Surface::Spline(Arc::new(spline::revolution(&curve, origin, z)));
    let quarters = units.angle.map(|scale| Way::Quarters { shift: 0.0, scale });
    Ok(Ground { surface, turned: whole.back, ways: quarters.zip(way).map(|(u, v)| [u, v]).filter(|_| !whole.back) })
}

/// Points of a conic around those that lie as high and as far from an axis as the borders of a face.
fn as_high(whole: &curve::Whole, origin: Vec3, z: Vec3, low: f64, high: f64, around: &[Vec3]) -> Option<Vec<Vec3>> {
    let far = |p: Vec3| (p - origin).cross(z).length();
    let most = around.iter().map(|p| far(*p)).fold(0.0, f64::max) * (1.0 + ROOM);
    let fits = |t: f64| {
        let p = whole.point(t);
        let height = (p - origin).dot(z);
        height >= low && height <= high && far(p) <= most
    };
    // From the middle of the curve outwards on both sides, in steps that grow
    let size = match &whole.kind {
        Kind::Hyperbola(_) => 0.01,
        _ => 0.01 * whole.scale.abs(),
    };
    let steps = (0..4000).map(|i| size * 1.005f64.powi(i) - size);
    let (mut first, mut last): (Option<f64>, Option<f64>) = (None, None);
    for t in steps.flat_map(|t| [t, -t]).filter(|t| fits(*t)) {
        first = Some(first.map_or(t, |first| first.min(t)));
        last = Some(last.map_or(t, |last| last.max(t)));
    }
    let (first, last) = (first?, last?);
    let room = size + ROOM * (last - first).max(first.abs().max(last.abs()));
    Some(vec![whole.point(first - room), whole.point(last + room)])
}

fn b_spline(reader: &mut Reader, record: &Record, units: &Units) -> Result<SplineSurface, Error> {
    let own = record.part("B_SPLINE_SURFACE_WITH_KNOTS");
    let named = |kinds: &[&str]| kinds.iter().find_map(|kind| record.part(kind));
    let Some(kind) = own.or(named(&["BEZIER_SURFACE", "UNIFORM_SURFACE", "QUASI_UNIFORM_SURFACE"])) else {
        return Err(record.error(format!("surfaces of the kind {} cannot be read", record.kind())));
    };
    let (base, first, rest) = match record.part("B_SPLINE_SURFACE") {
        Some(base) => (base, 0, 0),
        None => (kind, 1, 8),
    };
    let (degree_u, degree_v) = (base.whole(first)?, base.whole(first + 1)?);
    let rows = base.rows(first + 2, reference)?;
    let wrong = |message: &str| record.error(message);
    let count_v = rows.first().map_or(0, Vec::len);
    if rows.iter().any(|row| row.len() != count_v) {
        return Err(wrong("the rows of points have different lengths"));
    }
    let mut points = Vec::with_capacity(rows.len() * count_v);
    for id in rows.iter().flatten() {
        points.push(reader.point(*id, units)?);
    }
    let one = |degree: usize, count: usize, at: usize| {
        if own.is_none() {
            return spline::even_knots(kind.kind, degree, count).map_err(wrong);
        }
        spline::knots(degree, count, &kind.wholes(rest + at)?, &kind.numbers(rest + at + 2)?).map_err(wrong)
    };
    let (knots_u, knots_v) = (one(degree_u, rows.len(), 0)?, one(degree_v, count_v, 1)?);
    let weights = match record.part("RATIONAL_B_SPLINE_SURFACE") {
        Some(part) => {
            let weights = part.rows(0, number)?;
            if weights.len() != rows.len() || weights.iter().any(|row| row.len() != count_v) {
                return Err(wrong("the weights do not fit the points"));
            }
            spline::weights(weights.concat(), points.len()).map_err(wrong)?
        }
        None => Vec::new(),
    };
    Ok(SplineSurface { degree_u, degree_v, knots_u, knots_v, points, weights })
}
