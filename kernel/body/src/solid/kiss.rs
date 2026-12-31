// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curved faces of two bodies that touch in a point or along a circle, or nearly so.
//!
//! Around a place of touch the two surfaces are closer together than their facets are to them. Facets with corners in
//! different places then cross each other there: a wall gets pinholes where it is thin, and crumbs stay between the
//! bodies. So both faces get the same corners there, each exactly on its own surface, and the same edges between them:
//! then the facets are in the same order as the surfaces. Where the two touch along a circle or in a point, both get
//! corners in it, and where one goes into the other by less than its facets are wrong, also on the border of that.
//!
//! A large face gets corners also where a tiny one stands on it, which could otherwise hide behind one facet.
//!
//! Two surfaces that touch in a straight line are done in `beside`, those that are almost one in `ring`, a ball in a
//! plane in `cap`.

use super::bounds::{Bounds, Tree};
use super::crescent::crescent;
use super::faces::Faces;
use super::sheet::{Change, Sheet};
use super::walls::{Wall, margin};
use crate::Mesh;
use geom::{Frame, Surface};
use num::{Vec2, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

/// The least number of corners on a circle.
const LEAST: f64 = 24.0;
/// Faces that cross at a smaller angle than that with this cosine, 24 degrees, get the crossing as an edge. Where facets
/// are 0.002 mm beside their surface, they cross farther beside the true place the smaller the angle is.
const SHALLOW: f64 = 0.915;

/// Gives the faces that touch common facets. A body in `made` stands for the one in `bodies`.
pub fn kiss(bodies: &[&Mesh], made: &mut [Option<Mesh>], walls: &[Wall], pairs: &[[usize; 2]], tolerance: f64) {
    let wanted: Vec<[&Wall; 2]> =
        pairs.iter().map(|pair| pair.map(|i| &walls[i])).filter(|[a, b]| is_meant(a, b)).collect();
    // A face can touch several others, and what one of them brings has to go to the others as well. How often each body
    // has changed, and how often it had when a pair was done.
    let mut faces: Vec<Option<Faces>> = bodies.iter().map(|_| None).collect();
    let mut changes = vec![0; bodies.len()];
    let mut seen = vec![None; wanted.len()];
    let middle = |wall: &Wall| match wall.surface {
        Surface::Sphere { frame, .. } => Some(Bounds::of(&[frame.origin]).grown(4.0 * tolerance)),
        _ => None,
    };
    let balls = (0..).zip(walls).filter_map(|(i, wall)| middle(wall).map(|place| (i, place)));
    let balls = Tree::new(balls.collect());
    for _ in 0..3 {
        for (&[a, b], seen) in wanted.iter().zip(&mut seen) {
            if *seen == Some([changes[a.body], changes[b.body]]) {
                continue;
            }
            let both = [a, b].map(|wall| made[wall.body].as_ref().unwrap_or(bodies[wall.body]));
            for (wall, mesh) in [a, b].into_iter().zip(both) {
                faces[wall.body].get_or_insert_with(|| Faces::new(mesh));
            }
            let (Some(one), Some(two)) = (&faces[a.body], &faces[b.body]) else { continue };
            let joint = |crossing: Vec3| {
                let mut found = Vec::new();
                balls.find(&Bounds::of(&[crossing]), &mut found);
                if found.is_empty() {
                    Joint::Bare
                } else if found.iter().all(|&i| [a.body, b.body].contains(&walls[i as usize].body)) {
                    Joint::Ball
                } else {
                    Joint::Loose
                }
            };
            let found = touch(both, [one, two], [a, b], joint, tolerance);
            for (wall, change) in [a, b].into_iter().zip(found) {
                if let Some(change) = change {
                    change.apply(made[wall.body].get_or_insert_with(|| bodies[wall.body].clone()));
                    changes[wall.body] += 1;
                    faces[wall.body] = None;
                }
            }
            *seen = Some([changes[a.body], changes[b.body]]);
        }
    }
}

fn is_meant(a: &Wall, b: &Wall) -> bool {
    // Facets that are coarser than the kernel makes them are a shape of their own.
    if a.reach.max(b.reach) > 1.5 * geom::DISTANCE {
        return false;
    }
    let is_known = |surface: &Surface| match surface {
        // A tube that reaches its own axis has points without a normal.
        Surface::Torus { major, minor, .. } => major > minor,
        Surface::Spline(_) => false,
        _ => true,
    };
    let is_flat = |wall: &Wall| matches!(wall.surface, Surface::Plane { .. });
    is_known(a.surface) && is_known(b.surface) && !(is_flat(a) && is_flat(b))
}

/// What lies in the crossing of two rods of one size.
#[derive(Clone, Copy, PartialEq)]
enum Joint {
    /// No ball. Two roundings that meet are such rods, and their own borders have all the corners that they need.
    Bare,
    /// A ball that belongs to one of the two bodies: the joint of a bent wire.
    Ball,
    /// A ball of a third body. It would have to get everything that the rods get, and does not always.
    Loose,
}

/// What becomes of the two faces. `joint` tells what lies in the crossing of two rods.
fn touch(
    meshes: [&Mesh; 2],
    faces: [&Faces; 2],
    walls: [&Wall; 2],
    joint: impl Fn(Vec3) -> Joint,
    tolerance: f64,
) -> [Option<Change>; 2] {
    let [a, b] = walls;
    let margin = margin(a, b, tolerance);
    let is_flat = |wall: &Wall| matches!(wall.surface, Surface::Plane { .. });
    let is_straight = |wall: &Wall| matches!(wall.surface, Surface::Cylinder { .. } | Surface::Cone { .. });
    let is_plane = is_flat(b);
    let is_tiny = walls.map(|wall| (wall.bounds.high - wall.bounds.low).length() <= 4.0 * margin);
    if is_tiny != [true; 2] && is_tiny != [false; 2] {
        return tread(meshes, faces, walls, usize::from(is_tiny[0]), margin, tolerance);
    }
    // The other modules do what is not left here.
    let (mut circles, mut has_middle) = if is_straight(a) && (is_plane || is_straight(b)) {
        (Vec::new(), false)
    } else {
        // An edge that runs along the other surface gives that the same edge, however steep they cross.
        let is_edge = |frame: &Frame, r: f64| {
            let on = |p: Vec3| {
                let p = frame.local(p);
                p.z.abs() <= 2.0 * tolerance && (p.x.hypot(p.y) - r).abs() <= 2.0 * tolerance
            };
            walls.iter().any(|wall| wall.sides().any(|side| side.into_iter().all(on)))
        };
        circles(a.surface, b.surface, margin, tolerance, is_edge)
    };
    if circles.is_empty() && !is_plane {
        circles.extend(dent(a.surface, b.surface, &joint, margin, tolerance));
        // With the ellipses of two rods there are more
        has_middle = circles.len() <= 2;
    }
    if circles.is_empty() {
        let find = |i: usize| {
            let (own, other) = (walls[i], walls[1 - i]);
            let place = other.bounds.grown(margin);
            let corners = || {
                let corners = faces[i].corners(meshes[i], own.number).into_iter();
                corners.map(|corner| meshes[i].points[corner as usize]).filter(|p| place.holds(*p)).collect()
            };
            band([own.surface, other.surface], corners, margin, tolerance)
        };
        circles = find(0).or_else(|| find(1)).unwrap_or_default();
        has_middle = true;
    }
    // Two rods and the ball between them meet in two points, which lie on the borders of all three faces
    let is_ball = |wall: &Wall| matches!(wall.surface, Surface::Sphere { .. });
    let is_joint = is_ball(a) || is_ball(b) || {
        let touch = [circles.first(), circles.get(1)];
        matches!(touch, [Some(Circle::Line(p)), Some(Circle::Line(q))]
            if p.len() == 1 && q.len() == 1 && joint((p[0] + q[0]) * 0.5) != Joint::Bare)
    };
    let own = [0, 1].map(|i| {
        // The rods have to agree about the corners around these points, too
        if is_plane || is_straight(a) && is_straight(b) && !is_joint {
            return Vec::new();
        }
        near(meshes[i], faces[i], walls[i], walls[1 - i], margin, tolerance)
    });
    if circles.is_empty() && own.iter().all(Vec::is_empty) {
        return [None, None];
    }
    if circles.is_empty() && are_same(meshes, faces, walls, &own) {
        return [None, None];
    }
    let sheets = [0, 1].map(|i| Sheet::new(meshes[i], faces[i], walls[i], tolerance));
    let [Some(mut one), Some(mut two)] = sheets else { return [None, None] };
    // From here on the corners have the numbers of the two sheets.
    let own = [(&own[0], &one), (&own[1], &two)]
        .map(|(own, sheet)| own.iter().filter_map(|&corner| sheet.number_of(corner)).collect::<Vec<u32>>());
    // The corner of the second face for one of the first.
    let mut same: BTreeMap<u32, u32> = BTreeMap::new();
    // The corners of the first circle, where the faces are deepest in each other.
    let mut deepest: Vec<(Vec3, [u32; 2])> = Vec::new();
    for (at, circle) in circles.iter().enumerate() {
        let points = circle.points(&one, &two, tolerance);
        let mut last: Vec<Option<[u32; 2]>> = Vec::new();
        for &(p, is_end) in &points {
            let [p, q] = [&one, &two].map(|sheet| if is_end { p } else { sheet.foot(p, tolerance) });
            let add = |sheet: &mut Sheet, p| {
                let inside = if is_end { None } else { sheet.add(p) };
                if is_end || is_joint { inside.or_else(|| sheet.add_also_at_the_end(p)) } else { inside }
            };
            let corners = [add(&mut one, p), if is_plane { None } else { add(&mut two, q) }];
            last.push(match corners {
                [Some(i), Some(j)] => {
                    same.insert(i, j);
                    Some([i, j])
                }
                [Some(i), None] if is_plane => Some([i, i]),
                _ => None,
            });
        }
        let edges = match circle {
            Circle::Open(points) => points.len() - 1,
            _ if points.len() > 2 => points.len(),
            _ => 0,
        };
        for k in 0..edges {
            if let (Some(from), Some(to)) = (last[k], last[(k + 1) % points.len()])
                && one.force(from[0], to[0])
                && !is_plane
            {
                two.force(from[1], to[1]);
            }
        }
        let corners = points.iter().zip(&last).filter_map(|((p, _), corners)| Some((*p, (*corners)?)));
        if at == 0 {
            deepest = corners.collect();
        } else if points.len() > 2 && has_middle {
            // Edges from the border to the deepest place. Without them a triangle can lie between three points of the
            // border, the same one in both faces, and what is between the faces there is lost.
            for (p, border) in corners {
                let far = |place: &(Vec3, [u32; 2])| (place.0 - p).length();
                if let Some((_, inner)) = deepest.iter().min_by(|a, b| far(a).total_cmp(&far(b)))
                    && one.force(border[0], inner[0])
                    && !is_plane
                {
                    two.force(border[1], inner[1]);
                }
            }
        }
    }
    for i in &own[0] {
        if !same.contains_key(i) {
            let p = two.foot(one.mesh.points[*i as usize], tolerance);
            if let Some(j) = two.add(p) {
                same.insert(*i, j);
            }
        }
    }
    let known: Vec<u32> = {
        let mut known: Vec<u32> = same.values().copied().collect();
        known.sort_unstable();
        known
    };
    for j in &own[1] {
        if known.binary_search(j).is_err() {
            let p = one.foot(two.mesh.points[*j as usize], tolerance);
            if let Some(i) = one.add(p) {
                same.entry(i).or_insert(*j);
            }
        }
    }
    if !is_plane {
        give_edges(&mut one, &mut two, &same);
    }
    [one.change(), two.change()]
}

/// Gives both faces the same edges between the corners that both have.
///
/// First the second face gets those of the first one. An edge of the first face can also run to a corner that the second
/// one does not have, because it ends before, and cross an edge of the second face on the way. So the first face then
/// gets what it still lacks of the second one, or the facets of one would lie folded over those of the other there.
fn give_edges(one: &mut Sheet, two: &mut Sheet, same: &BTreeMap<u32, u32>) {
    let back: BTreeMap<u32, u32> = same.iter().map(|(&i, &j)| (j, i)).collect();
    let known = |(from, to): (u32, u32), other: &BTreeMap<u32, u32>| {
        let (i, j) = (*other.get(&from)?, *other.get(&to)?);
        (i != j).then_some((i, j))
    };
    // What the first face gets can change other edges of it, and the second one has to follow.
    for _ in 0..3 {
        for (i, j) in one.edges().into_iter().filter_map(|edge| known(edge, same)) {
            two.force(i, j);
        }
        let missing = two.edges().into_iter().filter_map(|edge| known(edge, &back));
        let missing: Vec<(u32, u32)> = missing.filter(|&(i, j)| !one.has_edge(i, j)).collect();
        // All of them get their turn, also after the first that could be made.
        if missing.into_iter().filter(|&(i, j)| one.force(i, j)).count() == 0 {
            break;
        }
    }
}

/// Have two faces the same triangles where they are close to each other?
fn are_same(meshes: [&Mesh; 2], faces: [&Faces; 2], walls: [&Wall; 2], near: &[Vec<u32>; 2]) -> bool {
    if near[0].len() != near[1].len() {
        return false;
    }
    let [one, two] = [0, 1].map(|i| {
        let place = |&corner: &u32| meshes[i].points[corner as usize];
        let mut found: Vec<[[u64; 3]; 3]> = Vec::new();
        for t in faces[i].triangles(walls[i].number).iter().map(|&t| &meshes[i].triangles[t as usize]) {
            if t.iter().all(|corner| near[i].binary_search(corner).is_ok()) {
                let mut corners = [&t[0], &t[1], &t[2]].map(place).map(|p| [p.x, p.y, p.z].map(f64::to_bits));
                corners.sort_unstable();
                found.push(corners);
            }
        }
        found.sort_unstable();
        found
    });
    !one.is_empty() && one == two
}

/// Gives a large curved face, the one with the number `large`, corners where a face touches it that is hardly larger than
/// its facets are wrong.
fn tread(
    meshes: [&Mesh; 2],
    faces: [&Faces; 2],
    walls: [&Wall; 2],
    large: usize,
    margin: f64,
    tolerance: f64,
) -> [Option<Change>; 2] {
    let ((mesh, own), small) = ((meshes[1 - large], faces[1 - large]), walls[1 - large]);
    let (whole, faces, at) = (meshes[large], faces[large], large);
    let large = walls[large];
    if matches!(large.surface, Surface::Plane { .. }) {
        return [None, None];
    }
    let corners = own.corners(mesh, small.number);
    let near = |&corner: &u32| {
        let p = mesh.points[corner as usize];
        let foot = large.surface.nearest(p);
        if foot.distance.abs() <= 2.0 * margin { Some(p) } else { None }
    };
    // A few are enough: the facets only have to come to the surface there.
    let step = corners.len().div_ceil(40).max(1);
    let points: Vec<Vec3> = corners.iter().step_by(step).filter_map(near).collect();
    if points.is_empty() {
        return [None, None];
    }
    let Some(mut sheet) = Sheet::new(whole, faces, large, tolerance) else { return [None, None] };
    for p in points {
        let foot = sheet.foot(p, 0.0);
        sheet.add(foot);
    }
    let change = sheet.change();
    if at == 0 { [change, None] } else { [None, change] }
}

/// The corners of a wall that are close to another one and look the same way as it, or the opposite way.
fn near(mesh: &Mesh, faces: &Faces, own: &Wall, other: &Wall, margin: f64, tolerance: f64) -> Vec<u32> {
    let place = other.bounds.grown(margin);
    let mut found = Vec::new();
    if !place.meets(&own.bounds) {
        return found;
    }
    for &t in faces.triangles(own.number) {
        let t = mesh.triangles[t as usize];
        found.extend(t.into_iter().filter(|&corner| place.holds(mesh.points[corner as usize])));
    }
    found.sort_unstable();
    found.dedup();
    found.retain(|&corner| {
        let p = mesh.points[corner as usize];
        let foot = other.surface.nearest(p);
        if foot.distance.abs() > margin {
            return false;
        }
        let home = own.surface.nearest(p);
        // A corner within an edge or a facet is not on the surface. The other face gets that edge, not the corner.
        if home.distance.abs() > 2.0 * tolerance {
            return false;
        }
        let (Some(m), Some(n)) = (own.surface.normal(home.u, home.v), other.surface.normal(foot.u, foot.v)) else {
            return false;
        };
        // So much two surfaces turn against each other from where they touch to where they are out of reach.
        let radius = roundness(own.surface, p).min(roundness(other.surface, p));
        m.cross(n).length() <= 2.0 * (2.0 * margin / radius).sqrt()
    });
    found
}

/// The smallest radius of a surface near a point.
pub fn roundness(surface: &Surface, p: Vec3) -> f64 {
    match surface {
        Surface::Sphere { radius, .. } | Surface::Cylinder { radius, .. } => *radius,
        Surface::Cone { frame, half_angle, .. } => {
            let p = frame.local(p);
            p.x.hypot(p.y) / half_angle.cos()
        }
        Surface::Torus { major, minor, .. } => minor.min(major - minor),
        Surface::Plane { .. } | Surface::Spline(_) => f64::INFINITY,
    }
}

/// The angle between two corners on a circle whose edges are as far beside it as facets may be.
fn round_step(radius: f64) -> f64 {
    (2.0 * (1.0 - (geom::DISTANCE / radius).min(1.0)).acos()).min(TAU / LEAST)
}

/// A circle around the common axis of two surfaces, or a point on the axis; or any line on both surfaces.
enum Circle {
    Round { frame: Frame, radius: f64 },
    Line(Vec<Vec3>),
    Open(Vec<Vec3>),
}

impl Circle {
    /// Its points: the corners that the faces have on it, and enough between them. And whether a point is a corner of a
    /// border that runs along the circle: no other place will do for that, even if it is not quite on the surface.
    fn points(&self, a: &Sheet, b: &Sheet, tolerance: f64) -> Vec<(Vec3, bool)> {
        let (frame, r) = match self {
            Circle::Round { frame, radius } => (frame, *radius),
            Circle::Line(points) | Circle::Open(points) => return points.iter().map(|&p| (p, false)).collect(),
        };
        if r <= 10.0 * tolerance {
            return vec![(frame.origin, false)];
        }
        let step = round_step(r);
        let angle = |p: Vec3| {
            let local = frame.local(p);
            local.y.atan2(local.x)
        };
        let is_on = |p: Vec3, reach: f64| {
            let local = frame.local(p);
            local.z.abs() <= reach && (local.x.hypot(local.y) - r).abs() <= reach
        };
        // The parts of the circle along which a face ends: from which angle, how far, and the two corners.
        let mut ends: Vec<(f64, f64, [Vec3; 2])> = Vec::new();
        for (from, to) in a.ends().chain(b.ends()) {
            if is_on(from, 1.5 * geom::DISTANCE) && is_on(to, 1.5 * geom::DISTANCE) {
                let (start, end) = (angle(from), angle(to));
                let turn = (end - start + PI).rem_euclid(TAU) - PI;
                // Not the short sides of a narrow face, which run across.
                if turn.abs() * r > 0.9 * (to - from).length() {
                    ends.push(if turn > 0.0 { (start, turn, [from, to]) } else { (end, -turn, [to, from]) });
                }
            }
        }
        let same = 4.0 * tolerance / r;
        let is_covered = |at: f64| {
            ends.iter().any(|(from, turn, _)| {
                let on = (at - from).rem_euclid(TAU);
                on > same && on < turn - same
            })
        };
        let mut found: Vec<(f64, Vec3, bool)> =
            ends.iter().flat_map(|(_, _, pair)| pair.map(|p| (angle(p), p, true))).collect();
        let bounds = Bounds::of(&[frame.origin]).grown(r + tolerance);
        for p in a.corners().chain(b.corners()).filter(|p| bounds.holds(*p) && is_on(*p, 2.0 * tolerance)) {
            if !is_covered(angle(p)) {
                found.push((angle(p), p, false));
            }
        }
        // Corners that are different ones in a face stay so, however near they are.
        found.sort_by(|one, two| one.0.total_cmp(&two.0).then(two.2.cmp(&one.2)));
        found.dedup_by(|next, kept| {
            let is_same = next.0 - kept.0 < same;
            if is_same && next.2 && !kept.2 {
                *kept = *next;
            }
            is_same
        });
        while found.len() > 1 && found[found.len() - 1].0 - found[0].0 > TAU - same {
            found.pop();
        }
        if found.is_empty() {
            found.push((-PI, frame.point(Vec3::new(-r, 0.0, 0.0)), false));
        }
        let mut points = Vec::new();
        for (i, &(from, place, is_end)) in found.iter().enumerate() {
            points.push((place, is_end));
            let to = found.get(i + 1).map_or(found[0].0 + TAU, |next| next.0);
            let count = ((to - from) / step - 1e-6).ceil().max(1.0);
            if is_covered((from + to) / 2.0) {
                continue;
            }
            for k in 1..count as usize {
                let (sine, cosine) = (from + (to - from) * k as f64 / count).sin_cos();
                points.push((frame.point(Vec3::new(r * cosine, r * sine, 0.0)), false));
            }
        }
        points
    }
}

/// What a surface looks like in a plane through its axis: distance from the axis, and height.
enum Outline {
    Line { on: Vec2, way: Vec2 },
    Arc { middle: Vec2, radius: f64 },
}

/// Seen along the axis z of `frame`; `None` if the surface does not turn around it.
fn outline(surface: &Surface, frame: &Frame, size: f64, tolerance: f64) -> Option<Outline> {
    let on_axis = |p: Vec3| {
        let p = frame.local(p);
        if p.x.hypot(p.y) <= tolerance { Some(p.z) } else { None }
    };
    let along = |other: &Frame| {
        let is_along = frame.z.cross(other.z).length() * size <= tolerance;
        if is_along { Some(frame.z.dot(other.z).signum()) } else { None }
    };
    match surface {
        Surface::Sphere { frame: own, radius } => {
            Some(Outline::Arc { middle: Vec2::new(0.0, on_axis(own.origin)?), radius: *radius })
        }
        Surface::Torus { frame: own, major, minor } => {
            along(own)?;
            Some(Outline::Arc { middle: Vec2::new(*major, on_axis(own.origin)?), radius: *minor })
        }
        Surface::Plane { frame: own } => {
            along(own)?;
            let height = own.z.dot(own.origin - frame.origin) / own.z.dot(frame.z);
            Some(Outline::Line { on: Vec2::new(0.0, height), way: Vec2::new(1.0, 0.0) })
        }
        Surface::Cylinder { frame: own, radius } => {
            along(own)?;
            on_axis(own.origin)?;
            Some(Outline::Line { on: Vec2::new(*radius, 0.0), way: Vec2::new(0.0, 1.0) })
        }
        Surface::Cone { frame: own, radius, half_angle } => {
            let sign = along(own)?;
            let way = Vec2::new(half_angle.sin() * sign, half_angle.cos());
            Some(Outline::Line { on: Vec2::new(*radius, on_axis(own.origin)?), way })
        }
        Surface::Spline(_) => None,
    }
}

/// The circles in which two surfaces with a common axis touch, or cross at a small angle: the place where they are
/// deepest, unless that is out of reach, and the borders. Of those in which they cross at another angle the ones for
/// which `is_edge` says that one of the faces has an edge there. And whether the first one is the deepest place.
fn circles(
    a: &Surface,
    b: &Surface,
    margin: f64,
    tolerance: f64,
    is_edge: impl Fn(&Frame, f64) -> bool,
) -> (Vec<Circle>, bool) {
    let nothing = (Vec::new(), false);
    let (one, two) = (axis(a), axis(b));
    let frame = match (one, two) {
        (Some(frame), None) | (None, Some(frame)) => match (a, b) {
            (Surface::Sphere { frame: ball, .. }, Surface::Plane { .. })
            | (Surface::Plane { .. }, Surface::Sphere { frame: ball, .. }) => Frame::around(ball.origin, frame.z),
            _ => Some(frame),
        },
        // A plane stands across every axis that it is given.
        (Some(frame), Some(other)) => Some(if matches!(a, Surface::Plane { .. }) { other } else { frame }),
        (None, None) => match (a, b) {
            (Surface::Sphere { frame: one, .. }, Surface::Sphere { frame: two, .. }) => {
                let way = two.origin - one.origin;
                if way.length() > 10.0 * tolerance { Frame::around(one.origin, way) } else { None }
            }
            _ => None,
        },
    };
    let Some(frame) = frame else { return nothing };
    let size = (extent(a) + extent(b)).max(1.0);
    let (Some(one), Some(two)) = (outline(a, &frame, size, tolerance), outline(b, &frame, size, tolerance)) else {
        return nothing;
    };
    // How deep they are in each other, where they are deepest, the two borders, and the cosine of the angle there.
    let (deep, at, borders, turn) = match (one, two) {
        (Outline::Arc { middle, radius }, Outline::Line { on, way })
        | (Outline::Line { on, way }, Outline::Arc { middle, radius }) => {
            let foot = on + way * (middle - on).dot(way);
            let away = (middle - foot).length();
            let wide = way * (radius * radius - away * away).max(0.0).sqrt();
            (radius - away, foot, [foot + wide, foot - wide], away / radius)
        }
        (Outline::Arc { middle: m, radius: r }, Outline::Arc { middle: n, radius: s }) => {
            let away = (n - m).length();
            let Some(way) = (n - m).unit() else { return nothing };
            let (outer, inner) = (r + s - away, away - (r - s).abs());
            let to = (away * away + r * r - s * s) / (2.0 * away);
            let is_outside = outer.abs() < inner.abs();
            let at = if is_outside || r > s { r } else { -r };
            let side = Vec2::new(-way.y, way.x) * (r * r - to * to).max(0.0).sqrt();
            let middle = m + way * to;
            let turn = (away * away - r * r - s * s).abs() / (2.0 * r * s);
            (if is_outside { outer } else { inner }, m + way * at, [middle + side, middle - side], turn)
        }
        _ => return nothing,
    };
    if deep < -2.0 * tolerance {
        return nothing;
    }
    let is_steep = deep > margin && turn < SHALLOW;
    let mut places = if deep > margin { Vec::new() } else { vec![at] };
    if deep > 4.0 * tolerance {
        places.extend(borders);
    }
    let circle = |place: Vec2| -> Option<Circle> {
        let origin = frame.point(Vec3::new(0.0, 0.0, place.y));
        let own = Frame::new(origin, frame.z, frame.x)?;
        let is_none =
            place.x < -10.0 * tolerance || is_steep && !(place.x > 10.0 * tolerance && is_edge(&own, place.x));
        if is_none { None } else { Some(Circle::Round { frame: own, radius: place.x }) }
    };
    (places.into_iter().filter_map(circle).collect(), deep <= margin)
}

/// The lines of a thin crescent or band between two surfaces with almost the same axis.
fn band(
    surfaces: [&Surface; 2],
    corners: impl FnOnce() -> Vec<Vec3>,
    margin: f64,
    tolerance: f64,
) -> Option<Vec<Circle>> {
    let found = crescent(surfaces, corners, 4.0 * tolerance, margin)?;
    let deepest = if found.is_band { Circle::Line(found.deepest) } else { Circle::Open(found.deepest) };
    Some([deepest].into_iter().chain(found.borders.into_iter().map(Circle::Line)).collect())
}

/// Where two surfaces without a common axis go into each other by less than `margin`: the deepest place, and the closed
/// line around it in which they cross. A ball is known for that, and two rods across each other.
fn dent(a: &Surface, b: &Surface, joint: impl Fn(Vec3) -> Joint, margin: f64, tolerance: f64) -> Vec<Circle> {
    let deepest = |ball: &Surface, other: &Surface| -> Option<Vec3> {
        let Surface::Sphere { frame, radius } = ball else { return None };
        let foot = other.nearest(frame.origin);
        let way = (other.point(foot.u, foot.v) - frame.origin).unit()?;
        Some(frame.origin + way * *radius)
    };
    if let (Surface::Cylinder { frame: one, radius: r }, Surface::Cylinder { frame: two, radius: s }) = (a, b) {
        // Rods of the same size through each other: they touch at two places above the crossing of their axes.
        let across = one.z.cross(two.z);
        let way = two.origin - one.origin;
        if let Some(up) = across.unit()
            && across.length() > 0.05
            && way.dot(up).abs() + (r - s).abs() <= 4.0 * tolerance
        {
            let on = one.origin + one.z * (way.cross(two.z).dot(across) / across.dot(across));
            let mut found = Vec::from([*r, -r].map(|height| Circle::Line(vec![on + up * height])));
            // At a small angle also the two ellipses in which they cross. They lie in the planes between the axes.
            let same_way = if one.z.dot(two.z) < 0.0 { -two.z } else { two.z };
            if let [Some(along), Some(aside)] = [one.z + same_way, one.z - same_way].map(|way| way.unit())
                && one.z.dot(same_way) > SHALLOW
                && joint(on) == Joint::Ball
            {
                let count = 2 * (PI / round_step(*r)).ceil() as usize;
                for (way, slope) in [(aside, one.z.dot(along)), (along, one.z.dot(aside).abs())] {
                    let place = |(sine, cosine): (f64, f64)| on + up * (r * cosine) + way * (r / slope * sine);
                    found.push(Circle::Line(
                        (0..count).map(|i| place((TAU * i as f64 / count as f64).sin_cos())).collect(),
                    ));
                }
            }
            return found;
        }
    }
    let place = match (a, b) {
        (Surface::Cylinder { frame: one, radius }, Surface::Cylinder { frame: two, .. }) => {
            let across = one.z.cross(two.z);
            let way = two.origin - one.origin;
            // The place on the first axis that is nearest to the second one.
            let along = way.cross(two.z).dot(across) / across.dot(across);
            let on = one.origin + one.z * along;
            let to = across * (way.dot(across) / across.dot(across));
            if across.length() < 0.05 { None } else { to.unit().map(|to| on + to * *radius) }
        }
        _ => deepest(a, b).or_else(|| deepest(b, a)),
    };
    let find = || -> Option<Vec<Circle>> {
        let place = place?;
        let foot = |surface: &Surface, p: Vec3| {
            let foot = surface.nearest(p);
            surface.point(foot.u, foot.v)
        };
        // Each surface at the same place, and from there on the first one: how far it is from the second.
        let (on_a, on_b) = (foot(a, place), foot(b, place));
        if (on_a - on_b).length() > margin {
            return None;
        }
        let normal = {
            let foot = a.nearest(on_a);
            a.normal(foot.u, foot.v)?
        };
        let apart = |p: Vec3| b.nearest(foot(a, p)).distance;
        let deep = apart(on_a);
        let widest = 4.0 * (2.0 * margin * roundness(a, place).min(roundness(b, place))).sqrt();
        let frame = Frame::around(on_a, normal)?;
        if deep.abs() <= 4.0 * tolerance {
            return Some(vec![Circle::Line(vec![(on_a + on_b) / 2.0])]);
        }
        let mut line = Vec::new();
        for i in 0..LEAST as usize {
            let (sine, cosine) = (TAU * i as f64 / LEAST).sin_cos();
            let way = frame.x * cosine + frame.y * sine;
            let mut far = (deep.abs() * 1e-2).max(tolerance);
            while apart(on_a + way * far) * deep > 0.0 {
                far *= 1.5;
                if far > widest {
                    // They only come close to each other here, or they cross in an open line.
                    return None;
                }
            }
            let mut near = 0.0;
            for _ in 0..60 {
                let middle = (near + far) / 2.0;
                if apart(on_a + way * middle) * deep > 0.0 { near = middle } else { far = middle }
            }
            line.push(foot(a, on_a + way * far));
        }
        Some(vec![Circle::Line(vec![on_a]), Circle::Line(line)])
    };
    find().unwrap_or_default()
}

/// The axis of a surface that has one of its own.
fn axis(surface: &Surface) -> Option<Frame> {
    match surface {
        Surface::Sphere { .. } | Surface::Spline(_) => None,
        Surface::Plane { frame }
        | Surface::Cylinder { frame, .. }
        | Surface::Cone { frame, .. }
        | Surface::Torus { frame, .. } => Some(*frame),
    }
}

fn extent(surface: &Surface) -> f64 {
    match surface {
        Surface::Sphere { radius, .. } => *radius,
        Surface::Torus { major, minor, .. } => major + minor,
        _ => 0.0,
    }
}
