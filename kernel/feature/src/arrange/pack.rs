// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! One layout for one order of the copies: each takes the free place with the smallest x, then y.

use super::convex::{self, Convex, DEEP};
use super::outline::Outline;
use super::shape::{Shape, box_of, lies_in, same, shape, sums};
use super::simpler;
use super::{Nesting, Part, Plate};
use num::{Error, Result, Vec2};
use std::collections::BTreeMap;
use std::rc::Rc;

/// The most places that one layout looks at.
const MOST_TRIES: u64 = 200_000_000;

/// One kind of plate.
pub struct Ground {
    pub low: Vec2,
    pub high: Vec2,
    /// The area without holes.
    pub size: f64,
    /// Its borders as polygons; empty when it is a rectangle with sides along the axes, where the box says all.
    loops: Vec<Vec<Vec2>>,
    /// How far the polygons may be from the true border.
    bend: f64,
}

/// The places where the point of one shape may not be, around the point of another one.
struct Fit {
    pieces: Vec<Convex>,
    border: Vec<[Vec2; 2]>,
    low: Vec2,
    high: Vec2,
}

impl Fit {
    fn new(pieces: Vec<Convex>) -> Fit {
        let border = convex::border_of(&pieces);
        let start = (Vec2::new(f64::MAX, f64::MAX), Vec2::new(f64::MIN, f64::MIN));
        let (low, high) = pieces.iter().fold(start, |(l, h), p| {
            (Vec2::new(l.x.min(p.low.x), l.y.min(p.low.y)), Vec2::new(h.x.max(p.high.x), h.y.max(p.high.y)))
        });
        Fit { pieces, border, low, high }
    }

    fn holds(&self, p: Vec2) -> bool {
        p.x > self.low.x
            && p.x < self.high.x
            && p.y > self.low.y
            && p.y < self.high.y
            && self.pieces.iter().any(|piece| piece.holds(p))
    }
}

/// Everything that stays the same from one order to the next.
pub struct World {
    pub shapes: Vec<Shape>,
    /// The first shape and the one behind the last of each part.
    pub of_part: Vec<(usize, usize)>,
    pub grounds: Vec<Ground>,
    /// The opened plates in the order of the list: the kind of each.
    pub stock: Vec<usize>,
    /// The area of each part.
    pub sizes: Vec<f64>,
    /// How far the true outline of a part may be outside its polygons.
    bends: Vec<f64>,
    part_of: Vec<usize>,
    gap: f64,
    margin: f64,
    between: BTreeMap<(usize, usize), Rc<Fit>>,
    beside: BTreeMap<(usize, usize), Rc<Fit>>,
    /// Places looked at so far, over all orders.
    pub tries: u64,
}

impl World {
    pub fn new(parts: &[Part], plates: &[Plate], nesting: &Nesting) -> Result<World> {
        let mut world = World {
            shapes: Vec::new(),
            of_part: Vec::new(),
            grounds: Vec::new(),
            stock: Vec::new(),
            sizes: Vec::new(),
            bends: Vec::new(),
            part_of: Vec::new(),
            gap: nesting.gap,
            margin: nesting.margin,
            between: BTreeMap::new(),
            beside: BTreeMap::new(),
            tries: 0,
        };
        let outlines = parts.iter().map(|part| Outline::new(&part.outline)).collect::<Result<Vec<Outline>>>()?;
        // The narrowest of all parts: what is narrower than it, with the gap on both sides, is of no use to any.
        let mut narrowest = f64::INFINITY;
        for outline in &outlines {
            narrowest = narrowest.min(simpler::width(&outline.polygons(nesting.tolerance, &[])?[0]));
        }
        let room = narrowest + 2.0 * nesting.gap - 4.0 * nesting.tolerance;
        for (number, (part, outline)) in parts.iter().zip(outlines).enumerate() {
            let bend = if outline.bends() { nesting.tolerance } else { 0.0 };
            let from = world.shapes.len();
            for mirrored in [false, true] {
                for &angle in &part.turns {
                    if mirrored && !part.mirror {
                        continue;
                    }
                    let mut shape = shape(&outline, angle, mirrored, (nesting.tolerance, room))?;
                    shape.beyond = if outline.has_splines() { nesting.tolerance } else { 0.0 };
                    // Turns that give the same polygons are one.
                    if !world.shapes[from..].iter().any(|s| same(s, &shape)) {
                        world.shapes.push(shape);
                        world.part_of.push(number);
                    }
                }
            }
            world.of_part.push((from, world.shapes.len()));
            world.sizes.push(outline.size);
            world.bends.push(bend);
        }
        for (number, plate) in plates.iter().enumerate() {
            let outline = Outline::new(&plate.outline)?;
            let ways = [Vec2::new(1.0, 0.0), Vec2::new(-1.0, 0.0), Vec2::new(0.0, 1.0), Vec2::new(0.0, -1.0)];
            let loops = outline.polygons(nesting.tolerance, &ways)?;
            let (low, high) = box_of(loops[0].iter());
            let box_area = (high.x - low.x) * (high.y - low.y);
            let along = |ring: &Vec<Vec2>| {
                (0..ring.len()).all(|i| {
                    let way = ring[(i + 1) % ring.len()] - ring[i];
                    way.x == 0.0 || way.y == 0.0
                })
            };
            let square = loops.len() == 1 && along(&loops[0]) && (outline.size - box_area).abs() <= 1e-9 * box_area;
            let bend = if outline.bends() { nesting.tolerance } else { 0.0 };
            let loops = if square { Vec::new() } else { loops };
            world.grounds.push(Ground { low, high, size: outline.size, loops, bend });
            world.stock.extend(std::iter::repeat_n(number, plate.count));
        }
        Ok(world)
    }

    /// Where shape `b` may not be around shape `a`.
    fn between(&mut self, a: usize, b: usize) -> Rc<Fit> {
        if let Some(fit) = self.between.get(&(a, b)) {
            return fit.clone();
        }
        let distance = self.gap + self.bends[self.part_of[a]] + self.bends[self.part_of[b]];
        let fit = Rc::new(Fit::new(sums(&self.shapes[a].pieces, &self.shapes[b].pieces, distance)));
        self.between.insert((a, b), fit.clone());
        fit
    }

    /// Where shape `b` may not be because of the border of plate `kind`.
    fn beside(&mut self, kind: usize, b: usize) -> Rc<Fit> {
        if let Some(fit) = self.beside.get(&(kind, b)) {
            return fit.clone();
        }
        let ground = &self.grounds[kind];
        let distance = self.margin + ground.bend + self.bends[self.part_of[b]];
        let sides: Vec<Vec<Vec2>> = ground
            .loops
            .iter()
            .flat_map(|ring| (0..ring.len()).map(|i| vec![ring[i], ring[(i + 1) % ring.len()]]))
            .collect();
        let fit = Rc::new(Fit::new(sums(&sides, &self.shapes[b].pieces, distance)));
        self.beside.insert((kind, b), fit.clone());
        fit
    }

    /// The best free place for a shape on a plate that holds `lying`, when it is better than `bound`.
    fn place(
        &mut self,
        kind: usize,
        shape: usize,
        lying: &[Lying],
        way: Way,
        floor: f64,
        bound: Key,
    ) -> Result<Option<(Key, Vec2)>> {
        let ground = &self.grounds[kind];
        let s = &self.shapes[shape];
        let (part_low, part_high, inside, beyond) = (s.low, s.high, s.inside, s.beyond);
        let rectangle = ground.loops.is_empty();
        let edge = if rectangle { self.margin + beyond } else { 0.0 };
        let low = Vec2::new(ground.low.x + edge - part_low.x, ground.low.y + edge - part_low.y);
        let mut high = Vec2::new(ground.high.x - edge - part_high.x, ground.high.y - edge - part_high.y);
        // A part that fits exactly may miss by a rounding.
        if high.x < low.x && high.x > low.x - 1e-7 {
            high.x = low.x;
        }
        if high.y < low.y && high.y > low.y - 1e-7 {
            high.y = low.y;
        }
        if high.x < low.x || high.y < low.y {
            return Ok(None);
        }
        // x counts first, or y when the parts are piled upward; `flip` turns a point so that x counts.
        let upward = way == Way::Upward;
        let flip = |p: Vec2| if upward { Vec2::new(p.y, p.x) } else { p };
        let far = match way {
            Way::Right => part_high.x,
            Way::Upward => part_high.y,
            Way::Middle => (part_low.x + part_high.x) / 2.0,
        };
        let key = |p: Vec2| {
            let q = flip(p);
            Key(q.x + far, q.y, q.x)
        };
        if !key(low).before(bound) {
            return Ok(None);
        }
        let mut fits: Vec<(Rc<Fit>, Vec2)> = Vec::with_capacity(lying.len() + 1);
        for other in lying {
            let fit = self.between(other.shape, shape);
            if fit.low.x + other.at.x < high.x
                && fit.high.x + other.at.x > low.x
                && fit.low.y + other.at.y < high.y
                && fit.high.y + other.at.y > low.y
            {
                fits.push((fit, other.at));
            }
        }
        if !rectangle {
            fits.push((self.beside(kind, shape), Vec2::new(0.0, 0.0)));
        }
        let ground = &self.grounds[kind];
        let mut best: Option<(Key, Vec2)> = None;
        let mut limit = bound;
        let mut last = 0;
        let mut tries = 0u64;
        let mut consider = |p: Vec2, best: &mut Option<(Key, Vec2)>, limit: &mut Key| {
            let slack = 1e-9;
            if p.x < low.x - slack || p.x > high.x + slack || p.y < low.y - slack || p.y > high.y + slack {
                return;
            }
            let p = Vec2::new(p.x.clamp(low.x, high.x), p.y.clamp(low.y, high.y));
            let found = key(p);
            if !found.before(*limit) || found.0 < floor - 1e-9 {
                return;
            }
            tries += 1;
            let holds = |i: usize| fits[i].0.holds(p - fits[i].1);
            if last < fits.len() && holds(last) {
                return;
            }
            if let Some(i) = (0..fits.len()).find(|&i| holds(i)) {
                last = i;
                return;
            }
            if !ground.loops.is_empty() && !lies_in(&ground.loops, inside + p) {
                return;
            }
            *limit = found;
            *best = Some((found, p));
        };
        for corner in [low, Vec2::new(low.x, high.y), Vec2::new(high.x, low.y), high] {
            consider(corner, &mut best, &mut limit);
        }
        // The pieces of all borders, turned so that x counts, in the order of their left ends.
        let (turned_low, turned_high) = (flip(low), flip(high));
        let mut pieces: Vec<(Vec2, Vec2, usize)> = Vec::new();
        for (i, (fit, at)) in fits.iter().enumerate() {
            for [a, b] in &fit.border {
                let (a, b) = (flip(*a + *at), flip(*b + *at));
                let (a, b) = if a.x <= b.x { (a, b) } else { (b, a) };
                if b.x >= turned_low.x - DEEP
                    && b.x + far >= floor - DEEP
                    && a.x <= turned_high.x + DEEP
                    && a.y.min(b.y) <= turned_high.y + DEEP
                    && a.y.max(b.y) >= turned_low.y - DEEP
                {
                    pieces.push((a, b, i));
                }
            }
        }
        pieces.sort_by(|a, b| a.0.x.total_cmp(&b.0.x).then(a.0.y.total_cmp(&b.0.y)));
        // Ends, and where the pieces cross the sides of the plate's box.
        for &(a, b, _) in &pieces {
            if a.x + far > limit.0 + DEEP {
                break;
            }
            consider(flip(a), &mut best, &mut limit);
            consider(flip(b), &mut best, &mut limit);
            let way = b - a;
            for x in [turned_low.x, turned_high.x] {
                if way.x > 0.0 && a.x <= x && b.x >= x {
                    consider(flip(Vec2::new(x, a.y + way.y * ((x - a.x) / way.x))), &mut best, &mut limit);
                }
            }
            for y in [turned_low.y, turned_high.y] {
                if way.y != 0.0 && (a.y - y) * (b.y - y) <= 0.0 {
                    consider(flip(Vec2::new(a.x + way.x * ((y - a.y) / way.y), y)), &mut best, &mut limit);
                }
            }
        }
        // Where the borders of two parts cross.
        for i in 0..pieces.len() {
            let (a, b, owner) = pieces[i];
            if a.x + far > limit.0 + DEEP {
                break;
            }
            let (bottom, top) = (a.y.min(b.y), a.y.max(b.y));
            for &(c, d, other) in &pieces[i + 1..] {
                if c.x > b.x + DEEP || c.x + far > limit.0 + DEEP {
                    break;
                }
                if other == owner || c.y.min(d.y) > top + DEEP || c.y.max(d.y) < bottom - DEEP {
                    continue;
                }
                let (u, v) = (b - a, d - c);
                let across = u.cross(v);
                if across.abs() <= 1e-12 * u.length() * v.length() {
                    continue;
                }
                let t = (c - a).cross(v) / across;
                let w = (c - a).cross(u) / across;
                if (-1e-9..=1.0 + 1e-9).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&w) {
                    consider(flip(a + u * t), &mut best, &mut limit);
                }
            }
        }
        self.tries += tries + pieces.len() as u64;
        Ok(best)
    }

    /// Lays the copies (by their parts) one after the other. A copy with a choice keeps to that shape of its part.
    pub fn lay(&mut self, order: &[(usize, Option<usize>)], way: Way) -> Result<Laid> {
        let start = self.tries;
        let mut laid = Laid { plates: Vec::new(), spots: vec![None; order.len()] };
        let mut used = vec![false; self.stock.len()];
        // A part that found no place on a plate finds none there later either.
        let mut full: BTreeMap<(usize, Option<usize>, usize), bool> = BTreeMap::new();
        // A plate only gets fuller, so a copy never finds a better place than the one like it before.
        let mut floors: BTreeMap<(usize, Option<usize>, usize), f64> = BTreeMap::new();
        for (index, &(part, choice)) in order.iter().enumerate() {
            let opened = laid.plates.len();
            let unused: Vec<usize> = (0..self.stock.len()).filter(|&i| !used[i]).collect();
            let mut found = None;
            for number in 0..opened {
                if found.is_some() {
                    break;
                }
                if full.contains_key(&(part, choice, number)) {
                    continue;
                }
                let (kind, lying) = (laid.plates[number].kind, std::mem::take(&mut laid.plates[number].lying));
                let floor = floors.get(&(part, choice, number)).copied().unwrap_or(f64::NEG_INFINITY);
                found = self.best(kind, (part, choice), &lying, way, floor)?.map(|(key, shape, at)| {
                    floors.insert((part, choice, number), key.0);
                    (number, shape, at)
                });
                laid.plates[number].lying = lying;
                if found.is_none() {
                    full.insert((part, choice, number), true);
                }
            }
            if found.is_none() {
                let mut tried = Vec::new();
                for slot in unused {
                    let kind = self.stock[slot];
                    if tried.contains(&kind) {
                        continue;
                    }
                    tried.push(kind);
                    if let Some((_, shape, at)) = self.best(kind, (part, choice), &[], way, f64::NEG_INFINITY)? {
                        used[slot] = true;
                        laid.plates.push(Sheet { kind, lying: Vec::new() });
                        found = Some((opened, shape, at));
                        break;
                    }
                }
            }
            if let Some((number, shape, at)) = found {
                laid.plates[number].lying.push(Lying { shape, at });
                laid.spots[index] = Some((number, shape, at));
            }
            if self.tries - start > MOST_TRIES {
                return Err(Error::limit("the layout takes too many steps: fewer parts, turns or corners"));
            }
        }
        Ok(laid)
    }

    /// The best turn and place of a part on one plate.
    fn best(
        &mut self,
        kind: usize,
        (part, choice): (usize, Option<usize>),
        lying: &[Lying],
        way: Way,
        floor: f64,
    ) -> Result<Option<(Key, usize, Vec2)>> {
        let (first, last) = self.of_part[part];
        let (from, to) = match choice {
            Some(choice) => (first + choice % (last - first), first + choice % (last - first) + 1),
            None => (first, last),
        };
        let mut bound = Key(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut found = None;
        for shape in from..to {
            if let Some((key, at)) = self.place(kind, shape, lying, way, floor, bound)? {
                bound = key;
                found = Some((key, shape, at));
            }
        }
        Ok(found)
    }
}

/// Which place counts as the best one.
#[derive(Clone, Copy, PartialEq)]
pub enum Way {
    /// The part reaches least far to the right.
    Right,
    /// The part reaches least far up.
    Upward,
    /// The middle of the part lies farthest to the left.
    Middle,
}

/// How good a place is: how far the part reaches, then how low it lies, then how far to the left.
#[derive(Clone, Copy)]
struct Key(f64, f64, f64);

impl Key {
    fn before(self, other: Key) -> bool {
        let differ = |a: f64, b: f64| (a - b).abs() > 1e-9;
        if differ(self.0, other.0) {
            return self.0 < other.0;
        }
        if differ(self.1, other.1) {
            return self.1 < other.1;
        }
        differ(self.2, other.2) && self.2 < other.2
    }
}

/// A shape where it lies.
pub struct Lying {
    pub shape: usize,
    pub at: Vec2,
}

/// An opened plate.
pub struct Sheet {
    pub kind: usize,
    pub lying: Vec<Lying>,
}

/// One finished layout: the opened plates, and plate, shape and place of every copy of the order.
pub struct Laid {
    pub plates: Vec<Sheet>,
    pub spots: Vec<Option<(usize, usize, Vec2)>>,
}
