// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What curves sweep over when each place of them moves away at a right angle, up to a distance on either side.
//!
//! It is the union of simple things: a strip beside each curve, a filling in each corner on the side to which the corner
//! points, and a cap at each open end. So its border consists of pieces of a few known curves, and whether a point
//! belongs to it can be asked of the old curves alone.

use super::corner::{Edge, corner};
use super::near::{Reach, feet, rounds, way_at};
use super::parallel::{Stretch, parallel, smooth_parts};
use super::{Corners, Ends, left};
use crate::plane::{TOUCH, line};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Curves that turn by less than this from one to the next, in radians, go on smoothly.
const SMOOTH: f64 = 1e-9;

/// A place that is no farther than this from the edge of a filling lies on it, in millimetres. Whoever asks stays
/// farther away from the border of all that is swept.
const SEAM: f64 = 1e-9;

/// To the left of the walk, and to the right of it.
pub(super) const SIDES: [f64; 2] = [1.0, -1.0];

/// Where a border of the swept part comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Origin {
    /// Beside a curve, on the side with this place in [`SIDES`]. The number is that of the given piece.
    Beside { piece: usize, side: usize },
    /// In the corner after a piece.
    Corner { after: usize, side: usize },
    /// Across the end of an open run.
    End { after: usize },
}

/// Curves in walking order that hang together.
pub(super) struct Run {
    pub pieces: Vec<Segment>,
    pub closed: bool,
}

/// The curves that move.
pub(super) struct Old {
    parts: Vec<Part>,
    is_open: bool,
}

pub(super) struct Sweep<'a> {
    old: &'a Old,
    /// The distances on both sides.
    reach: [f64; 2],
    /// Whether everything that is nearer than the distance belongs to it, whatever the direction. Else a place belongs
    /// to it only when a curve stands at a right angle to it, or in a filling.
    whole: bool,
    fills: Vec<(Vec<Segment>, Reach)>,
    pub curves: Vec<(u32, Segment)>,
    pub origins: Vec<Origin>,
}

/// A smooth part of a piece.
struct Part {
    segment: Segment,
    reach: Reach,
    /// The directions of the walk at its ends.
    ways: [Vec3; 2],
    /// The number of the given piece, over all runs.
    piece: usize,
    /// By how much the walk turns to the next part, positive to the left; `None` at an open end. And the part.
    next: Option<(f64, usize)>,
    /// The same from the part before.
    before: Option<(f64, usize)>,
}

impl Old {
    pub fn new(runs: &[Run]) -> Result<Old> {
        let mut parts = Vec::new();
        let mut pieces = 0;
        for run in runs {
            let first = parts.len();
            for piece in &run.pieces {
                for segment in smooth_parts(piece) {
                    let way = |t| way_at(&segment, t).ok_or_else(|| Error::refused("a curve stands still at its end"));
                    let ways = [way(segment.start)?, way(segment.end)?];
                    let reach = Reach::of(&segment);
                    parts.push(Part { segment, reach, ways, piece: pieces, next: None, before: None });
                }
                pieces += 1;
            }
            let count = parts.len() - first;
            let joints = if run.closed { count } else { count - 1 };
            for i in 0..joints {
                let (one, other) = (first + i, first + (i + 1) % count);
                let turn = turn(&parts[one], &parts[other]);
                parts[one].next = Some((turn, other));
                parts[other].before = Some((turn, one));
            }
        }
        Ok(Old { parts, is_open: runs.iter().any(|run| !run.closed) })
    }

    /// How far away the nearest curve is, and on which side of it the point lies, as a place in [`SIDES`].
    pub fn nearest(&self, p: Vec3) -> (f64, usize) {
        let mut best = (f64::INFINITY, 0.0);
        for part in &self.parts {
            if part.reach.distance(p) > best.0 {
                continue;
            }
            let t = part.segment.nearest(p);
            let foot = part.segment.curve.point(t);
            let distance = (p - foot).length();
            if distance >= best.0 {
                continue;
            }
            // Seen from a corner a point lies on the side to which the corner points.
            let corner = [(part.segment.start, part.before), (part.segment.end, part.next)];
            let corner = corner.into_iter().find(|&(end, _)| end == t).and_then(|(_, joint)| joint);
            let side = match corner {
                Some((turn, _)) if turn.abs() > SMOOTH => -turn,
                _ => way_at(&part.segment, t).map_or(0.0, |way| left(way).dot(p - foot)),
            };
            best = (distance, side);
        }
        (best.0, usize::from(best.1 < 0.0))
    }

    /// The side on which a point lies, as a place in [`SIDES`]. A point on the curves or straight before an open end lies
    /// on none.
    pub fn side(&self, p: Vec3) -> Result<usize> {
        let (distance, side) = self.nearest(p);
        let before_end = self.parts.iter().any(|part| {
            let ends = [(part.before, part.segment.start_point(), 0), (part.next, part.segment.end_point(), 1)];
            ends.into_iter().any(|(joint, end, i)| {
                let away = p - end;
                joint.is_none() && away.length() <= distance && left(part.ways[i]).dot(away).abs() <= TOUCH
            })
        });
        if distance <= TOUCH || before_end {
            return Err(Error::refused(
                "the point for the side of an offset lies on the curves or in their continuation",
            ));
        }
        Ok(side)
    }
}

impl Sweep<'_> {
    /// Both distances are 0 or more, and one of them is not 0. The ends count for open runs only. With `is_alone` the
    /// swept part alone is looked for, which ends at the curves themselves where one distance is 0.
    pub fn new(old: &Old, reach: [f64; 2], corners: [Corners; 2], ends: Ends, is_alone: bool) -> Result<Sweep<'_>> {
        let whole = !old.is_open || (ends == Ends::Round && reach[0] == reach[1]);
        let mut sweep = Sweep { old, reach, whole, fills: Vec::new(), curves: Vec::new(), origins: Vec::new() };
        for side in 0..2 {
            if reach[side] > 0.0 || is_alone {
                sweep.beside(side, corners[side], ends)?;
            }
        }
        if old.is_open {
            sweep.ends(ends)?;
        }
        Ok(sweep)
    }

    fn add(&mut self, origin: Origin, segment: Segment) {
        self.curves.push((self.origins.len() as u32, segment));
        self.origins.push(origin);
    }

    fn fill(&mut self, border: Vec<Segment>) {
        let reach = border.iter().map(Reach::of).reduce(Reach::with);
        self.fills.extend(reach.map(|reach| (border, reach)));
    }

    /// The new curves on one side, longer where they go on to the tip of a corner.
    fn beside(&mut self, side: usize, corners: Corners, ends: Ends) -> Result<()> {
        let (sign, distance) = (SIDES[side], self.reach[side]);
        let parts = &self.old.parts;
        let mut beside: Vec<Vec<Stretch>> =
            parts.iter().map(|part| parallel(&part.segment, sign * distance)).collect::<Result<_>>()?;
        let mut others = Vec::new();
        // Square ends go on for as far as they are wide to one side.
        let far =
            |is_open: bool| if is_open && ends == Ends::Square { self.reach[0].midpoint(self.reach[1]) } else { 0.0 };
        let mut longer: Vec<[f64; 2]> =
            parts.iter().map(|part| [far(part.before.is_none()), far(part.next.is_none())]).collect();
        let mut fills = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            let origin = Origin::Beside { piece: part.piece, side };
            let Some((turn, next)) = part.next.filter(|_| distance > 0.0) else { continue };
            let after = &parts[next];
            let at = part.segment.end_point();
            let normals = [left(part.ways[1]) * (sign * distance), left(after.ways[0]) * (sign * distance)];
            let places = [at + normals[0], after.segment.start_point() + normals[1]];
            if turn * sign > 0.0 {
                // The corner points to the other side. The strips lie on each other, up to where each of them ends.
                if !self.whole && turn.abs() > SMOOTH {
                    others.push((Origin::End { after: part.piece }, line(at, places[0])?));
                    others.push((Origin::End { after: part.piece }, line(at, places[1])?));
                }
                continue;
            }
            if turn.abs() <= SMOOTH || (places[1] - places[0]).length() <= TOUCH {
                continue;
            }
            let forwards = |part: &Part| part.segment.start < part.segment.end;
            let last = beside[i].last().filter(|stretch| stretch.whole[1]);
            let first = beside[next].first().filter(|stretch| stretch.whole[0]);
            let edges = [
                Edge::of(last, places[0], part.ways[1], forwards(part)),
                Edge::of(first, places[1], after.ways[0], forwards(after)),
            ];
            let corner = corner(at, turn, distance, corners, edges)?;
            longer[i][1] = corner.longer[0];
            longer[next][0] = corner.longer[1];
            let [one, other] = corner.straight;
            others.extend(one.map(|segment| (origin, segment)));
            others.extend(other.map(|segment| (Origin::Beside { piece: after.piece, side }, segment)));
            others.extend(corner.own.map(|segment| (Origin::Corner { after: part.piece, side }, segment)));
            fills.push(corner.fill);
        }
        for (i, [at_start, at_end]) in longer.into_iter().enumerate() {
            let origin = Origin::Beside { piece: parts[i].piece, side };
            let ways = parts[i].ways;
            for Stretch { mut segment, whole } in std::mem::take(&mut beside[i]) {
                let way = if segment.start < segment.end { 1.0 } else { -1.0 };
                let ends = [segment.start_point(), segment.end_point()];
                let square = [parts[i].before.is_none(), parts[i].next.is_none()];
                let bends = !matches!(segment.curve, Curve::Line { .. });
                // Beyond the square end of a curve that bends the outline goes on straight.
                if square[0] && bends {
                    if at_start > 0.0 && whole[0] {
                        others.push((origin, line(ends[0] - ways[0] * at_start, ends[0])?));
                    }
                } else {
                    segment.start -= way * at_start;
                }
                if square[1] && bends {
                    if at_end > 0.0 && whole[1] {
                        others.push((origin, line(ends[1], ends[1] + ways[1] * at_end)?));
                    }
                } else {
                    segment.end += way * at_end;
                }
                if bends && (at_start > 0.0 || at_end > 0.0) && (segment.end - segment.start).abs() > TAU {
                    segment.end = segment.start + way * TAU;
                }
                others.push((origin, segment));
            }
        }
        others.into_iter().for_each(|(origin, segment)| self.add(origin, segment));
        fills.into_iter().for_each(|border| self.fill(border));
        Ok(())
    }

    /// What closes the strips at the ends of open runs.
    fn ends(&mut self, ends: Ends) -> Result<()> {
        let half = self.reach[0].midpoint(self.reach[1]);
        let mut found = Vec::new();
        for part in &self.old.parts {
            let start = part.before.is_none().then(|| (part.segment.start_point(), part.ways[0], -part.ways[0]));
            let end = part.next.is_none().then(|| (part.segment.end_point(), part.ways[1], part.ways[1]));
            for (at, way, out) in start.into_iter().chain(end) {
                let sides = [at + left(way) * self.reach[0], at - left(way) * self.reach[1]];
                // Counter-clockwise around the cap.
                let [from, to] = if way == out { [sides[1], sides[0]] } else { sides };
                let own = match ends {
                    Ends::Flat => vec![line(from, to)?],
                    Ends::Round => {
                        let (origin, angle) = ((from + to) / 2.0, out.y.atan2(out.x));
                        let curve = Curve::Circle { frame: Frame { origin, ..Frame::WORLD }, radius: half };
                        vec![Segment { curve, start: angle - FRAC_PI_2, end: angle + FRAC_PI_2 }]
                    }
                    Ends::Square => {
                        let far = [from + out * half, to + out * half];
                        vec![line(from, far[0])?, line(far[0], far[1])?, line(far[1], to)?]
                    }
                };
                let curve = own[own.len() / 2].clone();
                let border = if ends == Ends::Flat { None } else { Some([own, vec![line(to, from)?]].concat()) };
                found.push((Origin::End { after: part.piece }, curve, border));
            }
        }
        for (origin, curve, border) in found {
            self.add(origin, curve);
            if let Some(border) = border {
                self.fill(border);
            }
        }
        Ok(())
    }

    /// Whether a point belongs to what is swept. On a border it may be either, but between the parts of what is swept it
    /// belongs to it.
    pub fn covers(&self, p: Vec3) -> bool {
        let strip = if self.whole {
            let (distance, side) = self.old.nearest(p);
            distance < self.reach[side]
        } else {
            let most = self.reach[0].max(self.reach[1]);
            self.old.parts.iter().filter(|part| part.reach.distance(p) < most).any(|part| {
                let near = |foot: f64| foot.abs() < self.reach[usize::from(foot < 0.0)];
                feet(&part.segment, p).into_iter().any(near)
            })
        };
        // A place exactly on the line between a strip and a filling lies in both, but rounding can deny it to both
        let on =
            |border: &[Segment]| border.iter().any(|piece| (piece.curve.point(piece.nearest(p)) - p).length() <= SEAM);
        strip
            || self
                .fills
                .iter()
                .any(|(border, reach)| reach.distance(p) <= SEAM && (rounds(border, p) != 0 || on(border)))
    }
}

/// By how much the walk turns between two parts, in radians, positive to the left.
fn turn(one: &Part, other: &Part) -> f64 {
    let [before, after] = [one.ways[1], other.ways[0]];
    let turn = before.cross(after).z.atan2(before.dot(after));
    if turn.abs() < PI - 1e-6 {
        return turn;
    }
    // Curves that come back on themselves: a little away from the tip one sees on which side.
    let place =
        |segment: &Segment, part: f64| segment.curve.point(segment.start + (segment.end - segment.start) * part);
    let (from, tip, to) = (place(&one.segment, 0.99), one.segment.end_point(), place(&other.segment, 0.01));
    let (before, after) = (tip - from, to - tip);
    if before.cross(after).z < 0.0 { -turn.abs() } else { turn.abs() }
}
