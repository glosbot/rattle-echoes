// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Closes some faces of a body to a solid of their own.
//!
//! 1. The edges between chosen faces and others are walked as closed chains, seen from the caps.
//! 2. A chain beside one surface is a border of a cap on it. Along a chain beside several surfaces the caps meet in new
//!    edges: from the corner where the chain passes from one surface to the next, the old edge between them goes on
//!    to the corner where the chain passes back. Three planes meet in a new corner.
//!    More of them are closed one by one, first the one whose two edges meet after the shortest way.
//! 3. The borders on one surface are sorted into faces: outer ones, holes, and pairs that run around a round surface.
//!    A cap mostly goes on where the face beside it ends. Where its border runs the other way round it lies on that
//!    face instead: on the floor of a pocket of which only the walls were chosen, or in a side with which a boss is
//!    flush.

use super::copies::{plain, tables};
use crate::checks::missing;
use crate::outline::SAME;
use body::exact::{self, Edge, Loop, Side};
use body::{Shapes, Topology};
use geom::{Curve, DISTANCE, Frame, Segment, Surface};
use num::{Error, Result, Vec2, Vec3, solve};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{PI, TAU};

/// The number of a surface, and whether the outside of the cap lies against its normal.
type Ground = (u32, bool);

/// Sides one behind the other on one surface.
struct Run {
    ground: Ground,
    sides: Vec<Side>,
}

/// The faces with their caps, as an open body whose faces look out of the old body, and the numbers of the round surfaces
/// on which caps go on from the faces beside them.
pub(super) fn closed(
    shapes: &Shapes,
    parts: &Topology,
    chosen: &BTreeSet<u32>,
) -> Result<(exact::Body, BTreeSet<u32>)> {
    let mut whole = tables(shapes, parts);
    let mut borders: BTreeMap<Ground, Vec<Vec<Side>>> = BTreeMap::new();
    for runs in chains(parts, &whole, chosen)? {
        for (ground, border) in capped(shapes, parts, chosen, &mut whole, runs)? {
            borders.entry(ground).or_default().push(border);
        }
    }
    let faces = std::mem::take(&mut whole.faces);
    whole.faces = faces.into_iter().zip(0..).filter(|(_, number)| chosen.contains(number)).map(|(f, _)| f).collect();
    let mut round = BTreeSet::new();
    let mut others: BTreeSet<u32> = chosen.iter().map(|face| parts.faces[*face as usize].surface).collect();
    for ((number, flipped), loops) in borders {
        let surface = &shapes.surfaces[number as usize];
        for (loops, turned) in sorted(surface, flipped, &whole, loops)? {
            let flipped = flipped != turned;
            if turned || matches!(surface, Surface::Plane { .. }) {
                others.insert(number);
            } else {
                round.insert(number);
            }
            whole.faces.push(plain(surface.clone(), flipped, loops.into_iter().map(Loop::Edges).collect()));
        }
    }
    if !round.is_disjoint(&others) {
        return Err(missing("a pattern of faces that end in the same round surface on which one of them lies"));
    }
    Ok((whole, round))
}

fn ends(whole: &exact::Body, side: Side) -> [u32; 2] {
    let edge = &whole.edges[side.edge as usize];
    if side.forward { [edge.start, edge.end] } else { [edge.end, edge.start] }
}

/// The closed chains of edges around the chosen faces, divided where the surface beside them changes.
fn chains(parts: &Topology, whole: &exact::Body, chosen: &BTreeSet<u32>) -> Result<Vec<Vec<Run>>> {
    let mut free: Vec<(Ground, Side)> = Vec::new();
    for face in chosen {
        for &(edge, backwards) in parts.faces[*face as usize].loops.iter().flat_map(|border| &border.edges) {
            if let Some(other) = parts.edges[edge as usize].faces.iter().find(|face| !chosen.contains(face)) {
                let other = &parts.faces[*other as usize];
                // The cap walks the edge the other way, and looks away from where the face beside it looks.
                free.push(((other.surface, !other.reversed), Side { edge, forward: backwards }));
            }
        }
    }
    let mut starts: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (i, (_, side)) in free.iter().enumerate() {
        starts.entry(ends(whole, *side)[0]).or_default().push(i);
    }
    if starts.values().any(|there| there.len() > 1) {
        return Err(missing("a pattern of faces that touch themselves in a corner"));
    }
    let mut used = vec![false; free.len()];
    let mut chains = Vec::new();
    for first in 0..free.len() {
        let mut chain: Vec<(Ground, Side)> = Vec::new();
        let mut next = first;
        while !used[next] {
            used[next] = true;
            chain.push(free[next]);
            let end = ends(whole, free[next].1)[1];
            next = starts.get(&end).ok_or_else(|| Error::broken("the border of some faces is open"))?[0];
        }
        if chain.is_empty() {
            continue;
        }
        // Begins where the surface changes, if it does.
        let last = chain.len() - 1;
        let change = (0..=last).find(|&i| chain[i].0 != chain[if i == 0 { last } else { i - 1 }].0);
        chain.rotate_left(change.unwrap_or(0));
        let mut runs: Vec<Run> = Vec::new();
        for (ground, side) in chain {
            match runs.last_mut() {
                Some(run) if run.ground == ground => run.sides.push(side),
                _ => runs.push(Run { ground, sides: vec![side] }),
            }
        }
        chains.push(runs);
    }
    Ok(chains)
}

/// The borders of the caps along one chain, with new edges between caps on different surfaces.
fn capped(
    shapes: &Shapes,
    parts: &Topology,
    chosen: &BTreeSet<u32>,
    whole: &mut exact::Body,
    runs: Vec<Run>,
) -> Result<Vec<(Ground, Vec<Side>)>> {
    if let [run] = &runs[..] {
        return Ok(vec![(run.ground, run.sides.clone())]);
    }
    let count = runs.len();
    // Joint i lies between run i and the next one.
    let joints: Vec<Joint> = (0..count)
        .map(|i| {
            let corner = ends(whole, runs[i].sides[runs[i].sides.len() - 1])[1];
            let grounds = [runs[i].ground, runs[(i + 1) % count].ground];
            Joint { corner, grounds, old: old_edge(parts, chosen, corner, grounds) }
        })
        .collect();
    // From the end of run i along new edges to the joint where its surface begins again.
    let mut ways: Vec<Option<(Vec<Side>, usize)>> = vec![None; count];
    let mut left: Vec<usize> = Vec::new();
    for i in 0..count {
        if ways[i].is_some() {
            continue;
        }
        let [a, b] = joints[i].grounds;
        let back = (0..count).filter(|j| ways[*j].is_none() && joints[*j].grounds == [b, a]);
        let mut found: Vec<(f64, usize, Segment)> = Vec::new();
        for j in back {
            let curve = between(shapes, whole, &joints[i], &joints[j])?;
            found.push((curve.length(), j, curve));
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, j, curve)) = found.into_iter().next() else {
            left.push(i);
            continue;
        };
        let edge = whole.edges.len() as u32;
        whole.edges.push(Edge { curve, start: joints[i].corner, end: joints[j].corner });
        ways[i] = Some((vec![Side { edge, forward: true }], j));
        ways[j] = Some((vec![Side { edge, forward: false }], i));
    }
    if !left.is_empty() {
        apex(shapes, whole, &joints, &left, &mut ways)?;
    }
    let mut used = vec![false; count];
    let mut borders = Vec::new();
    for first in 0..count {
        let mut border = Vec::new();
        let mut now = first;
        while !used[now] {
            used[now] = true;
            border.extend(&runs[now].sides);
            let (way, joint) = ways[now].as_ref().ok_or_else(|| Error::broken("a cap is not closed"))?;
            border.extend(way);
            now = (joint + 1) % count;
        }
        if !border.is_empty() {
            borders.push((runs[first].ground, border));
        }
    }
    Ok(borders)
}

/// Where the surface beside a chain changes.
struct Joint {
    corner: u32,
    grounds: [Ground; 2],
    /// The edge of the body between both surfaces that ends here, running towards the corner.
    old: Option<Segment>,
}

fn old_edge(parts: &Topology, chosen: &BTreeSet<u32>, corner: u32, grounds: [Ground; 2]) -> Option<Segment> {
    let wanted = BTreeSet::from(grounds.map(|ground| ground.0));
    parts.edges.iter().find_map(|edge| {
        let [start, end] = edge.corners?;
        let surfaces: BTreeSet<u32> = edge.faces.iter().map(|face| parts.faces[*face as usize].surface).collect();
        let fits = surfaces == wanted && !edge.faces.iter().any(|face| chosen.contains(face));
        match (fits, end == corner, start == corner) {
            (true, true, _) => Some(edge.curve.clone()),
            (true, _, true) => Some(edge.curve.reversed()),
            _ => None,
        }
    })
}

/// The new edge from one joint to another one between the same surfaces: the old edge goes on.
fn between(shapes: &Shapes, whole: &exact::Body, from: &Joint, to: &Joint) -> Result<Segment> {
    let [p, q] = [from, to].map(|joint| whole.corners[joint.corner as usize]);
    let straight = || line(p, q).ok_or_else(|| Error::refused("two corners around the chosen faces lie in one place"));
    let flat = from.grounds.iter().all(|g| matches!(shapes.surfaces[g.0 as usize], Surface::Plane { .. }));
    if flat {
        return straight();
    }
    // Seen from the other joint the same curve runs backwards.
    let old = from.old.clone().or_else(|| to.old.as_ref().map(Segment::reversed));
    match old {
        Some(Segment { curve: Curve::Line { .. }, .. }) => straight(),
        Some(Segment { curve: curve @ (Curve::Circle { .. } | Curve::Ellipse { .. }), start, end }) => {
            let (a, b) = (curve.nearest(p), curve.nearest(q));
            if (curve.point(b) - q).length() > 10.0 * SAME {
                return Err(missing("a pattern of faces between surfaces that meet in more than one curve"));
            }
            let turn = if end > start { (b - a).rem_euclid(TAU) } else { -(a - b).rem_euclid(TAU) };
            Ok(Segment { curve, start: a, end: a + turn })
        }
        Some(_) => Err(missing("a pattern of faces beside an edge that is a spline")),
        None => Err(missing("a pattern of faces between round faces without an edge that goes on")),
    }
}

fn line(from: Vec3, to: Vec3) -> Option<Segment> {
    let way = to - from;
    let direction = way.unit().filter(|_| way.length() > SAME)?;
    Some(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() })
}

/// Where the caps on two planes begin to meet. The edge between them goes on from here.
struct Front {
    corner: u32,
    /// The plane that ends here as one walks along the chain, and the one that begins.
    planes: [Ground; 2],
    /// The old edge between both planes, towards this corner. The new one goes on ahead, or back along a part of it when
    /// the caps lie on the faces beside them.
    old: Option<Vec3>,
    /// The joint at which the first plane ends, and the new sides from there to this corner.
    from: usize,
    out: Vec<Side>,
    /// The joint at which the second plane begins, and the new sides from this corner to there.
    to: usize,
    back: Vec<Side>,
}

/// Joints without a partner: planes that meet in new corners. One plane after the other is closed, where the edges on
/// both sides of it meet, until two are left.
fn apex(
    shapes: &Shapes,
    whole: &mut exact::Body,
    joints: &[Joint],
    left: &[usize],
    ways: &mut [Option<(Vec<Side>, usize)>],
) -> Result<()> {
    let unknown = || missing("a pattern of faces with faces around them that do not meet in pairs or as planes");
    let front = |n: &usize| {
        let Joint { corner, grounds, old } = &joints[*n];
        let old = old.as_ref().map(|old| old.end_point() - old.start_point());
        Front { corner: *corner, planes: *grounds, old, from: *n, out: vec![], to: *n, back: vec![] }
    };
    let mut fronts: Vec<Front> = left.iter().map(front).collect();
    let next = |n: usize, count: usize| (n + 1) % count;
    if (0..fronts.len()).any(|n| fronts[n].planes[1] != fronts[next(n, fronts.len())].planes[0]) {
        return Err(unknown());
    }
    while fronts.len() > 2 {
        // The plane between front n and the next one.
        let mut best: Option<(f64, usize, Vec3)> = None;
        for n in 0..fronts.len() {
            let two = [&fronts[n], &fronts[next(n, fronts.len())]];
            let Some(tip) = meeting(shapes, [two[0].planes[0], two[0].planes[1], two[1].planes[1]]) else { continue };
            let ways = two.map(|front| (tip - whole.corners[front.corner as usize], front.old));
            let behind = |old: Vec3, way: Vec3| old.dot(way) < -old.dot(old) - SAME * old.length();
            if ways.iter().any(|(way, old)| way.length() <= SAME || old.is_some_and(|old| behind(old, *way))) {
                continue;
            }
            let length = ways[0].0.length() + ways[1].0.length();
            if best.is_none_or(|(least, ..)| length < least) {
                best = Some((length, n, tip));
            }
        }
        let (_, n, tip) = best.ok_or_else(unknown)?;
        let corner = whole.corners.len() as u32;
        whole.corners.push(tip);
        let second = fronts.remove(next(n, fronts.len()));
        // Without the last one in front of it, the first one has moved.
        let n = n.min(fronts.len() - 1);
        let first = &mut fronts[n];
        let [one, two] = [edge(whole, first.corner, corner)?, edge(whole, second.corner, corner)?];
        let way = [second.out, vec![two, against(one)], std::mem::take(&mut first.back)].concat();
        ways[second.from] = Some((way, first.to));
        first.corner = corner;
        first.planes[1] = second.planes[1];
        first.old = None;
        first.out.push(one);
        first.to = second.to;
        first.back = [vec![against(two)], second.back].concat();
    }
    let [one, two] = &fronts[..] else { return Err(unknown()) };
    let last = edge(whole, one.corner, two.corner)?;
    ways[one.from] = Some(([&one.out[..], &[last], &two.back].concat(), two.to));
    ways[two.from] = Some(([&two.out[..], &[against(last)], &one.back].concat(), one.to));
    Ok(())
}

/// The point in which three planes meet.
fn meeting(shapes: &Shapes, grounds: [Ground; 3]) -> Option<Vec3> {
    let mut rows = [[0.0; 3]; 3];
    let mut right = [0.0; 3];
    for (n, ground) in grounds.iter().enumerate() {
        let Surface::Plane { frame } = &shapes.surfaces[ground.0 as usize] else { return None };
        rows[n] = [frame.z.x, frame.z.y, frame.z.z];
        right[n] = frame.z.dot(frame.origin);
    }
    solve(rows, right).map(|[x, y, z]| Vec3::new(x, y, z))
}

/// A new straight edge.
fn edge(whole: &mut exact::Body, start: u32, end: u32) -> Result<Side> {
    let curve = line(whole.corners[start as usize], whole.corners[end as usize]);
    let curve = curve.ok_or_else(|| Error::refused("a corner of the chosen faces needs no cap"))?;
    whole.edges.push(Edge { curve, start, end });
    Ok(Side { edge: whole.edges.len() as u32 - 1, forward: true })
}

fn against(side: Side) -> Side {
    Side { forward: !side.forward, ..side }
}

/// A border on the map of its surface.
struct Ring {
    sides: Vec<Side>,
    line: Vec<Vec2>,
    /// Above 0 when the cap lies inside of it.
    area: f64,
    around: bool,
}

/// The borders of one face, and whether it is turned over: its outside lies on the other side than expected.
type Sorted = (Vec<Vec<Side>>, bool);

/// The borders of one surface, sorted into faces.
fn sorted(surface: &Surface, flipped: bool, whole: &exact::Body, borders: Vec<Vec<Side>>) -> Result<Vec<Sorted>> {
    let ball = matches!(surface, Surface::Sphere { .. });
    // The border of a single cap on a ball, or on a closed spline surface, can go around either part of it.
    if borders.len() == 1 && (ball || matches!(surface, Surface::Spline(_))) {
        return Ok(vec![(borders, false)]);
    }
    let mut rings = Vec::with_capacity(borders.len());
    for sides in borders {
        rings.push(ring(surface, flipped, whole, sides)?);
    }
    if ball {
        // A cap that is larger than its border lets expect lies between all of them.
        let apart = rings.iter().all(|ring| ring.area > 0.0);
        let sides = rings.into_iter().map(|ring| ring.sides);
        return Ok(if apart {
            sides.map(|sides| (vec![sides], false)).collect()
        } else {
            vec![(sides.collect(), false)]
        });
    }
    let (around, rest): (Vec<Ring>, Vec<Ring>) = rings.into_iter().partition(|ring| ring.around);
    let (mut outer, mut holes): (Vec<Ring>, Vec<Ring>) = rest.into_iter().partition(|ring| ring.area > 0.0);
    outer.sort_by(|a, b| a.area.total_cmp(&b.area));
    // The largest first: what lies within belongs to it.
    holes.sort_by(|a, b| a.area.total_cmp(&b.area));
    let mut faces: Vec<Vec<Vec<Side>>> = outer.iter().map(|ring| vec![ring.sides.clone()]).collect();
    let band = match around.len() {
        0 => None,
        2 => {
            faces.push(around.into_iter().map(|ring| ring.sides).collect());
            Some(faces.len() - 1)
        }
        1 => return Err(Error::refused("the chosen faces enclose nothing")),
        _ => return Err(missing("a pattern of faces that end more than twice around one round face")),
    };
    let mut alone = Vec::new();
    for hole in holes {
        let within =
            outer.iter().position(|outer| outer.area > -hole.area && holds(surface, &outer.line, hole.line[0]));
        match within.or(band) {
            Some(face) => faces[face].push(hole.sides),
            None => alone.push(hole),
        }
    }
    // A border around nothing is that of a face turned over, and caps without holes that lie in it are its holes.
    let mut found = Vec::new();
    for ring in alone {
        let mut borders = vec![ring.sides];
        for (face, outer) in faces.iter_mut().zip(&outer) {
            if face.len() == 1 && holds(surface, &ring.line, outer.line[0]) {
                borders.append(face);
            }
        }
        found.push((borders, true));
    }
    found.extend(faces.into_iter().filter(|face| !face.is_empty()).map(|face| (face, false)));
    Ok(found)
}

fn periods(surface: &Surface) -> [f64; 2] {
    match surface {
        Surface::Plane { .. } | Surface::Sphere { .. } | Surface::Spline(_) => [0.0; 2],
        Surface::Cylinder { .. } | Surface::Cone { .. } => [TAU, 0.0],
        Surface::Torus { .. } => [TAU; 2],
    }
}

/// `x` moved by whole periods until it is near another place.
fn near(x: f64, other: f64, period: f64) -> f64 {
    if period > 0.0 { x - ((x - other) / period).round() * period } else { x }
}

fn ring(surface: &Surface, flipped: bool, whole: &exact::Body, sides: Vec<Side>) -> Result<Ring> {
    let mut points = Vec::new();
    for side in &sides {
        let edge = &whole.edges[side.edge as usize].curve;
        let edge = if side.forward { edge.clone() } else { edge.reversed() };
        // A long straight way around a cone or a cylinder does not exist, so facets step by less than half a turn.
        let stops = edge.facets(DISTANCE, &[])?;
        points.extend(stops[..stops.len() - 1].iter().map(|t| edge.curve.point(*t)));
    }
    let period = periods(surface);
    let place: Box<dyn Fn(Vec3) -> Vec2> = match surface {
        Surface::Sphere { frame, .. } => {
            // Seen from the middle of the border, through the point opposite to it.
            let sum = points.iter().fold(Vec3::ZERO, |sum, p| sum + (*p - frame.origin));
            let map = Frame::around(frame.origin, sum);
            let map = map.ok_or_else(|| missing("a pattern of faces that end on a great circle of a ball"))?;
            Box::new(move |p: Vec3| {
                let local = map.local(p);
                Vec2::new(local.x, local.y) * (1.0 / (local.length() + local.z))
            })
        }
        Surface::Spline(spline) if spline.is_closed_u() || spline.is_closed_v() => {
            return Err(missing("a pattern of faces that end several times on one closed spline surface"));
        }
        _ => Box::new(|p: Vec3| {
            let foot = surface.nearest(p);
            Vec2::new(foot.u, foot.v)
        }),
    };
    let mut line: Vec<Vec2> = Vec::with_capacity(points.len());
    for p in points {
        let mut at = place(p);
        if let Some(last) = line.last() {
            at = Vec2::new(near(at.x, last.x, period[0]), near(at.y, last.y, period[1]));
        }
        line.push(at);
    }
    let (first, last) = (line[0], line[line.len() - 1]);
    let end = Vec2::new(near(first.x, last.x, period[0]), near(first.y, last.y, period[1]));
    let around = (end - first).length() > PI;
    let twice: f64 = (0..line.len()).map(|i| (line[i] - first).cross(line[(i + 1) % line.len()] - first)).sum();
    Ok(Ring { sides, line, area: if flipped { -twice } else { twice }, around })
}

/// Does a point of the map lie inside a closed line?
fn holds(surface: &Surface, line: &[Vec2], p: Vec2) -> bool {
    let period = periods(surface);
    let middle = line.iter().fold(Vec2::new(0.0, 0.0), |sum, p| sum + *p) * (1.0 / line.len() as f64);
    let p = Vec2::new(near(p.x, middle.x, period[0]), near(p.y, middle.y, period[1]));
    let mut inside = false;
    for (i, a) in line.iter().enumerate() {
        let b = line[(i + 1) % line.len()];
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) {
            inside = !inside;
        }
    }
    inside
}
