// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What bends a loft between its sections: `rails` or a `centre` line. The sections themselves stay as they are.
//!
//! Fusion 360 does not say how it does that, and there was no file of it to compare with. So all rules here and in the
//! two modules are assumptions. The first one: a guide passes from section to section as evenly as the lines of the
//! loft do.

use super::along::{Pose, between};
use super::centre::Centre;
use super::curves::FOLLOW;
use super::matching::Track;
use super::rails::Rails;
use super::ring::Side;
use crate::checks::missing;
use num::{Error, Matrix, Result, Vec3};

/// Steps of less than this part of the way between two sections mean that a guide is no smooth curve.
const LEAST: f64 = 1e-6;

pub(crate) enum Guide {
    Rails(Rails),
    Centre(Centre),
}

/// What a guide does to all lines of the loft at one v.
pub(crate) enum Bend {
    /// The way by which each rail moves the skin, the section before this v, and how far behind it v lies: the part of
    /// the way to the next section, and how fast that grows.
    Moves { ways: Vec<Pose>, section: usize, part: f64, speed: f64 },
    /// Where the plane of an outline is, how it moves along the centre line, and how fast that is per unit of v.
    Plane { plane: Matrix, moving: Matrix, speed: f64 },
}

/// For each section how much a line of the loft takes of the way of each rail. Empty with a centre line.
pub(super) type Shares = Vec<Vec<f64>>;

impl Guide {
    /// Does it leave a strip as it is when that is flat?
    pub fn leaves(&self, strip: usize) -> bool {
        matches!(self, Guide::Rails(rails) if rails.leaves(strip))
    }

    /// The degree along the outline that a strip needs to be bent.
    pub fn degree(&self, strip: usize) -> usize {
        match self {
            Guide::Rails(rails) => rails.degree(strip),
            Guide::Centre(_) => 1,
        }
    }

    /// Does a blend go on over the smooth joint in front of one of these strips? Then the curves beside the joint need
    /// the same speed.
    pub fn needs_even(&self, track: &Track, run: &[usize]) -> bool {
        matches!(self, Guide::Rails(rails) if rails.needs_even(track, run))
    }

    /// The points of one line of the loft at all sections as the guide sees them.
    pub fn seen(&self, points: &[Vec3]) -> Vec<Vec3> {
        match self {
            Guide::Rails(_) => points.to_vec(),
            Guide::Centre(centre) => points.iter().enumerate().map(|(i, p)| centre.local(i, *p)).collect(),
        }
    }

    /// What a line takes of the rails. `points` are its control points in all sections, `parts` the places of their
    /// inner knots in the strip.
    pub fn shares(&self, strip: usize, parts: &[f64], points: &[Vec3]) -> Shares {
        match self {
            Guide::Rails(rails) => rails.shares(strip, parts, points),
            Guide::Centre(_) => Vec::new(),
        }
    }

    /// The way of a line at a section as the guide sees it. `point` is its point there, seen in the same way.
    pub fn local_way(&self, section: usize, point: Vec3, way: Vec3) -> Vec3 {
        match self {
            Guide::Rails(_) => way,
            Guide::Centre(centre) => centre.local_way(section, point, way),
        }
    }

    /// The places inside of the loft at which it gets an edge across, because a guide has a corner there.
    pub fn breaks(&self) -> Vec<f64> {
        match self {
            Guide::Rails(rails) => rails.breaks.clone(),
            Guide::Centre(centre) => centre.breaks.clone(),
        }
    }

    /// At a corner `side` says which of its two ways counts.
    pub fn bend(&self, places: &[f64], v: f64, side: Side) -> Bend {
        match self {
            Guide::Rails(rails) => {
                let next = places.partition_point(|&place| place < v || place == v && side == Side::Ahead);
                let section = next.clamp(1, places.len() - 1) - 1;
                let speed = 1.0 / (places[section + 1] - places[section]);
                Bend::Moves { ways: rails.ways(places, v, side), section, part: (v - places[section]) * speed, speed }
            }
            Guide::Centre(centre) => {
                let (length, speed) = centre.pace(v);
                let (plane, moving) = centre.plane(length, side);
                Bend::Plane { plane, moving, speed }
            }
        }
    }

    /// The places between which every line of the skin is a curve of degree 3: the `stops` at which the lines begin new
    /// curves, the corners of the guide, and as many between them as it takes to stay within `FOLLOW` of the guide.
    pub fn nodes(&self, places: &[f64], stops: &[f64], lines: &[(&Vec<Pose>, &Shares)]) -> Result<Vec<f64>> {
        let poses = |v: f64, side: Side| -> Vec<Pose> {
            let bend = self.bend(places, v, side);
            lines.iter().map(|(line, shares)| bend.bent(between(line, stops, v), shares)).collect()
        };
        let breaks = self.breaks();
        for &v in &breaks {
            let sides = [Side::Behind, Side::Ahead].map(|side| poses(v, side));
            if sides[0].iter().zip(&sides[1]).any(|(one, two)| (one.0 - two.0).length() > 10.0 * FOLLOW) {
                return Err(missing("a centre line with a corner between sections that do not stand across it"));
            }
        }
        let mut ends = stops.to_vec();
        ends.extend(breaks);
        ends.sort_by(f64::total_cmp);
        ends.dedup();
        let mut nodes = vec![ends[0]];
        for ends in ends.windows(2) {
            let mut waiting = vec![[ends[0], ends[1]]];
            while let Some(part) = waiting.pop() {
                let (from, to) = (poses(part[0], Side::Ahead), poses(part[1], Side::Behind));
                let good = (1..4).all(|quarter| {
                    let v = part[0] + (part[1] - part[0]) * quarter as f64 / 4.0;
                    poses(v, Side::Ahead)
                        .iter()
                        .enumerate()
                        .all(|(line, pose)| (between(&[from[line], to[line]], &part, v).0 - pose.0).length() <= FOLLOW)
                });
                if good {
                    nodes.push(part[1]);
                    continue;
                }
                if part[1] - part[0] < LEAST * (ends[1] - ends[0]) {
                    return Err(Error::limit(format!("a guide is too rough to be followed within {FOLLOW} mm")));
                }
                let half = (part[0] + part[1]) / 2.0;
                waiting.extend([[half, part[1]], [part[0], half]]);
            }
        }
        Ok(nodes)
    }
}

impl Bend {
    /// A line of the loft with the guide.
    pub fn bent(&self, own: Pose, shares: &Shares) -> Pose {
        match self {
            Bend::Plane { plane, moving, speed } => {
                (plane.point(own.0), moving.point(own.0) * *speed + plane.vector(own.1))
            }
            Bend::Moves { ways, section, part, speed } => {
                let (before, behind) = (&shares[*section], &shares[*section + 1]);
                let mut sum = own;
                for (rail, way) in ways.iter().enumerate() {
                    let grows = behind[rail] - before[rail];
                    let share = before[rail] + grows * part;
                    sum.0 = sum.0 + way.0 * share;
                    sum.1 = sum.1 + way.1 * share + way.0 * (grows * speed);
                }
                sum
            }
        }
    }
}
