// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pieces of surfaces put together along their borders, to one skin or to several, open or closed.
//!
//! 1. The ends of the borders that lie in one place become one corner. A closed curve has one only where another curve
//!    ends beside it.
//! 2. A curve is divided at every corner that lies beside it. So a circle fits the two halves of one, and a long side
//!    several short ones.
//! 3. Two pieces between the same corners that run beside each other within the limit are one edge. What has no partner
//!    stays a free border.
//! 4. The faces are turned, neighbour by neighbour, until all look to the same side, and `faces::body` makes the
//!    triangles.

use super::parts::{Part, keep_borders};
use body::exact::{self, Edge, Face, Loop, Shell, Side};
use body::faces::{self, Piece};
use body::{Body, Shapes, topology};
use geom::{Curve, DISTANCE, Segment};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, VecDeque};

/// The smallest limit that can be asked for, in millimetres: borders are not more exact.
const LEAST: f64 = 1e-9;

/// What [`stitch`] makes.
#[derive(Clone, Debug)]
pub struct Stitched {
    /// Each hangs together. They come in the order of their first faces.
    pub bodies: Vec<Body>,
    /// The largest distance between two borders that became one edge, in millimetres.
    pub gap: f64,
    /// The borders that found no partner, of all bodies together.
    pub free: Vec<Segment>,
}

/// Sews surface bodies together where their borders lie beside each other, no more than `limit` millimetres apart.
///
/// Borders may be divided differently: one long edge fits several short ones. Faces that look to different sides are
/// turned; the first one of each body that comes out keeps its front. A skin without a free border becomes a solid when
/// `close` is set; otherwise it stays a surface body. Bodies that touch nothing come back alone, and neighbours on one
/// surface become one face.
///
/// Refused, with the place: an edge at which three borders or more meet, a skin with only one side, an edge shorter than
/// the limit, a limit below 1e-9 mm, a solid among the bodies.
pub fn stitch(shapes: &mut Shapes, bodies: &[&Body], limit: f64, close: bool) -> Result<Stitched> {
    let mut parts = Vec::new();
    for (number, body) in bodies.iter().enumerate() {
        if body.solid {
            return Err(Error::refused(format!("stitch: body {} is a solid, which has no border", number + 1)));
        }
        let own = topology(shapes, body)?;
        parts.extend((0..own.faces.len()).map(|face| super::parts::part(shapes, body, &own, face)));
    }
    joined(shapes, &parts, limit, close)
}

/// The same for single pieces of surfaces, as [`body::faces::sew`] takes them, whose borders may be divided differently:
/// a circle beside two halves of one. The first piece of each body looks to where the normal of its surface points; a
/// solid looks outwards.
pub fn stitch_pieces(shapes: &mut Shapes, pieces: &[Piece], limit: f64, close: bool) -> Result<Stitched> {
    let part = |piece: &Piece| Part {
        surface: piece.surface.clone(),
        flipped: false,
        borders: piece.borders.clone(),
        tip: None,
    };
    joined(shapes, &pieces.iter().map(part).collect::<Vec<_>>(), limit, close)
}

/// One curve of a border.
struct Own<'a> {
    part: usize,
    /// Its number among the borders of the part.
    border: usize,
    segment: &'a Segment,
    /// Its box.
    low: Vec3,
    high: Vec3,
    /// It comes back to itself, and no other curve ends where it begins.
    floating: bool,
    /// Where it is divided, its ends included, in walking order: the parameter and the corner. Empty while it floats.
    stops: Vec<(f64, u32)>,
}

/// What lies between two stops of a curve.
struct Bit {
    part: usize,
    border: usize,
    segment: Segment,
    /// `None` for a closed curve without a corner.
    corners: Option<[u32; 2]>,
    points: Vec<Vec3>,
}

/// The parts, sewn. Their `flipped` says where they look; within one body the first one counts.
pub(super) fn joined(shapes: &mut Shapes, parts: &[Part], limit: f64, close: bool) -> Result<Stitched> {
    if !(limit >= LEAST && limit.is_finite()) || parts.is_empty() {
        return Err(Error::refused(format!("stitch: there are no faces, or the limit is below {LEAST} mm")));
    }
    let (curves, corners) = divided(parts, limit)?;
    let bits = bits(&curves)?;
    let (edge_of, uses, gap) = edges(&bits, limit)?;
    let (group, flipped) = sides(parts, &bits, &edge_of, &uses)?;
    let mut result = Stitched { bodies: Vec::new(), gap, free: Vec::new() };
    for number in 0..parts.len() {
        if group[number] != number {
            continue;
        }
        let own: Vec<usize> = (0..parts.len()).filter(|part| group[*part] == number).collect();
        let (whole, free) = exact(parts, &own, &flipped, &bits, &edge_of, &uses, &corners);
        let mut body = faces::body(shapes, &whole)?;
        let mut number =
            |(part, curve): &(usize, Segment)| (shapes.number(parts[*part].surface.clone()), curve.clone());
        let borders: Vec<(u32, Segment)> = free.iter().map(&mut number).collect();
        keep_borders(shapes, &borders);
        if free.is_empty() && close {
            outwards(&mut body)?;
        }
        result.free.extend(free.into_iter().map(|(_, curve)| curve));
        result.bodies.push(body);
    }
    Ok(result)
}

/// Makes a solid of a closed surface body.
pub(super) fn outwards(body: &mut Body) -> Result<()> {
    body.mesh.check().map_err(|why| Error::refused(format!("stitch: the skin does not close: {why}")))?;
    let first = body.mesh.points[0];
    let six = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|p| body.mesh.points[p as usize] - first);
        a.dot(b.cross(c))
    };
    let volume = body.mesh.triangles.iter().map(six).sum::<f64>() / 6.0;
    if volume.is_nan() || volume == 0.0 {
        return Err(Error::refused("stitch: the closed skin encloses nothing"));
    }
    if volume < 0.0 {
        body.mesh.triangles.iter_mut().for_each(|t| t.swap(1, 2));
    }
    body.solid = true;
    Ok(())
}

/// The curves of all borders with their stops, and the corners.
fn divided<'a>(parts: &'a [Part], limit: f64) -> Result<(Vec<Own<'a>>, Vec<Vec3>)> {
    let mut curves = Vec::new();
    for (part, Part { borders, .. }) in parts.iter().enumerate() {
        for (number, border) in borders.iter().enumerate() {
            for (i, segment) in border.iter().enumerate() {
                let (end, next) = (segment.end_point(), border[(i + 1) % border.len()].start_point());
                let open = (end - next).length();
                if open.is_nan() || open > limit {
                    let text = format!("stitch: a border of face {part} is open by {open} mm at {}", place(end));
                    return Err(Error::refused(text));
                }
                let floating = border.len() == 1;
                let long = segment.length();
                if long.is_nan() || long <= 2.0 * limit && (segment.start_point() - end).length() <= limit {
                    let text = format!("an edge of face {part} at {} is shorter than the limit of", place(end));
                    return Err(Error::refused(format!("stitch: {text} {limit} mm")));
                }
                let (low, high) = segment.bounds();
                curves.push(Own { part, border: number, segment, low, high, floating, stops: Vec::new() });
            }
        }
    }
    let mut corners = Corners { places: Vec::new(), limit };
    let mut ends: Vec<Vec3> = Vec::new();
    for own in curves.iter().filter(|own| !own.floating) {
        ends.extend([own.segment.start_point(), own.segment.end_point()]);
    }
    corners.add(&ends);
    // A closed spline cannot go on over the place where it begins. When it has a corner anywhere, it gets one there, too,
    // and then its partner needs one in the same place.
    loop {
        let mut more = Vec::new();
        for own in curves.iter_mut().filter(|own| own.floating && matches!(own.segment.curve, Curve::Spline(_))) {
            if corners.beside(own).next().is_some() {
                own.floating = false;
                more.push(own.segment.start_point());
            }
        }
        if more.is_empty() {
            break;
        }
        corners.add(&more);
    }
    for own in &mut curves {
        let segment = own.segment;
        let rising = segment.end > segment.start;
        let mut stops: Vec<(f64, u32)> = corners.beside(own).collect();
        if own.floating {
            stops.sort_by(|a, b| if rising { a.0.total_cmp(&b.0) } else { b.0.total_cmp(&a.0) });
            // Once around, back to the first stop
            if let (Some(&(t, corner)), Some(period)) = (stops.first(), segment.curve.period()) {
                stops.push((if rising { t + period } else { t - period }, corner));
            }
        } else {
            let ends = [segment.start_point(), segment.end_point()].map(|p| corners.at(p));
            stops.retain(|(_, corner)| !ends.contains(corner));
            stops.sort_by(|a, b| if rising { a.0.total_cmp(&b.0) } else { b.0.total_cmp(&a.0) });
            stops.insert(0, (segment.start, ends[0]));
            stops.push((segment.end, ends[1]));
        }
        own.stops = stops;
    }
    Ok((curves, corners.places))
}

/// Places that are farther from each other than the limit.
struct Corners {
    places: Vec<Vec3>,
    limit: f64,
}

impl Corners {
    fn add(&mut self, ends: &[Vec3]) {
        for end in ends {
            if !self.places.iter().any(|p| (*p - *end).length() <= self.limit) {
                self.places.push(*end);
            }
        }
    }

    /// The nearest one.
    fn at(&self, p: Vec3) -> u32 {
        let far = |i: &usize| (self.places[*i] - p).length();
        (0..self.places.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0) as u32
    }

    /// The corners on a curve, each with its parameter.
    fn beside<'b>(&'b self, own: &'b Own) -> impl Iterator<Item = (f64, u32)> + 'b {
        let inside = move |p: Vec3| {
            let on = |x: f64, low: f64, high: f64| x >= low - 2.0 * self.limit && x <= high + 2.0 * self.limit;
            on(p.x, own.low.x, own.high.x) && on(p.y, own.low.y, own.high.y) && on(p.z, own.low.z, own.high.z)
        };
        let near = move |(i, p): (usize, &Vec3)| {
            let t = own.segment.nearest(*p);
            ((own.segment.curve.point(t) - *p).length() <= self.limit).then_some((t, i as u32))
        };
        self.places.iter().enumerate().filter(move |(_, p)| inside(**p)).filter_map(near)
    }
}

/// The curves in pieces from stop to stop, in the order of the borders.
fn bits(curves: &[Own]) -> Result<Vec<Bit>> {
    let mut bits = Vec::new();
    for own in curves {
        let mut add = |start: f64, end: f64, corners: Option<[u32; 2]>| -> Result<()> {
            let segment = Segment { curve: own.segment.curve.clone(), start, end };
            let stops = segment.facets(DISTANCE, &[])?;
            // At the points of the facets and three more between each two, which show how the curve runs
            let between = |step: &[f64]| [0.0, 0.25, 0.5, 0.75].map(|part| step[0] + (step[1] - step[0]) * part);
            let looks = stops.windows(2).flat_map(between).chain([end]);
            let points = looks.map(|t| segment.curve.point(t)).collect();
            bits.push(Bit { part: own.part, border: own.border, segment, corners, points });
            Ok(())
        };
        if own.stops.is_empty() {
            add(own.segment.start, own.segment.end, None)?;
        }
        for stops in own.stops.windows(2) {
            add(stops[0].0, stops[1].0, Some([stops[0].1, stops[1].1]))?;
        }
    }
    Ok(bits)
}

/// For each bit the number of its edge and whether it runs along it; for each edge its bits, the one whose curve it has
/// first; and the largest gap.
type Edges = (Vec<(u32, bool)>, Vec<Vec<usize>>, f64);

fn edges(bits: &[Bit], limit: f64) -> Result<Edges> {
    let mut places: BTreeMap<Option<[u32; 2]>, Vec<usize>> = BTreeMap::new();
    for (i, bit) in bits.iter().enumerate() {
        places.entry(bit.corners.map(|[a, b]| [a.min(b), a.max(b)])).or_default().push(i);
    }
    let mut partner: Vec<Option<(usize, f64)>> = vec![None; bits.len()];
    for (at, &i) in places.values().flat_map(|own| own.iter().enumerate()) {
        let own = &places[&bits[i].corners.map(|[a, b]| [a.min(b), a.max(b)])];
        for &j in &own[at + 1..] {
            let apart = bits[i].off(&bits[j], limit).max(bits[j].off(&bits[i], limit));
            if apart > limit {
                continue;
            }
            if partner[i].is_some() || partner[j].is_some() {
                let middle = place(bits[i].points[bits[i].points.len() / 2]);
                return Err(Error::refused(format!("stitch: more than two borders meet along the edge at {middle}")));
            }
            (partner[i], partner[j]) = (Some((j, apart)), Some((i, apart)));
        }
    }
    let mut edge_of = vec![(0, true); bits.len()];
    let mut uses = Vec::new();
    let mut gap: f64 = 0.0;
    for i in 0..bits.len() {
        let number = uses.len() as u32;
        match partner[i] {
            None => {
                edge_of[i] = (number, true);
                uses.push(vec![i]);
            }
            Some((j, apart)) if i < j => {
                gap = gap.max(apart);
                // A line, circle or ellipse is the true curve more often than a spline
                let is_spline = |i: usize| matches!(bits[i].segment.curve, Curve::Spline(_));
                let (lead, other) = if is_spline(i) && !is_spline(j) { (j, i) } else { (i, j) };
                edge_of[lead] = (number, true);
                edge_of[other] = (number, !bits[lead].against(&bits[other]));
                uses.push(vec![lead, other]);
            }
            Some(_) => {}
        }
    }
    Ok((edge_of, uses, gap))
}

impl Bit {
    /// The largest distance from a point of this one to the other one. It stops at the first point beyond the limit.
    fn off(&self, other: &Bit, limit: f64) -> f64 {
        let curve = &other.segment;
        let (low, high) = (curve.start.min(curve.end), curve.start.max(curve.end));
        let far = |p: Vec3, t: f64| (curve.curve.point(t) - p).length();
        let (mut last, mut most) = (low, 0.0f64);
        for &p in &self.points {
            // The next point mostly lies beside the last one
            let walked = match &curve.curve {
                Curve::Spline(spline) => Some(spline.nearest_from(p, last).clamp(low, high)),
                _ => None,
            };
            last = walked.filter(|t| far(p, *t) <= limit).unwrap_or_else(|| curve.nearest(p));
            most = most.max(far(p, last));
            if most > limit {
                break;
            }
        }
        most
    }

    /// Whether the other one, which lies beside this one, runs in the opposite direction.
    fn against(&self, other: &Bit) -> bool {
        let way = |segment: &Segment, p: Vec3| {
            let along = segment.curve.tangent(segment.nearest(p)).unwrap_or(Vec3::ZERO);
            if segment.end < segment.start { -along } else { along }
        };
        let inner = &self.points[1..self.points.len() - 1];
        let looks = inner.iter().step_by(inner.len().div_ceil(8));
        looks.map(|p| way(&self.segment, *p).dot(way(&other.segment, *p))).sum::<f64>() < 0.0
    }
}

/// For each part the first one of its body, and whether it looks against the normal of its surface.
fn sides(
    parts: &[Part],
    bits: &[Bit],
    edge_of: &[(u32, bool)],
    uses: &[Vec<usize>],
) -> Result<(Vec<usize>, Vec<bool>)> {
    // The neighbours of each part, and whether both look to the same side of their surfaces.
    let mut beside: Vec<Vec<(usize, bool, usize)>> = vec![Vec::new(); parts.len()];
    for own in uses {
        let [one, other] = own[..] else { continue };
        let same = edge_of[one].1 != edge_of[other].1;
        beside[bits[one].part].push((bits[other].part, same, one));
        beside[bits[other].part].push((bits[one].part, same, one));
    }
    let mut found: Vec<Option<(usize, bool)>> = vec![None; parts.len()];
    for first in 0..parts.len() {
        if found[first].is_some() {
            continue;
        }
        found[first] = Some((first, parts[first].flipped));
        let mut waiting = VecDeque::from([(first, parts[first].flipped)]);
        while let Some((part, flipped)) = waiting.pop_front() {
            for &(other, same, bit) in &beside[part] {
                let wanted = flipped == same;
                match found[other] {
                    None => {
                        found[other] = Some((first, wanted));
                        waiting.push_back((other, wanted));
                    }
                    Some((_, known)) if known != wanted => {
                        return Err(Error::refused(format!(
                            "stitch: the faces along the edge at {} cannot look to the same side, the skin has only one",
                            place(bits[bit].points[bits[bit].points.len() / 2])
                        )));
                    }
                    Some(_) => {}
                }
            }
        }
    }
    Ok(found.into_iter().flatten().unzip())
}

/// The parts of one body as a file holds them, and its free borders with their parts.
fn exact(
    parts: &[Part],
    own: &[usize],
    flipped: &[bool],
    bits: &[Bit],
    edge_of: &[(u32, bool)],
    uses: &[Vec<usize>],
    corners: &[Vec3],
) -> (exact::Body, Vec<(usize, Segment)>) {
    let mut whole = exact::Body::default();
    let mut free = Vec::new();
    // The numbers that edges and corners have in this body
    let mut numbers: BTreeMap<u32, u32> = BTreeMap::new();
    let mut known: BTreeMap<u32, u32> = BTreeMap::new();
    let mut by_part: BTreeMap<usize, Vec<usize>> = own.iter().map(|part| (*part, Vec::new())).collect();
    for (i, bit) in bits.iter().enumerate() {
        if let Some(own) = by_part.get_mut(&bit.part) {
            own.push(i);
        }
    }
    for (part, own) in by_part {
        let mut loops: Vec<Vec<Side>> = vec![Vec::new(); parts[part].borders.len()];
        for i in own {
            let (edge, forward) = edge_of[i];
            let number = numbers.get(&edge).copied().unwrap_or_else(|| {
                let lead = &bits[uses[edge as usize][0]];
                let mut corner = |number: Option<u32>, p: Vec3| {
                    let fresh = whole.corners.len() as u32;
                    let found = number.map_or(fresh, |number| *known.entry(number).or_insert(fresh));
                    if found == fresh {
                        whole.corners.push(number.map_or(p, |number| corners[number as usize]));
                    }
                    found
                };
                let ends = [lead.segment.start_point(), lead.segment.end_point()];
                let start = corner(lead.corners.map(|corners| corners[0]), ends[0]);
                let end = lead.corners.map_or(start, |corners| corner(Some(corners[1]), ends[1]));
                for (corner, p) in [start, end].into_iter().zip(ends) {
                    whole.gap = whole.gap.max((whole.corners[corner as usize] - p).length());
                }
                whole.edges.push(Edge { curve: lead.segment.clone(), start, end });
                if uses[edge as usize].len() == 1 {
                    free.push((part, lead.segment.clone()));
                }
                whole.edges.len() as u32 - 1
            });
            numbers.insert(edge, number);
            loops[bits[i].border].push(Side { edge: number, forward });
        }
        if flipped[part] {
            for sides in &mut loops {
                sides.reverse();
                sides.iter_mut().for_each(|side| side.forward = !side.forward);
            }
        }
        let mut loops: Vec<Loop> = loops.into_iter().map(Loop::Edges).collect();
        if let Some(tip) = parts[part].tip {
            whole.corners.push(tip);
            loops.push(Loop::Corner(whole.corners.len() as u32 - 1));
        }
        let surface = parts[part].surface.clone();
        whole.faces.push(Face { name: String::new(), color: None, surface, flipped: flipped[part], loops });
    }
    let faces = (0..whole.faces.len() as u32).collect();
    whole.shells.push(Shell { closed: free.is_empty(), faces });
    (whole, free)
}

pub(super) fn place(p: Vec3) -> String {
    format!("({:.4}, {:.4}, {:.4})", p.x, p.y, p.z)
}
