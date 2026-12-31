// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves of every kind that a file can have, in space and on the flat map of a surface.

use super::Reader;
use super::spline;
use super::text::{Part, Record, Value, number, reference};
use super::unit::Units;
use crate::Error;
use geom::{Curve, Frame, Hyperbola, Parabola, Segment, Spline};
use num::{Matrix, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// Points that are closer than this are taken as the same place, in millimetres.
pub const SAME: f64 = 1e-6;
/// How far a curve that has no exact form here may be beside the one of the file, in millimetres: a curve beside another
/// one, and a curve that is only drawn on its surface.
pub const CLOSE: f64 = 1e-6;
/// Pieces of one curve may be this far apart, in millimetres.
const GAP: f64 = 0.01;
/// Curves can be made from others. Real files need three of them.
pub const DEPTH: usize = 12;
/// A piece of a hyperbola reaches no farther than this parameter. Behind it the numbers grow beyond all sizes.
const LONG: f64 = 100.0;

/// The curve itself, mostly without ends.
#[derive(Clone, Debug)]
pub enum Kind {
    Plain(Curve),
    Hyperbola(Hyperbola),
    Parabola(Parabola),
}

/// A curve as a file has it.
#[derive(Clone, Debug)]
pub struct Whole {
    pub kind: Kind,
    /// The file walks it against its parameter here.
    pub back: bool,
    /// The parameter here is `shift + scale * t` for the parameter t of the file.
    pub scale: f64,
    pub shift: f64,
    /// The parameters here between which the file uses it, of a TRIMMED_CURVE.
    pub ends: Option<(f64, f64)>,
}

impl Whole {
    fn new(kind: Kind) -> Whole {
        Whole { kind, back: false, scale: 1.0, shift: 0.0, ends: None }
    }

    pub fn point(&self, t: f64) -> Vec3 {
        match &self.kind {
            Kind::Plain(curve) => curve.point(t),
            Kind::Hyperbola(curve) => curve.point(t),
            Kind::Parabola(curve) => curve.point(t),
        }
    }

    pub fn nearest(&self, p: Vec3) -> f64 {
        match &self.kind {
            Kind::Plain(Curve::Spline(curve)) => spline::nearest(curve, p),
            Kind::Plain(curve) => curve.nearest(p),
            // One value of y belongs to one point only, which is quicker and as good for a point on the curve
            Kind::Hyperbola(curve) => (curve.frame.local(p).y / curve.minor).asinh(),
            Kind::Parabola(curve) => curve.frame.local(p).y,
        }
    }

    /// All of it, when it has ends or comes back to its beginning.
    fn all(&self) -> Option<Segment> {
        let Kind::Plain(curve) = &self.kind else { return None };
        let (start, end) = match curve {
            Curve::Line { .. } => return None,
            Curve::Circle { .. } | Curve::Ellipse { .. } => (0.0, TAU),
            Curve::Spline(spline) => spline::domain(spline),
        };
        let all = Segment { curve: curve.clone(), start, end };
        Some(if self.back { all.reversed() } else { all })
    }

    /// The piece between two parameters.
    pub fn piece(&self, from: f64, to: f64) -> Result<Segment, String> {
        match &self.kind {
            Kind::Plain(curve) => Ok(Segment { curve: curve.clone(), start: from, end: to }),
            Kind::Hyperbola(Hyperbola { frame, major, minor }) => {
                // Not a number either, when the hyperbola is far too large or small
                if !(from != to && (to - from).abs() <= LONG) {
                    return Err("this edge does not run along its hyperbola".into());
                }
                let spline = spline::hyperbola(frame, *major, *minor, from.min(to), from.max(to));
                let (first, last) = spline::domain(&spline);
                let (start, end) = if from < to { (first, last) } else { (last, first) };
                Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
            }
            Kind::Parabola(curve) => curve.piece(from, to).map_err(|error| error.text),
        }
    }

    /// The piece from one point to another, along the curve or, with `forward` off, against it. A `round` one begins and
    /// ends in the same point.
    pub fn between(&self, a: Vec3, b: Vec3, forward: bool, round: bool) -> Result<Segment, String> {
        let forward = forward != self.back;
        match &self.kind {
            Kind::Plain(Curve::Line { .. }) => {
                let (start, end) = (self.nearest(a), self.nearest(b));
                if round || start == end || (start < end) != forward {
                    return Err("this straight edge does not run from its start to its end".into());
                }
                self.piece(start, end)
            }
            Kind::Hyperbola(_) | Kind::Parabola(_) => {
                let (from, to) = (self.nearest(a), self.nearest(b));
                if (from < to) != forward {
                    let name = if matches!(self.kind, Kind::Hyperbola(_)) { "hyperbola" } else { "parabola" };
                    return Err(format!("this edge does not run along its {name}"));
                }
                self.piece(from, to)
            }
            Kind::Plain(curve @ (Curve::Circle { .. } | Curve::Ellipse { .. })) => {
                let start = curve.nearest(a);
                let mut turn = if round { TAU } else { (curve.nearest(b) - start).rem_euclid(TAU) };
                if !forward && !round {
                    turn = TAU - turn;
                }
                // Two corners in almost the same place: the edge between them is short, not a whole turn
                if !round && TAU - turn < 1e-9 {
                    turn -= TAU;
                }
                self.piece(start, if forward { start + turn } else { start - turn })
            }
            Kind::Plain(Curve::Spline(spline)) => along(spline, a, b, forward, round),
        }
    }
}

fn along(spline: &Arc<Spline>, a: Vec3, b: Vec3, forward: bool, round: bool) -> Result<Segment, String> {
    let (first, last) = spline::domain(spline);
    let (from, to) = if forward { (a, b) } else { (b, a) };
    let far = |p: Vec3, t: f64| (spline::point(spline, t).0 - p).length();
    let at = |p: Vec3, end: f64| {
        let distance = far(p, end);
        if distance <= SAME {
            return end;
        }
        let t = spline::nearest(spline, p);
        if distance <= far(p, t) + SAME { end } else { t }
    };
    let is_closed = (spline::point(spline, first).0 - spline::point(spline, last).0).length() <= SAME;
    let (low, high) = match (round && is_closed, far(a, first) <= GAP) {
        (true, true) => (first, last),
        (true, false) => (spline::nearest(spline, a), first),
        (false, _) => (at(from, first), at(to, last)),
    };
    let curve = Curve::Spline(spline.clone());
    if low < high {
        let (start, end) = if forward { (low, high) } else { (high, low) };
        return Ok(Segment { curve, start, end });
    }
    // An edge may run over the place where a closed curve begins. Then the two pieces become one curve
    if is_closed && first < low && low < last {
        let whole = Segment { curve, start: first, end: last };
        let begun = whole.starting_at(low).map_err(|error| error.text)?;
        let Curve::Spline(moved) = &begun.curve else { return Err("a closed curve became another one".into()) };
        let begin = begun.start.min(begun.end);
        let end = if round { begun.start.max(begun.end) } else { begin + (last - low) + (high - first) };
        let (start, end) = if forward { (begin, end) } else { (end, begin) };
        return Ok(Segment { curve: Curve::Spline(moved.clone()), start, end });
    }
    Err("this edge does not run along its spline".into())
}

/// The record that holds the curve in space, of one that also says how it lies on its surfaces.
pub fn in_space<'a>(reader: &mut Reader<'a>, record: Record<'a>) -> Result<Record<'a>, Error> {
    const ON: [&str; 4] = ["SURFACE_CURVE", "SEAM_CURVE", "INTERSECTION_CURVE", "BOUNDED_SURFACE_CURVE"];
    let Some(part) = ON.iter().find_map(|kind| record.part(kind)) else { return Ok(record) };
    // As one of several kinds of the same record it has no name of its own
    let at = if record.parts.len() == 1 { 1 } else { 0 };
    reader.record(part.reference(at)?)
}

/// The curve of a record.
pub fn whole(reader: &mut Reader, id: u64, units: &Units, depth: usize) -> Result<Whole, Error> {
    let record = reader.record(id)?;
    let record = in_space(reader, record)?;
    of_record(reader, &record, id, units, depth)
}

fn of_record(reader: &mut Reader, record: &Record, id: u64, units: &Units, depth: usize) -> Result<Whole, Error> {
    if depth > DEPTH {
        return Err(record.error("curves are made from each other too often"));
    }
    let part = &record.parts[0];
    let plain = |curve: Curve| Whole::new(Kind::Plain(curve));
    if record.parts.len() > 1 {
        return Ok(plain(Curve::Spline(Arc::new(b_spline(reader, record, units)?))));
    }
    Ok(match part.kind {
        "LINE" => {
            let origin = reader.point(part.reference(1)?, units)?;
            let (direction, size) = vector(reader, part.reference(2)?, units)?;
            Whole { scale: size, ..plain(Curve::Line { origin, direction }) }
        }
        "CIRCLE" => {
            let (frame, radius) = (reader.frame(part.reference(1)?, units)?, units.size(part, 2)?);
            Whole { scale: units.angle.unwrap_or(1.0), ..plain(Curve::Circle { frame, radius }) }
        }
        "ELLIPSE" => {
            let frame = reader.frame(part.reference(1)?, units)?;
            let (x, y) = (units.size(part, 2)?, units.size(part, 3)?);
            let scale = units.angle.unwrap_or(1.0);
            if x >= y {
                return Ok(Whole { scale, ..plain(Curve::Ellipse { frame, major: x, minor: y }) });
            }
            let frame = Frame { x: frame.y, y: -frame.x, ..frame };
            Whole { scale, shift: -TAU / 4.0, ..plain(Curve::Ellipse { frame, major: y, minor: x }) }
        }
        "HYPERBOLA" => {
            let frame = reader.frame(part.reference(1)?, units)?;
            let (major, minor) = (units.size(part, 2)?, units.size(part, 3)?);
            Whole::new(Kind::Hyperbola(Hyperbola { frame, major, minor }))
        }
        "PARABOLA" => {
            let frame = reader.frame(part.reference(1)?, units)?;
            let focal = part.number(2)? * units.length;
            // The standard allows a focal distance below 0: then the curve is turned by half a turn
            let (frame, focal) =
                if focal < 0.0 { (Frame { x: -frame.x, y: -frame.y, ..frame }, -focal) } else { (frame, focal) };
            let curve = Parabola::new(frame, focal).map_err(|error| part.error(error.text))?;
            Whole { scale: 2.0 * focal, ..Whole::new(Kind::Parabola(curve)) }
        }
        "POLYLINE" => {
            let points = different(reader, part, units)?;
            let last = points.len() - 1;
            let mut knots = vec![0.0];
            knots.extend((0..=last).map(|i| i as f64));
            knots.push(last as f64);
            plain(Curve::Spline(Arc::new(Spline { degree: 1, knots, points, weights: Vec::new() })))
        }
        "TRIMMED_CURVE" => {
            let whole = whole(reader, part.reference(1)?, units, depth + 1)?;
            // An edge ends in its corners. Other users of the curve want to know which piece is meant
            let ends = trimmed(reader, part, units, depth).ok().map(|piece| (piece.start, piece.end));
            let ends = ends.filter(|_| matches!(whole.kind, Kind::Plain(Curve::Circle { .. } | Curve::Ellipse { .. })));
            Whole { back: whole.back == part.flag(4)?, ends, ..whole }
        }
        "COMPOSITE_CURVE" | "COMPOSITE_CURVE_ON_SURFACE" | "BOUNDARY_CURVE" | "OUTER_BOUNDARY_CURVE" => {
            let pieces = pieces(reader, part, units, depth)?;
            if let [one] = &pieces[..] {
                return Ok(Whole { back: one.end < one.start, ..plain(one.curve.clone()) });
            }
            let joined = Spline::joined(&pieces, GAP).map_err(|error| part.error(error.text))?;
            plain(Curve::Spline(Arc::new(joined)))
        }
        "OFFSET_CURVE_3D" | "OFFSET_CURVE_2D" => {
            let basis = whole(reader, part.reference(1)?, units, depth + 1)?;
            let distance = part.number(2)? * units.length;
            let normal = if part.kind == "OFFSET_CURVE_3D" { reader.direction(part.reference(4)?)? } else { Vec3::Z };
            let all = match (&basis.kind, basis.all()) {
                (_, Some(all)) => all,
                (Kind::Plain(curve), None) => Segment { curve: curve.clone(), start: 0.0, end: 1.0 },
                _ => return Err(part.error("a curve beside a hyperbola or a parabola cannot be read")),
            };
            // The file goes to the left of the walk, `offset` to the right
            let beside = all.offset(normal, -distance, CLOSE).map_err(|error| part.error(error.text))?;
            Whole { kind: Kind::Plain(beside.curve), ends: None, ..basis }
        }
        "CURVE_REPLICA" => {
            let basis = whole(reader, part.reference(1)?, units, depth + 1)?;
            let place = operator(reader, part.reference(2)?, units)?;
            let size = place.even_scale().ok_or_else(|| part.error("this copy of a curve is stretched"))?.abs();
            let gone = || part.error("this copy of a curve has no place");
            match &basis.kind {
                Kind::Plain(curve) => {
                    let scale = if let Curve::Line { .. } = curve { basis.scale * size } else { basis.scale };
                    Whole { kind: Kind::Plain(curve.moved(&place).ok_or_else(gone)?), scale, ..basis }
                }
                _ => return Err(part.error("a copy of a hyperbola or a parabola cannot be read")),
            }
        }
        "PCURVE" | "DEGENERATE_PCURVE" | "BOUNDED_PCURVE" => plain(super::trace::alone(reader, id, units, depth)?),
        kind if B_SPLINES.contains(&kind) => plain(Curve::Spline(Arc::new(b_spline(reader, record, units)?))),
        kind => return Err(record.error(format!("curves of the kind {kind} cannot be read"))),
    })
}

/// Kinds of curves.
pub const CURVES: [&str; 28] = [
    "LINE",
    "CIRCLE",
    "ELLIPSE",
    "HYPERBOLA",
    "PARABOLA",
    "POLYLINE",
    "TRIMMED_CURVE",
    "COMPOSITE_CURVE",
    "COMPOSITE_CURVE_ON_SURFACE",
    "BOUNDARY_CURVE",
    "OUTER_BOUNDARY_CURVE",
    "OFFSET_CURVE_3D",
    "CURVE_REPLICA",
    "PCURVE",
    "BOUNDED_PCURVE",
    "SURFACE_CURVE",
    "SEAM_CURVE",
    "INTERSECTION_CURVE",
    "BOUNDED_SURFACE_CURVE",
    "B_SPLINE_CURVE_WITH_KNOTS",
    "B_SPLINE_CURVE",
    "BEZIER_CURVE",
    "UNIFORM_CURVE",
    "QUASI_UNIFORM_CURVE",
    "RATIONAL_B_SPLINE_CURVE",
    "BOUNDED_CURVE",
    "CURVE",
    "CONIC",
];
const B_SPLINES: [&str; 4] = ["B_SPLINE_CURVE_WITH_KNOTS", "BEZIER_CURVE", "UNIFORM_CURVE", "QUASI_UNIFORM_CURVE"];

/// A curve that stands for itself, as the pieces that it consists of, one behind the other.
pub fn alone(reader: &mut Reader, id: u64, units: &Units, depth: usize) -> Result<Vec<Segment>, Error> {
    let record = reader.record(id)?;
    let record = in_space(reader, record)?;
    let part = &record.parts[0];
    if depth > DEPTH {
        return Err(part.error("curves are made from each other too often"));
    }
    match part.kind {
        "POLYLINE" => {
            let points = different(reader, part, units)?;
            let line = |ends: &[Vec3]| {
                let direction = (ends[1] - ends[0]).unit()?;
                let end = (ends[1] - ends[0]).length();
                Some(Segment { curve: Curve::Line { origin: ends[0], direction }, start: 0.0, end })
            };
            Ok(points.windows(2).filter_map(line).collect())
        }
        "TRIMMED_CURVE" => Ok(vec![trimmed(reader, part, units, depth)?]),
        // Beside a piece the whole curve need not have ends
        "OFFSET_CURVE_3D" => {
            let basis = alone(reader, part.reference(1)?, units, depth + 1)?;
            let [one] = &basis[..] else {
                return Err(part.error("a curve beside one of several pieces cannot be read"));
            };
            let (distance, normal) = (part.number(2)? * units.length, reader.direction(part.reference(4)?)?);
            // The file goes to the left of the walk, `offset` to the right
            let beside = one.offset(normal, -distance, CLOSE).map_err(|error| part.error(error.text))?;
            Ok(vec![beside])
        }
        "COMPOSITE_CURVE" | "COMPOSITE_CURVE_ON_SURFACE" | "BOUNDARY_CURVE" | "OUTER_BOUNDARY_CURVE" => {
            pieces(reader, part, units, depth)
        }
        "CURVE_REPLICA" => {
            let place = operator(reader, part.reference(2)?, units)?;
            let moved = |piece: &Segment| {
                piece.moved(&place).ok_or_else(|| part.error("a copy of a curve that is stretched cannot be read"))
            };
            alone(reader, part.reference(1)?, units, depth + 1)?.iter().map(moved).collect()
        }
        _ => {
            let whole = of_record(reader, &record, id, units, depth)?;
            let all = whole.all().ok_or_else(|| part.error(format!("this {} has no ends", part.kind)))?;
            Ok(vec![all])
        }
    }
}

fn trimmed(reader: &mut Reader, part: &Part, units: &Units, depth: usize) -> Result<Segment, Error> {
    let whole = whole(reader, part.reference(1)?, units, depth + 1)?;
    let forward = part.flag(4)?;
    let by_points = part.value(5) == &Value::Word("CARTESIAN");
    let mut end = |index: usize| -> Result<f64, Error> {
        let list = part.list(index)?;
        let place = list.iter().find_map(reference);
        let at = list.iter().find_map(number);
        match (place, at) {
            (Some(point), at) if by_points || at.is_none() => Ok(whole.nearest(reader.point(point, units)?)),
            (point, Some(at)) => {
                let own = whole.shift + whole.scale * at;
                // OpenCascade writes the parameter of a parabola as the way along its second axis, not as the standard
                // has it. The point that it writes beside it tells which of the two is meant
                if let (Kind::Parabola(_), Some(point)) = (&whole.kind, point) {
                    let p = reader.point(point, units)?;
                    let way = at * units.length;
                    if (whole.point(own) - p).length() > GAP && (whole.point(way) - p).length() <= GAP {
                        return Ok(way);
                    }
                }
                Ok(own)
            }
            _ => Err(part.error("this piece of a curve does not say where it ends")),
        }
    };
    let (from, mut to) = (end(2)?, end(3)?);
    // The file counts along the curve that is trimmed, which can run against its parameter here
    let rising = forward != whole.back;
    let turn = match &whole.kind {
        Kind::Plain(curve @ (Curve::Circle { .. } | Curve::Ellipse { .. })) => curve.period(),
        Kind::Plain(Curve::Spline(spline)) => {
            let (first, last) = spline::domain(spline);
            let ends = [first, last].map(|t| spline::point(spline, t).0);
            ((ends[0] - ends[1]).length() <= SAME).then_some(last - first)
        }
        _ => None,
    };
    if let Some(turn) = turn {
        let small = 1e-9 * turn;
        let on = if rising { to - from } else { from - to };
        let on = on.rem_euclid(turn);
        let on = if on < small || turn - on < small { turn } else { on };
        to = if rising { from + on } else { from - on };
        if let Kind::Plain(curve @ Curve::Spline(spline)) = &whole.kind {
            let (first, last) = spline::domain(spline);
            if from.min(to) < first - small || from.max(to) > last + small {
                let whole = Segment { curve: curve.clone(), start: first, end: last };
                let low = first + (from.min(to) - first).rem_euclid(turn);
                let begun = whole.starting_at(low).map_err(|error| part.error(error.text))?;
                let begin = begun.start.min(begun.end);
                let (start, end) = if rising { (begin, begin + on) } else { (begin + on, begin) };
                return Ok(Segment { curve: begun.curve, start, end });
            }
        }
    }
    if from == to || (from < to) != rising || !(from.is_finite() && to.is_finite()) {
        return Err(part.error("this piece of a curve does not run from its start to its end"));
    }
    whole.piece(from, to).map_err(|text| part.error(text))
}

/// The pieces of a composite curve, each in the direction in which the whole runs.
fn pieces(reader: &mut Reader, part: &Part, units: &Units, depth: usize) -> Result<Vec<Segment>, Error> {
    let mut result: Vec<Segment> = Vec::new();
    for id in part.references(1)? {
        let piece = reader.record(id)?;
        let kinds = ["COMPOSITE_CURVE_SEGMENT", "REPARAMETRISED_COMPOSITE_CURVE_SEGMENT"];
        let Some(own) = kinds.iter().find_map(|kind| piece.part(kind)) else {
            return Err(piece.error(format!("{} is not a piece of a curve", piece.kind())));
        };
        let mut one = alone(reader, own.reference(2)?, units, depth + 1)?;
        if !own.flag(1)? {
            one = one.iter().rev().map(Segment::reversed).collect();
        }
        result.extend(one);
    }
    if result.is_empty() {
        return Err(part.error("a curve without pieces"));
    }
    for ends in result.windows(2) {
        let gap = (ends[0].end_point() - ends[1].start_point()).length();
        if gap > GAP {
            return Err(part.error(format!("two pieces of this curve are {gap:.4} mm apart")));
        }
    }
    Ok(result)
}

/// The points of a polyline without those that stay in one place.
fn different(reader: &mut Reader, part: &Part, units: &Units) -> Result<Vec<Vec3>, Error> {
    let mut points = Vec::new();
    for id in part.references(1)? {
        points.push(reader.point(id, units)?);
    }
    points.dedup();
    if points.len() < 2 { Err(part.error("a polyline without a length")) } else { Ok(points) }
}

/// Direction and length.
pub fn vector(reader: &mut Reader, id: u64, units: &Units) -> Result<(Vec3, f64), Error> {
    let vector = reader.record(id)?;
    let Some(part) = vector.part("VECTOR") else {
        return Err(vector.error("this should be a VECTOR"));
    };
    let size = number(part.value(2)).filter(|size| *size > 0.0 && size.is_finite()).unwrap_or(1.0);
    Ok((reader.direction(part.reference(1)?)?, size * units.length))
}

/// A spline of any of the kinds that the standard has.
fn b_spline(reader: &mut Reader, record: &Record, units: &Units) -> Result<Spline, Error> {
    let own = record.part("B_SPLINE_CURVE_WITH_KNOTS");
    let named = |kinds: &[&str]| kinds.iter().find_map(|kind| record.part(kind));
    let Some(kind) = own.or(named(&["BEZIER_CURVE", "UNIFORM_CURVE", "QUASI_UNIFORM_CURVE"])) else {
        return Err(record.error(format!("curves of the kind {} cannot be read", record.kind())));
    };
    // Alone it begins with a name and holds everything; together with weights each part has its own values
    let (base, first, rest) = match record.part("B_SPLINE_CURVE") {
        Some(base) => (base, 0, 0),
        None => (kind, 1, 6),
    };
    let degree = base.whole(first)?;
    let ids = base.references(first + 1)?;
    let mut points = Vec::with_capacity(ids.len());
    for id in ids {
        points.push(reader.point(id, units)?);
    }
    let wrong = |message: &str| record.error(message);
    let knots = if own.is_some() {
        spline::knots(degree, points.len(), &kind.wholes(rest)?, &kind.numbers(rest + 1)?).map_err(wrong)?
    } else {
        spline::even_knots(kind.kind, degree, points.len()).map_err(wrong)?
    };
    let weights = match record.part("RATIONAL_B_SPLINE_CURVE") {
        Some(part) => spline::weights(part.numbers(0)?, points.len()).map_err(wrong)?,
        None => Vec::new(),
    };
    Ok(Spline { degree, knots, points, weights })
}

/// The move of a CARTESIAN_TRANSFORMATION_OPERATOR_3D, which may turn, mirror and enlarge.
pub fn operator(reader: &mut Reader, id: u64, units: &Units) -> Result<Matrix, Error> {
    let record = reader.record(id)?;
    let Some(part) = record.parts.iter().find(|part| part.kind.starts_with("CARTESIAN_TRANSFORMATION_OPERATOR")) else {
        return Err(record.error(format!("this should be a place, not a {}", record.kind())));
    };
    // How many names stand in front differs between the editions: the point tells where the others are
    let mut at = None;
    for index in 0..part.count() {
        if let Some(id) = reference(part.value(index))
            && reader.record(id)?.part("CARTESIAN_POINT").is_some()
        {
            at = Some(index);
            break;
        }
    }
    let Some(at) = at.filter(|at| *at >= 2) else {
        return Err(part.error("this place has no origin"));
    };
    let mut axis = |index: usize| match reference(part.value(index)) {
        Some(id) => reader.direction(id).map(Some),
        None => Ok(None),
    };
    let (x, y, z) = (axis(at - 2)?, axis(at - 1)?, axis(at + 2)?);
    let size = number(part.value(at + 1)).unwrap_or(1.0);
    if !(size.is_finite() && size > 0.0) {
        return Err(part.error("this place has no possible size"));
    }
    // As the standard has it: z first, x square to it, and y on the side that the file names. That can be a mirror
    let z = z.unwrap_or_else(|| match (x, y) {
        (Some(x), Some(y)) => x.cross(y).unit().unwrap_or(Vec3::Z),
        _ => Vec3::Z,
    });
    let free = if z.cross(Vec3::X).length() < 1e-9 { Vec3::Y } else { Vec3::X };
    let square = |v: Vec3| (v - z * v.dot(z)).unit();
    let x = square(x.unwrap_or(free)).ok_or_else(|| part.error("the axes of this place are the same"))?;
    let side = z.cross(x);
    let y = if y.is_some_and(|y| y.dot(side) < 0.0) { -side } else { side };
    let origin = reader.point(part.reference(at)?, units)?;
    Ok(Matrix { x: x * size, y: y * size, z: z * size, origin })
}
