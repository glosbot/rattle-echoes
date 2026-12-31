// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Places of the net that lie near the surface move onto it, and take all points around them with them. That leaves fewer
//! and better triangles.

use super::cells::{Changes, Net};
use super::grid::{Grid, Map, Node, node, place};
use super::mend::is_near;
use super::surface::{AWAY, FREE, INNER, Owner, Surface};
use num::{Result, Vec3};

/// A place moves when the surface crosses one of its sides within this part of the side.
const NEAR: f64 = 0.35;
/// So near to its ends, as a part of it, a side gets no new place.
const ENDS: f64 = 0.15;
/// A new place on a side may lie this far beside it, as a part of the side, and as far from a corner across a face: an edge
/// in the middle between the places of the net lies 0.39 away.
const ASIDE: f64 = 0.45;
/// What is left of the volume of every tetrahedron at least.
const LEFT: f64 = 0.1;
/// The area of a triangle that comes out, at least as a part of the square of its longest side: below this it is a needle.
const FULL: f64 = 0.03;

/// A triangle that turns by more than this cosine when a point moves is measured: it could cut off an edge.
const SAME: f64 = 0.97;

/// Which things belong to a place, for all places: pairs in the order of the places.
struct Lists<T> {
    pairs: Vec<(Node, T)>,
}

impl<T: Copy + Ord> Lists<T> {
    fn new(mut pairs: Vec<(Node, T)>) -> Lists<T> {
        pairs.sort_unstable();
        Lists { pairs }
    }

    fn of(&self, node: Node) -> impl Iterator<Item = T> + '_ {
        let start = self.pairs.partition_point(|pair| pair.0 < node);
        self.pairs[start..].iter().take_while(move |pair| pair.0 == node).map(|pair| pair.1)
    }
}

/// Whether a place on a side of the box would leave that side with one of these other places, `FREE` left out.
fn leaves(grid: &Grid, node: Node, owner: &Owner) -> bool {
    let (at, end) = (place(node), grid.end());
    (0..3).any(|axis| {
        let is_side = at[axis] == 0 || at[axis] == end[axis];
        is_side && owner.iter().any(|&other| other != FREE && place(other)[axis] != at[axis])
    })
}

/// What the work on one place after the other needs of all of them.
struct Work<'a> {
    grid: &'a Grid<'a>,
    limit: f64,
    /// The triangles at each point.
    around: Vec<Vec<u32>>,
    /// The number of the last place for which a point was looked at as one of its own.
    seen: Vec<u32>,
    turn: u32,
}

impl Surface {
    /// What to change in the net before the surface is looked for once more, because an edge or a corner of the surface lies
    /// just beside a face or a tetrahedron, so that one of its sides crosses the surface twice: the nearest place of the net
    /// moves there, or the side gets a new place. `false` when nothing was added to the changes.
    pub fn wishes(&self, net: &Net, changes: &mut Changes, limit: f64) -> bool {
        let grid = &net.grid;
        // Where a side lies on the edge already, because both of its ends were moved there, nothing is left to wish.
        let has_edge = |owner: &Owner, target: Vec3| {
            let on: Vec<Vec3> = owner[..kind(owner)]
                .iter()
                .filter(|node| changes.moved.contains_key(node))
                .map(|&node| grid.spot(node))
                .collect();
            (0..on.len()).any(|i| (0..i).any(|j| beside(on[j], on[i], target) <= limit))
        };
        let wanted: Vec<&(Owner, Vec3)> =
            self.beside.iter().filter(|(owner, target)| !has_edge(owner, *target)).collect();
        let mut order: Vec<(u8, f64, Node, usize)> = Vec::new();
        for (i, (owner, target)) in wanted.iter().enumerate() {
            let count = kind(owner);
            for (k, &node) in owner[..count].iter().enumerate() {
                let from = grid.spot(node);
                let others = owner[..count].iter().enumerate().filter(|(other, _)| *other != k);
                let least = others.map(|(_, &other)| (grid.spot(other) - from).length()).fold(f64::INFINITY, f64::min);
                let part = (*target - from).length() / least;
                if part < NEAR && !leaves(grid, node, owner) {
                    order.push((4 - count as u8, part, node, i));
                }
            }
            // It may lie next to a corner of the cell on the other side.
            let (nodes, width) = net.around_point(*target);
            for node in nodes.into_iter().filter(|node| !owner.contains(node)) {
                let part = (*target - grid.spot(node)).length() / width;
                if part < ASIDE && !leaves(grid, node, owner) {
                    order.push((4 - count as u8, part, node, i));
                }
            }
        }
        order.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)).then(a.3.cmp(&b.3)));
        let tets = Lists::new((0u32..).zip(&self.tets).flat_map(|(i, tet)| tet.map(|node| (node, i))).collect());
        let mut done = vec![false; wanted.len()];
        let before = changes.count();
        for (_, _, node, i) in order {
            let target = wanted[i].1;
            if !done[i] && !changes.is_known(node) && self.keeps(grid, &tets, &changes.moved, node, target) {
                changes.moved.insert(node, target);
                done[i] = true;
            }
        }

        // The others lie beside the middle part of a side: how far, the side, and where.
        let mut sides: Vec<(f64, (Node, Node), Vec3)> = Vec::new();
        for ((owner, target), _) in wanted.iter().zip(&done).filter(|(_, done)| !**done) {
            let count = kind(owner);
            let mut best: Option<(f64, (Node, Node), Vec3)> = None;
            for i in 0..count {
                for j in 0..i {
                    let ends = (owner[j], owner[i]);
                    let (from, way) = (grid.spot(ends.0), grid.spot(ends.1) - grid.spot(ends.0));
                    let part = (*target - from).dot(way) / way.dot(way);
                    let off = (*target - from - way * part).length() / way.length();
                    if part > ENDS && part < 1.0 - ENDS && off < best.map_or(ASIDE, |best| best.0) {
                        best = Some((off, ends, *target));
                    }
                }
            }
            sides.extend(best);
        }
        sides.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let end = grid.end();
        // Two new places in one tetrahedron could turn it over: the second one waits for the next pass.
        let mut busy: Map<Node, ()> = Map::default();
        for (_, (a, b), target) in sides {
            if busy.contains_key(&a) || busy.contains_key(&b) {
                continue;
            }
            let (from, to) = (place(a), place(b));
            // The way across the square between a small cell and a large one: the other way may be enough.
            let is_across = (0..3).filter(|&axis| from[axis] != to[axis]).count() == 2
                && !(0..3).any(|axis| from[axis] == to[axis] && (from[axis] == 0 || from[axis] == end[axis]));
            if is_across && !changes.across.contains_key(&(a, b)) {
                changes.across.insert((a, b), ());
                busy.extend([(a, ()), (b, ())]);
                continue;
            }
            // The smallest cells leave no number between two of their places.
            let is_even = (0..3).all(|axis| (from[axis] + to[axis]) % 2 == 0);
            let middle = node(std::array::from_fn(|axis| (from[axis] + to[axis]) / 2));
            let is_near_side = (0..3).any(|axis| {
                let at = [grid.point(middle), target].map(|p| [p.x, p.y, p.z][axis]);
                from[axis] == to[axis] && (from[axis] == 0 || from[axis] == end[axis]) && at[0] != at[1]
            });
            if is_even && !is_near_side && !changes.is_known(middle) {
                changes.moved.insert(middle, target);
                changes.sides.insert((a, b), middle);
                busy.extend([(a, ()), (b, ())]);
            }
        }
        changes.count() > before
    }

    /// Which changes to take back, because a tetrahedron turned over with them, or nearly: one for each of these, a new
    /// place on a side before one that was moved.
    pub fn turned(&self, grid: &Grid, changes: &Changes) -> Vec<Node> {
        let is_bad = |tet: &&[Node; 4]| {
            tet.iter().any(|&node| grid.is_moved(node))
                && !(volume(tet.map(|node| grid.spot(node))) > LEFT * volume(tet.map(|node| grid.point(node))))
        };
        let added: Map<Node, ()> = changes.sides.values().map(|&node| (node, ())).collect();
        let last = |tet: &[Node; 4]| {
            let moved = tet.iter().copied().filter(|&node| grid.is_moved(node));
            moved.max_by_key(|node| (added.contains_key(node), *node))
        };
        let mut nodes: Vec<Node> = self.tets.iter().filter(is_bad).filter_map(last).collect();
        nodes.sort_unstable();
        nodes.dedup();
        nodes
    }

    /// Whether all tetrahedra at a place keep enough of their volume when it moves to a target.
    fn keeps(&self, grid: &Grid, tets: &Lists<u32>, moved: &Map<Node, Vec3>, node: Node, target: Vec3) -> bool {
        tets.of(node).all(|tet| {
            let corners = self.tets[tet as usize];
            let old = volume(corners.map(|corner| grid.point(corner)));
            let now = |corner: Node| moved.get(&corner).copied().unwrap_or_else(|| grid.spot(corner));
            volume(corners.map(|corner| if corner == node { target } else { now(corner) })) > LEFT * old
        })
    }

    /// Moves as many places as it can. Each move is a step that keeps the mesh closed: the triangles around the points that
    /// come together have to form one disc, whose border then gets one new middle. No tetrahedron may turn over, so the
    /// mesh does not run through itself afterwards either. Corners of the surface come first, then its edges.
    pub fn snap(&mut self, grid: &Grid, limit: f64) -> Result<()> {
        let owned = (0u32..).zip(&self.owners);
        let owned =
            owned.flat_map(|(i, owner)| owner.iter().take_while(|&&node| node != FREE).map(move |&node| (node, i)));
        let points = Lists::new(owned.collect());
        let tets = Lists::new((0u32..).zip(&self.tets).flat_map(|(i, tet)| tet.map(|node| (node, i))).collect());
        let mut around: Vec<Vec<u32>> = vec![Vec::new(); self.points.len()];
        for (i, t) in (0u32..).zip(&self.triangles) {
            t.iter().for_each(|&corner| around[corner as usize].push(i));
        }

        // Corners, folds, crossings; and among them the nearest first.
        let mut order: Vec<(u8, f64, Node, u32)> = Vec::new();
        for (i, owner) in (0u32..).zip(&self.owners) {
            let count = kind(owner);
            let places = owner.map(|node| if node == FREE { Vec3::ZERO } else { grid.spot(node) });
            for k in (0..count).filter(|_| count > 1) {
                let others = (0..count).filter(|&other| other != k);
                let least = others.map(|other| (places[other] - places[k]).length()).fold(f64::INFINITY, f64::min);
                let part = (self.points[i as usize] - places[k]).length() / least;
                if part < NEAR {
                    order.push((4 - count as u8, part, owner[k], i));
                }
            }
        }
        order.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)).then(a.3.cmp(&b.3)));

        // Where a place of the net has gone, and which points were taken along.
        let mut moved: Map<Node, Vec3> = Map::default();
        let mut taken = vec![false; self.points.len()];
        let mut work = Work { grid, limit, around, seen: vec![0; self.points.len()], turn: 0 };
        for (_, _, own_place, point) in order {
            let node = own_place;
            if moved.contains_key(&node) || taken[point as usize] {
                continue;
            }
            let owner = self.owners[point as usize];
            if leaves(grid, node, &owner) {
                continue;
            }
            let own: Vec<u32> = points.of(node).filter(|&point| !taken[point as usize]).collect();
            // A corner or an edge near a place is not given away for a point beside it.
            let target = self.crossings.get(point as usize).copied().unwrap_or(self.points[point as usize]);
            if own.iter().any(|&other| kind(&self.owners[other as usize]).max(2) > kind(&owner)) {
                // But the crossings that keep a little away from a place on the surface come together there.
                let from = grid.spot(node);
                let is_here = |&other: &u32| {
                    let owner = &self.owners[other as usize];
                    let far = owner.iter().filter(|&&end| end != FREE && end != node).map(|&end| grid.spot(end) - from);
                    let far = far.map(|way| way.length()).fold(0.0, f64::max);
                    kind(owner) <= 2 && (self.points[other as usize] - from).length() <= 1.5 * AWAY * far
                };
                let here: Vec<u32> = own.iter().copied().filter(is_here).collect();
                if here.len() > 1 && here.contains(&point) && self.gather(&here, point, target, false, &mut work)? {
                    here.iter().for_each(|&point| taken[point as usize] = true);
                }
                continue;
            }
            if self.keeps(grid, &tets, &moved, node, target)
                && self.gather(&own, point, target, kind(&owner) > 2, &mut work)?
            {
                own.iter().for_each(|&point| taken[point as usize] = true);
                moved.insert(node, target);
            }
        }
        Ok(())
    }

    /// Makes one point of several, if what is around them allows it: `first`, which is one of them, at `target`. Where
    /// there is an edge the new triangles are measured.
    fn gather(&mut self, own: &[u32], first: u32, target: Vec3, is_edge: bool, work: &mut Work) -> Result<bool> {
        work.turn += 1;
        own.iter().for_each(|&point| work.seen[point as usize] = work.turn);
        let mut near: Vec<u32> = own.iter().flat_map(|&point| work.around[point as usize].iter().copied()).collect();
        near.sort_unstable();
        near.dedup();
        near.retain(|&i| self.triangles[i as usize][0] != self.triangles[i as usize][1]);
        let is_own = |corner: u32| work.seen[corner as usize] == work.turn;
        // The triangles that stay, turned so that the corner which moves comes first.
        let mut stay: Vec<(u32, [u32; 3])> = Vec::with_capacity(near.len());
        for &i in &near {
            let t = self.triangles[i as usize];
            if t.iter().filter(|&&corner| is_own(corner)).count() == 1 {
                let k = t.iter().position(|&corner| is_own(corner)).unwrap_or(0);
                stay.push((i, [t[k], t[(k + 1) % 3], t[(k + 2) % 3]]));
            }
        }
        if stay.len() < 3 {
            return Ok(false);
        }
        // Their outer sides have to be one ring that comes to each of its points once.
        let (start, mut at) = (stay[0].1[1], stay[0].1[2]);
        let mut steps = 1;
        while at != start {
            let mut next = stay.iter().filter(|(_, t)| t[1] == at);
            match (next.next(), next.next()) {
                (Some((_, t)), None) if steps < stay.len() => at = t[2],
                _ => return Ok(false),
            }
            steps += 1;
        }
        if steps != stay.len() {
            return Ok(false);
        }
        let mut mean = [Vec3::ZERO; 7];
        let group = |i: u32| if self.sides[i as usize] == INNER { 6 } else { usize::from(self.sides[i as usize]) };
        let area = |t: [Vec3; 3]| (t[1] - t[0]).cross(t[2] - t[0]);
        for &i in &near {
            let own = area(self.triangles[i as usize].map(|corner| self.points[corner as usize]));
            mean[group(i)] = mean[group(i)] + own;
        }
        for &(i, corners) in &stay {
            let [k, a, b] = corners.map(|corner| self.points[corner as usize]);
            let (old, new) = (area([k, a, b]), area([target, a, b]));
            let full = |area: Vec3, middle: Vec3| {
                let longest = (a - middle).length().max((b - middle).length()).max((b - a).length());
                area.length() / (longest * longest)
            };
            let along = |one: Vec3, other: Vec3| match (one.unit(), other.unit()) {
                (Some(one), Some(other)) => one.dot(other),
                _ => 0.0,
            };
            let is_turned = along(new, mean[group(i)]) < 0.3 && along(new, old) < 0.7;
            if is_turned || full(new, target) < FULL.min(full(old, k) / 2.0) {
                return Ok(false);
            }
            if group(i) == 6 && (is_edge || along(new, old) < SAME) {
                let normal = new.unit().unwrap_or(Vec3::Z);
                if !is_near(work.grid, (target + a + b) / 3.0, normal, work.limit)? {
                    return Ok(false);
                }
            }
        }
        for &i in &near {
            self.triangles[i as usize] = [0; 3];
        }
        for &(i, [_, a, b]) in &stay {
            self.triangles[i as usize] = [first, a, b];
        }
        self.points[first as usize] = target;
        work.around[first as usize] = stay.into_iter().map(|(i, _)| i).collect();
        Ok(true)
    }
}

/// How many places of the net hold a point.
fn kind(owner: &Owner) -> usize {
    owner.iter().filter(|&&node| node != FREE).count()
}

/// How far a place is from the line between two others.
fn beside(from: Vec3, to: Vec3, place: Vec3) -> f64 {
    let way = to - from;
    let part = ((place - from).dot(way) / way.dot(way)).clamp(0.0, 1.0);
    (place - from - way * part).length()
}

pub fn volume([a, b, c, d]: [Vec3; 4]) -> f64 {
    (b - a).cross(c - a).dot(d - a)
}
