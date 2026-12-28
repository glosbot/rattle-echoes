// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The way from two places on the facets to the nearest places on the exact things.

use super::apart::Thing;
use super::facet::FAR;
use super::patch::{MEET, Patch};
use super::within::Beside;
use super::{SAME, Tree};
use geom::Segment;
use num::{Error, Matrix, Result, Vec3, solve};

/// Each round looks which faces meet at the two places and goes down from there. A second one goes on where the first
/// one has reached the border of a face.
const ROUNDS: usize = 4;
/// Far more than it takes wherever Newton's method finds the way.
const STEPS: usize = 100;
/// A step that brings the two nearer by less than this, in mm, was the last one.
const LITTLE: f64 = 1e-11;
/// Two things that touch, or run side by side, are as near a little farther on. This much of its own size on each
/// equation makes Newton's method stay where it is then.
const HOLD: f64 = 1e-9;

/// One of two things, and where it stands.
pub(super) struct Side<'a> {
    thing: &'a Thing<'a>,
    /// From its coordinates to those in which the distance is measured, and back.
    place: Matrix,
    back: Matrix,
}

/// What is looked at of a thing: all of it, or of a body the faces around one place.
struct Part<'a> {
    side: &'a Side<'a>,
    patches: Vec<Patch<'a>>,
}

#[derive(Clone, Copy)]
struct Spot<'a> {
    /// In the coordinates in which the distance is measured.
    point: Vec3,
    way: Way<'a>,
}

/// How a spot can move, and its parameters.
#[derive(Clone, Copy)]
enum Way<'a> {
    Fixed,
    Axis(f64),
    Edge(&'a Segment, f64),
    /// The number of the patch, and an edge of it. The place is the one on the surface: a stored edge may lie up to
    /// 0.005 mm beside it.
    Border(usize, &'a Segment, f64),
    /// The number of the patch, u and v.
    Face(usize, f64, f64),
}

/// How a spot moves when its parameters grow: the first derivatives, and the second ones. Zero without a parameter.
#[derive(Clone, Copy)]
struct Moves {
    first: [Vec3; 2],
    second: [[Vec3; 2]; 2],
}

/// The nearest places on the exact things, from two places on their facets or in a solid less than `FAR` below them.
/// Both are the same one when a solid contains the other place.
pub(super) fn approach(sides: &[Side; 2], from: [Vec3; 2]) -> Result<[Vec3; 2]> {
    let mut points = from;
    let mut least = f64::INFINITY;
    for _ in 0..ROUNDS {
        let parts = [sides[0].part(points[0], FAR)?, sides[1].part(points[1], FAR)?];
        points = descend(&parts, points)?;
        let distance = (points[0] - points[1]).length();
        if distance <= FAR && (parts[0].covers(points[0], points[1]) || parts[1].covers(points[1], points[0])) {
            return Ok([points[0]; 2]);
        }
        if distance <= SAME || distance > least - LITTLE {
            break;
        }
        least = distance;
    }
    Ok(points)
}

/// Goes from two places to where no small step brings them nearer to each other.
fn descend<'a>(parts: &[Part<'a>; 2], from: [Vec3; 2]) -> Result<[Vec3; 2]> {
    let start = |i: usize| {
        let spot = parts[i].nearest(from[i]).filter(|spot| (spot.point - from[i]).length() <= 2.0 * FAR);
        spot.ok_or_else(|| Error::limit("the facets lie too far from their surface to measure a distance"))
    };
    let mut spots = [start(0)?, start(1)?];
    for _ in 0..STEPS {
        let before = apart(&spots);
        // Going to and fro never misses the way, but takes tiny steps where the two almost touch. There Newton's
        // method is fast.
        spots = nearer(parts[0].nearest(spots[1].point).map(|one| [one, spots[1]]), spots);
        spots = nearer(parts[1].nearest(spots[0].point).map(|two| [spots[0], two]), spots);
        spots = nearer(newton(parts, &spots), spots);
        if before - apart(&spots) <= LITTLE {
            break;
        }
    }
    Ok(spots.map(|spot| spot.point))
}

fn apart(spots: &[Spot; 2]) -> f64 {
    (spots[0].point - spots[1].point).length()
}

/// The next two spots, if they are nearer to each other than the ones before.
fn nearer<'a>(next: Option<[Spot<'a>; 2]>, before: [Spot<'a>; 2]) -> [Spot<'a>; 2] {
    next.filter(|next| apart(next) < apart(&before)).unwrap_or(before)
}

/// One step to where the square of the distance does not change with any of the parameters, up to four.
fn newton<'a>(parts: &[Part<'a>; 2], spots: &[Spot<'a>; 2]) -> Option<[Spot<'a>; 2]> {
    let between = spots[0].point - spots[1].point;
    let moves = [parts[0].moves(&spots[0]), parts[1].moves(&spots[1])];
    // The first two parameters are those of the first spot. The second one moves the other end.
    let sign = |i: usize| if i < 2 { 1.0 } else { -1.0 };
    let first = |i: usize| moves[i / 2].first[i % 2] * sign(i);
    let mut matrix = [[0.0; 4]; 4];
    let mut right = [0.0; 4];
    for i in 0..4 {
        right[i] = -between.dot(first(i));
        for j in 0..4 {
            matrix[i][j] = first(i).dot(first(j));
            if i / 2 == j / 2 {
                matrix[i][j] += between.dot(moves[i / 2].second[i % 2][j % 2]) * sign(i);
            }
        }
        let own = first(i).dot(first(i));
        matrix[i][i] += if own > 0.0 { HOLD * own } else { 1.0 };
    }
    let by = solve(matrix, right)?;
    Some([parts[0].moved(&spots[0], [by[0], by[1]])?, parts[1].moved(&spots[1], [by[2], by[3]])?])
}

impl<'a> Side<'a> {
    pub fn new(thing: &'a Thing<'a>, place: Matrix, back: Matrix) -> Side<'a> {
        Side { thing, place, back }
    }

    /// Whether a point lies in a solid, more than `FAR` away from its facets.
    pub fn is_deep(&self, p: Vec3) -> bool {
        self.solid().is_some_and(|tree| tree.nearest(self.back.point(p)).distance > FAR)
    }

    fn solid(&self) -> Option<&'a Tree> {
        match self.thing {
            Thing::Body { tree, .. } if tree.closed => Some(tree),
            _ => None,
        }
    }

    /// What of the exact surface is nearest to a point that is at most `reach` away from the facets.
    pub fn beside(&'a self, p: Vec3, reach: f64) -> Result<Beside> {
        let part = self.part(p, reach)?;
        let own = self.back.point(p);
        let mut nearest = Vec::new();
        for (number, patch) in part.patches.iter().enumerate() {
            let spots = part.ways(number, own).into_iter().map(|way| part.spot(way).point);
            if let Some(point) = spots.min_by(|a, b| (*a - p).length().total_cmp(&(*b - p).length())) {
                nearest.push((patch, point, (point - p).length()));
            }
        }
        let first = nearest.iter().min_by(|a, b| a.2.total_cmp(&b.2));
        let first = first.filter(|(.., distance)| *distance <= reach + FAR);
        let &(_, point, distance) = first.ok_or_else(|| Error::limit("the facets lie too far from their surface"))?;
        // Of all the faces that meet there, how much of a turn each one fills, and how far the point is before it.
        let meet = nearest.iter().filter(|(_, other, _)| (*other - point).length() <= MEET);
        let one = |(patch, ..): &(&Patch, Vec3, f64)| {
            let there = self.back.point(point);
            let normal = self.place.vector(patch.normal_at(there)?);
            Some((patch.angle_at(there)?, normal.dot(p - point) / distance))
        };
        let sum = |sum: (f64, f64), (angle, up): (f64, f64)| (sum.0 + angle, sum.1 + angle * up);
        let sums = meet.map(one).collect::<Option<Vec<_>>>().map(|ones| ones.into_iter().fold((0.0, 0.0), sum));
        Ok(Beside { distance, point, out: sums.map(|(angle, up)| up / angle) })
    }

    fn part(&'a self, p: Vec3, reach: f64) -> Result<Part<'a>> {
        let patches = match self.thing {
            Thing::Body { shapes, mesh, topology, tree } => {
                let near = tree.near(self.back.point(p), reach);
                let meets = |number: &usize| {
                    topology.faces[*number].triangles.iter().any(|triangle| near.binary_search(triangle).is_ok())
                };
                let faces = (0..topology.faces.len()).filter(meets);
                faces.map(|face| Patch::new(shapes, mesh, topology, face)).collect::<Result<Vec<_>>>()?
            }
            Thing::Face { shapes, mesh, topology, face } => vec![Patch::new(shapes, mesh, topology, *face)?],
            _ => Vec::new(),
        };
        Ok(Part { side: self, patches })
    }
}

impl<'a> Part<'a> {
    /// The place nearest to a point. `None` without a face.
    fn nearest(&self, p: Vec3) -> Option<Spot<'a>> {
        let own = self.side.back.point(p);
        match self.side.thing {
            Thing::Point(_) => Some(self.spot(Way::Fixed)),
            Thing::Axis { origin, direction } => Some(self.spot(Way::Axis((own - *origin).dot(*direction)))),
            Thing::Edge(edge) => Some(self.spot(Way::Edge(edge, edge.nearest(own)))),
            Thing::Body { .. } | Thing::Face { .. } => {
                let mut best: Option<Spot> = None;
                let mut offer = |way: Way<'a>| {
                    let spot = self.spot(way);
                    if best.is_none_or(|best| (spot.point - p).length() < (best.point - p).length()) {
                        best = Some(spot);
                    }
                };
                for number in 0..self.patches.len() {
                    self.ways(number, own).into_iter().for_each(&mut offer);
                }
                best
            }
        }
    }

    /// How to get to the nearest place of one patch: into its middle, or else to one of its edges or tips.
    fn ways(&self, number: usize, own: Vec3) -> Vec<Way<'a>> {
        let patch = &self.patches[number];
        let foot = patch.ground().nearest(own);
        if patch.has(foot.u, foot.v) {
            return vec![Way::Face(number, foot.u, foot.v)];
        }
        let edges = patch.loops.iter().flatten().map(|step| step.segment);
        let edges = edges.map(|edge| Way::Border(number, edge, edge.nearest(own)));
        let tips = patch.tips().into_iter().filter(|&v| patch.has(0.0, v));
        edges.chain(tips.map(|v| Way::Face(number, 0.0, v))).collect()
    }

    fn spot(&self, way: Way<'a>) -> Spot<'a> {
        let own = match (way, self.side.thing) {
            (Way::Axis(t), Thing::Axis { origin, direction }) => *origin + *direction * t,
            (Way::Edge(edge, t), _) => edge.curve.point(t),
            (Way::Border(number, edge, t), _) => {
                let ground = self.patches[number].ground();
                let foot = ground.nearest(edge.curve.point(t));
                ground.surface.point(foot.u, foot.v)
            }
            (Way::Face(number, u, v), _) => self.patches[number].surface.point(u, v),
            (_, Thing::Point(p)) => *p,
            _ => Vec3::ZERO,
        };
        Spot { point: self.side.place.point(own), way }
    }

    /// The spot with these amounts added to its parameters. An edge ends where it ends; `None` beside a face.
    fn moved(&self, spot: &Spot<'a>, by: [f64; 2]) -> Option<Spot<'a>> {
        let along = |edge: &Segment, t: f64| (t + by[0]).clamp(edge.start.min(edge.end), edge.start.max(edge.end));
        Some(self.spot(match spot.way {
            Way::Fixed => Way::Fixed,
            Way::Axis(t) => Way::Axis(t + by[0]),
            Way::Edge(edge, t) => Way::Edge(edge, along(edge, t)),
            Way::Border(number, edge, t) => Way::Border(number, edge, along(edge, t)),
            Way::Face(number, u, v) => {
                let (u, v) = (u + by[0], v + by[1]);
                if !self.patches[number].has(u, v) {
                    return None;
                }
                Way::Face(number, u, v)
            }
        }))
    }

    fn moves(&self, spot: &Spot) -> Moves {
        let none = [Vec3::ZERO; 2];
        let Moves { first, second } = match (spot.way, self.side.thing) {
            (Way::Axis(_), Thing::Axis { direction, .. }) => {
                Moves { first: [*direction, Vec3::ZERO], second: [none; 2] }
            }
            (Way::Edge(edge, t) | Way::Border(_, edge, t), _) => {
                let [_, first, second] = edge.curve.derivatives(t);
                Moves { first: [first, Vec3::ZERO], second: [[second, Vec3::ZERO], none] }
            }
            (Way::Face(number, u, v), _) => {
                let d = self.patches[number].surface.derivatives(u, v);
                Moves { first: [d.u, d.v], second: [[d.uu, d.uv], [d.uv, d.vv]] }
            }
            _ => Moves { first: none, second: [none; 2] },
        };
        let there = |v: Vec3| self.side.place.vector(v);
        Moves { first: first.map(there), second: second.map(|row| row.map(there)) }
    }

    /// Whether a solid contains `other`, which lies beside the place `own` on its surface: behind all the faces that
    /// meet there.
    fn covers(&self, own: Vec3, other: Vec3) -> bool {
        if self.side.solid().is_none() {
            return false;
        }
        let way = self.side.back.vector(other - own);
        let own = self.side.back.point(own);
        let mut ups = self.patches.iter().filter_map(|patch| {
            let foot = patch.ground().nearest(own);
            patch.has(foot.u, foot.v).then(|| patch.normal(foot.u, foot.v)).flatten()
        });
        let is_behind = |up: Vec3| way.dot(up) < 0.0;
        ups.next().is_some_and(is_behind) && ups.all(is_behind)
    }
}
