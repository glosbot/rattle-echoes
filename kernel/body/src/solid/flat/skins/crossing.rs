// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where the skins of two bodies cross, end and touch.

use super::super::{APART, SAME};
use super::{EVEN, Skins, Spot};
use crate::solid::TOLERANCE;
use num::Vec3;
use std::collections::BTreeSet;

/// Surfaces that cross with a smaller sine touch: nobody can say where.
const TOUCH: f64 = 1e-6;
/// Less than this, in mm, no skin comes through another one.
const DIP: f64 = 1e-7;
/// Between two points at this distance, in mm, a surface shows how it bends.
const STEP: f64 = 1e-4;

/// Where the border goes through the way from one point to another: the part of the way, the place and what lies there.
pub type Crossing = (f64, Vec3, Spot);

impl Skins<'_> {
    /// Where on the way from one point to another the skin of the first one goes over into that of the second one. `None`
    /// when it cannot be told.
    ///
    /// Where a body has an edge and both skins are the same there, this edge is the border. Otherwise it is where the
    /// surfaces cross. Both points can lie on an edge that a body had before, beside the surfaces `rims`.
    pub fn crossing(
        &self,
        ends: [Vec3; 2],
        ways: [Vec3; 2],
        here: [&BTreeSet<u32>; 2],
        tops: [&BTreeSet<u32>; 2],
        rims: &[u32],
    ) -> Option<Crossing> {
        let way = (ways[0] + ways[1]).unit()?;
        let mut range = [0.0, 1.0];
        for k in 0..2 {
            if !tops[k].is_disjoint(here[1 - k]) {
                continue;
            }
            let (t, edge) = self.end(ends, k, tops[k], way)?;
            if let Some((p, rim)) = edge {
                let spot = self.spot(p, way, &[rim])?;
                if tops.iter().all(|top| !top.is_disjoint(&spot.top)) {
                    return Some((t, p, spot));
                }
            }
            range[1 - k] = t;
        }
        if range[0] >= range[1] {
            // Both end in one place: an edge between two faces of one body
            let more = 10.0 * APART / (ends[1] - ends[0]).length();
            range = [(range[1] - more).max(0.0), (range[0] + more).min(1.0)];
        }
        // A skin that ends where another one begins plays no part on the way to it
        let own = [0, 1].map(|k| tops[k].intersection(here[1 - k]).copied().collect::<BTreeSet<u32>>());
        let own = [0, 1].map(|k| if own[k].is_empty() { tops[k].clone() } else { own[k].clone() });
        let pairs = tops[0].iter().flat_map(|&a| tops[1].iter().map(move |&b| [a, b].map(|one| BTreeSet::from([one]))));
        let is_there =
            |found: &Crossing, tops: &[BTreeSet<u32>; 2]| tops.iter().all(|top| !top.is_disjoint(&found.2.top));
        self.even(ends, range, way, &own, rims).or_else(|| {
            pairs
                .into_iter()
                .find_map(|pair| self.even(ends, range, way, &pair, rims).filter(|found| is_there(found, &pair)))
        })
    }

    /// Where two skins are equally high in a range of the way from one point to another.
    fn even(
        &self,
        ends: [Vec3; 2],
        range: [f64; 2],
        way: Vec3,
        tops: &[BTreeSet<u32>; 2],
        rims: &[u32],
    ) -> Option<Crossing> {
        let at = |t: f64| ends[0] + (ends[1] - ends[0]) * t;
        let gap = |t: f64| Some(self.best(&tops[0], at(t), way)?.0 - self.best(&tops[1], at(t), way)?.0);
        let ([mut low, mut high], mut last) = ([(range[0], gap(range[0])?), (range[1], gap(range[1])?)], 0);
        // In a dent of one body the skin is the one that counts less
        let turned = low.1 < 0.0 && high.1 > 0.0;
        if low.1 * high.1 >= 0.0 {
            return None;
        }
        for _ in 0..100 {
            // The straight line between both, where the end that stays too long counts half
            let t = (low.0 * high.1 - high.0 * low.1) / (high.1 - low.1);
            let middle = (t, gap(t)?);
            if middle.1.abs() < 1e-3 * EVEN || high.0 - low.0 < 1e-14 {
                low = middle;
                break;
            }
            if (middle.1 > 0.0) != turned {
                low = middle;
                high.1 *= if last == 1 { 0.5 } else { 1.0 };
                last = 1;
            } else {
                high = middle;
                low.1 *= if last == -1 { 0.5 } else { 1.0 };
                last = -1;
            }
        }
        let mut p = at(low.0);
        let [a, b] = [self.best(&tops[0], p, way)?, self.best(&tops[1], p, way)?];
        let mut spot = self.spot(p, way, rims)?;
        let best = self.best(&spot.top, p, way)?.0;
        if turned && spot.top.is_disjoint(&tops[0]) && spot.top.is_disjoint(&tops[1]) {
            return None;
        }
        if best - a.0.max(b.0) <= EVEN {
            let [one, two] = [self.height(a.1, p, way)?.1, self.height(b.1, p, way)?.1];
            if one.cross(two).length() < TOUCH {
                return None;
            }
            let rim = spot.rims.first().copied();
            let on: Vec<u32> = [a.1, b.1].into_iter().chain(rim).collect();
            let place = |on: &[u32]| self.place(on, p, 10.0 * APART);
            // Where they hardly cross, the point can be anywhere on both
            p = place(&on).or_else(|| place(&on[..2])).or_else(|| place(&on[..1]))?;
            spot.top.extend([a.1, b.1]);
        }
        Some((low.0, p, spot))
    }

    /// Where a skin ends on the way between two points, seen from the one with the number `k`: the part of the way, and
    /// the place and the surface in which it ends. Without these it goes on, but too far away to matter.
    fn end(&self, ends: [Vec3; 2], k: usize, skin: &BTreeSet<u32>, way: Vec3) -> Option<(f64, Option<(Vec3, u32)>)> {
        let step = ends[1] - ends[0];
        let at = |t: f64| ends[0] + step * t;
        let layer = |t: f64| {
            let layers = self.layers(at(t), way, &[])?;
            Some(layers.into_iter().find(|layer| !layer.own.is_disjoint(skin)))
        };
        let [mut inside, mut outside] = [k as f64, 1.0 - k as f64];
        let mut found = layer(inside)??;
        while (outside - inside).abs() * step.length() > TOLERANCE {
            let middle = (inside + outside) / 2.0;
            match layer(middle)? {
                Some(layer) => (inside, found) = (middle, layer),
                None => outside = middle,
            }
        }
        // The one beside which the way runs is not the one that ends it
        let far = |rim: u32| {
            let (off, normal) = self.off(rim, at(inside))?;
            let across = normal.dot(step);
            (off.abs() <= APART && across.abs() > TOUCH * step.length()).then(|| ((off / across).abs(), rim))
        };
        let rim = found.steep.iter().filter_map(|&rim| far(rim)).min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, rim)) = rim else { return Some((inside, None)) };
        let mut t = inside;
        for _ in 0..20 {
            let (off, normal) = self.off(rim, at(t))?;
            let more = off / normal.dot(step);
            t -= more;
            if !((t - inside).abs() * step.length() <= 3.0 * APART) {
                return None;
            }
            if more.abs() < 1e-14 {
                break;
            }
        }
        let surface = self.best(&found.own, at(t), way)?.1;
        (t > 0.0 && t < 1.0).then_some((t, Some((self.place(&[surface, rim], at(t), 10.0 * APART)?, rim))))
    }

    /// The place where another skin comes the farthest through the one that counts at both ends of a way.
    pub fn dip(&self, ends: [Vec3; 2], spots: [&Spot; 2]) -> Option<(Vec3, Spot)> {
        let mut shared = spots[0].top.intersection(&spots[1].top);
        let (Some(&own), None) = (shared.next(), shared.next()) else { return None };
        let way = (spots[0].way + spots[1].way).unit()?;
        let at = |t: f64| ends[0] + (ends[1] - ends[0]) * t;
        let own = BTreeSet::from([own]);
        for &other in spots[0].here.union(&spots[1].here).filter(|other| !own.contains(other)) {
            let mut range = [0.0, 1.0];
            let others = BTreeSet::from([other]);
            let gap = |t: f64| Some(self.best(&own, at(t), way)?.0 - self.best(&others, at(t), way)?.0);
            // Where a skin ends is a long search. A surface that stays below the other one all the way ends nowhere above it
            let stays = |least: f64| [0.0, 0.5, 1.0, least].into_iter().all(|t| gap(t).is_some_and(|gap| gap >= -DIP));
            if lowest(gap).is_some_and(stays) {
                continue;
            }
            for k in 0..2 {
                if !spots[k].here.contains(&other) {
                    range[k] = self.end(ends, 1 - k, &BTreeSet::from([other]), way).map_or(range[k], |end| end.0);
                }
            }
            let part = |t: f64| range[0] + (range[1] - range[0]) * t;
            let Some(lowest) = lowest(|t| gap(part(t))).map(part) else { continue };
            if gap(lowest).is_some_and(|gap| gap < -DIP)
                && let Some(spot) = self.spot(at(lowest), way, &[])
                && spot.top.is_disjoint(&own)
            {
                return Some((at(lowest), spot));
            }
        }
        None
    }

    /// Where in or beside a triangle two surfaces lie on each other in the same direction, if they do: from `start` on.
    ///
    /// Two skins that cross there do so in two borders that go through this one point.
    pub fn touch(&self, corners: [Vec3; 3], start: Vec3, pair: [u32; 2], way: Vec3) -> Option<Vec3> {
        let x = (corners[1] - corners[0]).unit()?;
        let y = way.cross(x).unit()?;
        // How the distance between both grows along x and y
        let slope = |p: Vec3| {
            let [a, b] = [self.height(pair[0], p, way)?.1, self.height(pair[1], p, way)?.1];
            let more = b / b.dot(way) - a / a.dot(way);
            Some([more.dot(x), more.dot(y)])
        };
        let size = (0..3).map(|k| (corners[(k + 1) % 3] - corners[k]).length()).fold(0.0, f64::max);
        let mut place = start;
        for _ in 0..20 {
            // How the slope itself changes, towards two of the corners: past the end of a surface nothing would change
            let to = corners.map(|corner| (corner - place).unit().unwrap_or(Vec3::ZERO));
            let wide = |k: &usize| to[*k].cross(to[(*k + 1) % 3]).length();
            let k = (0..3).max_by(|a, b| wide(a).total_cmp(&wide(b)))?;
            let [one_way, other_way] = [to[k], to[(k + 1) % 3]];
            let here = slope(place)?;
            let [one, two] = [slope(place + one_way * STEP)?, slope(place + other_way * STEP)?];
            let bend = [one, two].map(|near| [0, 1].map(|k| (near[k] - here[k]) / STEP));
            let area = bend[0][0] * bend[1][1] - bend[0][1] * bend[1][0];
            let largest = bend.iter().flatten().fold(0.0f64, |most, value| most.max(value.abs()));
            if area.abs() <= 1e-3 * largest * largest {
                return None;
            }
            let along = (here[1] * bend[1][0] - here[0] * bend[1][1]) / area;
            let across = (here[0] * bend[0][1] - here[1] * bend[0][0]) / area;
            let step = one_way * along + other_way * across;
            if (place + step - start).length() > (2.0 * size).max(10.0 * APART) {
                return None;
            }
            // On the surfaces, so that it does not depend on the way from where it is seen, and not past the end of one
            place = pair.iter().fold(place + step, |p, &surface| {
                let foot = self.ground(surface).nearest(p);
                self.surfaces[surface as usize].point(foot.u, foot.v)
            });
            if step.length() < TOLERANCE {
                let [a, b] = pair.map(|surface| self.height(surface, place, way));
                return ((a?.0 - b?.0).abs() <= SAME).then_some(place);
            }
        }
        None
    }

    /// The place on some surfaces beside a point: the point itself where it lies on them already, or at a corner of more
    /// than three.
    pub fn on(&self, surfaces: &BTreeSet<u32>, p: Vec3) -> Option<Vec3> {
        let is_on = |surface: &u32| self.off(*surface, p).is_some_and(|(off, _)| off.abs() <= TOLERANCE);
        if surfaces.len() > 3 || surfaces.iter().all(is_on) {
            return Some(p);
        }
        self.place(&surfaces.iter().copied().collect::<Vec<u32>>(), p, 10.0 * APART)
    }

    /// The place on up to three surfaces beside a point.
    pub fn place(&self, surfaces: &[u32], start: Vec3, reach: f64) -> Option<Vec3> {
        let (mut p, mut last) = (start, f64::INFINITY);
        for _ in 0..30 {
            let (mut normals, mut off) = ([Vec3::ZERO; 3], [0.0; 3]);
            for (i, &surface) in surfaces.iter().enumerate() {
                (off[i], normals[i]) = self.off(surface, p)?;
            }
            let step = if surfaces.len() == 1 {
                normals[0] * -off[0]
            } else {
                if surfaces.len() == 2 {
                    normals[2] = normals[0].cross(normals[1]).unit()?;
                }
                let [a, b, c] = normals;
                let volume = a.cross(b).dot(c);
                if volume.abs() < TOUCH {
                    return None;
                }
                (b.cross(c) * off[0] + c.cross(a) * off[1] + a.cross(b) * off[2]) / -volume
            };
            p = p + step;
            let size = step.length();
            if (p - start).length() > reach {
                return None;
            }
            if size < 1e-12 || size < TOLERANCE && size >= last / 2.0 {
                return (off[..surfaces.len()].iter().all(|off| off.abs() < TOLERANCE)).then_some(p);
            }
            last = size;
        }
        None
    }
}

/// Where between 0 and 1 a gap is the smallest: the lowest place of the parabola through its ends and its middle, or the
/// middle where that is not in between.
fn lowest(gap: impl Fn(f64) -> Option<f64>) -> Option<f64> {
    let (from, middle, to) = (gap(0.0)?, gap(0.5)?, gap(1.0)?);
    let bend = 2.0 * (from + to - 2.0 * middle);
    let lowest = (3.0 * from + to - 4.0 * middle) / (2.0 * bend);
    Some(if bend > 0.0 && lowest > 0.02 && lowest < 0.98 { lowest } else { 0.5 })
}
