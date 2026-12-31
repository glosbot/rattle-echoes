// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The body between the threads of an outline and the pieces of a path, where the pieces end wherever the walls meet.
//!
//! Columns of points go along the path, one for each point of the outline. On a bent piece the points stand in rows at the
//! same places of the way; only its ends are cut off slantwise. There a column stands at every place where the end crosses
//! a row, so that each cell has either four corners or lies between two neighbouring rows.

use super::legs::{Leg, ahead, around};
use super::local::Row;
use super::meet::{Meet, Pass};
use super::thread::{Dot, Thread};
use crate::checks::missing;
use crate::outline::SAME;
use crate::skin::build::{close, finest, finished, store};
use crate::skin::carried::{placed, simple, stops};
use crate::skin::curves::evened;
use crate::skin::motion::{Kind, plane};
use crate::skin::surface::{flat, holds, round};
use body::{Body, Mesh, Shapes};
use geom::{Curve, DISTANCE, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::collections::HashMap;
use std::sync::Arc;

/// Places of the way closer than this are one, as shares of a piece.
const HAIR: f64 = 1e-9;
/// A point that goes on for less than this, in millimetres, does not go on at all.
const GONE: f64 = 1e-8;
/// The least share of its speed with which a point must leave the plane of the outline.
const SLANT: f64 = 1e-6;

/// What a strip between two rows of corners belongs to.
enum Part {
    /// The numbers of the corners at its start and at its end.
    Piece { start: Option<usize>, end: Option<usize> },
    /// Straight on behind the end of a bent piece, by so many millimetres at most.
    Past(usize, f64),
    /// Around a corner.
    Round(usize),
    /// Straight ahead to the start of a bent piece.
    Before(usize, f64),
}

struct Section {
    leg: Leg,
    part: Part,
    /// Goes on from the section before without a corner.
    smooth: bool,
    /// For each thread the number of its surface and where facets of it have to end.
    surfaces: Vec<u32>,
    cuts: Vec<Vec<f64>>,
    levels: Vec<f64>,
}

/// A corner that is cut or rounded, and the piece behind it.
pub(super) struct Corner {
    pub meet: Meet,
    pub behind: usize,
    pub rounded: bool,
}

struct Column {
    thread: usize,
    share: f64,
    dot: Dot,
    passes: Vec<Pass>,
}

pub(super) struct Plan<'a> {
    pub threads: &'a [Vec<Thread>],
    pub rings_closed: Vec<bool>,
    pub legs: Vec<Leg>,
    /// Which legs go on smoothly from the one before.
    pub smooth: Vec<bool>,
    pub corners: Vec<Corner>,
    pub closed: bool,
    pub solid: bool,
    /// All rings are circles around the path: where it closes, its points may lie beside the first ones.
    pub round: bool,
}

/// The body of a plan. None when the walls at a corner do not meet point by point.
pub(super) fn body(shapes: &mut Shapes, plan: Plan) -> Result<Option<Body>> {
    Ok(body_in_rows(shapes, plan)?.map(|(body, _)| body))
}

/// The same with the section of each triangle and the row behind which it stands. The flat ends stand before and behind
/// all rows of the first and the last section.
pub(super) fn body_in_rows(shapes: &mut Shapes, plan: Plan) -> Result<Option<(Body, Vec<Row>)>> {
    let Plan { threads, rings_closed, legs, smooth, corners, closed, solid, round } = plan;
    let flat_threads: Vec<&Thread> = threads.iter().flatten().collect();
    let pairs: Vec<[usize; 2]> =
        corners.iter().map(|corner| [(corner.behind + legs.len() - 1) % legs.len(), corner.behind]).collect();
    let passes = |dot: Dot| -> Result<Option<Vec<Pass>>> {
        let mut all = Vec::new();
        for (corner, pair) in corners.iter().zip(&pairs) {
            match corner.meet.pass(pair.map(|k| &legs[k]), dot)? {
                Some(pass) => all.push(pass),
                None => return Ok(None),
            }
        }
        Ok(Some(all))
    };
    // How far points go past the corners
    let mut farthest = vec![[0.0f64; 4]; corners.len()];
    for thread in &flat_threads {
        for i in 0..=16 {
            let Some(own) = passes(thread.dot(i as f64 / 16.0))? else { return Ok(None) };
            for ((far, pass), corner) in farthest.iter_mut().zip(own).zip(&corners) {
                if corner.rounded && pass.past.max(pass.before) > 1e-6 && (pass.past - pass.before).abs() > 1e-6 {
                    return Err(missing("a rounded corner of an outline that is slanted to the path"));
                }
                let own = [pass.past, -pass.past, pass.before, -pass.before];
                far.iter_mut().zip(own).for_each(|(far, own)| *far = far.max(own));
            }
        }
    }
    farthest.iter_mut().flatten().for_each(|far| *far = *far * 1.05 + 1e-3);

    let mut known = Known::default();
    let mut sections = Vec::new();
    let count = legs.len();
    let corner_at = |k: usize| corners.iter().position(|corner| corner.behind == k % count);
    let is_push = |leg: &Leg| matches!(leg.ride.kind, Kind::Push { .. });
    let kinds: Vec<bool> = legs.iter().map(is_push).collect();
    let ends: Vec<Matrix> = legs.iter().map(|leg| leg.ride.at(1.0)).collect();
    for k in 0..count {
        let leg = legs[k].clone();
        let mut joint = smooth[k];
        if let Some(c) = corner_at(k) {
            let (corner, far) = (&corners[c], farthest[c]);
            let before = (k + count - 1) % count;
            joint = false;
            if corner.rounded {
                let axis = Frame::new(corner.meet.corner, corner.meet.axis, corner.meet.ways[0]);
                let axis = axis.ok_or_else(|| Error::broken("a corner without an axis"))?;
                sections.push((around(&ends[before], &axis, corner.meet.angle), Part::Round(c), true));
                joint = true;
            } else {
                if !kinds[before] {
                    let by = corner.meet.ways[0] * far[0];
                    sections.push((ahead(&ends[before], by), Part::Past(c, far[0]), true));
                }
                if !kinds[k] {
                    let by = corner.meet.ways[1] * far[2];
                    let start = Matrix { origin: leg.ride.start.origin - by, ..leg.ride.start };
                    sections.push((ahead(&start, by), Part::Before(c, far[2]), false));
                    joint = true;
                }
            }
        }
        let part =
            Part::Piece { start: corner_at(k), end: if closed || k + 1 < count { corner_at(k + 1) } else { None } };
        sections.push((leg, part, joint));
    }
    // A straight piece is made as long as any of its points needs it
    let mut stretched: Vec<(f64, f64)> = Vec::new();
    for (leg, part, _) in &mut sections {
        let mut range = (0.0, 1.0);
        if let (Kind::Push { by, .. }, Part::Piece { start, end }) = (&leg.ride.kind, &part)
            && (start.is_some() || end.is_some())
        {
            let (by, long) = (*by, by.length());
            let more = |corner: &Option<usize>, which: usize| {
                corner.filter(|&c| !corners[c].rounded).map_or(0.0, |c| farthest[c][which] / long)
            };
            range = (-more(start, 2), 1.0 + more(end, 0));
            let from = Matrix { origin: leg.ride.start.origin + by * range.0, ..leg.ride.start };
            *leg = ahead(&from, by * (range.1 - range.0));
        }
        stretched.push(range);
    }
    let mut made = Vec::new();
    for (leg, part, smooth) in sections {
        let (mut surfaces, mut cuts, mut asked) = (Vec::new(), Vec::new(), Vec::new());
        for thread in &flat_threads {
            let (surface, own, levels) = side(&mut known, thread, &leg)?;
            surfaces.push(shapes.number(surface));
            cuts.push(own);
            asked.push(levels);
        }
        let levels = levels(&leg, &flat_threads, &asked)?;
        made.push(Section { leg, part, smooth, surfaces, cuts, levels });
    }
    let sections = made;

    // The range of a section that a point of the outline goes through, None when it goes through nothing of it
    let speeds: Vec<[f64; 2]> = corners.iter().map(|corner| corner.meet.speeds).collect();
    let range = |s: usize, passes: &[Pass]| -> Option<(f64, f64)> {
        match sections[s].part {
            Part::Piece { start, end } => {
                let (low, high) = stretched[s];
                let long = high - low;
                let push = is_push(&sections[s].leg);
                let place = |off: f64, c: usize, speed: f64| {
                    if corners[c].rounded && off > 0.0 || !push && off > 0.0 { 0.0 } else { off / speed }
                };
                let from = start.map_or(0.0, |c| -place(passes[c].before, c, speeds[c][1]));
                let to = end.map_or(1.0, |c| 1.0 + place(passes[c].past, c, speeds[c][0]));
                Some((
                    snapped((from - low) / long, &sections[s].levels),
                    snapped((to - low) / long, &sections[s].levels),
                ))
            }
            Part::Past(c, far) => (passes[c].past > GONE).then(|| (0.0, passes[c].past / far)),
            Part::Before(c, far) => (passes[c].before > GONE).then(|| (1.0 - passes[c].before / far, 1.0)),
            Part::Round(c) => (passes[c].past > GONE).then_some((0.0, 1.0)),
        }
    };

    // The columns: first where the outline and the surfaces ask for them, then where ends cross rows
    let mut columns: Vec<Vec<Column>> = Vec::new();
    let mut first = 0;
    for (ring, &ring_closed) in threads.iter().zip(&rings_closed) {
        let mut own = Vec::new();
        let mut stand = Vec::new();
        for (t, thread) in ring.iter().enumerate() {
            let asked: Vec<&[f64]> =
                sections.iter().map(|s| s.cuts[first + t].as_slice()).filter(|cuts| !cuts.is_empty()).collect();
            stand.push(shares(thread, &sections, &asked)?);
        }
        if closed {
            alike(ring, &mut stand);
        }
        if closed && round {
            // Half as wide, as they will lean by half their width at most
            stand.iter_mut().for_each(|shares| {
                let between: Vec<f64> =
                    shares.windows(2).flat_map(|pair| [pair[0], (pair[0] + pair[1]) / 2.0]).collect();
                *shares = between.into_iter().chain(shares.last().copied()).collect();
            });
        }
        for (t, (thread, shares)) in ring.iter().zip(stand).enumerate() {
            let t_all = first + t;
            let mut nodes = Vec::new();
            for share in shares {
                let dot = thread.dot(share);
                let Some(passes) = passes(dot)? else { return Ok(None) };
                nodes.push(Column { thread: t_all, share, dot, passes });
            }
            if !corners.is_empty() {
                let zero = |pass: &Pass, which: usize| if which == 0 { pass.past } else { pass.before };
                for c in 0..corners.len() {
                    for which in 0..2 {
                        if !corners[c].rounded && kinds[pairs[c][which]] {
                            continue;
                        }
                        let value = |column: &Column| Some(zero(&column.passes[c], which));
                        if !divide(&mut nodes, thread, &passes, &value, &[0.0])? {
                            return Ok(None);
                        }
                    }
                }
                for (s, section) in sections.iter().enumerate() {
                    if section.levels.len() <= 2 || !matches!(section.part, Part::Piece { .. }) {
                        continue;
                    }
                    for end in 0..2 {
                        let value = |column: &Column| {
                            range(s, &column.passes).map(|range| if end == 0 { range.0 } else { range.1 })
                        };
                        if !divide(&mut nodes, thread, &passes, &value, &section.levels)? {
                            return Ok(None);
                        }
                    }
                }
            }
            if ring_closed || t + 1 < ring.len() {
                nodes.pop();
            }
            own.extend(nodes);
        }
        first += ring.len();
        columns.push(own);
    }
    leaves(&sections, &columns, &range)?;
    let all: Vec<&Column> = columns.iter().flatten().collect();
    let back = if closed { returned(&sections, &all, round)? } else { Vec::new() };

    let mut net = Net { mesh: Mesh::default(), rows: Vec::new(), inner: HashMap::new(), joints: Vec::new() };
    for column in &all {
        let mut joints: Vec<u32> = Vec::new();
        for (s, section) in sections.iter().enumerate() {
            let Some((low, high)) = range(s, &column.passes) else {
                if s == 0 {
                    joints.push(u32::MAX);
                }
                joints.push(joints[joints.len() - 1]);
                continue;
            };
            if high - low <= HAIR {
                return Err(Meet::too_short());
            }
            let last = joints.len();
            if last == 0 {
                joints.push(net.put(section.leg.flow(low, column.dot).0));
            } else if joints[last - 1] == u32::MAX {
                let first = net.put(section.leg.flow(low, column.dot).0);
                joints.iter_mut().for_each(|joint| *joint = first);
            }
            if closed && s + 1 == sections.len() {
                joints.push(u32::MAX);
            } else {
                joints.push(net.put(section.leg.flow(high, column.dot).0));
            }
        }
        net.joints.push(joints);
    }
    if closed {
        let last = sections.len();
        for i in 0..all.len() {
            net.joints[i][last] = net.joints[back[i]][0];
        }
    }

    let mut rims: Vec<[Vec<u32>; 2]> = Vec::new();
    let mut start = 0;
    for (own, &ring_closed) in columns.iter().zip(&rings_closed) {
        for i in 0..own.len() - usize::from(!ring_closed) {
            let j = (i + 1) % own.len();
            for (s, section) in sections.iter().enumerate() {
                let ranges = [range(s, &own[i].passes), range(s, &own[j].passes)];
                let surface = section.surfaces[own[i].thread];
                net.strip([start + i, start + j], [own[i].dot, own[j].dot], s, section, ranges, surface);
            }
        }
        let last = sections.len();
        rims.push([0, last].map(|row| (start..start + own.len()).map(|column| net.joints[column][row]).collect()));
        start += own.len();
    }
    let (mut mesh, mut places) = (net.mesh, net.rows);
    if solid && !closed {
        let (first, last) = (&sections[0].leg.ride, &sections[sections.len() - 1].leg.ride);
        for (end, plane) in [first.at(0.0), last.at(1.0)].iter().enumerate() {
            let place = Frame::new(plane.origin, plane.x.cross(plane.y), plane.x);
            let place = place.ok_or_else(|| Error::broken("an end without a plane"))?;
            let surface = shapes.number(Surface::Plane { frame: place });
            close(&mut mesh, &place, rims.iter().map(|rim| &rim[end]), end == 0, surface)?;
            places.resize(mesh.triangles.len(), if end == 0 { (0, -1.0) } else { (sections.len() - 1, 2.0) });
        }
    }
    let turned = |thread: usize| -> usize {
        // Which thread the end of this one meets when the path is closed
        let first = all.iter().position(|column| column.thread == thread);
        first.and_then(|i| back.get(i)).map_or(thread, |&i| all[i].thread)
    };
    borders(shapes, threads, &rings_closed, &sections, closed, &turned);
    Ok(Some((finished(mesh, solid)?, places)))
}

struct Net {
    mesh: Mesh,
    /// Where each triangle stands.
    rows: Vec<Row>,
    /// The points between the ends of a section: column, section and place.
    inner: HashMap<(usize, usize, u64), u32>,
    /// For each column its points between the sections.
    joints: Vec<Vec<u32>>,
}

impl Net {
    fn put(&mut self, point: Vec3) -> u32 {
        self.mesh.points.push(point);
        self.mesh.points.len() as u32 - 1
    }

    /// The facets of a section between two columns.
    fn strip(
        &mut self,
        columns: [usize; 2],
        dots: [Dot; 2],
        s: usize,
        section: &Section,
        ranges: [Option<(f64, f64)>; 2],
        surface: u32,
    ) {
        let Some(either) = ranges[0].or(ranges[1]) else { return };
        let own = ranges.map(|range| range.unwrap_or(either));
        let (low, high) = (own[0].0.max(own[1].0), own[0].1.min(own[1].1));
        let mut rows: Vec<[u32; 2]> = vec![columns.map(|column| self.joints[column][s])];
        let mut places = vec![low];
        for &level in section.levels.iter().filter(|level| low - HAIR <= **level && **level <= high + HAIR) {
            let mut row = [0; 2];
            for k in 0..2 {
                row[k] = if ranges[k].is_none() || level <= own[k].0 + HAIR {
                    self.joints[columns[k]][s]
                } else if level >= own[k].1 - HAIR {
                    self.joints[columns[k]][s + 1]
                } else if let Some(&known) = self.inner.get(&(columns[k], s, level.to_bits())) {
                    known
                } else {
                    let new = self.put(section.leg.flow(level, dots[k]).0);
                    self.inner.insert((columns[k], s, level.to_bits()), new);
                    new
                };
            }
            rows.push(row);
            places.push(level);
        }
        rows.push(columns.map(|column| self.joints[column][s + 1]));
        for (pair, place) in rows.windows(2).zip(places) {
            let ([a, b], [d, c]) = (pair[0], pair[1]);
            for triangle in [[a, b, c], [a, c, d]] {
                if triangle[0] != triangle[1] && triangle[1] != triangle[2] && triangle[2] != triangle[0] {
                    self.mesh.triangles.push(triangle);
                    self.mesh.surfaces.push(surface);
                    self.rows.push((s, place));
                }
            }
        }
    }
}

/// A place that is as good as on a level lies on it.
fn snapped(v: f64, levels: &[f64]) -> f64 {
    let next = levels.partition_point(|level| *level < v);
    let near = |i: usize| levels.get(i).copied().filter(|level| (level - v).abs() <= HAIR);
    near(next).or_else(|| near(next.wrapping_sub(1))).unwrap_or(v)
}

/// Puts columns where a value goes through one of the levels between two columns. False when a point does not meet
/// itself at a corner.
fn divide(
    nodes: &mut Vec<Column>,
    thread: &Thread,
    passes: &impl Fn(Dot) -> Result<Option<Vec<Pass>>>,
    value: &impl Fn(&Column) -> Option<f64>,
    levels: &[f64],
) -> Result<bool> {
    let mut i = 0;
    while i + 1 < nodes.len() {
        if let (Some(one), Some(two)) = (value(&nodes[i]), value(&nodes[i + 1])) {
            let (least, most) = (one.min(two), one.max(two));
            let mut between: Vec<f64> =
                levels.iter().copied().filter(|level| *level > least + HAIR && *level < most - HAIR).collect();
            if one > two {
                between.reverse();
            }
            for level in between {
                let (mut low, mut high) = (nodes[i].share, nodes[i + 1].share);
                let number = nodes[i].thread;
                let mut new = None;
                for _ in 0..60 {
                    let share = (low + high) / 2.0;
                    if share <= low || share >= high {
                        break;
                    }
                    let dot = thread.dot(share);
                    let Some(own) = passes(dot)? else { return Ok(false) };
                    let column = Column { thread: number, share, dot, passes: own };
                    let Some(here) = value(&column) else { break };
                    let done = (here - level).abs() <= 0.01 * HAIR;
                    new = Some(column);
                    if done {
                        break;
                    }
                    if (here < level) == (one < two) { low = share } else { high = share }
                }
                if let Some(column) = new
                    && column.share - nodes[i].share > HAIR
                    && nodes[i + 1].share - column.share > HAIR
                {
                    nodes.insert(i + 1, column);
                    i += 1;
                }
            }
        }
        i += 1;
    }
    Ok(true)
}

/// Every point of a curve carried along: u is the place on the curve, v the one on the way.
fn product(thread: &Thread, leg: &Leg) -> SplineSurface {
    let curve = &thread.strand.curve;
    let [origin, x, y] = &leg.ride.curves;
    let weight = |weights: &[f64], i: usize| if weights.is_empty() { 1.0 } else { weights[i] };
    let (mut points, mut weights) = (Vec::new(), Vec::new());
    for (i, p) in curve.points.iter().enumerate() {
        for k in 0..origin.points.len() {
            let mut point = origin.points[k] + x.points[k] * p.x + y.points[k] * p.y;
            if let (Some([dx, dy]), Some(lean)) = (&leg.lean, &thread.lean) {
                point = point + dx.points[k] * lean.points[i].x + dy.points[k] * lean.points[i].y;
            }
            points.push(point);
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

/// The planes and cylinders so far.
#[derive(Default)]
struct Known {
    planes: Vec<Frame>,
    tubes: Vec<(Frame, f64)>,
}

impl Known {
    /// Pieces of one cylinder are one face.
    fn tube(&mut self, surface: Surface) -> Surface {
        let Surface::Cylinder { frame, radius } = surface else { return surface };
        let same = |(own, wide): &&(Frame, f64)| {
            let off = frame.origin - own.origin;
            (radius - wide).abs() <= 1e-9
                && own.z.cross(frame.z).length() < 1e-9
                && (off - own.z * off.dot(own.z)).length() < 1e-9
        };
        if let Some((frame, radius)) = self.tubes.iter().find(same).copied() {
            return Surface::Cylinder { frame, radius };
        }
        self.tubes.push((frame, radius));
        surface
    }
}

/// The simplest surface that a thread leaves behind, and where facets have to end along the thread and along the way.
fn side(known: &mut Known, thread: &Thread, leg: &Leg) -> Result<(Surface, Vec<f64>, Vec<f64>)> {
    let spline = product(thread, leg);
    let free = matches!(leg.ride.kind, Kind::Free);
    if let Some(frame) = flat(&spline.points) {
        // Neighbours in one plane are one face
        let same = |plane: &&Frame| plane.z.cross(frame.z).length() < 1e-9 && holds(plane, &spline.points);
        let frame = known.planes.iter().find(same).copied().unwrap_or(frame);
        if !known.planes.contains(&frame) {
            known.planes.push(frame);
        }
        let levels = if free { spline.facets(DISTANCE).1 } else { Vec::new() };
        return Ok((Surface::Plane { frame }, Vec::new(), levels));
    }
    if let Some(surface) = simple(&thread.strand.segment, &leg.ride).or_else(|| cone(thread, leg)) {
        return Ok((known.tube(surface), Vec::new(), Vec::new()));
    }
    spline.check().map_err(|why| Error::broken(format!("the side of a sweep: {why}")))?;
    let (cuts, levels) = spline.facets(DISTANCE);
    Ok((Surface::Spline(Arc::new(spline)), cuts, levels))
}

/// What a circle leaves behind that goes straight ahead and is offset evenly.
fn cone(thread: &Thread, leg: &Leg) -> Option<Surface> {
    let ([origin, x, y], Some([lean, _])) = (&leg.ride.curves, &leg.lean) else { return None };
    let (Curve::Circle { frame, radius }, 1) = (&thread.strand.segment.curve, origin.degree) else { return None };
    let still = |curve: &Spline| (curve.points[1] - curve.points[0]).length() * radius <= 1e-9;
    if !(still(x) && still(y) && (x.points[0].length() - 1.0).abs() < 1e-12) {
        return None;
    }
    let ends = [0.0, 1.0].map(|v| leg.ride.at(v));
    let middles = ends.map(|plane| plane.point(frame.origin));
    let axes = Frame::new(middles[0], ends[0].vector(frame.z), ends[0].vector(frame.x))?;
    if (middles[1] - middles[0]).cross(axes.z).length() > 1e-9 {
        return None;
    }
    let grows = thread.lean.as_ref()?.points[0].dot(thread.strand.curve.points[0] - frame.origin).signum();
    let radii = [0, 1].map(|i| radius + grows * lean.points[i].dot(x.points[0]));
    round(&axes, middles, radii)
}

/// Where the rows of a section stand.
fn levels(leg: &Leg, threads: &[&Thread], asked: &[Vec<f64>]) -> Result<Vec<f64>> {
    let asked: Vec<&[f64]> = asked.iter().map(Vec::as_slice).filter(|levels| !levels.is_empty()).collect();
    match &leg.ride.kind {
        Kind::Turn(axis, angle) => {
            // The outermost point of the outline goes the longest way
            let out = |p: Vec3| {
                let p = leg.ride.start.point(p) - axis.origin;
                (p - axis.z * p.dot(axis.z)).length()
            };
            let points = threads.iter().flat_map(|thread| (0..=16).map(|i| thread.dot(i as f64 / 16.0).at));
            let radius = points.map(out).fold(SAME, f64::max);
            let arc = Segment { curve: Curve::Circle { frame: *axis, radius }, start: 0.0, end: *angle };
            stops(&arc, &evened(&arc.to_spline()), &asked)
        }
        Kind::Shift(arc) => stops(arc, &evened(&arc.to_spline()), &asked),
        Kind::Push { .. } | Kind::Free | Kind::Wound(_) => {
            let mut knots = leg.ride.curves[0].knots.clone();
            knots.dedup();
            Ok(finest(asked.iter().copied(), &knots))
        }
    }
}

/// A closed path may bring one side of the outline back to another one, so sides of the same shape are divided alike.
fn alike(ring: &[Thread], stand: &mut [Vec<f64>]) {
    let long = |i: usize| ring[i].strand.segment.start_point() - ring[i].strand.segment.end_point();
    let same = |i: usize, j: usize| {
        let (a, b) = (&ring[i].strand.segment, &ring[j].strand.segment);
        (long(i).length() - long(j).length()).abs() <= SAME
            && match (&a.curve, &b.curve) {
                (Curve::Line { .. }, Curve::Line { .. }) => true,
                (Curve::Circle { radius: one, .. }, Curve::Circle { radius: two, .. }) => (one - two).abs() <= SAME,
                _ => false,
            }
    };
    let own = stand.to_vec();
    for (i, stand) in stand.iter_mut().enumerate() {
        let most = (0..ring.len()).filter(|&j| same(i, j)).max_by_key(|&j| own[j].len());
        if let Some(most) = most.filter(|&j| own[j].len() > own[i].len()) {
            stand.clone_from(&own[most]);
        }
    }
}

/// Where points stand along a thread, for all sections together.
fn shares(thread: &Thread, sections: &[Section], asked: &[&[f64]]) -> Result<Vec<f64>> {
    let segment = &thread.strand.segment;
    let start = &sections[0].leg.ride.start;
    let mut place = segment.moved(start).unwrap_or_else(|| segment.clone());
    // The facets fit the outline where it is largest
    if let Curve::Circle { radius, .. } = &mut place.curve {
        for section in sections {
            for v in [0.0, 1.0] {
                let more = section.leg.lean.as_ref().map_or(0.0, |lean| lean[0].point(v).length());
                *radius = radius.max(section.leg.ride.at(v).x.length() * own_radius(segment) + more);
            }
        }
    }
    stops(&place, &thread.strand.curve, asked)
}

fn own_radius(segment: &Segment) -> f64 {
    if let Curve::Circle { radius, .. } = &segment.curve { *radius } else { 0.0 }
}

/// Every point of the outline must leave its plane, and always to the same side. Where the path bends more tightly than
/// the outline reaches, some would run back.
fn leaves(
    sections: &[Section],
    columns: &[Vec<Column>],
    range: &impl Fn(usize, &[Pass]) -> Option<(f64, f64)>,
) -> Result<()> {
    let mut side = 0.0;
    for (s, section) in sections.iter().enumerate() {
        if let Part::Round(_) | Part::Past(..) | Part::Before(..) = section.part {
            continue;
        }
        let mut knots = section.leg.ride.curves[0].knots.clone();
        knots.dedup();
        let between = |ends: &[f64]| {
            let (from, to) = (ends[0], ends[1]);
            (0..4).map(move |k| from + (to - from) * k as f64 / 4.0)
        };
        for v in knots.windows(2).flat_map(between).chain([1.0]) {
            let frame = section.leg.ride.at(v);
            let normal = frame.x.cross(frame.y).unit().ok_or_else(|| Error::refused("the outline becomes flat"))?;
            let inside = |column: &&Column| {
                range(s, &column.passes).is_some_and(|(low, high)| low - HAIR <= v && v <= high + HAIR)
            };
            let flows = columns.iter().flatten().filter(inside);
            let ways: Vec<Vec3> = flows.map(|column| section.leg.flow(v, column.dot).1).collect();
            let fastest = ways.iter().map(|way| way.length()).fold(0.0, f64::max);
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

/// For each column the one where it arrives when the path leads back to its start.
fn returned(sections: &[Section], columns: &[&Column], round: bool) -> Result<Vec<usize>> {
    let last = &sections[sections.len() - 1].leg;
    let first = &sections[0].leg.ride.at(0.0);
    let start = plane(first.origin, first.x, first.y);
    if let Part::Piece { start: Some(_), .. } | Part::Round(_) | Part::Past(..) | Part::Before(..) = &sections[0].part {
        return Ok((0..columns.len()).collect());
    }
    let at = |dot: Dot| start.origin + start.x * dot.at.x + start.y * dot.at.y;
    let starts: Vec<Vec3> = columns.iter().map(|column| at(column.dot)).collect();
    let mut result = Vec::new();
    for (i, column) in columns.iter().enumerate() {
        let end = last.flow(1.0, column.dot).0;
        if (end - starts[i]).length() <= 10.0 * SAME {
            result.push(i);
            continue;
        }
        let rim = |i: usize| (starts[i] - start.origin).length();
        let alike = (0..starts.len()).filter(|&k| !round || (rim(k) - rim(i)).abs() <= SAME);
        let near = alike.min_by(|a, b| (end - starts[*a]).length().total_cmp(&(end - starts[*b]).length()));
        match near.filter(|&near| round || (end - starts[near]).length() <= 10.0 * SAME) {
            Some(near) => result.push(near),
            None => {
                return Err(Error::refused(
                    "the closed path brings the outline back in another place than it began: its corners do not meet themselves",
                ));
            }
        }
    }
    let mut used = result.clone();
    used.sort_unstable();
    used.dedup();
    if used.len() != result.len() {
        if round {
            return Err(missing("a round outline that comes back turned on a path with arcs and corners"));
        }
        return Err(Error::refused(
            "the closed path brings the outline back turned so that its corners do not meet themselves",
        ));
    }
    Ok(result)
}

/// Where two faces touch without a corner, nobody finds the border afterwards.
fn borders(
    shapes: &mut Shapes,
    threads: &[Vec<Thread>],
    rings_closed: &[bool],
    sections: &[Section],
    closed: bool,
    turned: &impl Fn(usize) -> usize,
) {
    let mut first = 0;
    for (ring, &ring_closed) in threads.iter().zip(rings_closed) {
        for (i, thread) in ring.iter().enumerate() {
            let own = first + i;
            let before = first + (i + ring.len() - 1) % ring.len();
            for (s, section) in sections.iter().enumerate() {
                if thread.strand.smooth
                    && (ring_closed || i > 0)
                    && let Some(way) = way(section, thread.dot(0.0))
                {
                    store(shapes, [section.surfaces[before], section.surfaces[own]], way);
                }
                if section.smooth && (s > 0 || closed) {
                    let last = (s + sections.len() - 1) % sections.len();
                    let other =
                        if s == 0 { (0..first + ring.len()).find(|&k| turned(k) == own).unwrap_or(own) } else { own };
                    let curve = match &section.leg.lean {
                        None => placed(&thread.strand, &section.leg.ride.at(0.0)),
                        Some(_) => across(thread, &section.leg),
                    };
                    store(shapes, [sections[last].surfaces[other], section.surfaces[own]], curve);
                }
            }
        }
        first += ring.len();
    }
}

/// The way of one point of the outline through a section.
fn way(section: &Section, dot: Dot) -> Option<Segment> {
    let Some([dx, dy]) = &section.leg.lean else { return section.leg.ride.way(dot.at) };
    let [origin, x, y] = &section.leg.ride.curves;
    let point = |k: usize| {
        origin.points[k]
            + x.points[k] * dot.at.x
            + y.points[k] * dot.at.y
            + dx.points[k] * dot.lean.x
            + dy.points[k] * dot.lean.y
    };
    let points: Vec<Vec3> = (0..origin.points.len()).map(point).collect();
    if let [from, to] = points[..] {
        let curve = Curve::Line { origin: from, direction: (to - from).unit()? };
        return Some(Segment { curve, start: 0.0, end: (to - from).length() });
    }
    Some(Segment { curve: Curve::Spline(Arc::new(Spline { points, ..origin.clone() })), start: 0.0, end: 1.0 })
}

/// The thread where a section with a taper begins.
fn across(thread: &Thread, leg: &Leg) -> Segment {
    let curve = product(thread, leg).line_at_v(0.0);
    let (start, end) = curve.domain();
    Segment { curve: Curve::Spline(Arc::new(curve)), start, end }
}
