// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cuts a free skin by planes into charts: pieces without a hole that can be seen whole from one side, so that one surface
//! can be laid over each. Neighbours get their new points, too, so that the mesh stays closed.

use super::groups::{Group, Skin};
use super::jets::Jets;
use super::parts::Parts;
use super::planes::Flat;
use super::small::onto;
use geom::Frame;
use num::Vec3;
use std::collections::{BTreeMap, HashMap};

/// The normals of a chart lean at most so much from that of its base, in radians.
const LEAN: f64 = 1.2;
/// A free skin goes over into a known surface smoothly when the normals of both differ by less than this, in radians.
pub const SMOOTH: f64 = 0.06;
/// A cut that comes nearer to a point than this part of a side, or of the usual length of a side, goes through the point.
const SNAP: f64 = 0.2;
/// The largest part of a chart, seen from above, that may lie on its back.
const TURNED: f64 = 0.05;
/// More points than this do not fit into one surface.
const POINTS: usize = 700;
/// So many charts are the most that one mesh can have.
const MOST: usize = 600;

/// A mesh whose free skins are cut into charts.
pub struct Charts {
    pub points: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    /// The chart or the other group of each triangle.
    pub of: Vec<u32>,
    /// The group of the original mesh from which each of these comes; `true` for a free one.
    pub from: Vec<(u32, bool)>,
    /// The normals of the points of free skins, by the number of the original group.
    pub normals: HashMap<(u32, u32), Vec3>,
    /// The two points of the original mesh beside each point.
    pub homes: Vec<[u32; 2]>,
    /// The planes on which each point lies.
    on: Vec<Vec<u32>>,
    /// How long a side of the free triangles is, about.
    step: f64,
    /// So far beside the usual places lie the cuts, as a part of the size of a chart.
    shift: f64,
    /// The surfaces of the original groups.
    skins: Vec<Skin>,
    planes: Vec<Flat>,
    pub jets: BTreeMap<u32, Jets>,
}

/// What a chart looks like.
struct Look {
    triangles: Vec<u32>,
    /// The middles, normals and areas of the triangles.
    middles: Vec<(Vec3, Vec3, f64)>,
    /// Pairs of triangles of the chart that share a side, by their places in it.
    pairs: Vec<[u32; 2]>,
    /// The sides at the border.
    border: Vec<[u32; 2]>,
    points: usize,
    size: f64,
    area: f64,
}

impl Charts {
    /// The mesh with one chart for each free group. All cuts will lie beside the usual ones by `shift` of the chart's size.
    pub fn new(parts: &Parts, groups: &[Group], of: &[u32], shift: f64) -> Charts {
        let mesh = &parts.net.mesh;
        let mut charts = Charts {
            points: mesh.points.clone(),
            triangles: mesh.triangles.clone(),
            of: parts.of.iter().map(|&patch| of[patch as usize]).collect(),
            from: groups.iter().zip(0..).map(|(group, i)| (i, group.skin == Skin::Free)).collect(),
            normals: HashMap::new(),
            homes: (0..mesh.points.len() as u32).map(|i| [i, i]).collect(),
            on: vec![Vec::new(); mesh.points.len()],
            planes: Vec::new(),
            step: 0.0,
            shift,
            skins: groups.iter().map(|group| group.skin).collect(),
            jets: BTreeMap::new(),
        };
        let (mut area, mut count) = (0.0, 0);
        for (number, group) in groups.iter().enumerate().filter(|(_, group)| group.skin == Skin::Free) {
            for &patch in &group.patches {
                area += parts.patches[patch as usize].area;
                count += parts.patches[patch as usize].triangles.len();
            }
            let triangles = group.patches.iter().flat_map(|&p| parts.patches[p as usize].triangles.iter().copied());
            let mut corners: Vec<u32> =
                group.patches.iter().flat_map(|&p| parts.corners[p as usize].iter().copied()).collect();
            corners.sort_unstable();
            corners.dedup();
            let jets = Jets::new(&parts.net, triangles);
            for corner in corners {
                let (_, normal) = jets.at(mesh.points[corner as usize], &[corner], &[]);
                charts.normals.insert((number as u32, corner), normal);
            }
            charts.jets.insert(number as u32, jets);
        }
        charts.step = (2.0 * area / count.max(1) as f64).sqrt();
        charts
    }

    /// Cuts until every chart is good. Gives back whether that worked out.
    pub fn divide(&mut self) -> bool {
        let mut chart = 0;
        while chart < self.from.len() {
            if self.from[chart].1 {
                let look = self.look(chart as u32);
                if !self.is_good(chart as u32, &look) {
                    if self.from.len() >= MOST || !self.halve(chart as u32) {
                        return false;
                    }
                    continue;
                }
            }
            chart += 1;
        }
        true
    }

    /// Whether a point is a corner of the original mesh, not one of a cut.
    pub fn is_old(&self, point: u32) -> bool {
        self.homes[point as usize] == [point; 2]
    }

    fn normal(&self, group: u32, point: u32) -> Vec3 {
        self.normals.get(&(group, point)).copied().unwrap_or(Vec3::ZERO)
    }

    fn look(&self, chart: u32) -> Look {
        let own: Vec<u32> = (0..self.triangles.len() as u32).filter(|&t| self.of[t as usize] == chart).collect();
        let from = self.from[chart as usize].0;
        let mut sides: BTreeMap<[u32; 2], u32> = BTreeMap::new();
        let (mut pairs, mut points) = (Vec::new(), Vec::new());
        let mut middles = Vec::new();
        for (i, &t) in own.iter().enumerate() {
            let corners = self.triangles[t as usize];
            points.extend(corners);
            for k in 0..3 {
                let (a, b) = (corners[k], corners[(k + 1) % 3]);
                match sides.remove(&[b, a]) {
                    Some(other) => pairs.push([other, i as u32]),
                    None => {
                        sides.insert([a, b], i as u32);
                    }
                }
            }
            let [a, b, c] = corners.map(|p| self.points[p as usize]);
            let normal = corners.iter().fold(Vec3::ZERO, |sum, &p| sum + self.normal(from, p));
            let normal = normal.unit().unwrap_or(Vec3::Z);
            middles.push(((a + b + c) / 3.0, normal, (b - a).cross(c - a).length() / 2.0));
        }
        points.sort_unstable();
        points.dedup();
        let border: Vec<[u32; 2]> = sides.into_keys().collect();
        let places = || points.iter().map(|&p| self.points[p as usize]);
        let middle = places().fold(Vec3::ZERO, |sum, p| sum + p) / points.len().max(1) as f64;
        let size = 2.0 * places().map(|p| (p - middle).length()).fold(0.0, f64::max);
        let area = middles.iter().map(|m| m.2).sum();
        Look { triangles: own, middles, pairs, border, points: points.len(), size, area }
    }

    fn is_good(&self, chart: u32, look: &Look) -> bool {
        let sides = look.pairs.len() + look.border.len();
        let is_disc = look.points + look.triangles.len() == sides + 1 && !look.border.is_empty();
        is_disc && look.points <= POINTS && self.base(chart).is_some()
    }

    /// The plane over which a chart is laid out: its origin near the middle, its z along the normals. Nothing when a part
    /// of the chart is too steep over it.
    pub fn base(&self, chart: u32) -> Option<Frame> {
        let own = || self.triangles.iter().zip(&self.of).filter(|(_, of)| **of == chart).map(|(t, _)| *t);
        let mut points: Vec<u32> = own().flatten().collect();
        points.sort_unstable();
        points.dedup();
        let from = self.from[chart as usize].0;
        let normals: Vec<Vec3> = points.iter().map(|&p| self.normal(from, p)).collect();
        // The direction from which the steepest place is least steep: again and again a little towards the steepest
        let mut up = normals.iter().fold(Vec3::ZERO, |sum, n| sum + *n).unit()?;
        let steepest = |up: Vec3| normals.iter().copied().min_by(|a, b| a.dot(up).total_cmp(&b.dot(up)));
        let (mut best, mut least) = (up, steepest(up)?.dot(up));
        for step in 2..60 {
            let worst = steepest(up)?;
            up = (up + worst / f64::from(step)).unit()?;
            let most = steepest(up)?.dot(up);
            if most > least {
                (best, least) = (up, most);
            }
        }
        // Slivers beside a cut can lie on their back, but no part that counts
        let (mut turned, mut all) = (0.0, 0.0);
        for t in own() {
            let [a, b, c] = t.map(|p| self.points[p as usize]);
            let up = (b - a).cross(c - a).dot(best);
            all += up.abs();
            turned += (-up).max(0.0);
        }
        if least < LEAN.cos() || turned > TURNED * all {
            return None;
        }
        let middle = points.iter().fold(Vec3::ZERO, |sum, &p| sum + self.points[p as usize]) / points.len() as f64;
        Frame::around(middle, best)
    }

    /// Cuts a chart by the plane that serves best. False when no plane does.
    pub fn halve(&mut self, chart: u32) -> bool {
        let look = self.look(chart);
        let found = self.best(&look);
        let Some(flat) = found else { return false };
        // A cut that leaves the chart whole would come again and again
        let before = self.from.len();
        self.cut(chart, flat);
        self.from.len() > before
    }

    fn best(&self, look: &Look) -> Option<Flat> {
        // Where borders meet already
        let mut meets: HashMap<u32, Vec<u32>> = HashMap::new();
        for (t, corners) in self.triangles.iter().enumerate() {
            for p in corners {
                let around = meets.entry(*p).or_default();
                if !around.contains(&self.of[t]) {
                    around.push(self.of[t]);
                }
            }
        }
        let on_border: Vec<u32> = look.border.iter().map(|side| side[0]).collect();
        let is_corner = |p: &&u32| {
            let around = &meets[*p];
            around.len() > 2 || !self.on[**p as usize].is_empty() && self.on[**p as usize].len() > 1
        };
        let corners: Vec<Vec3> = on_border.iter().filter(is_corner).map(|&p| self.points[p as usize]).collect();

        let mut cloud = [[0.0; 3]; 3];
        let middle = look.middles.iter().fold(Vec3::ZERO, |sum, m| sum + m.0 * m.2) / look.area;
        look.middles.iter().for_each(|m| super::small::add_square(&mut cloud, m.0 - middle, m.2));
        let own = super::small::axes(cloud).map(|(_, way)| super::planes::straight(way, 0.2));
        let mut ways = vec![Vec3::X, Vec3::Y, Vec3::Z];
        for way in own {
            if ways.iter().all(|other| other.cross(way).length() > 0.2) {
                ways.push(way);
            }
        }
        let mut best: Option<(f64, Flat)> = None;
        let mut take = |flat: Flat, more: f64| {
            if let Some(score) = self.score(look, &corners, &flat)
                && best.is_none_or(|(least, _)| score + more < least)
            {
                best = Some((score + more, flat));
            }
        };
        for flat in &self.planes {
            take(*flat, -0.3);
        }
        for way in ways {
            let heights = || look.middles.iter().map(|m| m.0.dot(way));
            let (low, high) = (heights().fold(f64::MAX, f64::min), heights().fold(f64::MIN, f64::max));
            for (share, more) in
                [(0.5, 0.0), (0.43, 0.02), (0.57, 0.02), (0.36, 0.05), (0.64, 0.05), (0.28, 0.1), (0.72, 0.1)]
            {
                take(Flat { normal: way, height: low + (high - low) * (share + self.shift) }, more);
            }
        }
        best.map(|(_, flat)| flat)
    }

    /// How good the two halves would be; less is better.
    fn score(&self, look: &Look, corners: &[Vec3], flat: &Flat) -> Option<f64> {
        let above: Vec<bool> = look.middles.iter().map(|m| flat.above(m.0) > 0.0).collect();
        let upper: f64 = look.middles.iter().zip(&above).filter(|(_, above)| **above).map(|(m, _)| m.2).sum();
        let less = (upper / look.area).min(1.0 - upper / look.area);
        if less < 0.1 {
            return None;
        }
        // The pieces, and whether each is a disc: its triangles minus the sides between them, and its points
        let mut pieces = crate::unclean::Groups::new(above.len());
        let mut steep: f64 = 0.0;
        for &[a, b] in &look.pairs {
            let (a, b) = (a as usize, b as usize);
            if above[a] == above[b] {
                pieces.join(a as u32, b as u32);
            } else {
                steep = steep.max(look.middles[a].1.dot(flat.normal).abs());
            }
        }
        let mut all: BTreeMap<u32, (f64, Vec<u32>)> = BTreeMap::new();
        for i in 0..above.len() as u32 {
            let own = all.entry(pieces.of(i)).or_default();
            own.0 += look.middles[i as usize].2;
            own.1.push(i);
        }
        let mut score = 0.5 * (all.len() as f64 - 2.0) + 0.4 * (0.5 - less) + 0.8 * (steep - 0.6).max(0.0);
        let mut spread: f64 = 0.0;
        for (area, own) in all.values() {
            if *area < 0.03 * look.area {
                score += 1.0;
            }
            // How far the normals point apart: 0 when they are parallel, a half over a half ball
            let sum =
                own.iter().fold(Vec3::ZERO, |sum, &i| sum + look.middles[i as usize].1 * look.middles[i as usize].2);
            spread += (area - sum.length()) / look.area;
            score += if self.is_disc(look, own) { 0.0 } else { 1.0 };
        }
        // New corners beside old ones would leave borders without a length
        for &[a, b] in &look.border {
            let [p, q] = [a, b].map(|p| self.points[p as usize]);
            let (up, down) = (flat.above(p), flat.above(q));
            if up * down <= 0.0 && up != down {
                let crossing = p + (q - p) * (up / (up - down));
                let near = |c: &&Vec3| {
                    (**c - crossing).length() < 0.12 * look.size && flat.above(**c).abs() > 1e-9 * look.size
                };
                score += corners.iter().filter(near).count() as f64;
                // Borders that meet in a sharp corner contradict each other there
                let square = (q - p).unit().map_or(1.0, |way| way.dot(flat.normal).abs());
                score += 2.0 * (0.6 - square).max(0.0) + 12.0 * (0.35 - square).max(0.0);
            }
        }
        Some(score + 3.0 * spread)
    }

    fn is_disc(&self, look: &Look, own: &[u32]) -> bool {
        let mut sides: BTreeMap<[u32; 2], u32> = BTreeMap::new();
        let mut points: Vec<u32> = Vec::new();
        for &i in own {
            let corners = self.triangles[look.triangles[i as usize] as usize];
            points.extend(corners);
            for k in 0..3 {
                let (a, b) = (corners[k], corners[(k + 1) % 3]);
                *sides.entry([a.min(b), a.max(b)]).or_default() += 1;
            }
        }
        points.sort_unstable();
        points.dedup();
        points.len() + own.len() == sides.len() + 1 && sides.values().any(|count| *count == 1)
    }

    /// Cuts a chart along a plane, and gives each of its pieces a number.
    fn cut(&mut self, chart: u32, flat: Flat) {
        let plane = match self.planes.iter().position(|known| *known == flat) {
            Some(known) => known as u32,
            None => {
                self.planes.push(flat);
                self.planes.len() as u32 - 1
            }
        };
        let (from, _) = self.from[chart as usize];
        let own: Vec<u32> = (0..self.triangles.len() as u32).filter(|&t| self.of[t as usize] == chart).collect();
        let tiny = 1e-9
            * own.iter().map(|&t| self.points[self.triangles[t as usize][0] as usize].length()).fold(1.0, f64::max);
        let mut sides: HashMap<u32, f64> = HashMap::new();
        for p in own.iter().flat_map(|&t| self.triangles[t as usize]) {
            let above = flat.above(self.points[p as usize]);
            let is_on = self.on[p as usize].contains(&plane) || above.abs() <= tiny;
            sides.insert(p, if is_on { 0.0 } else { above });
            if is_on && !self.on[p as usize].contains(&plane) {
                self.on[p as usize].push(plane);
            }
        }
        self.snap(&own, plane, &mut sides);
        // The known surface behind each side of the border
        let mut behind: HashMap<[u32; 2], Skin> = HashMap::new();
        for (corners, &of) in self.triangles.iter().zip(&self.of) {
            let (other, is_free) = self.from[of as usize];
            for k in (0..3).filter(|_| !is_free) {
                behind.insert([corners[(k + 1) % 3], corners[k]], self.skins[other as usize]);
            }
        }
        let mut new: BTreeMap<[u32; 2], u32> = BTreeMap::new();
        for &t in &own {
            let corners = self.triangles[t as usize];
            for k in 0..3 {
                let (a, b) = (corners[k].min(corners[(k + 1) % 3]), corners[k].max(corners[(k + 1) % 3]));
                if sides[&a] * sides[&b] < 0.0 && !new.contains_key(&[a, b]) {
                    let skin = behind.get(&[corners[k], corners[(k + 1) % 3]]).copied();
                    new.insert([a, b], self.between([a, b], sides[&a] / (sides[&a] - sides[&b]), plane, from, skin));
                }
            }
        }
        let mut made: Vec<([u32; 3], u32)> = Vec::with_capacity(self.triangles.len() + 2 * new.len());
        for (corners, &of) in self.triangles.iter().zip(&self.of) {
            let at = |k: usize| {
                let (a, b) = (corners[k], corners[(k + 1) % 3]);
                new.get(&[a.min(b), a.max(b)]).copied()
            };
            pieces(*corners, [at(0), at(1), at(2)], |t| made.push((t, of)));
        }
        new.values().for_each(|&p| {
            sides.insert(p, 0.0);
        });
        (self.triangles, self.of) = made.into_iter().unzip();
        self.number(chart, &sides);
    }

    /// Points close beside a cut count as lying on it: otherwise it would leave slivers behind.
    fn snap(&mut self, own: &[u32], plane: u32, sides: &mut HashMap<u32, f64>) {
        let mut around: BTreeMap<u32, Vec<[u32; 2]>> = BTreeMap::new();
        for corners in own.iter().map(|&t| self.triangles[t as usize]) {
            (0..3).for_each(|k| {
                around.entry(corners[k]).or_default().push([corners[(k + 1) % 3], corners[(k + 2) % 3]]);
            });
        }
        for (point, others) in around {
            let above = sides[&point];
            let near = |other: u32| {
                let share = above / (above - sides[&other]);
                let long = (self.points[point as usize] - self.points[other as usize]).length();
                above * sides[&other] < 0.0 && share * long < SNAP * long.max(self.step)
            };
            // A triangle with all of its corners on the cut would belong to neither side
            let is_free = others.iter().all(|pair| pair.iter().any(|other| sides[other] != 0.0));
            if above != 0.0 && is_free && others.iter().flatten().any(|&other| near(other)) {
                sides.insert(point, 0.0);
                self.on[point as usize].push(plane);
            }
        }
    }

    /// The point in which a plane cuts a side, on the skin; beside a known surface it lies on that.
    fn between(&mut self, [a, b]: [u32; 2], share: f64, plane: u32, from: u32, known: Option<Skin>) -> u32 {
        let straight = self.points[a as usize] + (self.points[b as usize] - self.points[a as usize]) * share;
        // A side along an older cut stays in its plane
        let mut on: Vec<u32> =
            self.on[a as usize].iter().copied().filter(|p| self.on[b as usize].contains(p)).collect();
        on.push(plane);
        let flats: Vec<Flat> = on.iter().map(|&p| self.planes[p as usize]).collect();
        let [[a0, a1], [b0, b1]] = [self.homes[a as usize], self.homes[b as usize]];
        let mut homes = vec![a0, a1, b0, b1];
        homes.sort_unstable();
        homes.dedup();
        let jets = &self.jets[&from];
        let (mut place, normal) = jets.at(straight, &homes, &flats);
        let is_smooth = |skin: &Skin| skin.beside(straight).is_some_and(|(_, out)| out.cross(normal).length() < SMOOTH);
        let is_smooth = known.as_ref().is_some_and(is_smooth);
        if is_smooth {
            place = straight;
        }
        for _ in 0..3 {
            let Some((above, out)) = known.and_then(|skin| skin.beside(place)) else { break };
            let tangent = Flat { normal: out, height: place.dot(out) - above };
            // Where the skin goes over into it smoothly, only the known one counts
            if is_smooth {
                let all: Vec<(Vec3, f64)> =
                    flats.iter().chain([&tangent]).map(|flat| (flat.normal, flat.above(place))).collect();
                place = place + onto(&all, (place - straight).length() + 1.0);
            } else {
                let both: Vec<Flat> = flats.iter().copied().chain([tangent]).collect();
                place = jets.at(place, &homes, &both).0;
            }
        }
        let number = self.points.len() as u32;
        self.points.push(place);
        self.normals.insert((from, number), normal);
        let near = |p: &u32| (self.points[*p as usize] - place).length();
        homes.sort_by(|p, q| near(p).total_cmp(&near(q)).then(p.cmp(q)));
        self.homes.push([homes[0], homes[homes.len().min(2) - 1]]);
        self.on.push(on);
        number
    }

    /// The pieces of a chart on both sides of a cut: the first keeps the number.
    fn number(&mut self, chart: u32, sides: &HashMap<u32, f64>) {
        let own: Vec<u32> = (0..self.triangles.len() as u32).filter(|&t| self.of[t as usize] == chart).collect();
        let above: Vec<bool> = own
            .iter()
            .map(|&t| {
                self.triangles[t as usize]
                    .iter()
                    .map(|p| sides[p])
                    .fold(0.0, |most: f64, s| if s.abs() > most.abs() { s } else { most })
                    > 0.0
            })
            .collect();
        let mut pieces = crate::unclean::Groups::new(own.len());
        let mut open: HashMap<[u32; 2], u32> = HashMap::new();
        for (i, &t) in own.iter().enumerate() {
            let corners = self.triangles[t as usize];
            for k in 0..3 {
                let (a, b) = (corners[k], corners[(k + 1) % 3]);
                match open.get(&[b, a]) {
                    Some(&other) if above[other as usize] == above[i] => pieces.join(other, i as u32),
                    Some(_) => {}
                    None => {
                        open.insert([a, b], i as u32);
                    }
                }
            }
        }
        let mut numbers: BTreeMap<u32, u32> = BTreeMap::new();
        for (i, &t) in own.iter().enumerate() {
            let piece = pieces.of(i as u32);
            let next = if numbers.is_empty() { chart } else { self.from.len() as u32 };
            let number = *numbers.entry(piece).or_insert(next);
            if number as usize == self.from.len() {
                self.from.push(self.from[chart as usize]);
            }
            self.of[t as usize] = number;
        }
    }
}

/// A triangle whose sides may have a new point each, as triangles without such points.
fn pieces([a, b, c]: [u32; 3], new: [Option<u32>; 3], mut add: impl FnMut([u32; 3])) {
    match new {
        [None, None, None] => add([a, b, c]),
        [Some(x), None, None] => [[a, x, c], [x, b, c]].into_iter().for_each(add),
        [None, Some(_), None] => pieces([b, c, a], [new[1], None, None], add),
        [None, None, Some(_)] => pieces([c, a, b], [new[2], None, None], add),
        [Some(x), Some(y), None] => [[x, b, y], [a, x, y], [a, y, c]].into_iter().for_each(add),
        [None, Some(_), Some(_)] => pieces([b, c, a], [new[1], new[2], None], add),
        [Some(_), None, Some(_)] => pieces([c, a, b], [new[2], new[0], None], add),
        [Some(x), Some(y), Some(z)] => [[a, x, z], [x, b, y], [z, y, c], [x, y, z]].into_iter().for_each(add),
    }
}
