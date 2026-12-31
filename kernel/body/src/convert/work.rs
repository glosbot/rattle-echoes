// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The borders of the new faces, cell by cell.

use super::chart::round;
use super::plan::{Cell, Piece, Plan};
use crate::exact::{Body, Edge, Side};
use geom::{Segment, Surface};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// A side of a cell, counter-clockwise: at the lowest v, the highest u, the highest v, the lowest u. And how far along it
/// a place is, rising on the way.
#[derive(Clone, Copy, Debug)]
struct Spot {
    side: usize,
    along: f64,
}

/// A closed border of a new face.
#[derive(Clone, Debug, Default)]
pub(super) struct Ring {
    pub sides: Vec<Side>,
    places: Vec<[f64; 2]>,
}

impl Ring {
    fn area(&self) -> f64 {
        let Some(first) = self.places.first() else { return 0.0 };
        let mut sum = 0.0;
        for pair in self.places.windows(2) {
            let [a, b] = [pair[0], pair[1]].map(|p| [p[0] - first[0], p[1] - first[1]]);
            sum += a[0] * b[1] - a[1] * b[0];
        }
        sum / 2.0
    }

    fn holds(&self, p: [f64; 2]) -> bool {
        let mut inside = false;
        for (k, a) in self.places.iter().enumerate() {
            let b = self.places[(k + 1) % self.places.len()];
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                inside = !inside;
            }
        }
        inside
    }
}

/// Cutting one face.
pub(super) struct Work<'p, 'b> {
    plan: &'p Plan<'p>,
    body: &'b mut Body,
    /// The pieces of the border in each cell, in chains, and whether a chain is closed.
    chains: BTreeMap<[usize; 2], Vec<(Vec<Piece>, bool)>>,
    /// The corners on each line, by the axis and the number of the line, with rising values of the other parameter.
    on: BTreeMap<(usize, usize), Vec<(f64, u32)>>,
    /// The edges that lie on lines, by the axis, the number of the line and that of the corner at the lower end.
    made: BTreeMap<(usize, usize, usize), u32>,
    /// Those of them that lie on lines nobody asked for.
    pub aids: BTreeSet<u32>,
    /// The edges that a neighbour cell uses: the cell on the other side of them belongs to the face.
    whole: bool,
}

impl<'p, 'b> Work<'p, 'b> {
    pub fn new(plan: &'p Plan<'p>, body: &'b mut Body, loops: &[Vec<Side>]) -> Result<Work<'p, 'b>> {
        let mut chains: BTreeMap<[usize; 2], Vec<(Vec<Piece>, bool)>> = BTreeMap::new();
        let mut on: BTreeMap<(usize, usize), Vec<(f64, u32)>> = BTreeMap::new();
        for sides in loops {
            let walks = round(plan.chart, body, sides, plan.near)?;
            let pieces: Vec<([usize; 2], Piece)> = walks.iter().map(|walk| plan.placed(body, walk)).collect();
            for (_, piece) in &pieces {
                for (end, place) in [(0, piece.places[0]), (1, piece.places[piece.places.len() - 1])] {
                    if piece.at_tip[end] {
                        continue;
                    }
                    for axis in 0..2 {
                        if let Some(line) = plan.on(axis, place) {
                            on.entry((axis, line)).or_default().push((place[1 - axis], piece.corners[end]));
                        }
                    }
                }
            }
            // From where one piece goes on into the next within a cell they are one chain
            let count = pieces.len();
            let goes_on = |k: usize| {
                let ((cell, a), (next, b)) = (&pieces[k], &pieces[(k + 1) % count]);
                let (end, start) = (a.places[a.places.len() - 1], b.places[0]);
                let scale = plan.chart.scale(end);
                let far = (0..2).map(|axis| (end[axis] - start[axis]).abs() * scale[axis]).fold(0.0, f64::max);
                cell == next && !a.at_tip[1] && far <= 4.0 * plan.near
            };
            match (0..count).find(|&k| !goes_on(k)) {
                None => {
                    let cell = pieces[0].0;
                    chains.entry(cell).or_default().push((pieces.into_iter().map(|(_, piece)| piece).collect(), true));
                }
                Some(last) => {
                    let mut chain = Vec::new();
                    for k in (last + 1..=last + count).map(|k| k % count) {
                        chain.push(pieces[k].1.clone());
                        if !goes_on(k) {
                            chains.entry(pieces[k].0).or_default().push((std::mem::take(&mut chain), false));
                        }
                    }
                }
            }
        }
        let mut work =
            Work { plan, body, chains, on, made: BTreeMap::new(), aids: BTreeSet::new(), whole: loops.is_empty() };
        work.corners_of_cells();
        Ok(work)
    }

    /// A value of the other parameter within the period in which its lines lie.
    fn turned_in(&self, axis: usize, value: f64) -> f64 {
        let (chart, lines) = (self.plan.chart, &self.plan.lines[axis]);
        let period = chart.period[axis];
        if period == 0.0 {
            return value;
        }
        let low = lines[0].at;
        let at = low + (value - low).rem_euclid(period);
        if low + period - at < 1e-9 * period { low } else { at }
    }

    /// Puts the places where two lines cross among the corners on them.
    fn corners_of_cells(&mut self) {
        let lines = &self.plan.lines;
        let mut tips: BTreeMap<usize, u32> = BTreeMap::new();
        for (i, one) in lines[0].iter().enumerate() {
            for (j, two) in lines[1].iter().enumerate() {
                let corner = match one.tip.or(two.tip) {
                    Some(tip) => {
                        let key = if one.tip.is_some() { i } else { lines[0].len() + j };
                        *tips.entry(key).or_insert_with(|| self.corner(tip.point))
                    }
                    None => {
                        let p = self.plan.chart.point([one.at, two.at]);
                        let near = |line: Option<&Vec<(f64, u32)>>| {
                            let own = line.into_iter().flatten().map(|(_, corner)| *corner);
                            own.into_iter()
                                .find(|&c| (self.body.corners[c as usize] - p).length() <= 2.0 * self.plan.near)
                        };
                        match near(self.on.get(&(0, i))).or_else(|| near(self.on.get(&(1, j)))) {
                            Some(corner) => corner,
                            None => {
                                self.body.corners.push(p);
                                self.body.corners.len() as u32 - 1
                            }
                        }
                    }
                };
                self.on.entry((0, i)).or_default().push((two.at, corner));
                self.on.entry((1, j)).or_default().push((one.at, corner));
            }
        }
        let keys: Vec<(usize, usize)> = self.on.keys().copied().collect();
        for key in keys {
            let mut own = self.on.remove(&key).unwrap_or_default();
            own.iter_mut().for_each(|(at, _)| *at = self.turned_in(1 - key.0, *at));
            own.sort_by(|a, b| a.0.total_cmp(&b.0));
            // The same corner comes from the loops of both sides
            let mut seen: Vec<(f64, u32)> = Vec::with_capacity(own.len());
            for (at, corner) in own {
                if seen.iter().all(|(_, known)| *known != corner) {
                    seen.push((at, corner));
                }
            }
            self.on.insert(key, seen);
        }
    }

    /// The number of a corner at a point.
    fn corner(&mut self, p: Vec3) -> u32 {
        let known = self.body.corners.iter().position(|q| (*q - p).length() <= self.plan.near);
        known.unwrap_or_else(|| {
            self.body.corners.push(p);
            self.body.corners.len() - 1
        }) as u32
    }

    /// The borders of all new faces: for each the outer one first.
    pub fn rings(&mut self) -> Result<Vec<Vec<Ring>>> {
        let mut result = Vec::new();
        let numbers: Vec<[usize; 2]> =
            (0..self.plan.count(0)).flat_map(|i| (0..self.plan.count(1)).map(move |j| [i, j])).collect();
        let mut left = Vec::new();
        let reach = [0, 1].map(|axis| self.plan.chart.ends(axis));
        for number in numbers {
            // Behind a tip at its end the surface has nothing
            let ends = self.plan.cell(number).ends;
            if (0..2).any(|axis| ends[axis][0] >= reach[axis][1] || ends[axis][1] <= reach[axis][0]) {
                continue;
            }
            let own = self.chains.remove(&number).unwrap_or_default();
            let (closed, open): (Vec<_>, Vec<_>) = own.into_iter().partition(|(_, closed)| *closed);
            let rings: Vec<Ring> = closed.into_iter().map(|(pieces, _)| ring_of(&pieces)).collect();
            let (outer, holes): (Vec<Ring>, Vec<Ring>) = rings.into_iter().partition(|ring| ring.area() > 0.0);
            if open.is_empty() {
                left.push((number, outer, holes));
                continue;
            }
            let mut outer = outer;
            outer.extend(self.around(number, open.into_iter().map(|(pieces, _)| pieces).collect())?);
            result.extend(sorted(outer, holes)?);
        }
        // The cells that no edge enters: some hold holes, and their neighbours say whether the others belong to the face
        loop {
            let mut waiting = Vec::new();
            let mut changed = false;
            for (number, mut outer, holes) in left {
                let is_loose = |hole: &Ring| !outer.iter().any(|ring| ring.holds(hole.places[0]));
                if self.whole || holes.iter().any(is_loose) || self.is_inside(number) {
                    outer.push(self.all_of(number)?);
                    result.extend(sorted(outer, holes)?);
                    changed = true;
                } else {
                    waiting.push((number, outer, holes));
                }
            }
            left = waiting;
            if !changed {
                break;
            }
        }
        for (_, outer, holes) in left {
            result.extend(sorted(outer, holes)?);
        }
        Ok(result)
    }

    /// Whether the cell beside one of the sides of this one belongs to the face there.
    fn is_inside(&self, number: [usize; 2]) -> bool {
        let cell = self.plan.cell(number);
        (0..4).any(|side| {
            let axis = 1 - side % 2;
            let high = usize::from(side == 1 || side == 2);
            let Some(line) = cell.lines[axis][high] else { return false };
            let ends = cell.ends[1 - axis];
            self.between(axis, line, ends[0], ends[1]).iter().any(|(key, ..)| self.made.contains_key(key))
        })
    }

    /// The steps from corner to corner on a line between two values of the other parameter: the key in `made`, both corners
    /// and their values.
    #[allow(clippy::type_complexity)]
    fn between(&self, axis: usize, line: usize, from: f64, to: f64) -> Vec<((usize, usize, usize), [(f64, u32); 2])> {
        let Some(own) = self.on.get(&(axis, line)).filter(|own| !own.is_empty()) else { return Vec::new() };
        if self.plan.lines[axis][line].tip.is_some() {
            return Vec::new();
        }
        let other = 1 - axis;
        let period = self.plan.chart.period[other];
        let place = |value: f64| {
            let mut at = [0.0f64; 2];
            (at[axis], at[other]) = (self.plan.lines[axis][line].at, value);
            at
        };
        let mut result = Vec::new();
        let copies = if period > 0.0 { vec![-1.0, 0.0, 1.0] } else { vec![0.0] };
        for copy in copies {
            for (k, &(at, corner)) in own.iter().enumerate() {
                let (next, turn) = if k + 1 < own.len() { (own[k + 1], 0.0) } else { (own[0], period) };
                if k + 1 == own.len() && period == 0.0 {
                    continue;
                }
                let (low, high) = (at + copy * period, next.0 + turn + copy * period);
                // In millimetres: near a tip the other parameter means little
                let middle = (low + high) * 0.5;
                let slack: f64 = 4.0 * self.plan.near / self.plan.chart.scale(place(middle))[other];
                let slack = slack.min(0.25 * (high - low));
                if low >= from - slack && high <= to + slack {
                    result.push(((axis, line, k), [(low, corner), (high, next.1)]));
                }
            }
        }
        result
    }

    /// The edge between two neighbouring corners on a line.
    fn edge(&mut self, key: (usize, usize, usize), [low, high]: [(f64, u32); 2]) -> Result<u32> {
        if let Some(&edge) = self.made.get(&key) {
            return Ok(edge);
        }
        let (axis, line, _) = key;
        let line = self.plan.lines[axis][line];
        let chart = self.plan.chart;
        // Within the ends of a spline surface, where there is always a line at the beginning
        let other = 1 - axis;
        let mut middle = [0.0; 2];
        (middle[axis], middle[other]) = (line.at, (low.0 + high.0) * 0.5);
        let inside = chart.inside(middle);
        let shift = inside[other] - middle[other];
        let [first, last] = chart.ends(other);
        let (mut from, mut to) = ((low.0 + shift).max(first), (high.0 + shift).min(last));
        if let (Surface::Spline(spline), true) = (chart.surface(), chart.period[other] > 0.0) {
            let (first, last) = if other == 0 { spline.domain_u() } else { spline.domain_v() };
            (from, to) = (from.max(first), to.min(last));
        }
        let curve: Option<Segment> = if axis == 0 {
            Some(chart.surface().line_at_u(inside[0], (from, to)))
        } else {
            chart.surface().line_at_v(inside[1], (from, to))
        };
        let curve = curve.ok_or_else(|| Error::broken("a line of a surface without a length"))?;
        self.body.edges.push(Edge { curve, start: low.1, end: high.1 });
        let edge = self.body.edges.len() as u32 - 1;
        self.made.insert(key, edge);
        if line.aid {
            self.aids.insert(edge);
        }
        Ok(edge)
    }

    /// The place on the sides of a cell where a chain begins or ends.
    fn spot(&self, cell: &Cell, at: [f64; 2], tip: bool) -> Result<Spot> {
        let scale = self.plan.chart.scale(at);
        let is_at = |axis: usize, high: usize| {
            let line = cell.lines[axis][high]?;
            let off = (at[axis] - cell.ends[axis][high]).abs();
            let is_tip = self.plan.lines[axis][line].tip.is_some();
            // Around a tip there are no millimetres
            let near = if is_tip || tip { off < 1e-6 } else { off * scale[axis] <= 4.0 * self.plan.near };
            near.then_some(())
        };
        let on = [is_at(1, 0), is_at(0, 1), is_at(1, 1), is_at(0, 0)].map(|on| on.is_some());
        // A corner of the cell is where its next side begins
        let corner = (0..4).find(|&side| on[side] && on[(side + 1) % 4]).map(|side| (side + 1) % 4);
        let side = corner.or_else(|| on.iter().position(|on| *on));
        let side = side.ok_or_else(|| {
            eprintln!("DBG {at:?} {tip} {cell:?} {:?} {:?}", self.plan.lines, self.chains.len());
            Error::broken("a border ends inside of a cell")
        })?;
        let along = match (side, corner) {
            (_, Some(_)) => self.start(cell, side),
            (0, _) => at[0],
            (1, _) => at[1],
            (2, _) => -at[0],
            _ => -at[1],
        };
        Ok(Spot { side, along })
    }

    fn start(&self, cell: &Cell, side: usize) -> f64 {
        [cell.ends[0][0], cell.ends[1][0], -cell.ends[0][1], -cell.ends[1][1]][side]
    }

    fn end(&self, cell: &Cell, side: usize) -> f64 {
        [cell.ends[0][1], cell.ends[1][1], -cell.ends[0][0], -cell.ends[1][0]][side]
    }

    /// The way along one side of a cell between two places on it.
    fn along(&mut self, cell: &Cell, side: usize, from: f64, to: f64, ring: &mut Ring) -> Result<()> {
        let axis = 1 - side % 2;
        let high = usize::from(side == 1 || side == 2);
        let line = cell.lines[axis][high].ok_or_else(|| Error::broken("a border leaves the face without an end"))?;
        let rises = side < 2;
        let (low, top) = if rises { (from, to) } else { (-to, -from) };
        let mut steps = self.between(axis, line, low, top);
        if !rises {
            steps.reverse();
        }
        for (key, ends) in steps {
            let edge = self.edge(key, ends)?;
            ring.sides.push(Side { edge, forward: rises });
        }
        let mut place = [0.0; 2];
        for along in [from, to] {
            (place[axis], place[1 - axis]) = (cell.ends[axis][high], if rises { along } else { -along });
            ring.places.push(place);
        }
        Ok(())
    }

    /// A cell as a whole.
    fn all_of(&mut self, number: [usize; 2]) -> Result<Ring> {
        let cell = self.plan.cell(number);
        let mut ring = Ring::default();
        for side in 0..4 {
            let (from, to) = (self.start(&cell, side), self.end(&cell, side));
            self.along(&cell, side, from, to, &mut ring)?;
        }
        Ok(ring)
    }

    /// The chains of a cell, joined along its sides.
    fn around(&mut self, number: [usize; 2], chains: Vec<Vec<Piece>>) -> Result<Vec<Ring>> {
        let cell = self.plan.cell(number);
        let mut spots = Vec::with_capacity(chains.len());
        for chain in &chains {
            let (first, last) = (&chain[0], &chain[chain.len() - 1]);
            let start = self.spot(&cell, first.places[0], first.at_tip[0])?;
            let end = self.spot(&cell, last.places[last.places.len() - 1], last.at_tip[1])?;
            spots.push((start, end));
        }
        // In the units of the parameter: two places nearer than this are one
        let slack = |side: usize, tip: bool| -> f64 {
            let ends = cell.ends[side % 2];
            let width = ends[1] - ends[0];
            if tip || !width.is_finite() { 1e-7 } else { 1e-7 * width }
        };
        let mut used = vec![false; chains.len()];
        let mut rings = Vec::new();
        for first in 0..chains.len() {
            if used[first] {
                continue;
            }
            let (mut ring, mut at) = (Ring::default(), first);
            loop {
                if used[at] {
                    return Err(Error::broken("the borders in a cell do not close"));
                }
                used[at] = true;
                for piece in &chains[at] {
                    ring.sides.push(piece.side);
                    ring.places.extend(&piece.places);
                }
                let last = &chains[at][chains[at].len() - 1];
                let from = spots[at].1;
                let by = slack(from.side, last.at_tip[1]).max(self.width(&cell, from.side, from.along));
                // The next chain that begins on the way around, and how many sides later
                let ahead = |k: usize| -> Option<(usize, f64, usize)> {
                    let to = spots[k].0;
                    let steps = (to.side + 4 - from.side) % 4;
                    if steps > 0 {
                        return Some((steps, to.along, k));
                    }
                    let first = &chains[k][0];
                    // The same edge back from a tip: the face lies all around it
                    let is_back = last.at_tip[1] && first.side.edge == last.side.edge;
                    if to.along > from.along + by || (to.along - from.along).abs() <= by && !is_back {
                        Some((0, to.along.max(from.along), k))
                    } else {
                        Some((4, to.along, k))
                    }
                };
                let next = (0..chains.len())
                    .filter_map(ahead)
                    .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
                    .ok_or_else(|| Error::broken("a border in a cell without an end"))?;
                let to = spots[next.2].0;
                let mut along = from.along;
                for step in 0..=next.0 {
                    let side = (from.side + step) % 4;
                    let end = if step == next.0 { to.along } else { self.end(&cell, side) };
                    if end - along > by {
                        self.along(&cell, side, along, end, &mut ring)?;
                    }
                    if step < next.0 {
                        along = self.start(&cell, (side + 1) % 4);
                    }
                }
                at = next.2;
                if at == first {
                    break;
                }
            }
            rings.push(ring);
        }
        Ok(rings)
    }

    /// `near` in the units of the parameter along a side of a cell.
    fn width(&self, cell: &Cell, side: usize, along: f64) -> f64 {
        let axis = 1 - side % 2;
        let mut place = [0.0; 2];
        place[axis] = cell.ends[axis][usize::from(side == 1 || side == 2)];
        place[1 - axis] = if side < 2 { along } else { -along };
        let scale = self.plan.chart.scale(place)[1 - axis];
        if scale > 1e-3 { 4.0 * self.plan.near / scale } else { 0.0 }
    }
}

fn ring_of(pieces: &[Piece]) -> Ring {
    let mut ring = Ring::default();
    for piece in pieces {
        ring.sides.push(piece.side);
        ring.places.extend(&piece.places);
    }
    ring
}

/// Each hole with the smallest border around it.
fn sorted(outer: Vec<Ring>, holes: Vec<Ring>) -> Result<Vec<Vec<Ring>>> {
    let mut result: Vec<Vec<Ring>> = outer.into_iter().map(|ring| vec![ring]).collect();
    for hole in holes {
        // Some places of a hole can lie on the border around it
        let inside = |ring: &Ring| 2 * hole.places.iter().filter(|p| ring.holds(**p)).count() > hole.places.len();
        let around = result.iter_mut().filter(|rings| inside(&rings[0]));
        let around = around.min_by(|a, b| a[0].area().total_cmp(&b[0].area()));
        around.ok_or_else(|| Error::broken("a hole lies in no part of its face"))?.push(hole);
    }
    Ok(result)
}
