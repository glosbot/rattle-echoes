// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The body that an outline leaves behind when it is carried along a path: one face for each of its curves and each
//! piece of the path.

use super::build::{close, finest, finished, store, weave};
use super::curves::evened;
use super::grid::{Bends, COLUMNS, Columns, rows as fewest_rows};
use super::motion::{Kind, Ride, rides};
use super::ring::{Outline, Ring};
use super::surface::{flat, holds, round};
use crate::coil::facets::facets as wound_facets;
use crate::outline::SAME;
use crate::sweep::Sweep;
use body::{Body, Mesh, Shapes};
use geom::{Curve, DISTANCE, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::sync::Arc;

/// One curve of an outline, in its plane.
pub(crate) struct Strand {
    pub segment: Segment,
    /// The same with knots from 0 to 1.
    pub curve: Spline,
    /// It goes on from the one before without a corner.
    pub smooth: bool,
}

/// What a strand leaves behind on one ride.
pub(crate) struct Side {
    pub surface: u32,
    /// Where a grid of facets needs lines: along the strand, and along the ride.
    pub cuts: Vec<f64>,
    pub levels: Vec<f64>,
    /// On a free or a wound ride: what the rows have to fit.
    bends: Option<Bends>,
}

/// A point of an outline, and the strand that begins there or goes on.
struct Column {
    point: Vec3,
    strand: usize,
}

/// The planes in which rows of points stand. Between two of them is a ride.
struct Rows {
    planes: Vec<Matrix>,
    rides: Vec<usize>,
}

pub(crate) fn carried(shapes: &mut Shapes, outline: &Outline, step: &Sweep) -> Result<Body> {
    let (rides, closed) = rides(step, reach(outline))?;
    ridden(shapes, outline, &rides, closed, step.solid)
}

/// The greatest distance of an outline from the origin of its plane, or a little more.
pub(crate) fn reach(outline: &Outline) -> f64 {
    let strands = outline.rings.iter().flat_map(strands);
    strands.flat_map(|strand| strand.curve.points).map(|p| p.length()).fold(0.0, f64::max)
}

/// The same for rides that somebody else has made. `closed` says that the last one leads back to the first.
pub(crate) fn ridden(
    shapes: &mut Shapes,
    outline: &Outline,
    rides: &[Ride],
    closed: bool,
    solid: bool,
) -> Result<Body> {
    let rings: Vec<Vec<Strand>> = outline.rings.iter().map(strands).collect();
    let mut planes: Vec<Frame> = Vec::new();
    let mut sides: Vec<Vec<Vec<Side>>> = Vec::new();
    let mut columns: Vec<Vec<Column>> = Vec::new();
    // Where the columns of each strand stand, as shares of it
    let mut stands: Vec<Vec<Vec<f64>>> = Vec::new();
    for (ring, strands) in outline.rings.iter().zip(&rings) {
        let mut own = Vec::new();
        for strand in strands {
            own.push(rides.iter().map(|ride| side(shapes, &mut planes, strand, ride)).collect::<Result<Vec<Side>>>()?);
        }
        let (points, places) = columns_of(strands, &own, ring.closed, rides)?;
        columns.push(points);
        stands.push(places);
        sides.push(own);
    }
    let points: Vec<Vec3> = columns.iter().flatten().map(|column| column.point).collect();
    if solid {
        leaves(rides, &points)?;
    } else {
        unfolded(rides, rings.iter().flatten())?;
    }
    let walls: Vec<(&Strand, &[Side], &[f64])> = rings
        .iter()
        .flatten()
        .zip(sides.iter().flatten())
        .zip(stands.iter().flatten())
        .map(|((strand, sides), stand)| (strand, sides.as_slice(), stand.as_slice()))
        .collect();
    let rows = rows(rides, &walls, &points, closed)?;

    let mut mesh = Mesh::default();
    let mut rims = Vec::new();
    for ((columns, sides), ring) in columns.iter().zip(&sides).zip(&outline.rings) {
        rims.push(wall(&mut mesh, columns, sides, &rows, [ring.closed, closed]));
    }
    if solid && !closed {
        for (end, plane) in [rows.planes[0], rows.planes[rows.planes.len() - 1]].iter().enumerate() {
            let place = Frame::new(plane.origin, plane.z, plane.x);
            let place = place.ok_or_else(|| Error::broken("an end without a plane"))?;
            let surface = shapes.number(Surface::Plane { frame: place });
            close(&mut mesh, &place, rims.iter().map(|rim| &rim[end]), end == 0, surface)?;
        }
    }
    for (strands, sides) in rings.iter().zip(&sides) {
        store_borders(shapes, strands, sides, rides);
    }
    finished(mesh, solid)
}

/// Facets between all columns and all rows. Returns the first and the last row. `closed` says it for the ring and for
/// the path.
fn wall(mesh: &mut Mesh, columns: &[Column], sides: &[Vec<Side>], rows: &Rows, closed: [bool; 2]) -> [Vec<u32>; 2] {
    let mut numbers: Vec<Vec<u32>> = Vec::new();
    for column in columns {
        let first = mesh.points.len() as u32;
        mesh.points.extend(rows.planes.iter().map(|plane| plane.point(column.point)));
        let mut own: Vec<u32> = (first..mesh.points.len() as u32).collect();
        if closed[1] {
            own.push(first);
        }
        numbers.push(own);
    }
    for i in 0..columns.len() - usize::from(!closed[0]) {
        let sides = &sides[columns[i].strand];
        let pair = [&numbers[i], &numbers[(i + 1) % columns.len()]];
        weave(mesh, pair.map(Vec::as_slice), |level| sides[rows.rides[level]].surface);
    }
    [0, rows.planes.len() - 1].map(|row| numbers.iter().map(|column| column[row]).collect())
}

/// A face that meets itself in an edge would hide it, so a ring of one curve with a corner becomes two.
pub(crate) fn strands(ring: &Ring) -> Vec<Strand> {
    let mut result = Vec::new();
    for (i, piece) in ring.pieces.iter().enumerate() {
        let smooth = (i > 0 || ring.closed) && ring.is_smooth(i);
        let Segment { curve, start, end } = &piece.segment;
        let halves = if ring.closed && ring.pieces.len() == 1 && !smooth {
            vec![(*start, (start + end) / 2.0, false), ((start + end) / 2.0, *end, true)]
        } else {
            vec![(*start, *end, smooth)]
        };
        for (start, end, smooth) in halves {
            let segment = Segment { curve: curve.clone(), start, end };
            result.push(Strand { curve: evened(&segment.to_spline()), segment, smooth });
        }
    }
    result
}

/// Every point of the outline must leave its plane, and always to the same side. Where the path bends more tightly than
/// the outline reaches, some would run back.
fn leaves(rides: &[Ride], points: &[Vec3]) -> Result<()> {
    let mut side = 0.0;
    for ride in rides {
        let mut knots = ride.curves[0].knots.clone();
        knots.dedup();
        let between = |ends: &[f64]| {
            let (from, to) = (ends[0], ends[1]);
            (0..4).map(move |k| from + (to - from) * k as f64 / 4.0)
        };
        for v in knots.windows(2).flat_map(between).chain([1.0]) {
            let (plane, speed) = ride.moving(v);
            let ways: Vec<Vec3> = points.iter().map(|p| speed.point(*p)).collect();
            let fastest = ways.iter().map(|way| way.length()).fold(0.0, f64::max);
            let normal = plane.z / plane.x.length();
            for way in &ways {
                let leaves = way.dot(normal);
                if side == 0.0 && leaves.abs() > SLANT * fastest {
                    side = leaves.signum();
                }
                if leaves * side <= SLANT * fastest {
                    return Err(Error::refused(
                        "the path bends more tightly than the outline is wide, or leads along its plane: the body would run through itself",
                    ));
                }
            }
        }
    }
    Ok(())
}

/// A wall without an inside only must not be folded: nowhere may it run along itself, and it keeps its side. That is less
/// than `leaves` asks. An outline that keeps its direction can come back to its own plane on a path that winds.
fn unfolded<'a>(rides: &[Ride], strands: impl Iterator<Item = &'a Strand>) -> Result<()> {
    for strand in strands {
        let places: Vec<f64> = strand
            .curve
            .knots
            .windows(2)
            .filter(|ends| ends[0] < ends[1])
            .flat_map(|ends| (0..4).map(|k| ends[0] + (ends[1] - ends[0]) * f64::from(k) / 4.0))
            .chain([1.0])
            .collect();
        let line: Vec<[Vec3; 2]> =
            places.iter().map(|&u| strand.curve.derivatives(u)).map(|[p, d, _]| [p, d]).collect();
        // Which side of the wall is up at each place, on the way so far
        let mut before: Vec<Option<Vec3>> = vec![None; line.len()];
        for ride in rides {
            let mut knots = ride.curves[0].knots.clone();
            knots.dedup();
            let inner = |ends: &[f64]| {
                let (from, to) = (ends[0], ends[1]);
                (0..4).map(move |k| from + (to - from) * f64::from(k) / 4.0)
            };
            // Behind a corner of the path the wall may stand anyhow
            if !ride.smooth {
                before.fill(None);
            }
            for v in knots.windows(2).flat_map(inner).chain([1.0]) {
                let (plane, speed) = ride.moving(v);
                let mut beside: Option<Vec3> = None;
                for ([p, d], before) in line.iter().zip(&mut before) {
                    let (along, way) = (plane.vector(*d), speed.point(*p));
                    let up = along.cross(way);
                    let steep = up.length() > SLANT * along.length() * way.length();
                    let turned = |other: &Option<Vec3>| other.is_some_and(|other| other.dot(up) <= 0.0);
                    if !steep || turned(before) || turned(&beside) {
                        return Err(Error::refused(
                            "the path leads along the outline, or bends more tightly than it is wide: the wall would be folded",
                        ));
                    }
                    (*before, beside) = (Some(up), Some(up));
                }
            }
        }
    }
    Ok(())
}

/// The least share of its speed with which a point must leave the plane of the outline.
const SLANT: f64 = 1e-6;

/// The surface that a strand leaves behind: the simplest one that fits exactly.
fn side(shapes: &mut Shapes, planes: &mut Vec<Frame>, strand: &Strand, ride: &Ride) -> Result<Side> {
    let spline = product(&strand.curve, &ride.curves);
    spline.check().map_err(|why| Error::broken(format!("the side of a sweep: {why}")))?;
    let (surface, asks) = if let Some(frame) = flat(&spline.points) {
        // Neighbours in one plane are one face
        let same = |plane: &&Frame| plane.z.cross(frame.z).length() < 1e-12 && holds(plane, &[frame.origin]);
        let frame = planes.iter().find(same).copied().unwrap_or(frame);
        if !planes.contains(&frame) {
            planes.push(frame);
        }
        (Surface::Plane { frame }, false)
    } else if let Some(surface) = simple(&strand.segment, ride) {
        (surface, false)
    } else {
        (Surface::Spline(Arc::new(spline.clone())), true)
    };
    let bends = matches!(ride.kind, Kind::Wound(_) | Kind::Free).then(|| Bends::new(&spline));
    let (cuts, levels) = match (asks, &bends) {
        (true, Some(bends)) => (bends.cuts(matches!(strand.segment.curve, Curve::Circle { .. })), Vec::new()),
        (true, None) => spline.facets(DISTANCE),
        _ => (Vec::new(), Vec::new()),
    };
    Ok(Side { surface: shapes.number(surface), cuts, levels, bends })
}

/// The surface that a line or an arc of an outline leaves behind on a ride, and into how many steps its facets divide the
/// curve and the ride.
pub(crate) fn wall_of(shapes: &mut Shapes, segment: &Segment, ride: &Ride) -> Result<(u32, [usize; 2])> {
    let strand = Strand { segment: segment.clone(), curve: evened(&segment.to_spline()), smooth: false };
    let side = side(shapes, &mut Vec::new(), &strand, ride)?;
    let (cuts, levels) = if side.bends.is_some() {
        let (cuts, levels) = wound_facets(&product(&strand.curve, &ride.curves), DISTANCE);
        (if side.cuts.is_empty() { Vec::new() } else { cuts }, levels)
    } else {
        (side.cuts, side.levels)
    };
    Ok((side.surface, [&cuts, &levels].map(|places| places.len().max(2) - 1)))
}

/// Every point of a curve carried along: u is the place on the curve, v the one on the way.
fn product(curve: &Spline, ways: &[Spline; 3]) -> SplineSurface {
    let [origin, x, y] = ways;
    let weight = |weights: &[f64], i: usize| if weights.is_empty() { 1.0 } else { weights[i] };
    let mut points = Vec::new();
    let mut weights = Vec::new();
    for (i, p) in curve.points.iter().enumerate() {
        for k in 0..origin.points.len() {
            points.push(origin.points[k] + x.points[k] * p.x + y.points[k] * p.y);
            weights.push(weight(&curve.weights, i) * weight(&origin.weights, k));
        }
    }
    if curve.weights.is_empty() && origin.weights.is_empty() {
        weights.clear();
    }
    SplineSurface {
        degree_u: curve.degree,
        degree_v: origin.degree,
        knots_u: curve.knots.clone(),
        knots_v: origin.knots.clone(),
        points,
        weights,
    }
}

/// How far a wound side may lie beside the cylinder or cone that it becomes, in millimetres: the exactness of the curves
/// of `Kind::Wound`.
const WOUND: f64 = 2e-7;

/// The cylinder, cone, ball or ring on which a side lies.
pub(crate) fn simple(segment: &Segment, ride: &Ride) -> Option<Surface> {
    const OFF: f64 = 1e-9;
    let start = &ride.start;
    match (&ride.kind, &segment.curve) {
        (Kind::Push { by, sizes }, Curve::Circle { frame, radius }) => {
            let axes = Frame::new(start.point(frame.origin), start.vector(frame.z), start.vector(frame.x))?;
            // Where the size changes, no corner of the path cuts the end slantwise
            let end = if sizes[0] == sizes[1] { axes.origin + *by } else { ride.at(1.0).point(frame.origin) };
            if (end - axes.origin).cross(axes.z).length() > OFF {
                return None;
            }
            round(&axes, [axes.origin, end], sizes.map(|size| radius * size))
        }
        (Kind::Turn(axis, _), Curve::Line { .. }) => {
            let ends = [segment.start_point(), segment.end_point()].map(|p| start.point(p));
            let middles = ends.map(|p| axis.origin + axis.z * (p - axis.origin).dot(axis.z));
            let out = [ends[0] - middles[0], ends[1] - middles[1]];
            let radii = out.map(Vec3::length);
            if out[0].cross(out[1]).length() > OFF * radii[0].max(radii[1]) || out[0].dot(out[1]) < 0.0 {
                return None;
            }
            round(axis, middles, radii)
        }
        (Kind::Turn(axis, _), Curve::Circle { frame, radius }) => {
            let (middle, normal) = (start.point(frame.origin), start.vector(frame.z));
            let origin = axis.origin + axis.z * (middle - axis.origin).dot(axis.z);
            if normal.dot(axis.z).abs() * radius > OFF || (middle - origin).dot(normal).abs() > OFF {
                return None;
            }
            let (frame, major) = (Frame { origin, ..*axis }, (middle - origin).length());
            Some(if major <= OFF {
                Surface::Sphere { frame, radius: *radius }
            } else {
                Surface::Torus { frame, major, minor: *radius }
            })
        }
        (Kind::Shift(arc), Curve::Line { .. }) => {
            let Curve::Circle { frame, radius } = &arc.curve else { return None };
            let ends = [segment.start_point(), segment.end_point()].map(|p| start.point(p));
            if (ends[1] - ends[0]).cross(frame.z).length() > OFF {
                return None;
            }
            let origin = frame.origin + (ends[0] - arc.start_point());
            Some(Surface::Cylinder { frame: Frame { origin, ..*frame }, radius: *radius })
        }
        (Kind::Wound(axis), Curve::Line { .. }) => {
            // Height and distance from the axis: the line slides along itself when all of them lie on one line
            let places = [0.0, 0.5, 1.0].map(|share| {
                let plane = ride.at(share);
                let ends = [segment.start_point(), segment.end_point()];
                [ends[0], (ends[0] + ends[1]) / 2.0, ends[1]].map(|p| {
                    let p = axis.local(plane.point(p));
                    (p.z, p.x.hypot(p.y))
                })
            });
            let all = places.as_flattened();
            let low = all.iter().copied().fold(all[0], |a, b| if b.0 < a.0 { b } else { a });
            let high = all.iter().copied().fold(all[0], |a, b| if b.0 > a.0 { b } else { a });
            let (up, out) = (high.0 - low.0, high.1 - low.1);
            let off = |p: &(f64, f64)| ((p.0 - low.0) * out - (p.1 - low.1) * up).abs();
            if up <= SAME || all.iter().any(|p| off(p) > WOUND * up.hypot(out)) {
                return None;
            }
            // The curves are exact at the start and not between the knots
            let radii = if out.abs() <= WOUND { [all[0].1; 2] } else { [low.1, high.1] };
            round(axis, [low, high].map(|p| axis.origin + axis.z * p.0), radii)
        }
        _ => None,
    }
}

/// The same points of a ring serve all rides. On circles they depend on the place in space, so that a pin and an extruded
/// hole have the same facets.
fn columns_of(
    strands: &[Strand],
    sides: &[Vec<Side>],
    closed: bool,
    rides: &[Ride],
) -> Result<(Vec<Column>, Vec<Vec<f64>>)> {
    let (mut result, mut stands) = (Vec::new(), Vec::new());
    for (i, (strand, sides)) in strands.iter().zip(sides).enumerate() {
        let asked: Vec<&[f64]> =
            sides.iter().map(|side| side.cuts.as_slice()).filter(|cuts| !cuts.is_empty()).collect();
        let placed = strand.segment.moved(&rides[0].start).unwrap_or_else(|| strand.segment.clone());
        let distance = if sides.iter().all(|side| side.bends.is_some()) { Some(circle_distance(rides)) } else { None };
        let stops = stops_within(&placed, &strand.curve, &asked, distance)?;
        let own = &stops[..stops.len() - usize::from(closed || i + 1 < strands.len())];
        result
            .extend(own.iter().map(|&share| Column { point: along(&strand.segment, &strand.curve, share), strand: i }));
        stands.push(stops);
    }
    Ok((result, stands))
}

/// `walls` are the strands with their sides on all rides and the places of their columns.
fn rows(rides: &[Ride], walls: &[(&Strand, &[Side], &[f64])], points: &[Vec3], closed: bool) -> Result<Rows> {
    let mut rows = Rows { planes: Vec::new(), rides: Vec::new() };
    for (i, ride) in rides.iter().enumerate() {
        let of_ride = walls.iter().map(|(_, sides, _)| sides[i].levels.as_slice());
        let asked: Vec<&[f64]> = of_ride.filter(|levels| !levels.is_empty()).collect();
        let stops = match &ride.kind {
            Kind::Turn(axis, angle) => {
                // The outermost point of the outline goes the longest way
                let out = |p: &Vec3| {
                    let p = ride.start.point(*p) - axis.origin;
                    (p - axis.z * p.dot(axis.z)).length()
                };
                let radius = points.iter().map(out).fold(0.0, f64::max);
                let arc = Segment { curve: Curve::Circle { frame: *axis, radius }, start: 0.0, end: *angle };
                stops(&arc, &evened(&arc.to_spline()), &asked)?
            }
            Kind::Shift(arc) => stops(arc, &evened(&arc.to_spline()), &asked)?,
            Kind::Push { .. } => {
                let mut knots = ride.curves[0].knots.clone();
                knots.dedup();
                finest(asked.iter().copied(), &knots)
            }
            Kind::Free | Kind::Wound(_) => {
                let size = [0.0, 0.5, 1.0].map(|v| ride.at(v).x.length()).into_iter().fold(0.0, f64::max);
                let bent: Vec<(&Bends, Columns)> = walls
                    .iter()
                    .filter_map(|(strand, sides, stand)| {
                        Some((sides[i].bends.as_ref()?, columns(&strand.segment, stand, size)))
                    })
                    .collect();
                fewest_rows(&bent, &creases(&ride.curves[0]))
            }
        };
        // The first row of a ride is the last one of the ride before
        let skip = usize::from(i > 0);
        rows.planes.extend(stops[skip..].iter().map(|&share| ride.at(share)));
        rows.rides.extend(vec![i; stops.len() - 1]);
    }
    if closed {
        rows.planes.pop();
    }
    Ok(rows)
}

/// How far the columns of a strand stand from each other, `size` times as large as in its plane.
pub(crate) fn columns<'a>(segment: &Segment, stand: &'a [f64], size: f64) -> Columns<'a> {
    let Curve::Circle { radius, .. } = &segment.curve else { return Columns::At(stand) };
    let widest = stand.windows(2).map(|pair| pair[1] - pair[0]).fold(0.0, f64::max);
    let angle = widest * (segment.end - segment.start).abs();
    // The parameter of the curve runs a little faster than the angle in some places
    Columns::Round { beside: radius * size * (1.0 - (angle / 2.0).cos()), step: 1.25 * widest }
}

/// The ends of a way and the knots at which it can have a crease.
pub(crate) fn creases(way: &Spline) -> Vec<f64> {
    let mut result = vec![0.0];
    for knots in way.knots.chunk_by(|a, b| a == b) {
        if knots.len() >= way.degree && knots[0] > 0.0 && knots[0] < 1.0 {
            result.push(knots[0]);
        }
    }
    result.push(1.0);
    result
}

/// A point of a curve behind a share: of its angle on a circle, otherwise of its knots.
pub(crate) fn along(segment: &Segment, curve: &Spline, share: f64) -> Vec3 {
    match &segment.curve {
        Curve::Circle { .. } => segment.curve.point(segment.start + (segment.end - segment.start) * share),
        _ => curve.point(share),
    }
}

/// Where facets end along a curve, as shares like those of `along`. `asked` holds what surfaces need, as knots.
pub(crate) fn stops(segment: &Segment, curve: &Spline, asked: &[&[f64]]) -> Result<Vec<f64>> {
    stops_within(segment, curve, asked, None)
}

/// How far the columns of circles may cut into them, in their own plane, when the rows of all rides get what they leave.
/// The outline can grow on its way.
fn circle_distance(rides: &[Ride]) -> f64 {
    let size = |ride: &Ride| ride.at(0.0).x.length().max(ride.at(1.0).x.length());
    let first = rides[0].start.x.length();
    let largest = rides.iter().map(size).fold(first, f64::max);
    COLUMNS * DISTANCE * first / largest
}

/// The same with circles that are cut into by at most `own`. No other surface has its columns there, so between the
/// regular places of all circles there are as many as it takes, and not only two, four or eight times as many.
fn stops_within(segment: &Segment, curve: &Spline, asked: &[&[f64]], own: Option<f64>) -> Result<Vec<f64>> {
    let Curve::Circle { radius, .. } = &segment.curve else {
        let mut knots = curve.knots.clone();
        knots.dedup();
        let own = curve.facets(DISTANCE / 2.0);
        return Ok(finest(asked.iter().copied().chain([own.as_slice()]), &knots));
    };
    // Points on a circle stand at regular angles, so that circles around one axis have theirs in the same places. The
    // angle between two of them is at most the smallest one that is asked for.
    let chord = |pair: &[f64]| (curve.point(pair[1]) - curve.point(pair[0])).length();
    let half = |chord: f64| (chord / (2.0 * radius)).min(1.0).asin();
    let least =
        asked.iter().flat_map(|places| places.windows(2)).map(|pair| half(chord(pair))).fold(f64::INFINITY, f64::min);
    let share = |angle: f64| (angle - segment.start) / (segment.end - segment.start);
    if let Some(own) = own {
        let regular = segment.facets(2.0 * radius, &[])?;
        let step = 2.0 * least.min((1.0 - (own / radius).min(1.0)).acos());
        // A full circle begins at a regular place and not at its start
        let mut result = vec![share(regular[0])];
        for pair in regular.windows(2) {
            let (from, to) = (share(pair[0]), share(pair[1]));
            let count = ((pair[1] - pair[0]).abs() / step - 1e-9).ceil().max(1.0);
            result.extend((1..count as usize).map(|k| from + (to - from) * k as f64 / count));
            result.push(to);
        }
        return Ok(result);
    }
    let distance = if least < 1.5 { DISTANCE.min(2.0 * radius * (1.0 - least.cos())) } else { DISTANCE };
    Ok(segment.facets(distance, &[])?.into_iter().map(share).collect())
}

/// Where two faces touch without a corner, nobody finds the border afterwards.
fn store_borders(shapes: &mut Shapes, strands: &[Strand], sides: &[Vec<Side>], rides: &[Ride]) {
    for (i, strand) in strands.iter().enumerate() {
        let before = (i + strands.len() - 1) % strands.len();
        for (k, ride) in rides.iter().enumerate() {
            if strand.smooth
                && let Some(curve) = ride.way(strand.segment.start_point())
            {
                store(shapes, [sides[before][k].surface, sides[i][k].surface], curve);
            }
            if ride.smooth {
                let last = (k + rides.len() - 1) % rides.len();
                store(shapes, [sides[i][last].surface, sides[i][k].surface], placed(strand, &ride.at(0.0)));
            }
        }
    }
}

/// A strand where a plane puts it, also when the plane cuts it slantwise.
pub(crate) fn placed(strand: &Strand, plane: &Matrix) -> Segment {
    let moved = if let Curve::Spline(_) = strand.segment.curve { None } else { strand.segment.moved(plane) };
    moved.unwrap_or_else(|| {
        let points = strand.curve.points.iter().map(|p| plane.point(*p)).collect();
        Segment { curve: Curve::Spline(Arc::new(Spline { points, ..strand.curve.clone() })), start: 0.0, end: 1.0 }
    })
}
