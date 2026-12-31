// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A smoother skin over the same net of triangles, with the same volume and the same sharp edges.
//!
//! | way | what it does |
//! | --- | --- |
//! | `Gentle` | takes waves of a few triangles away and leaves larger ones: each round draws every point towards the middle of its neighbours and pushes it back a little more (G. Taubin, "A signal processing approach to fair surface design", 1995) |
//! | `Strong` | draws only, so larger waves go, too |
//! | `Flats` | for scans of parts with flat sides whose edges drown in noise: first the directions of the triangles are made even with those that look nearly the same way, then the points follow (X. Sun et al., "Fast and effective feature-preserving mesh denoising", 2007) |
//!
//! After each round every closed part gets its volume back by a small, even shift of its skin.

use crate::reduce::ground::{long, normal};
use crate::reduce::net::{Keep, Kind, Net};
use crate::unclean::{Groups, touches};
use crate::wall::lift;
use body::Mesh;
use num::{Error, Result, Vec3};

/// Which waves go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    /// Noise of a few triangles; the form stays.
    #[default]
    Gentle,
    /// Larger waves as well. Many rounds make each part between sharp edges as flat as its edges allow. Large triangles are
    /// drawn more than small ones: where a round skin has both, make them even first ([`crate::even`]).
    Strong,
    /// Flat sides become flat and the edges between them crisp, also where noise hides them. Edges that bend less than
    /// `Smooth::sharp` may go.
    Flats,
}

/// How a mesh becomes smoother.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Smooth {
    /// Which waves go.
    pub way: Way,
    /// How many times. Noise goes with 5 to 20 rounds.
    pub rounds: usize,
    /// Edges where the skin bends by more than this many radians stay sharp: their points move only across their line, and
    /// corners stay. One that ends in the open skin after three sides or less is noise and no edge. For `Flats` it is the angle from which on two sides are different ones.
    pub sharp: f64,
    /// Whether the lines between triangles with different surface numbers stay, as sharp edges do.
    pub groups: bool,
    /// No point moves farther than this from its first place, in millimetres. So no point of either skin lies farther from
    /// the other. Infinite: no limit.
    pub farthest: f64,
}

impl Smooth {
    /// This many gentle rounds, with edges from 40 degrees on kept.
    pub fn new(rounds: usize) -> Smooth {
        Smooth { way: Way::Gentle, rounds, sharp: 40f64.to_radians(), groups: false, farthest: f64::INFINITY }
    }
}

/// A smoother mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct Smoothed {
    /// With the same triangles and surface numbers as the old one, the points in the same order.
    pub mesh: Mesh,
    /// How far the point that moved most lies from its old place.
    pub moved: f64,
    /// How rough the old and the new skin are: the mean angle between two triangles side by side, in radians, without the
    /// sharp edges. Only the roots of the mean squares.
    pub rough: [f64; 2],
}

/// How far a point is drawn towards its neighbours, and pushed back: waves longer than ten steps stay.
const DRAW: f64 = 0.5;
const PUSH: f64 = -0.5263;
/// Rounds in which the points follow the directions of their triangles.
const FOLLOW: usize = 10;
/// The volume comes back to this part of itself.
const VOLUME: f64 = 1e-12;

/// Makes a mesh smoother. Borders are lines like sharp edges, so an open mesh keeps its corners. Every closed part keeps
/// its volume to 12 digits.
///
/// Refused: a mesh with more than two triangles at a side, wrong numbers, a limit that is too narrow to keep the volume,
/// and rounds that would make the skin cross itself.
pub fn smooth(mesh: &Mesh, how: &Smooth) -> Result<Smoothed> {
    if !(how.farthest > 0.0 && how.sharp >= 0.0) {
        return Err(Error::refused("a smoother mesh needs a largest distance above 0 and an angle from 0 on"));
    }
    // Noise makes edges everywhere: for `Flats` only borders and groups are lines
    let sharp = if how.way == Way::Flats { f64::INFINITY } else { how.sharp };
    let mut net = Net::new(mesh, Keep { sharp, groups: how.groups })?;
    net.drop_twigs(sharp);
    let old = mesh.points.clone();
    let mut work = Work::new(net, *how, &old)?;
    let before = work.rough();
    for _ in 0..how.rounds {
        match how.way {
            Way::Gentle => {
                work.draw(DRAW);
                work.draw(PUSH);
            }
            Way::Strong => work.draw(DRAW),
            Way::Flats => {}
        }
        if how.way != Way::Flats {
            work.hold()?;
        }
    }
    if how.way == Way::Flats && how.rounds > 0 {
        work.flats()?;
    }
    let after = work.rough();
    let made = Mesh { points: work.net.points, ..mesh.clone() };
    let moved = old.iter().zip(&made.points).map(|(a, b)| (*a - *b).length()).fold(0.0, f64::max);
    if let Some(touch) = touches(&made)?.first() {
        let p = made.points[made.triangles[touch.triangles[0] as usize][0] as usize];
        return Err(Error::refused(format!(
            "the smoother mesh would cross itself near ({}, {}, {}), if it does not do so already; take fewer rounds",
            p.x, p.y, p.z
        )));
    }
    Ok(Smoothed { mesh: made, moved, rough: [before, after] })
}

struct Work<'a> {
    net: Net,
    how: Smooth,
    old: &'a [Vec3],
    /// The neighbours of each point that draw it, and how much: the nearer, the more. Points on lines have two.
    pulls: Vec<Vec<(u32, f64)>>,
    /// How much of the shift for the volume a point takes: less near lines, which stay.
    shares: Vec<f64>,
    /// The closed parts: their triangles, their points and their first volumes.
    parts: Vec<(Vec<u32>, Vec<u32>, f64)>,
}

/// Six times the volume of some triangles, seen from a point.
fn volume(points: &[Vec3], triangles: &[[u32; 3]], part: &[u32], from: Vec3) -> f64 {
    let of = |&t: &u32| {
        let [a, b, c] = triangles[t as usize].map(|p| points[p as usize] - from);
        a.dot(b.cross(c))
    };
    part.iter().map(of).sum()
}

impl<'a> Work<'a> {
    fn new(net: Net, how: Smooth, old: &'a [Vec3]) -> Result<Work<'a>> {
        let count = net.points.len();
        let mut pulls = Vec::with_capacity(count);
        let mut hops = vec![u32::MAX; count];
        for p in 0..count as u32 {
            let kind = net.kinds[p as usize];
            let all = net.neighbours(p).into_iter().filter(|&q| kind == Kind::Free || net.is_line(p, q));
            let mut own: Vec<(u32, f64)> = all
                .map(|q| (q, 1.0 / long(net.points[q as usize] - net.points[p as usize])))
                .filter(|(_, weight)| weight.is_finite())
                .collect();
            if kind == Kind::Corner {
                own.clear();
            }
            let sum: f64 = own.iter().map(|(_, weight)| weight).sum();
            own.iter_mut().for_each(|(_, weight)| *weight /= sum);
            pulls.push(own);
            if kind != Kind::Free {
                hops[p as usize] = 0;
            }
        }
        // The shift for the volume fades out over a few triangles towards a line
        const FADE: u32 = 4;
        let mut edge: Vec<u32> = (0..count as u32).filter(|&p| hops[p as usize] == 0).collect();
        for hop in 1..FADE {
            let mut next = Vec::new();
            for p in edge {
                for q in net.neighbours(p) {
                    if hops[q as usize] == u32::MAX {
                        hops[q as usize] = hop;
                        next.push(q);
                    }
                }
            }
            edge = next;
        }
        let shares = hops.iter().map(|&hop| f64::from(hop.min(FADE)) / f64::from(FADE)).collect();
        let parts = parts(&net);
        Ok(Work { net, how, old, pulls, shares, parts })
    }

    /// The directions of all triangles, as long as twice their areas.
    fn normals(&self) -> Vec<Vec3> {
        (0..self.net.triangles.len() as u32).map(|t| normal(self.net.place(t))).collect()
    }

    /// Moves every point by a part of the way to the middle of its neighbours: across the skin only, or across its line, so
    /// that flat sides and straight edges stay as they are.
    fn draw(&mut self, part: f64) {
        let normals = self.normals();
        let step = |p: usize| {
            let here = self.net.points[p];
            let own = &self.pulls[p];
            if own.is_empty() {
                return here;
            }
            let way =
                own.iter().fold(Vec3::ZERO, |sum, (q, weight)| sum + (self.net.points[*q as usize] - here) * *weight);
            let moved = if self.net.kinds[p] == Kind::Free {
                let up = self.net.around[p].iter().fold(Vec3::ZERO, |sum, &t| sum + normals[t as usize]);
                up * (way.dot(up) / up.dot(up))
            } else {
                let [(a, _), (b, _)] = own[..] else { return here };
                let along = self.net.points[b as usize] - self.net.points[a as usize];
                way - along * (way.dot(along) / along.dot(along))
            };
            if moved.is_finite() { self.near(p, here + moved * part) } else { here }
        };
        self.net.points = (0..self.net.points.len()).map(step).collect();
    }

    /// A place, or the last one on the way there that the limit allows.
    fn near(&self, p: usize, to: Vec3) -> Vec3 {
        let way = to - self.old[p];
        let far = long(way);
        // A little less, so that rounding stays below the limit
        if far > self.how.farthest { self.old[p] + way * (self.how.farthest * (1.0 - 1e-12) / far) } else { to }
    }

    /// Where a point goes when the skin moves outwards by 1.
    fn ups(&self) -> Vec<Vec3> {
        let normals = self.normals();
        let up = |p: usize| {
            if self.shares[p] == 0.0 {
                return Vec3::ZERO;
            }
            let all: Vec<(Vec3, f64)> = self.net.around[p]
                .iter()
                .filter_map(|&t| Some((normals[t as usize].unit()?, long(normals[t as usize]))))
                .collect();
            // On a needle the common step would be long: there the mean direction has to do
            let step = lift(&all, 0.1).map(|(step, _)| step).filter(|step| long(*step) < 3.0);
            let mean = || all.iter().fold(Vec3::ZERO, |sum, (n, size)| sum + *n * *size).unit().unwrap_or(Vec3::ZERO);
            step.unwrap_or_else(mean) * self.shares[p]
        };
        (0..self.net.points.len()).map(up).collect()
    }

    /// Gives every closed part the volume back that it had.
    fn hold(&mut self) -> Result<()> {
        if self.parts.is_empty() {
            return Ok(());
        }
        let ups = self.ups();
        for (triangles, points, wanted) in &self.parts {
            let from = self.old[points[0] as usize];
            let before: Vec<Vec3> = points.iter().map(|&p| self.net.points[p as usize]).collect();
            let missing = |net: &Net| wanted - volume(&net.points, &net.triangles, triangles, from);
            let least = VOLUME * wanted.abs();
            let mut left = missing(&self.net);
            // Newton's steps with the area for the derivative, then with what the last step gave
            let mut shift = 0.0;
            let mut slope: f64 = triangles
                .iter()
                .map(|&t| {
                    let across = normal(self.net.place(t));
                    self.net.triangles[t as usize].iter().map(|&p| ups[p as usize].dot(across)).sum::<f64>()
                })
                .sum();
            const STEPS: usize = 40;
            for _ in 0..STEPS {
                if left.abs() <= least || slope == 0.0 {
                    break;
                }
                let next = shift + left / slope;
                for (&p, here) in points.iter().zip(&before) {
                    let place = self.near(p as usize, *here + ups[p as usize] * next);
                    self.net.points[p as usize] = place;
                }
                let now = missing(&self.net);
                if now != left {
                    slope = (left - now) / (next - shift);
                }
                (shift, left) = (next, now);
                if !shift.is_finite() {
                    break;
                }
            }
            if !(left.abs() <= least.max(1e3 * f64::EPSILON * wanted.abs())) {
                return Err(Error::refused(
                    "the smoother mesh cannot keep its volume: too few points may move, or not far enough",
                ));
            }
        }
        Ok(())
    }

    /// Makes the directions of triangles even with those around them that look nearly the same way, then lets the points
    /// follow.
    fn flats(&mut self) -> Result<()> {
        let count = self.net.triangles.len();
        let sizes: Vec<f64> = self.normals().iter().map(|n| long(*n)).collect();
        let mut ups: Vec<Vec3> = self.normals().into_iter().map(|n| n.unit().unwrap_or(Vec3::ZERO)).collect();
        // All triangles that share a point
        let beside: Vec<Vec<u32>> = (0..count)
            .map(|t| {
                let around = self.net.triangles[t].iter().flat_map(|&p| &self.net.around[p as usize]);
                let mut all: Vec<u32> = around.copied().collect();
                all.sort_unstable();
                all.dedup();
                all
            })
            .collect();
        let least = self.how.sharp.min(std::f64::consts::FRAC_PI_2).cos();
        for _ in 0..self.how.rounds {
            let even = |t: usize| {
                let mut sum = Vec3::ZERO;
                for &other in &beside[t] {
                    let like = (ups[t].dot(ups[other as usize]) - least).max(0.0);
                    sum = sum + ups[other as usize] * (like * like * sizes[other as usize]);
                }
                sum.unit().unwrap_or(ups[t])
            };
            ups = (0..count).map(even).collect();
        }
        for _ in 0..FOLLOW * 4 {
            for p in 0..self.net.points.len() {
                let own = &self.net.around[p];
                if self.net.kinds[p] != Kind::Free || own.is_empty() {
                    continue;
                }
                let here = self.net.points[p];
                let mut sum = Vec3::ZERO;
                for &t in own {
                    let [a, b, c] = self.net.place(t);
                    let up = ups[t as usize];
                    sum = sum + up * up.dot((a + b + c) / 3.0 - here);
                }
                self.net.points[p] = self.near(p, here + sum / own.len() as f64);
            }
        }
        self.hold()
    }

    /// The root of the mean square of the angles at sides that are no lines.
    fn rough(&self) -> f64 {
        let (mut sum, mut count) = (0.0, 0.0);
        for (t, beside) in crate::reduce::ground::beside(&self.net.triangles).iter().enumerate() {
            for k in 0..3 {
                let corners = self.net.triangles[t];
                let other = beside[k];
                if other == u32::MAX || (other as usize) < t || self.net.is_line(corners[k], corners[(k + 1) % 3]) {
                    continue;
                }
                let (n, m) = (normal(self.net.place(t as u32)), normal(self.net.place(other)));
                let angle = n.cross(m).length().atan2(n.dot(m));
                if angle <= self.how.sharp {
                    sum += angle * angle;
                    count += 1.0;
                }
            }
        }
        if count > 0.0 { (sum / count).sqrt() } else { 0.0 }
    }
}

/// The parts without a border: their triangles, their points, and six times their volume.
fn parts(net: &Net) -> Vec<(Vec<u32>, Vec<u32>, f64)> {
    let beside = crate::reduce::ground::beside(&net.triangles);
    let mut groups = Groups::new(net.triangles.len());
    for (t, others) in beside.iter().enumerate() {
        others.iter().filter(|&&other| other != u32::MAX).for_each(|&other| groups.join(t as u32, other));
    }
    let mut members = std::collections::BTreeMap::new();
    for t in 0..net.triangles.len() as u32 {
        members.entry(groups.of(t)).or_insert_with(Vec::new).push(t);
    }
    let is_closed = |part: &Vec<u32>| part.iter().all(|&t| !beside[t as usize].contains(&u32::MAX));
    members
        .into_values()
        .filter(is_closed)
        .map(|part| {
            let mut points: Vec<u32> = part.iter().flat_map(|&t| net.triangles[t as usize]).collect();
            points.sort_unstable();
            points.dedup();
            let size = volume(&net.points, &net.triangles, &part, net.points[points[0] as usize]);
            (part, points, size)
        })
        .collect()
}
