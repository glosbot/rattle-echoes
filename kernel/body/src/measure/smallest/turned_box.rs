// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The smallest box around bodies, over all the ways it can be turned.

use super::cloud::{Cloud, Proof, across, spread, turned};
use super::flat::{rectangle, rim};
use super::support::Reach;
use crate::measure::Bounds;
use geom::Frame;
use num::{Result, Vec2, Vec3};

/// Every pair of hull edges is tried when there are at most so many of them.
const EDGES: usize = 160;
/// So many places of each family of a pair of edges are sampled first.
const SAMPLES: usize = 24;
/// So many candidates are refined by turning, and so many directions of faces are tried.
const STARTS: usize = 16;
const WAYS: usize = 500;
/// At most so many rounds of adding exact places, and so many exact boxes in the last polish.
const ROUNDS: usize = 8;
const POLISH: usize = 180;

/// What a smallest box is smallest in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Least {
    /// The volume.
    Volume,
    /// The area of its six sides.
    Area,
}

/// A box turned in space around bodies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurnedBox {
    /// Its middle, and the directions of its sides: x along the longest, z along the shortest, right-handed.
    pub frame: Frame,
    /// The lengths along x, y and z, in mm, longest first. The box holds the exact bodies.
    pub size: Vec3,
    /// In mm³.
    pub volume: f64,
    /// Of all six sides, in mm².
    pub area: f64,
    /// No box around the bodies has a smaller volume (or area, by `Least`): the one of their convex hull.
    pub least: f64,
    /// How sure it is that no smaller box exists.
    pub proof: Proof,
}

impl TurnedBox {
    /// The box in coordinates of its own frame.
    pub fn bounds(&self) -> Bounds {
        Bounds { min: -self.size / 2.0, max: self.size / 2.0 }
    }

    /// Whether a point lies in the box or on it, up to `gap` mm outside.
    pub fn holds(&self, p: Vec3, gap: f64) -> bool {
        let local = self.frame.local(p);
        [(local.x, self.size.x), (local.y, self.size.y), (local.z, self.size.z)]
            .into_iter()
            .all(|(at, size)| at.abs() <= size / 2.0 + gap)
    }
}

/// Three directions of length 1 at right angles.
type Axes = [Vec3; 3];

#[derive(Clone, Copy)]
struct Found {
    axes: Axes,
    cost: f64,
}

struct Search {
    least: Least,
    /// The size of the whole, which puts a tiny weight on the sides of a box without volume.
    size: f64,
}

impl Search {
    fn cost(&self, [a, b, c]: [f64; 3]) -> f64 {
        let area = 2.0 * (a * b + b * c + c * a);
        match self.least {
            Least::Volume => a * b * c + 1e-10 * self.size * area + 1e-20 * self.size * self.size * (a + b + c),
            Least::Area => area + 1e-10 * self.size * (a + b + c),
        }
    }

    fn widths(points: &[Vec3], axes: Axes) -> [f64; 3] {
        axes.map(|axis| {
            let (low, high) = points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), &p| {
                let at = axis.dot(p);
                (low.min(at), high.max(at))
            });
            high - low
        })
    }

    fn of(&self, points: &[Vec3], axes: Axes) -> Found {
        Found { axes, cost: self.cost(Search::widths(points, axes)) }
    }

    /// The best box with one side along `n`: the best rectangle of the points seen along it.
    fn along(&self, points: &[Vec3], n: Vec3) -> Found {
        let (u, v) = across(n);
        let flat: Vec<Vec2> = points.iter().map(|&p| Vec2::new(u.dot(p), v.dot(p))).collect();
        let hull: Vec<Vec2> = rim(&flat).into_iter().map(|i| flat[i]).collect();
        let [depth, ..] = Search::widths(points, [n, u, v]);
        let found = rectangle(&hull, &|w, h| self.cost([depth, w, h]));
        let side = u * found.x + v * found.y;
        let side = side.unit().unwrap_or(u);
        self.of(points, [n, side, n.cross(side)])
    }

    /// Turns a box by ever smaller steps, and puts each of its sides in turn into the best rectangle, until neither
    /// makes it smaller.
    fn refine(&self, points: &[Vec3], mut best: Found) -> Found {
        let mut step = 0.05f64;
        for _ in 0..400 {
            if step < 1e-9 {
                break;
            }
            let mut better = false;
            let [a, b, c] = best.axes;
            let turns = [a, b, c, (a + b) * 0.707, (b + c) * 0.707, (c + a) * 0.707];
            for axis in turns.iter().filter_map(|t| t.unit()) {
                for angle in [step, -step] {
                    let found = self.of(points, best.axes.map(|v| turned(v, axis, angle)));
                    if found.cost < best.cost * (1.0 - 1e-13) {
                        best = found;
                        better = true;
                    }
                }
            }
            if !better {
                for k in 0..3 {
                    let found = self.along(points, best.axes[k]);
                    if found.cost < best.cost * (1.0 - 1e-12) {
                        best = found;
                        better = true;
                    }
                }
                if !better {
                    step *= 0.4;
                }
            }
        }
        best
    }

    /// The boxes of which two neighbouring sides lie on the two edges with these directions: the first side's normal
    /// turns about the first edge. Gives the best when it could be better than `than`.
    fn pair(&self, points: &[Vec3], first: Vec3, second: Vec3, than: f64) -> Option<Found> {
        let (u, v) = across(first);
        let axes = |t: f64| -> Option<Axes> {
            let (sin, cos) = t.sin_cos();
            let n = u * cos + v * sin;
            let other = n.cross(second);
            let other = other.unit().filter(|_| other.length() > 1e-6)?;
            Some([n, other, n.cross(other)])
        };
        let cost = |t: f64| axes(t).map_or(f64::INFINITY, |a| self.cost(Search::widths(points, a)));
        let step = std::f64::consts::PI / SAMPLES as f64;
        let values: Vec<f64> = (0..SAMPLES).map(|i| cost(step * i as f64)).collect();
        let mut best: Option<Found> = None;
        for i in 0..SAMPLES {
            let (before, here, after) = (values[(i + SAMPLES - 1) % SAMPLES], values[i], values[(i + 1) % SAMPLES]);
            if here > before || here > after || here > than * 1.2 {
                continue;
            }
            let (mut low, mut high) = (step * (i as f64 - 1.0), step * (i as f64 + 1.0));
            for _ in 0..40 {
                let (a, b) = (low + 0.382 * (high - low), low + 0.618 * (high - low));
                if cost(a) < cost(b) { high = b } else { low = a }
            }
            let t = if cost((low + high) / 2.0) < here { (low + high) / 2.0 } else { step * i as f64 };
            if let Some(found) = axes(t).map(|a| self.of(points, a))
                && best.is_none_or(|b| found.cost < b.cost)
            {
                best = Some(found);
            }
        }
        best
    }

    /// Good boxes of the points, the best first, and whether every pair of edges was tried.
    fn starts(&self, cloud: &Cloud, hints: &[Vec3]) -> (Vec<Found>, bool) {
        let points = &cloud.points;
        let mut found: Vec<Found> = cloud.ways(hints, WAYS).into_iter().map(|n| self.along(points, n)).collect();
        found.extend(spread(100, true).map(|n| self.along(points, n)));
        found.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        let every = cloud.edges.len() <= EDGES;
        if every {
            let mut best = found.first().map_or(f64::INFINITY, |f| f.cost);
            let edges = &cloud.edges;
            for i in 0..edges.len() {
                for j in 0..edges.len() {
                    if edges[i].cross(edges[j]).length() < 1e-9 && j <= i {
                        continue;
                    }
                    if let Some(one) = self.pair(points, edges[i], edges[j], best)
                        && one.cost < best * (1.0 + 1e-9)
                    {
                        best = best.min(one.cost);
                        found.push(one);
                    }
                }
            }
            found.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        }
        // Only boxes that differ are worth a refinement of their own.
        let mut picked: Vec<Found> = Vec::new();
        for one in found {
            let same = |p: &Found| one.axes.iter().all(|&a| p.axes.iter().any(|&b| a.cross(b).length() < 0.05));
            if !picked.iter().any(same) {
                picked.push(one);
                if picked.len() == STARTS {
                    break;
                }
            }
        }
        (picked, every)
    }
}

impl Reach<'_> {
    /// The box with the least volume, or the least area, that holds the exact bodies, over all ways to turn it.
    ///
    /// The search is that of `Proof`: every side of the convex hull, every pair of its edges when it is small, and
    /// turning from the best starts (Chang, Gorissen, Melchior 2011), on the mesh points and the exact outermost
    /// places that stick out of the box. Its sides are exact to 2e-6 mm and hold the bodies.
    pub fn smallest_box(&self, least: Least) -> Result<TurnedBox> {
        let search = Search { least, size: self.size };
        let hints = self.hints(24);
        let mut cloud = Cloud::new(self)?;
        let (starts, every) = search.starts(&cloud, &hints);
        let mut starts: Vec<Found> = starts.into_iter().map(|s| search.refine(&cloud.points, s)).collect();
        starts.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        let mut best: Option<(f64, Axes, [f64; 6])> = None;
        for _ in 0..ROUNDS {
            let axes = starts[0].axes;
            let (cost, limits, places) = self.exact(&search, axes)?;
            if best.as_ref().is_none_or(|b| cost < b.0) {
                best = Some((cost, axes, limits));
            }
            if cost <= starts[0].cost * (1.0 + 1e-9) || !cloud.add(&places, 1e-9 * self.size)? {
                break;
            }
            starts.truncate(4);
            starts = starts.iter().map(|s| search.refine(&cloud.points, search.of(&cloud.points, s.axes))).collect();
            starts.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        }
        let Some((mut cost, mut axes, mut limits)) = best else {
            return Err(num::Error::broken("no box was found"));
        };
        // A last turn by small steps on the exact bodies, where a round face leaves room.
        if cost > starts[0].cost * (1.0 + 1e-9) {
            let (mut step, mut left) = (2e-3f64, POLISH);
            while step > 1e-7 && left > 0 {
                let mut better = false;
                for axis in axes {
                    for angle in [step, -step] {
                        if left == 0 {
                            break;
                        }
                        left -= 1;
                        let tried = axes.map(|v| turned(v, axis, angle));
                        let (c, l, _) = self.exact(&search, tried)?;
                        if c < cost * (1.0 - 1e-12) {
                            (cost, axes, limits, better) = (c, tried, l, true);
                        }
                    }
                }
                if !better {
                    step *= 0.25;
                }
            }
        }
        Ok(finish(axes, limits, &cloud, least, every))
    }

    /// The box along these directions around the exact bodies: its cost, its limits and the places that bound it.
    fn exact(&self, search: &Search, axes: Axes) -> Result<(f64, [f64; 6], Vec<Vec3>)> {
        let mut limits = [0.0; 6];
        let mut places = Vec::with_capacity(6);
        for (i, axis) in axes.into_iter().enumerate() {
            let (low, high) = (self.reach(-axis)?, self.reach(axis)?);
            (limits[2 * i], limits[2 * i + 1]) = (-low.distance, high.distance);
            places.extend([low.place, high.place]);
        }
        let widths = [limits[1] - limits[0], limits[3] - limits[2], limits[5] - limits[4]];
        Ok((search.cost(widths), limits, places))
    }
}

/// The box with its sides sorted by length.
fn finish(axes: Axes, limits: [f64; 6], cloud: &Cloud, least: Least, every: bool) -> TurnedBox {
    let mut sides: [(f64, Vec3, f64); 3] = [0, 1, 2].map(|i| {
        let (low, high) = (limits[2 * i], limits[2 * i + 1]);
        ((high - low).max(0.0), axes[i], (low + high) / 2.0)
    });
    sides.sort_by(|a, b| b.0.total_cmp(&a.0));
    let origin = sides.iter().fold(Vec3::ZERO, |sum, &(_, axis, middle)| sum + axis * middle);
    let size = Vec3::new(sides[0].0, sides[1].0, sides[2].0);
    let x = sides[0].1;
    let y = sides[1].1;
    let frame = Frame { origin, x, y, z: x.cross(y) };
    let volume = size.x * size.y * size.z;
    let area = 2.0 * (size.x * size.y + size.y * size.z + size.z * size.x);
    let (value, bound) = match least {
        Least::Volume => (volume, cloud.volume),
        Least::Area => (area, cloud.area),
    };
    let proof = if value <= bound * (1.0 + 1e-6) {
        Proof::Proven
    } else if every {
        Proof::EveryEdge
    } else {
        Proof::Searched
    };
    TurnedBox { frame, size, volume, area, least: bound, proof }
}
