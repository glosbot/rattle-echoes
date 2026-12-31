// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Even triangles on the same skin: sides of one length, or shorter where the skin bends, and angles near 60 degrees.
//!
//! Long sides are halved, short ones vanish, sides are turned to give better angles, and points move to the middle of
//! their neighbours (M. Botsch, L. Kobbelt, "A remeshing approach to multiresolution modeling", 2004). Every point stays on
//! the old skin, in the smooth patch between lines where it began, and points on a line stay on that line (`old`). At
//! the end the distance between both skins is measured, and where it is too large the sides become shorter.

mod old;
mod quality;
mod refine;

pub use quality::{Quality, quality};
pub use refine::refine;

use crate::reduce::Apart;
use crate::reduce::ground::{Skin, is_within, long, normal};
use crate::reduce::net::{Keep, Kind, Net, key};
use crate::unclean::touches;
use body::Mesh;
use num::{Error, Result, Vec3};
use old::Old;
use refine::{MOST, Side};
use std::collections::{BinaryHeap, HashMap, HashSet};

/// How the triangles become even. All lengths in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Even {
    /// How long the sides should be. Most become 0.8 to 1.3 times as long.
    pub length: f64,
    /// Where the skin bends so much that triangles with sides of `length` would lie too far away, sides may become as short
    /// as this. The same as `length`: they are equal everywhere.
    pub finest: f64,
    /// No point of the new mesh lies farther than this from the old one, and no point of the old one farther from the new.
    pub within: f64,
    /// Edges where the skin bends by more than this many radians stay as they are. `PI` keeps only borders.
    pub sharp: f64,
    /// Whether the lines between triangles with different surface numbers stay, as sharp edges do.
    pub groups: bool,
}

impl Even {
    /// Sides of one length, with edges from 40 degrees on kept.
    pub fn new(length: f64, within: f64) -> Even {
        Even { length, finest: length, within, sharp: 40f64.to_radians(), groups: false }
    }
}

/// A mesh with even triangles.
#[derive(Clone, Debug, PartialEq)]
pub struct Evened {
    /// Closed where the old one was. All its points lie on the old skin. Each triangle has the surface number of the old one
    /// under its middle.
    pub mesh: Mesh,
    /// How far the new mesh (`there`) and the old one (`back`) lie from each other, over all their points, up to a
    /// hundredth of the allowed distance too large.
    pub apart: Apart,
}

/// Rounds of cutting, joining, turning and moving.
const ROUNDS: usize = 12;
/// Rounds after sides became shorter somewhere.
const MORE: usize = 5;
/// So often sides become shorter where the distance is too large, each time by this factor.
const TRIES: usize = 12;
const SHORTER: f64 = 0.75;
/// Sides longer and shorter than these parts of the wanted length are changed.
const LONG: f64 = 4.0 / 3.0;
const SHORT: f64 = 4.0 / 5.0;
/// A triangle never leans more against the old skin than the angle with this cosine.
const LEAN: f64 = 0.5;

/// Lays even triangles on a skin. The result does not cross itself; holes and parts stay as many as they are.
///
/// Refused: a mesh that crosses itself or has more than two triangles at a side ([`crate::repair`] mends both), lengths
/// that are not above 0, and a distance that sides of the finest length do not keep.
pub fn even(given: &Mesh, how: &Even) -> Result<Evened> {
    let sizes = [how.length, how.finest, how.within];
    if !sizes.iter().all(|x| *x > 0.0 && x.is_finite()) || how.finest > how.length || !(how.sharp >= 0.0) {
        return Err(Error::refused(
            "even triangles need lengths and a distance above 0, the finest no longer than the usual one, and an angle",
        ));
    }
    // The same skin with a place for a size in the middle of its long triangles, too
    let mesh = &refine(given, 2.0 * how.length)?;
    let keep = Keep { sharp: how.sharp, groups: how.groups };
    let first = Net::new(mesh, keep)?;
    if mesh.triangles.is_empty() {
        return Ok(Evened { mesh: mesh.clone(), apart: Apart::default() });
    }
    let mut old = Old::new(mesh, &first)?;
    let skin = Skin::new(mesh)?;
    old.measure(&first, how.within, [how.finest, how.length]);
    let mut work = Work::new(&old, Net::new(mesh, keep)?);
    work.rounds(&old, ROUNDS)?;
    for _ in 0..TRIES {
        let (made, feet) = work.mesh(&old);
        let bad = far(mesh, &skin, &made, &feet, how.within)?;
        let crossings = touches(&made)?;
        if bad.is_empty() && crossings.is_empty() {
            let new = Skin::new(&made)?;
            let apart = crate::reduce::between(&new, &skin, how.within)?;
            let surfaces = feet.iter().map(|&t| mesh.surfaces[t as usize]).collect();
            return Ok(Evened { mesh: Mesh { surfaces, ..made }, apart });
        }
        let mut places = bad;
        places.extend(crossings.iter().flat_map(|touch| touch.triangles).map(|t| feet[t as usize]));
        let mut points: Vec<u32> = places.iter().flat_map(|&t| mesh.triangles[t as usize]).collect();
        points.sort_unstable();
        points.dedup();
        let mut changed = false;
        for &p in &points {
            let size = &mut old.sizes[p as usize];
            let next = (*size * SHORTER).max(how.finest);
            changed |= next < *size;
            *size = next;
        }
        if !changed {
            let p = mesh.points[points[0] as usize];
            let what = if places.is_empty() || !crossings.is_empty() {
                "would cross itself, or does so already,".to_string()
            } else {
                format!("lies more than {} mm away", how.within)
            };
            return Err(Error::refused(format!(
                "with sides of {} mm the skin {what} near ({}, {}, {}); allow shorter sides there",
                how.finest, p.x, p.y, p.z
            )));
        }
        old.graded(&first);
        work.rounds(&old, MORE)?;
    }
    Err(Error::limit("even triangles near enough to the skin were not found; try shorter sides"))
}

/// The old triangles at places where one skin lies too far from the other.
fn far(mesh: &Mesh, skin: &Skin, made: &Mesh, feet: &[u32], within: f64) -> Result<Vec<u32>> {
    const STEPS: usize = 100_000;
    let new = Skin::new(made)?;
    let mut bad: Vec<u32> = (0..made.triangles.len())
        .filter(|&t| !is_within(skin, new.corners[t], within, STEPS, |_| {}))
        .map(|t| feet[t])
        .collect();
    bad.extend(
        (0..mesh.triangles.len())
            .filter(|&t| !is_within(&new, skin.corners[t], within, STEPS, |_| {}))
            .map(|t| t as u32),
    );
    Ok(bad)
}

struct Work {
    /// The surface numbers of its triangles are those of their patches.
    net: Net,
    /// The line of each point that may move along one.
    chain: Vec<u32>,
    /// The line of each side that is one between two corners.
    straight: HashMap<[u32; 2], u32>,
    /// How long sides may be at each point.
    sizes: Vec<f64>,
}

impl Work {
    fn new(old: &Old, mut net: Net) -> Work {
        net.surfaces.clone_from(&old.patch);
        Work { net, chain: old.chain.clone(), straight: old.straight.clone(), sizes: old.sizes.clone() }
    }

    /// The mesh, and the old triangle under the middle of each new one.
    fn mesh(&self, old: &Old) -> (Mesh, Vec<u32>) {
        let made = self.net.mesh();
        let foot = |(t, &patch): (&[u32; 3], &u32)| {
            let [a, b, c] = t.map(|p| made.points[p as usize]);
            old.foot(patch, (a + b + c) / 3.0).triangle
        };
        let feet = made.triangles.iter().zip(&made.surfaces).map(foot).collect();
        (made, feet)
    }

    fn rounds(&mut self, old: &Old, count: usize) -> Result<()> {
        for p in 0..self.net.points.len() as u32 {
            if !self.net.around[p as usize].is_empty() {
                self.sizes[p as usize] = self.settle(old, p, self.net.points[p as usize], old.sizes.get(p as usize)).1;
            }
        }
        for _ in 0..count {
            self.cut(old)?;
            self.join(old);
            self.turn();
            self.relax(old);
        }
        self.turn();
        Ok(())
    }

    /// The place of a point when it wants to go somewhere: on its line or in its patch, and the size there.
    fn settle(&self, old: &Old, p: u32, to: Vec3, corner: Option<&f64>) -> (Vec3, f64) {
        match self.net.kinds[p as usize] {
            // Corners are old points and keep their numbers
            Kind::Corner => (self.net.points[p as usize], corner.copied().unwrap_or(self.sizes[p as usize])),
            Kind::Line => old.on_line(self.chain[p as usize], to),
            Kind::Free => {
                let foot = old.foot(self.net.surfaces[self.net.around[p as usize][0] as usize], to);
                (foot.place, old.size(&foot))
            }
        }
    }

    fn length(&self, a: u32, b: u32) -> f64 {
        long(self.net.points[a as usize] - self.net.points[b as usize])
    }

    /// The length of a side as a part of what it should be.
    fn part(&self, a: u32, b: u32) -> f64 {
        2.0 * self.length(a, b) / (self.sizes[a as usize] + self.sizes[b as usize])
    }

    fn sides(&self, wanted: impl Fn(f64) -> bool) -> BinaryHeap<Side> {
        let mut heap = BinaryHeap::new();
        for p in 0..self.net.points.len() as u32 {
            for q in self.net.neighbours(p).into_iter().filter(|&q| q > p) {
                let length = self.part(p, q);
                if wanted(length) {
                    heap.push(Side { length, ends: [p, q] });
                }
            }
        }
        heap
    }

    /// Halves long sides, the longest first.
    fn cut(&mut self, old: &Old) -> Result<()> {
        let mut heap = self.sides(|part| part > LONG);
        while let Some(Side { ends: [a, b], .. }) = heap.pop() {
            let middle = (self.net.points[a as usize] + self.net.points[b as usize]) / 2.0;
            let mut line = u32::MAX;
            if self.net.is_line(a, b) {
                let own = [a, b].into_iter().find(|&p| self.net.kinds[p as usize] == Kind::Line);
                line = own
                    .map_or_else(|| self.straight.remove(&key(a, b)), |p| Some(self.chain[p as usize]))
                    .ok_or_else(|| Error::broken("a side between two corners lost its line"))?;
            }
            let new = self.net.split(a, b, middle);
            self.chain.push(line);
            self.sizes.push((self.sizes[a as usize] + self.sizes[b as usize]) / 2.0);
            if self.net.count > MOST {
                return Err(Error::limit(format!("sides that short make more than {MOST} triangles")));
            }
            let (place, size) = self.settle(old, new, middle, None);
            self.sizes[new as usize] = size;
            if self.may_move(old, new, place) {
                self.net.points[new as usize] = place;
            }
            for q in self.net.neighbours(new) {
                let length = self.part(new, q);
                if length > LONG {
                    heap.push(Side { length, ends: key(new, q) });
                }
            }
        }
        Ok(())
    }

    /// Whether the triangles at a point still look as the skin does when it moves there.
    fn may_move(&self, old: &Old, p: u32, to: Vec3) -> bool {
        self.net.around[p as usize].iter().all(|&t| {
            let corners = self.net.triangles[t as usize];
            let new = corners.map(|q| if q == p { to } else { self.net.points[q as usize] });
            self.fits(old, self.net.surfaces[t as usize], new)
        })
    }

    /// Whether a triangle has an area and looks as its patch does under its middle.
    fn fits(&self, old: &Old, patch: u32, [a, b, c]: [Vec3; 3]) -> bool {
        let across = normal([a, b, c]);
        let size = long(across);
        let up = old.foot(patch, (a + b + c) / 3.0).up;
        let longest = (b - a).dot(b - a).max((c - b).dot(c - b)).max((a - c).dot(a - c));
        size > 1e-6 * longest && across.dot(up) >= LEAN * size * long(up)
    }

    /// Makes the ends of short sides one point, until hardly any can be.
    fn join(&mut self, old: &Old) {
        const PASSES: usize = 20;
        for _ in 0..PASSES {
            if self.join_once(old) * 100 <= self.net.count {
                break;
            }
        }
    }

    /// The shortest first, and nothing twice. How many went.
    fn join_once(&mut self, old: &Old) -> usize {
        let mut count = 0;
        let mut sides = self.sides(|part| part < SHORT).into_sorted_vec();
        let mut touched = HashSet::new();
        for Side { ends: [a, b], .. } in sides.drain(..) {
            // What has changed waits for the next time
            if touched.contains(&a) || touched.contains(&b) || !self.net.may_join(a, b) {
                continue;
            }
            let kinds = [a, b].map(|p| self.net.kinds[p as usize]);
            let (from, to) = (self.net.points[a as usize], self.net.points[b as usize]);
            // `stays` has the kind that the new point will have
            let (stays, goes, place) = match kinds {
                [Kind::Corner, Kind::Corner] => continue,
                [Kind::Corner, _] | [Kind::Line, Kind::Free] => (a, b, from),
                [_, Kind::Corner] | [Kind::Free, Kind::Line] => (b, a, to),
                _ => (a, b, self.settle(old, a, (from + to) / 2.0, None).0),
            };
            let shared = self.net.beside(a, b);
            let mut all = self.net.neighbours(a);
            all.extend(self.net.neighbours(b));
            let size = self.sizes[stays as usize];
            let is_long = |&q: &u32| {
                q != a
                    && q != b
                    && 2.0 * long(self.net.points[q as usize] - place) > LONG * (size + self.sizes[q as usize])
            };
            let fits = |t: &u32| {
                let corners = self.net.triangles[*t as usize];
                let new = corners.map(|q| if q == a || q == b { place } else { self.net.points[q as usize] });
                self.fits(old, self.net.surfaces[*t as usize], new)
            };
            let around = [a, b].map(|p| &self.net.around[p as usize]);
            if all.iter().any(is_long) || !around.into_iter().flatten().filter(|t| !shared.contains(t)).all(fits) {
                continue;
            }
            if self.net.kinds[goes as usize] == Kind::Line && self.net.kinds[stays as usize] == Kind::Corner {
                let beyond =
                    |&q: &u32| q != stays && self.net.is_line(goes, q) && self.net.kinds[q as usize] == Kind::Corner;
                if let Some(end) = self.net.neighbours(goes).into_iter().find(beyond) {
                    self.straight.insert(key(stays, end), self.chain[goes as usize]);
                }
            }
            self.net.join(stays, goes);
            self.net.points[stays as usize] = place;
            touched.extend(all);
            count += 1;
        }
        count
    }

    /// Turns sides whose two triangles then have a larger smallest angle, until none is left.
    fn turn(&mut self) {
        const PASSES: usize = 10;
        for _ in 0..PASSES {
            let mut changed = false;
            for a in 0..self.net.points.len() as u32 {
                for b in self.net.neighbours(a).into_iter().filter(|&b| b > a) {
                    if self.net.is_line(a, b) {
                        continue;
                    }
                    let Some((pair, far)) = self.net.across(a, b) else { continue };
                    if far[0] != far[1] && self.is_better(a, b, far) && self.net.beside(far[0], far[1]).is_empty() {
                        self.net.turn(a, b, pair, far);
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }

    /// Whether the corners c and d should be joined and not a and b: the angles there add up to more than half a turn, and
    /// the four corners lie nearly flat.
    fn is_better(&self, a: u32, b: u32, [c, d]: [u32; 2]) -> bool {
        let [a, b, c, d] = [a, b, c, d].map(|p| self.net.points[p as usize]);
        let angle = |p: Vec3| (a - p).cross(b - p).length().atan2((a - p).dot(b - p));
        if angle(c) + angle(d) <= std::f64::consts::PI + 1e-6 {
            return false;
        }
        let before = [normal([a, b, c]), normal([b, a, d])];
        let after = [normal([a, d, c]), normal([d, b, c])];
        let looks = before[0].unit().unwrap_or(Vec3::ZERO) + before[1].unit().unwrap_or(Vec3::ZERO);
        after.iter().all(|up| up.dot(looks) > 0.8 * long(*up) * long(looks) && long(*up) > 0.0)
    }

    /// Moves each point towards the middle of its neighbours, along the skin or its line.
    fn relax(&mut self, old: &Old) {
        for p in 0..self.net.points.len() as u32 {
            if self.net.around[p as usize].is_empty() {
                continue;
            }
            let here = self.net.points[p as usize];
            let to = match self.net.kinds[p as usize] {
                Kind::Corner => continue,
                Kind::Line => {
                    let beside = self.net.neighbours(p).into_iter().filter(|&q| self.net.is_line(p, q));
                    let ends: Vec<u32> = beside.collect();
                    let [a, b] = ends[..] else { continue };
                    let (a, b) = (self.net.points[a as usize], self.net.points[b as usize]);
                    (a + b) / 2.0
                }
                Kind::Free => {
                    // Larger triangles for their size draw more
                    let (mut sum, mut weight) = (Vec3::ZERO, 0.0);
                    for &t in &self.net.around[p as usize] {
                        let [a, b, c] = self.net.place(t);
                        let size = self.net.triangles[t as usize].iter().map(|&q| self.sizes[q as usize]).sum::<f64>();
                        let own = long(normal([a, b, c])) / (size * size);
                        sum = sum + (a + b + c) * (own / 3.0);
                        weight += own;
                    }
                    if !(weight > 0.0) {
                        continue;
                    }
                    sum / weight
                }
            };
            for part in [1.0, 0.4] {
                let (place, size) = self.settle(old, p, here + (to - here) * part, None);
                if self.may_move(old, p, place) {
                    self.net.points[p as usize] = place;
                    self.sizes[p as usize] = size;
                    break;
                }
            }
        }
    }
}
