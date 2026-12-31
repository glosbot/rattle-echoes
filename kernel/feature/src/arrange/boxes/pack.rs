// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The problem in the form that the search uses, and one greedy placement of the pieces in a given order.
//!
//! The gap is put into the pieces: a piece of size d takes d + g along the axes where the gap holds, and a container
//! of inner size L with walls w offers L - 2 w + g. Then the pieces only must not overlap.

use super::{Arrangement, Box3, Container, Filled, Packing, PlacedBox, Pose, Poses};
use num::{Error, Matrix, Result, Vec3};

/// Rounding that a sum of lengths may be off, in millimetres.
pub const EPS: f64 = 1e-7;
/// The share of a base that may be missing by rounding.
const SHARE_EPS: f64 = 1e-9;

/// One way a kind of piece may stand.
#[derive(Clone, Copy, Debug)]
pub struct Turned {
    pub pose: Pose,
    /// Its sizes along x, y and z.
    pub size: [f64; 3],
}

#[derive(Clone, Debug)]
pub struct Item {
    pub turned: Vec<Turned>,
    pub size: [f64; 3],
    pub count: u32,
    pub fragile: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Bin {
    pub kind: usize,
    /// The room for the inflated pieces.
    pub room: [f64; 3],
    /// Inner size of the container.
    pub size: [f64; 3],
    pub open: Option<usize>,
}

/// Everything about a call that does not change during the search.
#[derive(Clone, Debug)]
pub struct Problem {
    pub items: Vec<Item>,
    pub bins: Vec<Bin>,
    /// What each size of a piece grows by.
    pub inflate: [f64; 3],
    /// The distance of the lowest inner place from the lowest inner corner of a container.
    pub start: [f64; 3],
    pub support: f64,
    /// Flat rectangles: the height is only a placeholder.
    pub flat: bool,
}

/// A piece in a bin: its lowest corner (without the walls), its sizes, its kind and copy.
#[derive(Clone, Copy, Debug)]
pub struct Put {
    pub item: usize,
    pub copy: u32,
    pub turned: usize,
    pub at: [f64; 3],
    pub size: [f64; 3],
}

/// The result of one greedy placement.
#[derive(Clone, Debug, Default)]
pub struct Layout {
    /// Per bin number (index into `Problem::bins`), its pieces; only bins that were opened.
    pub bins: Vec<(usize, Vec<Put>)>,
    pub left: Vec<(usize, u32)>,
}

/// How the place for a piece is chosen among all the free ones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rule {
    /// The lowest along the first of these axes, then the second, then the third.
    Low([usize; 3]),
    /// The free space that the piece fills best along one axis.
    ShortSide,
    /// The smallest free space.
    Small,
}

pub const RULES: [Rule; 5] =
    [Rule::Low([2, 1, 0]), Rule::Low([0, 2, 1]), Rule::Low([1, 2, 0]), Rule::ShortSide, Rule::Small];

/// The pieces in the order in which they are placed, and which orientation each must have (`None`: any).
#[derive(Clone, Debug)]
pub struct Order {
    pub pieces: Vec<(usize, u32)>,
    pub fixed: Vec<Option<usize>>,
    pub rule: Rule,
}

#[derive(Clone, Copy)]
struct Space {
    lo: [f64; 3],
    hi: [f64; 3],
}

struct Open {
    bin: usize,
    spaces: Vec<Space>,
    put: Vec<Put>,
    /// Kinds and orientations that found no room since the last box was put here: no need to look again.
    failed: Vec<(usize, Option<usize>)>,
    /// The room that the pieces have not taken.
    rest: f64,
}

impl Open {
    fn new(bin: usize, room: [f64; 3]) -> Open {
        let spaces = vec![Space { lo: [0.0; 3], hi: room }];
        Open { bin, spaces, put: Vec::new(), failed: Vec::new(), rest: room[0] * room[1] * room[2] }
    }
}

impl Problem {
    pub fn new(boxes: &[Box3], containers: &[Container], options: &Packing, flat: bool) -> Result<Problem> {
        let items = boxes.iter().map(Item::new).collect();
        let grounded = options.support > 0.0 && !flat;
        let inflate = [options.gap, options.gap, if flat || grounded { 0.0 } else { options.gap }];
        let start = [options.wall, options.wall, if flat || grounded { 0.0 } else { options.wall }];
        let mut bins = Vec::new();
        for (kind, container) in containers.iter().enumerate() {
            let size = [container.size.x, container.size.y, container.size.z];
            let top = if flat { 0.0 } else { options.wall };
            let room = [
                size[0] - 2.0 * options.wall + inflate[0],
                size[1] - 2.0 * options.wall + inflate[1],
                size[2] - start[2] - top + inflate[2],
            ];
            if room.iter().zip(inflate).any(|(r, g)| *r - g <= EPS) {
                return Err(Error::refused(format!("container {kind}: the walls leave no room")));
            }
            let bin = Bin { kind, room, size, open: container.open };
            bins.extend((0..container.count).map(|_| bin));
        }
        let support = if flat { 0.0 } else { options.support };
        Ok(Problem { items, bins, inflate, start, support, flat })
    }

    pub fn total(&self) -> usize {
        self.items.iter().map(|i| i.count as usize).sum()
    }

    /// Places the pieces of an order one after another. `work` is counted up by the places looked at.
    pub fn place(&self, order: &Order, work: &mut u64) -> Layout {
        let smallest = self.smallest();
        let mut open: Vec<Open> = Vec::new();
        let mut unused = 0;
        let mut left = Vec::new();
        'pieces: for (&(item, copy), &fixed) in order.pieces.iter().zip(&order.fixed) {
            for bin in &mut open {
                if self.try_put(bin, item, copy, fixed, order.rule, smallest, work) {
                    continue 'pieces;
                }
            }
            // A new one, and past those that are too small for it. Kinds that have failed are not tried twice.
            let mut at = unused;
            let mut failed = usize::MAX;
            while at < self.bins.len() {
                let bin = self.bins[at];
                if bin.kind != failed {
                    let mut new = Open::new(at, bin.room);
                    if self.try_put(&mut new, item, copy, fixed, order.rule, smallest, work) {
                        // The bins that were passed over stay usable for later pieces.
                        for number in unused..at {
                            open.push(Open::new(number, self.bins[number].room));
                        }
                        unused = at + 1;
                        open.push(new);
                        continue 'pieces;
                    }
                    failed = bin.kind;
                }
                at += 1;
            }
            left.push((item, copy));
        }
        open.sort_by_key(|o| o.bin);
        let bins = open.into_iter().filter(|o| !o.put.is_empty()).map(|o| (o.bin, o.put)).collect();
        Layout { bins, left }
    }

    /// The smallest side of any piece, inflated: a space narrower than that is of no use.
    fn smallest(&self) -> [f64; 3] {
        let mut smallest = [f64::INFINITY; 3];
        for turned in self.items.iter().flat_map(|i| &i.turned) {
            for axis in 0..3 {
                smallest[axis] = smallest[axis].min(turned.size[axis] + self.inflate[axis]);
            }
        }
        smallest
    }

    #[allow(clippy::too_many_arguments)]
    fn try_put(
        &self,
        open: &mut Open,
        item: usize,
        copy: u32,
        fixed: Option<usize>,
        rule: Rule,
        smallest: [f64; 3],
        work: &mut u64,
    ) -> bool {
        let kind = &self.items[item];
        let volume: f64 = (0..3).map(|a| kind.size[a] + self.inflate[a]).product();
        // A turned piece grows by the gap on other sides, so its room is a little more or less: allow for that.
        if volume * 0.5 > open.rest || open.failed.contains(&(item, fixed)) {
            return false;
        }
        let free = self.bins[open.bin].open;
        let mut best: Option<([f64; 6], usize, [f64; 3])> = None;
        for space in &open.spaces {
            for (number, turned) in kind.turned.iter().enumerate() {
                if fixed.is_some_and(|f| f % kind.turned.len() != number) {
                    continue;
                }
                *work += 1;
                let size = turned.size;
                let takes: [f64; 3] = std::array::from_fn(|a| size[a] + self.inflate[a]);
                if (0..3).any(|a| takes[a] > space.hi[a] - space.lo[a] + EPS) {
                    continue;
                }
                let mut check = |at: [f64; 3], work: &mut u64| {
                    let key = key(rule, free, space, at, takes, size);
                    if best.as_ref().is_some_and(|b| !less(&key, &b.0)) {
                        return false;
                    }
                    *work += open.put.len() as u64 / 8;
                    if self.allowed(&open.put, at, size, kind.fragile) {
                        best = Some((key, number, at));
                        return true;
                    }
                    false
                };
                if !check(space.lo, work) && self.support > 0.0 && space.lo[2] > EPS {
                    for at in self.ledges(&open.put, space, takes) {
                        check(at, work);
                    }
                }
            }
        }
        let Some((_, turned, at)) = best else {
            open.failed.push((item, fixed));
            return false;
        };
        let size = kind.turned[turned].size;
        open.put.push(Put { item, copy, turned, at, size });
        open.failed.clear();
        let takes: [f64; 3] = std::array::from_fn(|a| size[a] + self.inflate[a]);
        open.rest -= takes[0] * takes[1] * takes[2];
        split(&mut open.spaces, Space { lo: at, hi: std::array::from_fn(|a| at[a] + takes[a]) }, smallest, work);
        true
    }

    /// Other places on the bottom of a space where a box might rest: at the sides of the boxes below it.
    fn ledges(&self, put: &[Put], space: &Space, takes: [f64; 3]) -> Vec<[f64; 3]> {
        let floor = space.lo[2];
        let mut along = [vec![space.lo[0]], vec![space.lo[1]]];
        let under = |p: &&Put| {
            (p.at[2] + p.size[2] - floor).abs() <= EPS
                && (0..2).all(|a| p.at[a] < space.hi[a] && p.at[a] + p.size[a] > space.lo[a])
        };
        for below in put.iter().filter(under) {
            for (axis, list) in along.iter_mut().enumerate() {
                list.push(below.at[axis].max(space.lo[axis]));
                list.push((below.at[axis] + below.size[axis] - takes[axis] + self.inflate[axis]).max(space.lo[axis]));
            }
        }
        for list in &mut along {
            list.sort_by(f64::total_cmp);
            list.dedup_by(|a, b| (*a - *b).abs() <= EPS);
        }
        let fits = |axis: usize, x: f64| x + takes[axis] <= space.hi[axis] + EPS;
        let mut found = Vec::new();
        for &x in along[0].iter().filter(|&&x| fits(0, x)) {
            for &y in along[1].iter().filter(|&&y| fits(1, y)) {
                found.push([x, y, floor]);
            }
        }
        found
    }

    /// Whether a box may stand here: supported, and nothing rests on a fragile one.
    pub fn allowed(&self, put: &[Put], at: [f64; 3], size: [f64; 3], fragile: bool) -> bool {
        let over = |p: &Put| overlap(at[0], size[0], p.at[0], p.size[0]) * overlap(at[1], size[1], p.at[1], p.size[1]);
        for other in put {
            let on_it = (other.at[2] + other.size[2] - at[2]).abs() <= EPS;
            let under_it = (at[2] + size[2] - other.at[2]).abs() <= EPS;
            if (on_it && self.items[other.item].fragile || under_it && fragile) && over(other) > EPS {
                return false;
            }
        }
        if self.support <= 0.0 || at[2] <= EPS {
            return true;
        }
        let held: f64 = put.iter().filter(|p| (p.at[2] + p.size[2] - at[2]).abs() <= EPS).map(over).sum();
        held >= (self.support - SHARE_EPS) * size[0] * size[1]
    }

    /// The layout in the form of the answer.
    pub fn arrangement(&self, layout: &Layout) -> Arrangement {
        let mut placed = Vec::new();
        let mut containers = Vec::new();
        for (number, (bin, puts)) in layout.bins.iter().enumerate() {
            let bin = &self.bins[*bin];
            let mut used = [0.0_f64; 3];
            let mut volume = 0.0;
            for put in puts {
                let turned = self.items[put.item].turned[put.turned];
                let at: [f64; 3] = std::array::from_fn(|a| self.start[a] + put.at[a]);
                for axis in 0..3 {
                    used[axis] = used[axis].max(at[axis] + put.size[axis]);
                }
                volume += put.size[0] * put.size[1] * put.size[2];
                placed.push(PlacedBox {
                    item: put.item,
                    copy: put.copy,
                    container: number,
                    at: vector(at),
                    size: vector(put.size),
                    pose: turned.pose,
                    place: matrix(turned.pose, self.items[put.item].size, at),
                });
            }
            let mut inner = bin.size;
            if let Some(axis) = bin.open {
                inner[axis] = used[axis];
            }
            let share = volume / (inner[0] * inner[1] * inner[2]);
            containers.push(Filled { kind: bin.kind, share, used: vector(used) });
        }
        placed.sort_by_key(|p| (p.item, p.copy));
        let mut left = layout.left.clone();
        left.sort_unstable();
        Arrangement { placed, containers, left }
    }
}

impl Item {
    fn new(item: &Box3) -> Item {
        let size = [item.size.x, item.size.y, item.size.z];
        let poses: &[[usize; 3]] = match item.poses {
            Poses::All => &[[0, 1, 2], [1, 0, 2], [0, 2, 1], [2, 0, 1], [1, 2, 0], [2, 1, 0]],
            Poses::Upright => &[[0, 1, 2], [1, 0, 2]],
            Poses::Fixed => &[[0, 1, 2]],
        };
        let mut turned: Vec<Turned> = Vec::new();
        for &pose in poses {
            let size = pose.map(|i| size[i]);
            if !turned.iter().any(|t| t.size == size) {
                turned.push(Turned { pose: Pose(pose), size });
            }
        }
        Item { turned, size, count: item.count, fragile: item.fragile }
    }
}

/// Length of the common part of two intervals, each given by its start and length.
pub fn overlap(a: f64, la: f64, b: f64, lb: f64) -> f64 {
    ((a + la).min(b + lb) - a.max(b)).max(0.0)
}

fn vector(v: [f64; 3]) -> Vec3 {
    Vec3::new(v[0], v[1], v[2])
}

/// The turn that brings the box from the origin to its place. A mirroring permutation gets one axis flipped, so that the
/// matrix only turns.
fn matrix(pose: Pose, size: [f64; 3], at: [f64; 3]) -> Matrix {
    let unit = [Vec3::X, Vec3::Y, Vec3::Z];
    let mut columns = [Vec3::ZERO; 3];
    for (world, &own) in pose.0.iter().enumerate() {
        columns[own] = unit[world];
    }
    let mut origin = vector(at);
    let mut matrix = Matrix { x: columns[0], y: columns[1], z: columns[2], origin };
    if matrix.determinant() < 0.0 {
        origin = origin + columns[0] * size[0];
        matrix = Matrix { x: -columns[0], y: columns[1], z: columns[2], origin };
    }
    matrix
}

/// Compares two keys: by the first number that differs by more than rounding.
fn less(a: &[f64; 6], b: &[f64; 6]) -> bool {
    for (x, y) in a.iter().zip(b) {
        if (x - y).abs() > EPS {
            return x < y;
        }
    }
    false
}

fn key(rule: Rule, free: Option<usize>, space: &Space, at: [f64; 3], takes: [f64; 3], size: [f64; 3]) -> [f64; 6] {
    let top = free.map_or(0.0, |k| at[k] + takes[k]);
    let spare: [f64; 3] = std::array::from_fn(|a| space.hi[a] - space.lo[a] - takes[a]);
    let short = spare[0].min(spare[1]).min(spare[2]);
    match rule {
        Rule::Low([a, b, c]) => [top, at[a], at[b], at[c], size[a], size[b]],
        Rule::ShortSide => {
            let longest = spare[0].max(spare[1]).max(spare[2]);
            [top, short, longest, at[2], at[1], at[0]]
        }
        Rule::Small => {
            let volume: f64 = (0..3).map(|a| space.hi[a] - space.lo[a]).product();
            [top, volume, short, at[2], at[1], at[0]]
        }
    }
}

/// Takes the space of a placed piece away from all free spaces, and keeps only the largest ones.
fn split(spaces: &mut Vec<Space>, taken: Space, smallest: [f64; 3], work: &mut u64) {
    let hit = |s: &Space| (0..3).all(|a| taken.lo[a] < s.hi[a] - EPS && taken.hi[a] > s.lo[a] + EPS);
    let mut kept = Vec::with_capacity(spaces.len());
    let mut fresh = Vec::new();
    for space in spaces.drain(..) {
        if !hit(&space) {
            kept.push(space);
            continue;
        }
        for axis in 0..3 {
            let mut below = space;
            below.hi[axis] = taken.lo[axis];
            let mut above = space;
            above.lo[axis] = taken.hi[axis];
            for part in [below, above] {
                if (0..3).all(|a| part.hi[a] - part.lo[a] >= smallest[a] - EPS) {
                    fresh.push(part);
                }
            }
        }
    }
    let inside = |a: &Space, b: &Space| (0..3).all(|i| a.lo[i] >= b.lo[i] - EPS && a.hi[i] <= b.hi[i] + EPS);
    let old = kept.len();
    *work += (fresh.len() * (old + fresh.len()) / 4) as u64;
    for (number, part) in fresh.iter().enumerate() {
        let covered = kept[..old].iter().any(|k| inside(part, k))
            || fresh
                .iter()
                .enumerate()
                .any(|(other, f)| other != number && inside(part, f) && (other < number || !inside(f, part)));
        if !covered {
            kept.push(*part);
        }
    }
    *spaces = kept;
}
