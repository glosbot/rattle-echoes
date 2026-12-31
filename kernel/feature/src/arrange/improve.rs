// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The search over the orders in which the copies are laid.

use super::pack::{Laid, Way, World};
use super::{Layout, Nesting, Part, Placed, Plate, PlateUse, placement};
use num::Result;

/// No further order is tried once so many places have been looked at.
const ENOUGH: u64 = 60_000_000;

/// A copy in an order: its part, and the shape of the part that it is held to.
type Item = (usize, Option<usize>);

/// Lays the parts out in several orders and keeps the best layout.
pub fn search(parts: &[Part], plates: &[Plate], nesting: &Nesting) -> Result<Layout> {
    let mut world = World::new(parts, plates, nesting)?;
    let copies: Vec<usize> = parts.iter().enumerate().flat_map(|(i, p)| std::iter::repeat_n(i, p.count)).collect();
    // What one would try by hand first: large parts before small ones, by area, by the longer side, by the height.
    let extent = |part: usize| {
        let shape = &world.shapes[world.of_part[part].0];
        [shape.high.x - shape.low.x, shape.high.y - shape.low.y]
    };
    let weights: [Vec<f64>; 4] = [
        world.sizes.clone(),
        (0..parts.len()).map(|p| extent(p)[0].max(extent(p)[1])).collect(),
        (0..parts.len()).map(|p| extent(p)[1]).collect(),
        (0..parts.len()).map(|p| extent(p)[0]).collect(),
    ];
    let mut starts = Vec::new();
    for weight in &weights {
        let mut order = copies.clone();
        order.sort_by(|&a, &b| {
            weight[b].total_cmp(&weight[a]).then(world.sizes[b].total_cmp(&world.sizes[a])).then(a.cmp(&b))
        });
        let order: Vec<Item> = order.into_iter().map(|part| (part, None)).collect();
        for way in [Way::Right, Way::Upward, Way::Middle] {
            if !starts.iter().any(|s| *s == (order.clone(), way)) {
                starts.push((order.clone(), way));
            }
        }
    }
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut best: Option<(Score, Vec<Item>, Way, Laid)> = None;
    for round in 0..starts.len() + nesting.rounds {
        let (order, way) = if round < starts.len() {
            starts[round].clone()
        } else {
            let Some((_, order, way, _)) = &best else { break };
            (random.change(order, &world), *way)
        };
        if best.is_some() && world.tries > ENOUGH {
            break;
        }
        let laid = world.lay(&order, way)?;
        let score = score(&world, &order, &laid);
        // An order that is as good replaces the best one, so that the search can wander on a level.
        let better = best.as_ref().is_none_or(|(old, ..)| !old.before(&score));
        if better {
            best = Some((score, order, way, laid));
        }
    }
    let Some((_, order, _, laid)) = best else { return Err(num::Error::broken("no order was tried")) };
    Ok(layout(&world, parts, nesting, &order, &laid))
}

/// Smaller is better: area left over, plates, how much of the last plate is used, how far the parts lie from its start.
struct Score([f64; 4]);

impl Score {
    fn before(&self, other: &Score) -> bool {
        for (a, b) in self.0.iter().zip(&other.0) {
            if (a - b).abs() > 1e-9 * (1.0 + b.abs()) {
                return a < b;
            }
        }
        false
    }
}

fn score(world: &World, order: &[Item], laid: &Laid) -> Score {
    let mut left = 0.0;
    let (mut reach, mut weight) = (0.0_f64, 0.0);
    for (&(part, _), spot) in order.iter().zip(&laid.spots) {
        let Some((plate, shape, at)) = *spot else {
            left += world.sizes[part];
            continue;
        };
        let ground = &world.grounds[laid.plates[plate].kind];
        let shape = &world.shapes[shape];
        let far = at.x + shape.high.x - ground.low.x;
        let middle = at.x + (shape.low.x + shape.high.x) / 2.0 - ground.low.x;
        weight += world.sizes[part] * middle;
        if plate + 1 == laid.plates.len() {
            // The box that the last plate needs: its length, and a little its height.
            let high = at.y + shape.high.y - ground.low.y;
            reach = reach.max(far + 1e-3 * high);
        }
    }
    Score([left, laid.plates.len() as f64, reach, weight])
}

fn layout(world: &World, parts: &[Part], nesting: &Nesting, order: &[Item], laid: &Laid) -> Layout {
    let mut plates: Vec<PlateUse> = laid
        .plates
        .iter()
        .map(|sheet| {
            let area = world.grounds[sheet.kind].size;
            PlateUse { kind: sheet.kind, area, used: 0.0, length: 0.0, height: 0.0 }
        })
        .collect();
    let mut placed = Vec::new();
    let mut left = Vec::new();
    let mut copies = vec![0; parts.len()];
    for (&(part, _), spot) in order.iter().zip(&laid.spots) {
        let copy = copies[part];
        copies[part] += 1;
        let Some((plate, shape, at)) = *spot else {
            left.push((part, copy));
            continue;
        };
        let shape = &world.shapes[shape];
        let ground = &world.grounds[laid.plates[plate].kind];
        let used = &mut plates[plate];
        used.used += world.sizes[part];
        used.length = used.length.max(at.x + shape.high.x - ground.low.x + nesting.margin);
        used.height = used.height.max(at.y + shape.high.y - ground.low.y + nesting.margin);
        let matrix = placement(shape.angle, shape.mirrored, at);
        placed.push(Placed { part, copy, plate, angle: shape.angle, mirrored: shape.mirrored, shift: at, matrix });
    }
    placed.sort_by_key(|p| (p.part, p.copy));
    left.sort_unstable();
    Layout { placed, left, plates }
}

/// Numbers that look random and are the same every time (xorshift64*, Marsaglia 2003).
struct Random(u64);

impl Random {
    fn below(&mut self, count: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % count.max(1)
    }

    /// A few times: two copies change places, one moves elsewhere, or one is held to a turn or set free again.
    fn change(&mut self, order: &[Item], world: &World) -> Vec<Item> {
        let mut order = order.to_vec();
        let n = order.len();
        for _ in 0..1 + self.below(3) {
            let (i, j) = (self.below(n), self.below(n));
            match self.below(4) {
                0 => order.swap(i, j),
                1 => {
                    let moved = order.remove(i);
                    order.insert(j, moved);
                }
                _ => {
                    let (from, to) = world.of_part[order[i].0];
                    let choice = self.below(to - from + 1);
                    order[i].1 = (choice < to - from).then_some(choice);
                }
            }
        }
        order
    }
}
