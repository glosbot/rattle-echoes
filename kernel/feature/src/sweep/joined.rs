// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners of an outline that turns or grows on its way, or of a path that leaves the plane of the corner. There the walls
//! do not meet point by point, so whole bodies are joined: the runs between the corners, and what lies in the corners.
//!
//! - An outline that grows: in the corner stands what the straight continuations of both runs have in common. That is the
//!   same body as the one with walls that end where they meet, when every line across the corner meets the outline once
//!   on either side of the path.
//! - An outline that turns, or one of which that is not true: both runs go on until they are cut half way between their
//!   directions. What stands on both sides of that plane is the same only for an outline that keeps its size.
//! - Rounded: the outer half of the outline turns around the corner, and on the inner side the runs meet or are cut as above.

use super::legs::{Leg, Motion};
use super::net::{self, Plan};
use super::thread::{Thread, border, is_good};
use crate::checks::missing;
use crate::outline::SAME;
use crate::{Axis, Extrude, Revolve, extrude, revolve};
use area2d::common;
use body::{Body, Shapes, cut, intersect, join, pieces};
use geom::{Curve, Frame, Segment};
use num::{Error, Matrix, Result, Vec3};
use sketch::Border;

/// Corners come as near as this to the line around which the path turns without counting for either side, as a share of
/// the outline.
const HAIR: f64 = 1e-7;

/// A corner of the path before one of its pieces.
#[derive(Clone, Copy)]
pub(super) struct Bend {
    pub behind: usize,
    pub point: Vec3,
    pub ways: [Vec3; 2],
    pub axis: Vec3,
    pub angle: f64,
    pub rounded: bool,
}

pub(super) struct Runs<'a> {
    pub motion: &'a Motion<'a>,
    pub threads: &'a [Vec<Thread>],
    pub legs: &'a [Leg],
    pub smooth: &'a [bool],
    pub bends: &'a [Bend],
    pub closed: bool,
    pub reach: f64,
}

/// What the outer border leaves behind without what the inner ones do.
pub(super) fn body(shapes: &mut Shapes, runs: &Runs) -> Result<Body> {
    let bodies = (0..runs.threads.len()).map(|ring| runs.solid(shapes, ring)).collect::<Result<Vec<Body>>>()?;
    let (outer, holes) = bodies.split_first().ok_or_else(|| Error::broken("a sweep without an outline"))?;
    let body = if holes.is_empty() { outer.clone() } else { cut(shapes, outer, &holes.iter().collect::<Vec<_>>())? };
    match pieces(&body)?.len() {
        1 => Ok(body),
        _ => Err(Error::refused("a piece of the path is too short for the outline between its corners")),
    }
}

impl Runs<'_> {
    /// What one ring leaves behind.
    fn solid(&self, shapes: &mut Shapes, ring: usize) -> Result<Body> {
        let threads = &self.threads[ring..=ring];
        let count = self.legs.len();
        let mut meets = Vec::new();
        for bend in self.bends {
            meets.push(!self.motion.is_turning() && self.reaches_around(&threads[0], bend)?);
        }
        let mut bodies = Vec::new();
        for (i, bend) in self.bends.iter().enumerate() {
            // From this corner to the next one
            let last = i + 1 == self.bends.len();
            let next = if !last { Some(i + 1) } else { self.closed.then_some(0) };
            let to = if !last {
                self.bends[i + 1].behind
            } else if self.closed {
                self.bends[0].behind + count
            } else {
                count
            };
            let open = |bend: Option<usize>| bend.filter(|&bend| !meets[bend]);
            if i == 0 && !self.closed {
                bodies.push(self.run(shapes, threads, (0..bend.behind).collect(), [None, open(Some(0))])?);
            }
            let pieces = (bend.behind..to).map(|k| k % count).collect();
            bodies.push(self.run(shapes, threads, pieces, [open(Some(i)), open(next)])?);
            if bend.rounded {
                bodies.push(self.turned(shapes, &threads[0], bend)?);
            } else if meets[i] {
                bodies.push(self.tip(shapes, threads, bend)?);
            }
        }
        join(shapes, &bodies.iter().collect::<Vec<_>>())
    }

    fn before(&self, bend: &Bend) -> usize {
        (bend.behind + self.legs.len() - 1) % self.legs.len()
    }

    /// The pieces between two corners. `cuts` are the corners in which the run is cut half way.
    fn run(
        &self,
        shapes: &mut Shapes,
        threads: &[Vec<Thread>],
        pieces: Vec<usize>,
        cuts: [Option<usize>; 2],
    ) -> Result<Body> {
        let mut legs: Vec<Leg> = pieces.iter().map(|&k| self.legs[k].clone()).collect();
        let mut smooth: Vec<bool> = pieces.iter().enumerate().map(|(i, &k)| i > 0 && self.smooth[k]).collect();
        let ends = [pieces[0], pieces[pieces.len() - 1]];
        let mut more = [0.0; 2];
        for (end, bend) in cuts.iter().enumerate() {
            let Some(bend) = bend.map(|bend| &self.bends[bend]) else { continue };
            self.is_free(&pieces, end, bend)?;
            if !bend.rounded {
                more[end] = self.far(bend)?;
                let by = if end == 0 { -more[end] } else { more[end] };
                let by = self.motion.offset(ends[end], end as f64) + self.motion.slope() * by;
                if !is_good(&threads[0], by) {
                    return Err(fast());
                }
            }
        }
        if let ([k], true) = (&pieces[..], self.motion.road.stretches[ends[0]].is_line() && more != [0.0; 2]) {
            legs = vec![self.motion.longer(*k, more, self.reach)?.ok_or_else(fast)?];
        } else {
            if more[0] > 0.0 {
                legs.insert(0, self.motion.beyond(ends[0], false, more[0], self.reach)?.ok_or_else(fast)?);
                smooth = [vec![false, true], smooth.split_off(1)].concat();
            }
            if more[1] > 0.0 {
                legs.push(self.motion.beyond(ends[1], true, more[1], self.reach)?.ok_or_else(fast)?);
                smooth.push(true);
            }
        }
        let mut body = plain(shapes, threads, legs, smooth)?;
        for (end, bend) in cuts.iter().enumerate() {
            let Some(bend) = bend.map(|bend| &self.bends[bend]) else { continue };
            let knife = self.beyond_the_middle(shapes, bend, end == 0)?;
            body = cut(shapes, &body, &[&knife])?;
            let on = if end == 0 { -bend.ways[1] } else { bend.ways[0] };
            let slant = self.size(bend, 1 - end)? * self.slant(bend, 1 - end)?;
            let last = |p: &Vec3| (*p - bend.point).dot(on) >= more[end] - slant - SAME;
            let near = |p: &Vec3| (*p - bend.point).length() < 2.0 * more[end];
            if !bend.rounded && body.mesh.points.iter().any(|p| near(p) && last(p)) {
                return Err(Error::refused("an outline that grows this fast does not end in a corner"));
            }
        }
        Ok(body)
    }

    /// How far the outline reaches from the corner on one side of it: 0 for the piece before, 1 for the one behind.
    fn size(&self, bend: &Bend, side: usize) -> Result<f64> {
        let (k, v) = if side == 0 { (self.before(bend), 1.0) } else { (bend.behind, 0.0) };
        let pose = self.motion.pose(k, v)?;
        Ok(pose[1].length().max(pose[2].length()) * self.reach + (pose[0] - bend.point).length())
    }

    /// The sine of the angle between the outline and the plane across the path.
    fn slant(&self, bend: &Bend, side: usize) -> Result<f64> {
        let (k, v) = if side == 0 { (self.before(bend), 1.0) } else { (bend.behind, 0.0) };
        let pose = self.motion.pose(k, v)?;
        Ok(pose[1].cross(pose[2]).unit().map_or(1.0, |z| z.cross(bend.ways[side]).length()))
    }

    /// So far both runs go on for certain.
    fn far(&self, bend: &Bend) -> Result<f64> {
        let size = self.size(bend, 0)?.max(self.size(bend, 1)?);
        let slant = self.slant(bend, 0)?.max(self.slant(bend, 1)?);
        Ok(size * ((bend.angle / 2.0).tan() * 1.5 + 2.0 * slant + 0.1))
    }

    fn block(&self, bend: &Bend) -> Result<f64> {
        Ok(self.far(bend)? + 1.5 * self.size(bend, 0)?.max(self.size(bend, 1)?))
    }

    /// A block on one side of the plane half way between the directions.
    fn beyond_the_middle(&self, shapes: &mut Shapes, bend: &Bend, behind: bool) -> Result<Body> {
        let side = self.block(bend)?;
        let up = (bend.ways[0] + bend.ways[1]) * if behind { -1.0 } else { 1.0 };
        let place = Frame::new(bend.point, up, bend.axis).ok_or_else(|| Error::broken("a corner without a plane"))?;
        let border = rectangle([-side, side], side);
        extrude(shapes, &Extrude { place, borders: &[border], start: 0.0, end: side, taper: [0.0; 2], solid: true })
    }

    /// The block must not reach any other part of the run.
    fn is_free(&self, pieces: &[usize], end: usize, bend: &Bend) -> Result<()> {
        let (side, size) = (self.block(bend)?, self.size(bend, 0)?.max(self.size(bend, 1)?));
        let up = (bend.ways[0] + bend.ways[1]).unit().unwrap_or(bend.ways[0]) * if end == 0 { -1.0 } else { 1.0 };
        for &k in pieces {
            let stretch = &self.motion.road.stretches[k];
            for i in 0..=128 {
                let v = i as f64 / 128.0;
                let gone = if end == 0 {
                    stretch.length(v) - self.motion.road.stretches[pieces[0]].length(0.0)
                } else {
                    self.motion.road.stretches[pieces[pieces.len() - 1]].length(1.0) - stretch.length(v)
                };
                let p = stretch.spot(v)?.point - bend.point;
                if gone.abs() > 2.0 * size && p.dot(up) > -size && p.length() < side + size {
                    return Err(missing("a path that comes back close beside one of its corners"));
                }
            }
        }
        Ok(())
    }

    /// What the straight continuations of both runs have in common.
    fn tip(&self, shapes: &mut Shapes, threads: &[Vec<Thread>], bend: &Bend) -> Result<Body> {
        let before = self.before(bend);
        let slanted =
            (0..2).map(|side| Ok(self.size(bend, side)? * self.slant(bend, side)?)).collect::<Result<Vec<f64>>>()?;
        let slanted = slanted.into_iter().fold(0.0, f64::max);
        let mut far = self.far(bend)?;
        for _ in 0..6 {
            let mut ends = Vec::new();
            for (k, end) in [(before, true), (bend.behind, false)] {
                let by = self.motion.offset(k, if end { 1.0 } else { 0.0 });
                let more = self.motion.slope() * if end { far } else { -far };
                match self.motion.beyond(k, end, far, self.reach)? {
                    Some(leg) if is_good(&threads[0], by + more) => {
                        ends.push(plain(shapes, threads, vec![leg], vec![false])?)
                    }
                    _ => {
                        return Err(Error::refused("an outline that grows this fast does not meet itself in a corner"));
                    }
                }
            }
            let tip = intersect(shapes, &ends[0], &ends[1])?;
            // The walls have met when nothing of the tip reaches the ends of the continuations
            let most = |way: Vec3| tip.mesh.points.iter().map(|p| (*p - bend.point).dot(way)).fold(0.0, f64::max);
            if most(bend.ways[0]).max(most(-bend.ways[1])) < far - slanted - SAME {
                return Ok(tip);
            }
            far = far * 2.0 + slanted;
        }
        Err(Error::refused("the walls of the sweep do not meet in a corner of the path"))
    }

    /// The outer half of the outline turned around the corner.
    fn turned(&self, shapes: &mut Shapes, ring: &[Thread], bend: &Bend) -> Result<Body> {
        let before = self.before(bend);
        let pose = self.motion.pose(before, 1.0)?;
        let (x, y) = (pose[1], pose[2]);
        let normal = x.cross(y).unit().ok_or_else(|| Error::refused("the outline becomes flat"))?;
        let even =
            (x.length() - y.length()).abs() * self.reach <= SAME && x.dot(y).abs() * self.reach <= SAME * x.length();
        if normal.cross(bend.ways[0]).length() * self.reach > SAME || !even {
            return Err(missing("a rounded corner of an outline that is slanted to the path or stretched"));
        }
        let place = Matrix { x, y, z: normal * x.length(), origin: pose[0] };
        let out = bend.ways[0].cross(bend.axis);
        let flat = Frame::new(bend.point, out.cross(bend.axis), out)
            .ok_or_else(|| Error::broken("a corner without a plane"))?;
        let into = |v: Vec3| Vec3::new(v.dot(flat.x), v.dot(flat.y), v.dot(flat.z));
        let into = Matrix { x: into(Vec3::X), y: into(Vec3::Y), z: into(Vec3::Z), origin: -into(flat.origin) };
        let whole = place.then(&into);
        let mut own: Border = Vec::new();
        for (i, segment) in border(ring, self.motion.offset(before, 1.0))? {
            own.push((i, segment.moved(&whole).ok_or_else(|| Error::broken("an outline that cannot be moved"))?));
        }
        let far = 4.0 * (self.reach * x.length() + (pose[0] - bend.point).length()) + 1.0;
        let half = rectangle([0.0, far], far);
        let mut bodies = Vec::new();
        for area in common(&[own], &[half])? {
            let axis = Axis { origin: bend.point, direction: bend.axis };
            let step = Revolve { place: flat, borders: &area.borders, axis, start: 0.0, end: bend.angle, solid: true };
            bodies.push(revolve(shapes, &step)?);
        }
        join(shapes, &bodies.iter().collect::<Vec<_>>())
    }

    /// Does every line across the corner meet the outline once on either side of the path? Then its height above the
    /// plane of the corner rises all along one side, and falls all along the other.
    fn reaches_around(&self, ring: &[Thread], bend: &Bend) -> Result<bool> {
        for (k, v, way) in [(self.before(bend), 1.0, bend.ways[0]), (bend.behind, 0.0, bend.ways[1])] {
            let leg = &self.legs[k];
            let out = way.cross(bend.axis);
            let points: Vec<Vec3> = ring
                .iter()
                .flat_map(|thread| (0..64).map(|i| leg.flow(v, thread.dot(i as f64 / 64.0)).0 - bend.point))
                .collect();
            let hair = HAIR * points.iter().map(|p| p.length()).fold(0.0, f64::max);
            let mut sides = [0.0f64; 2];
            for (i, p) in points.iter().enumerate() {
                let q = points[(i + 1) % points.len()];
                let (aside, rises) = ((*p + q).dot(out) / 2.0, (q - *p).dot(bend.axis));
                if rises.abs() <= hair {
                    continue;
                }
                let side = &mut sides[usize::from(aside > 0.0)];
                if aside.abs() <= hair || *side * rises < 0.0 {
                    return Ok(false);
                }
                *side = rises;
            }
            if sides[0] * sides[1] >= 0.0 {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

fn fast() -> Error {
    Error::refused("an outline that grows this fast does not meet itself in a corner")
}

/// Between two x and as far as this to both sides of the x axis.
fn rectangle([low, high]: [f64; 2], side: f64) -> Border {
    let corners = [(low, -side), (high, -side), (high, side), (low, side)].map(|(x, y)| Vec3::new(x, y, 0.0));
    let line = |i: usize| {
        let by = corners[(i + 1) % 4] - corners[i];
        let curve = Curve::Line { origin: corners[i], direction: by / by.length() };
        (1000 + i as u32, Segment { curve, start: 0.0, end: by.length() })
    };
    (0..4).map(line).collect()
}

/// A run without corners.
fn plain(shapes: &mut Shapes, threads: &[Vec<Thread>], legs: Vec<Leg>, smooth: Vec<bool>) -> Result<Body> {
    let plan = Plan {
        threads,
        rings_closed: vec![true],
        legs,
        smooth,
        corners: Vec::new(),
        closed: false,
        solid: true,
        round: false,
    };
    net::body(shapes, plan)?.ok_or_else(|| Error::broken("a sweep without corners that does not meet itself"))
}
