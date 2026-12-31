// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The same surface without T-junctions: every step of a `TCage` divided into the smallest one, and how much each point of
//! the cage counts for each point of the fine net.

use crate::bezier::{Look, looks, regular};
use crate::cage::{Cage, edge};
use crate::net::Net;
use crate::tcage::TCage;
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// How far the shares of all points at one place may be from adding up to one: rounding.
const ONE: f64 = 1e-9;
/// The most faces of a fine net.
const MANY: usize = 1_000_000;

/// The net with the smallest step everywhere. Its first points are those of the cage, with the same numbers.
pub(crate) struct Fine {
    /// With the points in their places after `new`, and with those of the cage and zeros after `topology`.
    pub cage: Cage,
    net: Net,
    /// The first face of each face of the cage, how many lie along its first side, and how many along its second.
    parts: Vec<(u32, [usize; 2])>,
    /// Which edges of the net lie on edges of the cage.
    lines: Vec<bool>,
    /// The number of fine steps along the sides of a face of the cage that has no T-junction and four equal sides.
    plain: Vec<Option<u32>>,
    /// The faces of the cage at each of its points, also those that have the point on a side.
    around: Vec<Vec<u32>>,
}

/// A walk along one line of the net away from a point: where it meets lines that cross it, in fine steps, and whether it
/// ends in the last of these places, at a rim or a sharp edge.
#[derive(Clone, Debug)]
struct Row {
    knots: Vec<i64>,
    ends: bool,
}

/// Which face of an older net each face is, and which point each point.
pub(crate) struct Same {
    faces: Vec<u32>,
    points: Vec<u32>,
}

impl Fine {
    /// The fine net with its points.
    pub fn new(cage: &TCage, depth: u32) -> Result<Fine> {
        let mut fine = Fine::topology(cage, depth)?;
        let (places, sums) = fine.places(&cage.points)?;
        if let Some(i) = sums.iter().position(|sum| (sum - 1.0).abs() > ONE) {
            let near = places[i] / if sums[i] == 0.0 { 1.0 } else { sums[i] };
            return Err(Error::refused(format!(
                "T-junctions of a cage lie so near to each other that its points count for {} instead of 1 at \
                 ({:.3}, {:.3}, {:.3})",
                sums[i], near.x, near.y, near.z
            )));
        }
        fine.net.points.clone_from(&places);
        fine.cage.points = places;
        Ok(fine)
    }

    /// The fine net without places for its new points.
    pub fn topology(cage: &TCage, depth: u32) -> Result<Fine> {
        let parts_of = |a: u32, b: u32| (cage.step(a, b) * f64::from(1u32 << depth)) as usize;
        let mut points = cage.points.clone();
        let (mut creases, mut lines) = (BTreeMap::new(), BTreeSet::new());
        // The points on each edge of the cage, from the smaller number to the larger one
        let mut along: BTreeMap<[u32; 2], Vec<u32>> = BTreeMap::new();
        for [a, b] in cage.outline().edges() {
            let mut row = vec![a];
            for _ in 1..parts_of(a, b) {
                points.push(Vec3::ZERO);
                row.push(points.len() as u32 - 1);
            }
            row.push(b);
            for pair in row.windows(2) {
                lines.insert(edge(pair[0], pair[1]));
                if let Some(sharp) = cage.creases.get(&[a, b]) {
                    creases.insert(edge(pair[0], pair[1]), *sharp);
                }
            }
            along.insert([a, b], row);
        }
        let (mut faces, mut parts, mut plain) = (Vec::new(), Vec::new(), Vec::new());
        for face in &cage.faces {
            let sides = [0, 1, 2, 3].map(|side| {
                let mut row = Vec::new();
                let next = face.sides[(side + 1) % 4][0];
                for (i, &a) in face.sides[side].iter().enumerate() {
                    let b = face.sides[side].get(i + 1).copied().unwrap_or(next);
                    let mut own = along[&edge(a, b)].clone();
                    if a > b {
                        own.reverse();
                    }
                    row.extend(&own[..own.len() - 1]);
                }
                row.push(next);
                row
            });
            let [n, m] = [sides[0].len() - 1, sides[1].len() - 1];
            if faces.len() + n * m > MANY {
                return Err(Error::limit(format!("a cage with T-junctions that needs more than {MANY} small faces")));
            }
            let mut at = |i: usize, j: usize| match (i, j) {
                (i, 0) => sides[0][i],
                (i, j) if i == n => sides[1][j],
                (i, j) if j == m => sides[2][n - i],
                (0, j) => sides[3][m - j],
                _ => {
                    points.push(Vec3::ZERO);
                    points.len() as u32 - 1
                }
            };
            let grid: Vec<u32> = (0..=n).flat_map(|i| (0..=m).map(move |j| (i, j))).map(|(i, j)| at(i, j)).collect();
            parts.push((faces.len() as u32, [n, m]));
            let of = |i: usize, j: usize| grid[i * (m + 1) + j];
            for i in 0..n {
                faces.extend((0..m).map(|j| vec![of(i, j), of(i + 1, j), of(i + 1, j + 1), of(i, j + 1)]));
            }
            let is_plain = n == m && face.sides.iter().all(|side| side.len() == 1);
            plain.push(is_plain.then_some(n as u32));
        }
        let mut around = vec![Vec::new(); cage.points.len()];
        for (number, face) in cage.faces.iter().enumerate() {
            face.sides.iter().flatten().for_each(|point| around[*point as usize].push(number as u32));
        }
        let fine = Cage { points, faces, creases, corners: cage.corners.clone() };
        fine.check()?;
        let net = Net::new(&fine);
        let lines = net.edges.iter().map(|e| lines.contains(&edge(e.ends[0], e.ends[1]))).collect();
        Ok(Fine { cage: fine, net, parts, lines, plain, around })
    }

    /// Where the points of the fine net lie for these points of the cage, and what the shares add up to.
    fn places(&self, points: &[Vec3]) -> Result<(Vec<Vec3>, Vec<f64>)> {
        let mut places = vec![Vec3::ZERO; self.cage.points.len()];
        let mut sums = vec![0.0; places.len()];
        for (point, place) in points.iter().enumerate() {
            for (to, share) in self.shares(point as u32)? {
                places[to as usize] = places[to as usize] + *place * share;
                sums[to as usize] += share;
            }
        }
        Ok((places, sums))
    }

    /// How much a point of the cage counts for the points of the fine net.
    fn shares(&self, point: u32) -> Result<BTreeMap<u32, f64>> {
        if let Some((step, near)) = self.even(point) {
            return Ok(self.stepped(point, step, &near));
        }
        let mut shares = BTreeMap::new();
        for &face in self.net.faces_at(point) {
            let Some([own, next, _, last]) = self.seen_from(face, point) else { continue };
            let steps = [self.line(face, own, next, last)?, self.line(face, own, last, next)?];
            // Row by row over the faces of this quarter
            let mut start = [own, next, 0, last];
            start[2] = self.opposite(face, own);
            let mut row = Some((face, start));
            for (i, first) in steps[0].iter().enumerate() {
                let Some((mut face, mut four)) = row else { break };
                for (j, second) in steps[1].iter().enumerate() {
                    // The place of the first point of this face; the last faces give their far sides, too
                    let share = first * second;
                    if share != 0.0 {
                        if looks(&self.net, face, four[0]) != Look::Even {
                            return Err(self.too_near(point));
                        }
                        let old = shares.insert(four[0], share);
                        if old.is_some_and(|old: f64| (old - share).abs() > ONE) {
                            return Err(self.too_near(point));
                        }
                    }
                    let Some(up) = self.next(face, [four[3], four[2]]) else {
                        // A line that ends in a rim has its last place there
                        if let Some(second) = steps[1].get(j + 1).filter(|_| steps[1].len() == j + 2) {
                            shares.insert(four[3], first * second);
                        }
                        break;
                    };
                    (face, four) = up;
                }
                let Some((face, four)) = row else { break };
                row = self.next(face, [four[1], four[2]]).map(|(f, q)| (f, [q[0], q[3], q[2], q[1]]));
                if row.is_none() && i + 2 == steps[0].len() {
                    self.last_row(&mut shares, (face, four), steps[0][i + 1], &steps[1]);
                }
            }
        }
        Ok(shares)
    }

    /// The places on a rim or a sharp edge where the lines of one quarter end.
    fn last_row(&self, shares: &mut BTreeMap<u32, f64>, start: (u32, [u32; 4]), first: f64, seconds: &[f64]) {
        let (mut face, mut four) = start;
        for (j, second) in seconds.iter().enumerate() {
            shares.insert(four[1], first * second);
            match self.next(face, [four[3], four[2]]) {
                Some(up) => (face, four) = up,
                None => {
                    if let Some(second) = seconds.get(j + 1) {
                        shares.insert(four[2], first * second);
                    }
                    break;
                }
            }
        }
    }

    fn too_near(&self, point: u32) -> Error {
        Error::limit(format!(
            "a T-junction of a cage too near to a special point or the end of a sharp edge, at point {point}"
        ))
    }

    /// The corners of a face from one of them on.
    fn seen_from(&self, face: u32, point: u32) -> Option<[u32; 4]> {
        let mut four = self.net.four(face)?;
        let at = four.iter().position(|p| *p == point)?;
        four.rotate_left(at);
        Some(four)
    }

    fn opposite(&self, face: u32, point: u32) -> u32 {
        self.seen_from(face, point).map_or(point, |four| four[2])
    }

    /// The face beyond the side `over` = [a, b] of a face, with its corners in the order [a, b, beyond b,
    /// beyond a]. `None` at a rim and at a sharp edge.
    fn next(&self, face: u32, over: [u32; 2]) -> Option<(u32, [u32; 4])> {
        let side = *self.net.sides(face).iter().find(|e| {
            let ends = self.net.edges[**e as usize].ends;
            ends.contains(&over[0]) && ends.contains(&over[1])
        })?;
        if self.net.edges[side as usize].sharp > 0.0 {
            return None;
        }
        let other = self.net.across(side, face)?;
        let four = self.net.four(other)?;
        let at = four.iter().position(|p| *p == over[0])?;
        let (after, before) = (four[(at + 1) % 4], four[(at + 3) % 4]);
        let far = four[(at + 2) % 4];
        let beside = if after == over[1] { before } else { after };
        Some((other, [over[0], over[1], far, beside]))
    }

    /// How a point counts along one line that leaves it, at the fine steps 0, 1, 2 and so on, up to where it counts no more
    /// or the line ends. `face` is the face between the line to `ahead` and the one to `beside`.
    fn line(&self, face: u32, own: u32, ahead: u32, beside: u32) -> Result<Vec<f64>> {
        let front = self.row(face, own, ahead, beside);
        let is_end = self.edge_of(face, own, beside).is_some_and(|e| self.net.edges[e as usize].sharp > 0.0);
        let back = if is_end {
            Row { knots: Vec::new(), ends: true }
        } else {
            let behind = self.next(face, [own, beside]);
            let (face, four) = behind.ok_or_else(|| self.too_near(own))?;
            self.row(face, own, four[3], beside)
        };
        let known = |row: &Row| row.ends || row.knots.len() >= 2;
        if !known(&front) || !known(&back) {
            return Err(self.too_near(own));
        }
        let line = Line { front, back };
        let last = match line.front.knots.get(1) {
            Some(second) if !(line.front.ends && line.front.knots.len() == 2) => second - 1,
            _ => line.front.knots.last().copied().unwrap_or(0),
        };
        Ok((0..=last).map(|t| line.share(t)).collect())
    }

    fn edge_of(&self, face: u32, a: u32, b: u32) -> Option<u32> {
        let sides = self.net.sides(face).iter().copied();
        sides.into_iter().find(|e| {
            let ends = self.net.edges[*e as usize].ends;
            ends.contains(&a) && ends.contains(&b)
        })
    }

    /// Walks from a point along the side of a face, on the faces on the side of `beside`, to the third line that crosses.
    fn row(&self, face: u32, own: u32, ahead: u32, beside: u32) -> Row {
        let mut row = Row { knots: Vec::new(), ends: false };
        let (mut face, mut from, mut at, mut up) = (face, own, ahead, beside);
        for steps in 1..=self.cage.faces.len() as i64 {
            let far = self.opposite(face, from);
            let far = if far == up { return row } else { far };
            let Some(across) = self.edge_of(face, at, far) else { return row };
            // Every line that touches this one from a side counts
            let straight = self.straight(at, face, from);
            let crossing = self.net.edges_at(at).iter().any(|e| {
                let end = self.net.other_end(*e, at);
                end != from && Some(end) != straight && self.lines[*e as usize]
            });
            let is_end = self.net.edges[across as usize].sharp > 0.0;
            if crossing || is_end {
                row.knots.push(steps);
            }
            row.ends = is_end;
            if is_end || row.knots.len() == 3 {
                return row;
            }
            let (Some((next, four)), Some(ahead)) = (self.next(face, [at, far]), straight) else { return row };
            if four[3] != ahead {
                return row;
            }
            (face, from, at, up) = (next, at, ahead, far);
        }
        row
    }

    /// The point after `at` on the line that comes from `from`, where four faces or a rim let it go straight on.
    fn straight(&self, at: u32, face: u32, from: u32) -> Option<u32> {
        let edge = self.edge_of(face, from, at)?;
        let beside: Vec<u32> = self.net.edges[edge as usize].faces.to_vec();
        let mut others = self.net.edges_at(at).iter().filter(|e| {
            **e != edge
                && !self.net.edges[**e as usize].faces.iter().any(|f| *f != crate::net::NONE && beside.contains(f))
        });
        let next = others.next().map(|e| self.net.other_end(*e, at));
        next.filter(|_| others.next().is_none())
    }

    /// The step of a point around which no T-junction lies and all steps are the same, over two rings of faces, and these.
    fn even(&self, point: u32) -> Option<(u32, Vec<u32>)> {
        let first = &self.around[point as usize];
        let step = self.plain[*first.first()? as usize]?;
        let mut near: BTreeSet<u32> = first.iter().copied().collect();
        for _ in 0..2 {
            if near.iter().any(|face| self.plain[*face as usize] != Some(step)) {
                return None;
            }
            let corners: Vec<u32> = near.iter().flat_map(|face| self.corners(*face)).collect();
            near.extend(corners.iter().flat_map(|p| self.around[*p as usize].iter().copied()));
        }
        // The second ring need not be plain, but what lies in it is not reached by the point then
        let inner: BTreeSet<u32> =
            first.iter().flat_map(|f| self.corners(*f)).flat_map(|p| self.around[p as usize].clone()).collect();
        Some((step, inner.into_iter().collect()))
    }

    /// The four corners of a face of the cage.
    fn corners(&self, face: u32) -> [u32; 4] {
        let (first, [n, m]) = self.parts[face as usize];
        let at = |i: usize, j: usize| &self.cage.faces[first as usize + i * m + j];
        [at(0, 0)[0], at(n - 1, 0)[1], at(n - 1, m - 1)[2], at(0, m - 1)[3]]
    }

    /// The shares by the steps of Catmull and Clark: right also at special points and sharp edges.
    fn stepped(&self, point: u32, step: u32, near: &[u32]) -> BTreeMap<u32, f64> {
        let mut own = Cage::default();
        let mut numbers = BTreeMap::new();
        for &face in near {
            let corners = self.corners(face).map(|p| {
                *numbers.entry(p).or_insert_with(|| {
                    own.points.push(if p == point { Vec3::X } else { Vec3::ZERO });
                    own.points.len() as u32 - 1
                })
            });
            own.faces.push(corners.to_vec());
        }
        for (&a, &i) in &numbers {
            if let Some(sharp) = self.cage.corners.get(&a) {
                own.corners.insert(i, *sharp);
            }
        }
        for (number, &face) in near.iter().enumerate() {
            let (first, [n, m]) = self.parts[face as usize];
            let sides = [first, first + ((n - 1) * m) as u32, first + (n * m - 1) as u32, first + (m - 1) as u32];
            for (k, small) in sides.into_iter().enumerate() {
                let side = self.net.sides(small)[k];
                let fine = &self.net.edges[side as usize];
                if self.cage.creases.contains_key(&edge(fine.ends[0], fine.ends[1])) {
                    let corners = &own.faces[number];
                    own.creases.insert(edge(corners[k], corners[(k + 1) % 4]), f64::INFINITY);
                }
            }
        }
        let mut net = Net::new(&own);
        (0..step.trailing_zeros()).for_each(|_| net = net.refined());
        let mut shares = BTreeMap::new();
        for small in 0..net.count() {
            let tag = net.tags[small as usize];
            let (first, [_, m]) = self.parts[near[tag.root as usize] as usize];
            let fine = self.net.face(first + tag.at[0] * m as u32 + tag.at[1]);
            for (a, b) in net.face(small).iter().zip(fine) {
                let share = net.place(*a).x;
                if share != 0.0 {
                    shares.insert(*b, share);
                }
            }
        }
        shares
    }

    /// Which faces and points of this net are which of another one that divides the same surface in the same way. Both cages
    /// have faces with the same first corners under the same numbers.
    pub fn matched(&self, new: &Fine) -> Result<Same> {
        let wrong = || Error::broken("two fine nets of one cage are different");
        const OPEN: u32 = u32::MAX;
        let mut same = Same { faces: vec![OPEN; new.net.count() as usize], points: vec![OPEN; new.cage.points.len()] };
        if new.net.count() != self.net.count() || new.cage.points.len() != self.cage.points.len() {
            return Err(wrong());
        }
        for (number, (first, _)) in self.parts.iter().enumerate() {
            let mut waiting = vec![(new.parts[number].0, *first, 0usize)];
            while let Some((face, old, turn)) = waiting.pop() {
                if same.faces[face as usize] != OPEN {
                    continue;
                }
                same.faces[face as usize] = old;
                let (own, other) = (new.net.face(face), self.net.face(old));
                for k in 0..4 {
                    same.points[own[k] as usize] = other[(k + turn) % 4];
                }
                for k in 0..4 {
                    let sides = (new.net.sides(face)[k], self.net.sides(old)[(k + turn) % 4]);
                    let Some(next) = new.net.across(sides.0, face) else { continue };
                    let there = self.net.across(sides.1, old).ok_or_else(wrong)?;
                    let at = |net: &Net, face: u32, side: u32| net.sides(face).iter().position(|s| *s == side);
                    let from = at(&new.net, next, sides.0).ok_or_else(wrong)?;
                    let to = at(&self.net, there, sides.1).ok_or_else(wrong)?;
                    waiting.push((next, there, (to + 4 - from) % 4));
                }
            }
        }
        if same.faces.contains(&OPEN) { Err(wrong()) } else { Ok(same) }
    }

    /// Where the points of the cage of this net have to lie so that it has the surface of an older one, and the faces of the
    /// cage in which it cannot have it: none when all is well. `None` when a point beside a special one would have to change.
    pub fn pulled_back(
        &self,
        cage: &TCage,
        old: &Fine,
        same: &Same,
        limit: f64,
    ) -> Result<Option<(Vec<Vec3>, BTreeSet<u32>)>> {
        let mut points = Vec::with_capacity(cage.points.len());
        for point in 0..cage.points.len() as u32 {
            let before = ((point as usize) < old.around.len()).then(|| old.even(point)).flatten();
            let now = self.even(point);
            if let (Some((a, _)), Some((b, _))) = (&before, &now)
                && a == b
            {
                points.push(cage.points[point as usize]);
                continue;
            }
            let face = self.net.faces_at(point)[0];
            let Some([own, next, _, last]) = self.seen_from(face, point) else { return Ok(None) };
            let there = same.faces[face as usize];
            let first = old.net.face(there).iter().position(|p| *p == same.points[own as usize]);
            let (Some(piece), Some(first)) = (regular(&old.net, there), first) else { return Ok(None) };
            let around = |ahead: u32, beside: u32| -> Option<[f64; 3]> {
                let front = *self.row(face, own, ahead, beside).knots.first()?;
                let is_end = self.net.edges[self.edge_of(face, own, beside)? as usize].sharp > 0.0;
                let back = if is_end {
                    front
                } else {
                    let (face, four) = self.next(face, [own, beside])?;
                    *self.row(face, own, four[3], beside).knots.first()?
                };
                Some([-back as f64, 0.0, front as f64])
            };
            let (Some(u), Some(v)) = (around(next, last), around(last, next)) else { return Ok(None) };
            points.push(piece.turned(first).polar(u, v));
        }
        let (places, sums) = self.places(&points)?;
        let mut open = BTreeSet::new();
        for face in 0..self.net.count() {
            let is_off = |p: &u32| {
                let off = places[*p as usize] - old.cage.points[same.points[*p as usize] as usize];
                !(off.length() <= limit && (sums[*p as usize] - 1.0).abs() <= ONE)
            };
            if self.net.face(face).iter().any(is_off) {
                open.insert(self.parts.partition_point(|(first, _)| *first <= face) as u32 - 1);
            }
        }
        Ok(Some((points, open)))
    }
}

/// The lines before and behind a point, with their places counted from it.
struct Line {
    front: Row,
    back: Row,
}

impl Line {
    /// The k-th place from the point, backwards for k below 0. Beyond an end the line is its own mirror image.
    fn knot(&self, k: i64) -> i64 {
        let (row, sign) = if k < 0 { (&self.back, -1) } else { (&self.front, 1) };
        let n = row.knots.len() as i64;
        let at = |i: i64| if i == 0 { 0 } else { sign * row.knots[i as usize - 1] };
        match k.abs() {
            i if i <= n => at(i),
            i if row.ends => 2 * at(n) - self.knot(sign * (2 * n - i)),
            // Too far away to count
            i => at(n) + sign * (i - n) * (at(n) - at((n - 1).max(0))).abs().max(1),
        }
    }

    /// The control value there: 1 in the point, 0 in the others, and beyond an end what goes on straight.
    fn value(&self, k: i64) -> f64 {
        let (row, sign) = if k < 0 { (&self.back, -1) } else { (&self.front, 1) };
        let n = row.knots.len() as i64;
        if k.abs() > n && row.ends {
            2.0 * self.value(sign * n) - self.value(sign * (2 * n - k.abs()))
        } else {
            f64::from(u8::from(k == 0))
        }
    }

    /// How much the point counts for the point of the fine net at a step t from 0 on: the polar form of its spline at the
    /// three fine knots there.
    fn share(&self, t: i64) -> f64 {
        let mut k = 0;
        while self.knot(k + 1) <= t && !(self.front.ends && k + 1 == self.front.knots.len() as i64) {
            k += 1;
        }
        let x = |i: i64| self.knot(i) as f64;
        let mut values = [k - 1, k, k + 1, k + 2].map(|i| self.value(i));
        for (level, at) in [t - 1, t, t + 1].into_iter().enumerate() {
            for i in (level + 1..4).rev() {
                let j = k - 1 + i as i64;
                let (low, high) = (x(j - 2), x(j + 1 - level as i64));
                let share = (at as f64 - low) / (high - low);
                values[i] = values[i - 1] * (1.0 - share) + values[i] * share;
            }
        }
        values[3]
    }
}
