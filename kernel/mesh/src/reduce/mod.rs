// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Fewer triangles for the same skin, within a largest distance that holds for every point of both meshes.
//!
//! Two neighbouring points become one, again and again, always where the skin changes least (`quadric`). Before each step
//! the change is measured: no point of the new triangles may lie farther than the given distance from the first mesh, and
//! no point of the first mesh farther from the new triangles (`ground`). For that every triangle of the first mesh knows
//! which of the present ones it lies at. So the distance is kept at every moment and never only estimated.

mod apart;
pub(crate) mod ground;
pub(crate) mod net;
mod quadric;

pub use apart::{Apart, apart};

use crate::unclean::{Box3, Tree, touches};
use apart::from_to;
use body::Mesh;
use ground::{Far, Few, Skin, farthest, is_within, long, nearest, normal};
use net::{Keep, Kind, Net, key};
use num::{Error, Result, Vec3, side_of_plane};
use quadric::Quadric;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

/// What a reduced mesh has to keep. All lengths in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reduce {
    /// No point of the new mesh lies farther than this from the old one, and no point of the old one farther from the new.
    pub within: f64,
    /// As many triangles are enough: the work ends there. 0 makes as few as the distance allows. A number that the
    /// distance does not allow is refused, with the one that it does.
    pub count: usize,
    /// Edges where the skin bends by more than this many radians stay edges, and their lines keep the distance as lines.
    /// Lines whose own bend is larger keep that corner in its place. `PI` keeps only borders.
    pub sharp: f64,
    /// No new side of a triangle is longer than this. Infinite: any length.
    pub longest: f64,
    /// Whether the lines between triangles with different surface numbers stay, as sharp edges do. For meshes whose groups
    /// mean something, like colours; not where every flat side has a number of its own.
    pub groups: bool,
}

impl Reduce {
    /// As few triangles as this distance allows, with edges from 40 degrees on kept.
    pub fn within(distance: f64) -> Reduce {
        Reduce { within: distance, count: 0, sharp: 40f64.to_radians(), longest: f64::INFINITY, groups: false }
    }
}

/// A mesh with fewer triangles.
#[derive(Clone, Debug, PartialEq)]
pub struct Reduced {
    /// Closed where the old one was. Each triangle has the surface number of one that lay there.
    pub mesh: Mesh,
    /// How far the new mesh (`there`) and the old one (`back`) lie from each other: measured at the end once more, over
    /// all their points, up to a hundredth of the allowed distance too large.
    pub apart: Apart,
}

/// The measured distance is at most this part of the allowed one too large.
const NEAR: f64 = 0.01;
/// Pieces that a triangle is divided into for one question. More than that counts as too far.
const STEPS: usize = 3000;
/// A new triangle leans less than the angle with this cosine against the one it takes the place of.
const LEAN: f64 = 0.3;
/// No triangle gets thinner than this part of its longest side, unless one there was thinner before.
const THIN: f64 = 1e-3;
/// So many times places are held still where the new skin would cross itself.
const ROUNDS: usize = 12;

/// Takes away as many triangles as the distance allows. The result does not cross itself, holes and parts stay as many as
/// they are, and flat sides with straight edges stay exactly as they are.
///
/// Refused: a mesh that crosses itself or has more than two triangles at a side ([`crate::repair`] mends both), a
/// distance or a length that is not above 0, and a number of triangles that the distance does not allow.
pub fn reduce(mesh: &Mesh, how: &Reduce) -> Result<Reduced> {
    if !(how.within > 0.0 && how.within.is_finite() && how.longest > 0.0 && how.sharp >= 0.0) {
        return Err(Error::refused(
            "fewer triangles need a distance and a longest side above 0, and an angle from 0 on",
        ));
    }
    let keep = Keep { sharp: how.sharp, groups: how.groups };
    let mut net = Net::new(mesh, keep)?;
    if mesh.triangles.is_empty() {
        return Ok(Reduced { mesh: mesh.clone(), apart: Apart::default() });
    }
    let skin = Skin::new(mesh)?;
    let mut held = vec![false; mesh.points.len()];
    // Only where a first try crosses itself it is worth the time to look for that at every step
    let mut near: Option<Near> = None;
    for _ in 0..ROUNDS {
        for (kind, held) in net.kinds.iter_mut().zip(&held) {
            if *held {
                *kind = Kind::Corner;
            }
        }
        let mut work = Work::new(mesh, &skin, net, *how);
        work.near = near.as_ref();
        work.run();
        let (made, homes) = (work.net.mesh(), work.homes());
        let crossings = touches(&made)?;
        if crossings.is_empty() {
            if how.count > 0 && made.triangles.len() > how.count {
                return Err(Error::refused(format!(
                    "{} triangles are the fewest found within {} mm, not {}",
                    made.triangles.len(),
                    how.within,
                    how.count
                )));
            }
            return finished(made, &skin, how.within);
        }
        if near.is_none() {
            near = Some(Near::new(&skin));
            net = Net::new(mesh, keep)?;
            continue;
        }
        // Where the new skin still crosses itself, the old points stay in the next round
        let mut more = false;
        for t in crossings.iter().flat_map(|touch| touch.triangles) {
            for &old in &homes[t as usize] {
                for corner in mesh.triangles[old as usize] {
                    more |= !std::mem::replace(&mut held[corner as usize], true);
                }
            }
        }
        if !more {
            let t = crossings[0].triangles[0];
            let p = made.points[made.triangles[t as usize][0] as usize];
            return Err(Error::refused(format!(
                "the mesh crosses or touches itself near ({}, {}, {}); join it with itself first",
                p.x, p.y, p.z
            )));
        }
        net = Net::new(mesh, keep)?;
    }
    Err(Error::limit("fewer triangles without a skin that crosses itself were not found; try a smaller distance"))
}

fn finished(made: Mesh, skin: &Skin, within: f64) -> Result<Reduced> {
    let new = Skin::new(&made)?;
    let apart = between(&new, skin, within)?;
    if apart.most() > (1.0 + NEAR) * within {
        return Err(Error::broken(format!("a reduced mesh lies {} mm away, not within {within}", apart.most())));
    }
    Ok(Reduced { mesh: made, apart })
}

/// The boxes of the old triangles.
struct Near(Tree);

impl Near {
    fn new(skin: &Skin) -> Near {
        Near(Tree::new(skin.corners.iter().map(|corners| box_of(corners, 0.0)).collect()))
    }
}

fn box_of(corners: &[Vec3; 3], more: f64) -> Box3 {
    let mut all = Box3::of(&corners.map(|p| [p.x, p.y, p.z]));
    (0..3).for_each(|k| (all.low[k], all.high[k]) = (all.low[k] - more, all.high[k] + more));
    all
}

/// Whether a side of one triangle goes through the inside of the other.
fn cross(a: &[Vec3; 3], b: &[Vec3; 3]) -> bool {
    let goes_through = |p: Vec3, q: Vec3, t: &[Vec3; 3]| {
        let ends = [p, q].map(|p| side_of_plane(t[0], t[1], t[2], p));
        ends[0] == ends[1].reverse() && ends[0] != Ordering::Equal && {
            let round = [0, 1, 2].map(|k| side_of_plane(p, q, t[k], t[(k + 1) % 3]));
            round[0] == round[1] && round[1] == round[2]
        }
    };
    if !box_of(a, 0.0).meets(&box_of(b, 0.0)) {
        return false;
    }
    (0..3).any(|k| goes_through(a[k], a[(k + 1) % 3], b) || goes_through(b[k], b[(k + 1) % 3], a))
}

/// The distances of a new skin and an old one, as exactly as a report about this limit needs them.
pub(crate) fn between(new: &Skin, old: &Skin, within: f64) -> Result<Apart> {
    Ok(Apart { there: from_to(new, old, NEAR * within)?, back: from_to(old, new, NEAR * within)? })
}

/// Two points that may become one.
struct Pair {
    cost: f64,
    ends: [u32; 2],
    /// How often each end had changed when the cost was counted.
    ages: [u32; 2],
    place: Vec3,
    /// Another place that costs hardly more, for where the first one would fold the skin.
    spare: Option<Vec3>,
}

impl PartialEq for Pair {
    fn eq(&self, other: &Pair) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Pair {}
impl PartialOrd for Pair {
    fn partial_cmp(&self, other: &Pair) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Pair {
    /// The cheapest is the largest, for a heap that gives the largest first.
    fn cmp(&self, other: &Pair) -> Ordering {
        other.cost.total_cmp(&self.cost).then(other.ends.cmp(&self.ends)).then(other.ages.cmp(&self.ages))
    }
}

struct Work<'a> {
    skin: &'a Skin,
    near: Option<&'a Near>,
    old: &'a Mesh,
    how: Reduce,
    net: Net,
    /// Where the old points lie, so that the numbers of the quadrics stay small.
    middle: Vec3,
    /// Half the size of the mesh.
    size: f64,
    quadrics: Vec<Quadric>,
    ages: Vec<u32>,
    /// Pairs at a point that were not allowed. They are asked again when something beside them has changed.
    waiting: Vec<Vec<u32>>,
    heap: BinaryHeap<Pair>,
    /// The old triangles that lie at each present one.
    guests: Vec<Vec<u32>>,
    /// The present triangles at which each old one lies. Together they are near to all of it.
    hosts: Vec<Vec<u32>>,
    /// No point of a present triangle lies farther from the old skin.
    off: Vec<f64>,
    /// The old points along each line between two present ones.
    along: HashMap<[u32; 2], Vec<u32>>,
    /// The old point that each point on a line began as.
    firsts: Vec<u32>,
}

/// What a step will change.
struct Plan {
    place: Vec3,
    /// The triangles that stay, with their new corners.
    fan: Vec<(u32, [Vec3; 3])>,
    /// How far each of them lies from the old skin.
    off: Vec<f64>,
    /// The old triangles there, and their new hosts.
    hosts: Vec<(u32, Vec<u32>)>,
    along: Vec<([u32; 2], Vec<u32>)>,
}

impl<'a> Work<'a> {
    fn new(old: &'a Mesh, skin: &'a Skin, net: Net, how: Reduce) -> Work<'a> {
        let mut used = old.triangles.iter().flatten().map(|&p| old.points[p as usize]);
        let first = used.next().unwrap_or(Vec3::ZERO);
        let (low, high) = used.fold((first, first), |(low, high), p| {
            let low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
            (low, Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z)))
        });
        let middle = (low + high) / 2.0;
        let mut quadrics = vec![Quadric::ZERO; net.points.len()];
        for t in 0..net.triangles.len() as u32 {
            let corners = net.place(t).map(|p| p - middle);
            let across = normal(corners);
            let Some(up) = across.unit() else { continue };
            let own = Quadric::plane(corners[0], up, long(across) / 2.0);
            net.triangles[t as usize].iter().for_each(|&p| quadrics[p as usize] += own);
            // A line stays in the plane through it across the skin
            for k in 0..3 {
                let (a, b) = (net.triangles[t as usize][k], net.triangles[t as usize][(k + 1) % 3]);
                let way = corners[(k + 1) % 3] - corners[k];
                if let Some(aside) = up.cross(way).unit().filter(|_| net.is_line(a, b)) {
                    let wall = Quadric::plane(corners[k], aside, way.dot(way));
                    quadrics[a as usize] += wall;
                    quadrics[b as usize] += wall;
                }
            }
        }
        let (points, count) = (net.points.len(), net.triangles.len());
        Work {
            skin,
            near: None,
            old,
            how,
            net,
            middle,
            size: long(high - low) / 2.0,
            quadrics,
            ages: vec![0; points],
            waiting: vec![Vec::new(); points],
            heap: BinaryHeap::new(),
            guests: (0..count as u32).map(|t| vec![t]).collect(),
            hosts: (0..count as u32).map(|t| vec![t]).collect(),
            off: vec![0.0; count],
            along: HashMap::new(),
            firsts: (0..points as u32).collect(),
        }
    }

    /// For each triangle of `net.mesh()`, the old ones at it.
    fn homes(&self) -> Vec<Vec<u32>> {
        let alive = (0..self.guests.len()).filter(|&t| !self.net.gone[t]);
        alive.map(|t| self.guests[t].clone()).collect()
    }

    fn run(&mut self) {
        for p in 0..self.net.points.len() as u32 {
            for q in self.net.neighbours(p).into_iter().filter(|&q| q > p) {
                self.offer(p, q);
            }
        }
        while let Some(pair) = self.heap.pop() {
            if self.how.count > 0 && self.net.count <= self.how.count {
                break;
            }
            let [a, b] = pair.ends;
            if pair.ages != [self.ages[a as usize], self.ages[b as usize]] || self.net.beside(a, b).is_empty() {
                continue;
            }
            let plan = self.plan(a, b, pair.place).or_else(|| self.plan(a, b, pair.spare?));
            match plan {
                Some(plan) => self.step(a, b, plan),
                None => {
                    self.waiting[a as usize].push(b);
                    self.waiting[b as usize].push(a);
                }
            }
        }
    }

    /// Finds the best place for two neighbours that become one, and puts them into the heap.
    fn offer(&mut self, a: u32, b: u32) {
        let (a, b) = (a.min(b), a.max(b));
        let kinds = [a, b].map(|p| self.net.kinds[p as usize]);
        let places = [a, b].map(|p| self.net.points[p as usize] - self.middle);
        let mut sum = self.quadrics[a as usize];
        sum += self.quadrics[b as usize];
        let values = places.map(|p| sum.at(p));
        let better = usize::from(values[1] < values[0]);
        // What rounding leaves of nothing
        let nothing = 1e-13 * sum.weight * self.size * self.size;
        let is_loose = kinds == [Kind::Free; 2] || kinds == [Kind::Line; 2];
        let spare = (is_loose && values[1 - better] <= nothing).then_some(places[1 - better] + self.middle);
        let (place, value) = match kinds {
            [Kind::Corner, Kind::Corner] => return,
            [Kind::Line, Kind::Free] | [Kind::Corner, _] => (places[0], values[0]),
            [Kind::Free, Kind::Line] | [_, Kind::Corner] => (places[1], values[1]),
            _ if values[better] <= nothing => (places[better], values[better]),
            _ => {
                let middle = (places[0] + places[1]) / 2.0;
                let reach = 2.0 * long(places[1] - places[0]);
                let mut best = (places[better], values[better]);
                for p in [Some(middle), sum.lowest(middle).filter(|p| long(*p - middle) <= reach)].into_iter().flatten()
                {
                    if sum.at(p) < best.1 {
                        best = (p, sum.at(p));
                    }
                }
                best
            }
        };
        // Where all cost nothing, short sides go first
        let side = places[1] - places[0];
        let cost = value.max(0.0) + 1e-12 * side.dot(side) * sum.weight;
        let ages = [self.ages[a as usize], self.ages[b as usize]];
        self.heap.push(Pair { cost, ends: [a, b], ages, place: place + self.middle, spare });
    }

    /// Looks whether `a` and `b` may become one point at this place, and what that changes.
    fn plan(&self, a: u32, b: u32, place: Vec3) -> Option<Plan> {
        let net = &self.net;
        if !net.may_join(a, b) {
            return None;
        }
        let shared = net.beside(a, b);
        let own: Vec<u32> = net.around[a as usize]
            .iter()
            .chain(&net.around[b as usize])
            .copied()
            .filter(|t| !shared.contains(t))
            .collect();
        let before: Vec<[Vec3; 3]> = own.iter().chain(&shared).map(|&t| net.place(t)).collect();
        let is_end = |p: u32| p == a || p == b;
        let new = |t: u32| {
            net.triangles[t as usize].map(|corner| if is_end(corner) { place } else { net.points[corner as usize] })
        };
        let fan: Vec<(u32, [Vec3; 3])> = own.iter().map(|&t| (t, new(t))).collect();
        self.is_sound(&before, &fan).then_some(())?;
        let within = self.how.within;
        if self.skin.foot(place).distance > within {
            return None;
        }
        let along = self.lines(a, b, place)?;
        if self.near.is_some_and(|near| self.crosses(near, [a, b], &fan)) {
            return None;
        }
        // The new triangles from the old skin: no farther than those that go, and what lies between the two
        let known = own.iter().chain(&shared).map(|&t| self.off[t as usize]).fold(0.0, f64::max);
        let near = 0.05 * within;
        let mut step = Some(Far::default());
        if known < within {
            for (_, corners) in &fan {
                step = step.and_then(|far| farthest(&Few(&before), *corners, far, (near, within - known), 200));
            }
        }
        let sum = step.filter(|_| known < within).map_or(f64::INFINITY, |far| known + far.most);
        let off = if sum <= within {
            vec![sum; fan.len()]
        } else {
            // A large triangle lies over many old ones
            let old: usize = own.iter().chain(&shared).map(|&t| self.guests[t as usize].len()).sum();
            let steps = STEPS + 20 * old;
            let fits = |(_, corners): &(u32, [Vec3; 3])| is_within(self.skin, *corners, within, steps, |_| {});
            fan.iter().all(fits).then(|| vec![within; fan.len()])?
        };
        let hosts = self.moved(&own, &shared, &fan)?;
        Some(Plan { place, fan, off, hosts, along })
    }

    /// Whether no triangle turns over, gets too thin or too large.
    fn is_sound(&self, before: &[[Vec3; 3]], fan: &[(u32, [Vec3; 3])]) -> bool {
        let shape = |t: [Vec3; 3]| {
            let sides = [0, 1, 2].map(|k| t[(k + 1) % 3] - t[k]);
            let longest = sides.iter().map(|side| side.dot(*side)).fold(0.0, f64::max);
            (normal(t), longest)
        };
        // Twice the area over the square of the longest side is the height over that side
        let thin = |(up, longest): (Vec3, f64)| if longest > 0.0 { long(up) / longest } else { 0.0 };
        let mut allowed = f64::INFINITY;
        for (old, (_, new)) in before.iter().zip(fan) {
            let (was, is) = (shape(*old), shape(*new));
            if is.1.sqrt() > self.how.longest && is.1 > was.1 {
                return false;
            }
            let (up, down) = (was.0, is.0);
            if thin(was) > 1e-9 && up.dot(down) <= LEAN * long(up) * long(down) {
                return false;
            }
            if thin(is) < THIN {
                if allowed == f64::INFINITY {
                    allowed = before.iter().map(|t| thin(shape(*t))).fold(THIN, f64::min);
                }
                if thin(is) <= allowed.max(1e-9) {
                    return false;
                }
            }
        }
        true
    }

    /// Whether new triangles go through others that share no corner with them.
    fn crosses(&self, near: &Near, ends: [u32; 2], fan: &[(u32, [Vec3; 3])]) -> bool {
        fan.iter().any(|(own, corners)| {
            let around = box_of(corners, self.how.within);
            let mine = self.net.triangles[*own as usize];
            let mut seen = Vec::new();
            let mut found = false;
            near.0.each(&around, |old| {
                for &t in &self.hosts[old as usize] {
                    if seen.contains(&t) {
                        continue;
                    }
                    seen.push(t);
                    let theirs = self.net.triangles[t as usize];
                    let is_beside = theirs.iter().any(|p| mine.contains(p) || ends.contains(p));
                    found |= !is_beside && cross(corners, &self.net.place(t));
                }
                !found
            });
            found
        })
    }

    /// The old points along the lines that will end at the new place, when they stay near enough.
    fn lines(&self, a: u32, b: u32, place: Vec3) -> Option<Vec<([u32; 2], Vec<u32>)>> {
        let net = &self.net;
        let mut made = Vec::new();
        if net.kinds[a as usize] == Kind::Free && net.kinds[b as usize] == Kind::Free {
            return Some(made);
        }
        let own = |p: u32, q: u32| self.along.get(&key(p, q)).cloned().unwrap_or_default();
        let on = |p: u32| net.kinds[p as usize] != Kind::Free;
        // What was on the side between them, and the ends themselves, goes to every line that is left
        let mut between = if net.is_line(a, b) { own(a, b) } else { Vec::new() };
        between.extend([a, b].into_iter().filter(|&p| on(p)).map(|p| self.firsts[p as usize]));
        for p in [a, b] {
            for q in net.neighbours(p) {
                if q == a || q == b || !net.is_line(p, q) {
                    continue;
                }
                let end = net.points[q as usize];
                let is_near = |old: &u32| {
                    let old = self.old.points[*old as usize];
                    long(old - nearest(old, &[place, end, end])) <= self.how.within
                };
                let theirs = own(p, q);
                if !theirs.iter().all(is_near) {
                    return None;
                }
                let more = between.iter().filter(|old| is_near(old)).copied();
                made.push((key(a, q), theirs.iter().copied().chain(more).collect::<Vec<u32>>()));
            }
        }
        // Each point between them has to be near to one of the lines
        let is_kept = |old: &u32| {
            made.iter().any(|(_, all)| all.contains(old))
                || long(self.old.points[*old as usize] - place) <= self.how.within
        };
        between.iter().all(is_kept).then_some(made)
    }

    /// New hosts for the old triangles at the ones that go or change.
    fn moved(&self, own: &[u32], shared: &[u32], fan: &[(u32, [Vec3; 3])]) -> Option<Vec<(u32, Vec<u32>)>> {
        let mut guests: Vec<u32> = own.iter().chain(shared).flat_map(|&t| &self.guests[t as usize]).copied().collect();
        guests.sort_unstable();
        guests.dedup();
        let new: Vec<[Vec3; 3]> = fan.iter().map(|(_, corners)| *corners).collect();
        let within = self.how.within;
        let mut made = Vec::with_capacity(guests.len());
        let mut ring: Vec<u32> = Vec::new();
        for guest in guests {
            let triangle = self.skin.corners[guest as usize];
            let changes = |t: &&u32| own.contains(t) || shared.contains(t);
            let others: Vec<u32> = self.hosts[guest as usize].iter().filter(|t| !changes(t)).copied().collect();
            let mut used = others.clone();
            let mut add = |t: u32| {
                if !used.contains(&t) {
                    used.push(t);
                }
            };
            let fits = |all: &[[Vec3; 3]], numbers: &dyn Fn(u32) -> u32, add: &mut dyn FnMut(u32)| {
                is_within(&Few(all), triangle, within, STEPS, |i| add(numbers(i)))
            };
            let done = if others.is_empty() {
                fits(&new, &|i| fan[i as usize].0, &mut add)
            } else {
                let numbers: Vec<u32> = fan.iter().map(|(t, _)| *t).chain(others.iter().copied()).collect();
                let mut all = new.clone();
                all.extend(others.iter().map(|&t| self.net.place(t)));
                fits(&all, &|i| numbers[i as usize], &mut add)
            };
            if !done {
                // A strip narrower than the distance counted for the triangle beside its own: ask those around, too
                if ring.is_empty() {
                    ring = self.ring(own, shared);
                }
                let numbers: Vec<u32> =
                    fan.iter().map(|(t, _)| *t).chain(others.iter().copied()).chain(ring.iter().copied()).collect();
                let mut all = new.clone();
                all.extend(numbers[new.len()..].iter().map(|&t| self.net.place(t)));
                fits(&all, &|i| numbers[i as usize], &mut add).then_some(())?;
            }
            made.push((guest, used));
        }
        Some(made)
    }

    /// The triangles that touch those of a step but do not change.
    fn ring(&self, own: &[u32], shared: &[u32]) -> Vec<u32> {
        let corners = own.iter().chain(shared).flat_map(|&t| self.net.triangles[t as usize]);
        let mut all: Vec<u32> = corners.flat_map(|p| &self.net.around[p as usize]).copied().collect();
        all.sort_unstable();
        all.dedup();
        all.retain(|t| !own.contains(t) && !shared.contains(t));
        all
    }

    fn step(&mut self, a: u32, b: u32, plan: Plan) {
        let mut sum = self.quadrics[a as usize];
        sum += self.quadrics[b as usize];
        self.quadrics[a as usize] = sum;
        for q in self.net.neighbours(b) {
            self.along.remove(&key(b, q));
        }
        self.along.remove(&key(a, b));
        // A free point that goes onto a line stands for the point that was there
        if self.net.kinds[a as usize] == Kind::Free {
            self.firsts[a as usize] = self.firsts[b as usize];
        }
        self.net.join(a, b).iter().for_each(|&t| self.guests[t as usize] = Vec::new());
        self.net.points[a as usize] = plan.place;
        for (line, old) in plan.along {
            self.along.insert(line, old);
        }
        for ((t, _), off) in plan.fan.iter().zip(plan.off) {
            self.guests[*t as usize].clear();
            self.off[*t as usize] = off;
        }
        for (guest, hosts) in plan.hosts {
            for t in &hosts {
                if !self.guests[*t as usize].contains(&guest) {
                    self.guests[*t as usize].push(guest);
                }
            }
            self.hosts[guest as usize] = hosts;
        }
        self.ages[a as usize] += 1;
        self.ages[b as usize] += 1;
        let beside = self.net.neighbours(a);
        for &q in &beside {
            self.offer(a, q);
        }
        // What was refused beside the change may be allowed now
        for q in beside {
            for r in std::mem::take(&mut self.waiting[q as usize]) {
                if r != a && r != b && !self.net.beside(q, r).is_empty() {
                    self.waiting[r as usize].retain(|&other| other != q);
                    self.offer(q, r);
                }
            }
        }
        self.waiting[a as usize].clear();
        self.waiting[b as usize].clear();
    }
}
