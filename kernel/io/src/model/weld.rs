// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! One point for all corners at the same place.

use super::Triangles;
use num::Vec3;
use std::collections::BTreeMap;

/// Gives points numbers, the same one for the same place. Only places with the same digits are the same.
#[derive(Debug, Default)]
pub(crate) struct Welder {
    /// Each point once, in the order in which they came.
    pub points: Vec<Vec3>,
    /// Numbers of points, at a place that follows from their digits or behind it; `u32::MAX` is free. At most half full.
    table: Vec<u32>,
}

impl Welder {
    /// The number of the point at this place.
    pub fn add(&mut self, p: Vec3) -> u32 {
        // -0 and 0 are one place
        let p = Vec3::new(p.x + 0.0, p.y + 0.0, p.z + 0.0);
        if self.table.len() < 2 * (self.points.len() + 1) {
            self.grow();
        }
        let mask = self.table.len() - 1;
        let mut at = spread(p) as usize & mask;
        loop {
            let number = self.table[at];
            if number == u32::MAX {
                self.table[at] = self.points.len() as u32;
                self.points.push(p);
                return self.points.len() as u32 - 1;
            }
            if self.points[number as usize] == p {
                return number;
            }
            at = (at + 1) & mask;
        }
    }

    fn grow(&mut self) {
        let size = (4 * self.points.len()).next_power_of_two().max(64);
        self.table = vec![u32::MAX; size];
        for (number, p) in (0u32..).zip(&self.points) {
            let mut at = spread(*p) as usize & (size - 1);
            while self.table[at] != u32::MAX {
                at = (at + 1) & (size - 1);
            }
            self.table[at] = number;
        }
    }
}

/// A number that differs in all its bits for places that differ in a few.
fn spread(p: Vec3) -> u64 {
    [p.x, p.y, p.z].iter().fold(0x9e37_79b9_7f4a_7c15, |sum: u64, x| {
        let mixed = (sum ^ x.to_bits()).wrapping_mul(0xff51_afd7_ed55_8ccd);
        mixed ^ mixed >> 32
    })
}

/// The part with one point for each place. Triangles that name one place twice are left out with all that belongs to
/// them; the number says how many. Points that nothing names stay.
fn joined_points(part: &mut Triangles) -> usize {
    let mut welder = Welder::default();
    let numbers: Vec<u32> = part.points.iter().map(|p| welder.add(*p)).collect();
    part.points = welder.points;
    part.triangles.iter_mut().flatten().chain(part.lines.iter_mut().flatten()).for_each(|c| *c = numbers[*c as usize]);
    without_empty(part)
}

/// Leaves out the triangles that name a point twice, and says how many there were.
fn without_empty(part: &mut Triangles) -> usize {
    let is_empty = |[a, b, c]: &[u32; 3]| a == b || b == c || c == a;
    let count = part.triangles.iter().filter(|corners| is_empty(corners)).count();
    if count > 0 {
        let stays: Vec<bool> = part.triangles.iter().map(|corners| !is_empty(corners)).collect();
        keep(&mut part.triangles, &stays);
        keep(&mut part.looks, &stays);
        keep(&mut part.normals, &stays);
        keep(&mut part.colours, &stays);
        keep(&mut part.places, &stays);
    }
    count
}

/// Keeps the entries that stay; an empty list stays empty.
fn keep<T>(list: &mut Vec<T>, stays: &[bool]) {
    let mut stays = stays.iter();
    list.retain(|_| stays.next().copied().unwrap_or(true));
}

/// How far two corners may lie apart that are one, as a share of the largest coordinate: a few steps of a number of 32 bits.
const ROUNDED: f64 = 1.0 / (1 << 21) as f64;

/// The points at the borders where the triangles are open, by the numbers of their corners.
fn border_points(part: &Triangles) -> Vec<u32> {
    let mut sides: Vec<[u32; 2]> = Vec::with_capacity(3 * part.triangles.len());
    for [a, b, c] in &part.triangles {
        sides.extend([[*a, *b], [*b, *c], [*c, *a]].map(|[a, b]| [a.min(b), a.max(b)]));
    }
    sides.sort_unstable();
    let open = sides.chunk_by(|a, b| a == b).filter(|same| same.len() % 2 == 1);
    let mut points: Vec<u32> = open.flat_map(|same| same[0]).collect();
    points.sort_unstable();
    points.dedup();
    points
}

/// Some programs work out a corner once for each face that ends in it, and the last digits differ. Points at open borders
/// that lie so near to each other become one, if that closes the solid; otherwise the part stays as it is.
fn close(part: &mut Triangles) -> usize {
    let border = border_points(part);
    let size = border
        .iter()
        .map(|&i| part.points[i as usize])
        .fold(0.0, |most: f64, p| most.max(p.x.abs()).max(p.y.abs()).max(p.z.abs()));
    let near = size * ROUNDED;
    if border.is_empty() || near <= 0.0 {
        return 0;
    }
    // Two points that are near each other lie in one cell or in two that touch
    let cell = |p: Vec3| [p.x, p.y, p.z].map(|x| (x / near).floor() as i64);
    let mut cells: BTreeMap<[i64; 3], u32> = BTreeMap::new();
    let mut numbers: Vec<u32> = (0u32..).take(part.points.len()).collect();
    for number in border {
        let p = part.points[number as usize];
        let [x, y, z] = cell(p);
        let around = (0..27).map(|i| [x + i / 9 - 1, y + i / 3 % 3 - 1, z + i % 3 - 1]);
        let known = around
            .filter_map(|cell| cells.get(&cell).copied())
            .find(|&other| (part.points[other as usize] - p).length() <= near);
        match known {
            Some(other) => numbers[number as usize] = other,
            None => _ = cells.entry([x, y, z]).or_insert(number),
        }
    }
    let mut closed = part.clone();
    let corners = closed.triangles.iter_mut().flatten().chain(closed.lines.iter_mut().flatten());
    corners.for_each(|c| *c = numbers[*c as usize]);
    let empty = without_empty(&mut closed);
    if closed.triangles.is_empty() || closed.mesh().check().is_err() {
        return 0;
    }
    // The points that nothing names any more go
    let mut count = 0;
    let places: Vec<u32> = (0u32..)
        .zip(&numbers)
        .map(|(own, &number)| {
            count += u32::from(own == number);
            count - u32::from(own == number)
        })
        .collect();
    let mut stays = (0u32..).zip(&numbers).map(|(own, &number)| own == number);
    closed.points.retain(|_| stays.next().unwrap_or(true));
    let corners = closed.triangles.iter_mut().flatten().chain(closed.lines.iter_mut().flatten());
    corners.for_each(|c| *c = places[*c as usize]);
    *part = closed;
    empty
}

/// What every reader does with a part at the end: triangles that name a point twice go, and where the triangles do not close
/// a solid as the file numbers its points, points with the same digits become one, and then, if that closes it, those that
/// differ by the last digits of 32 bits. The number says how many triangles went.
///
/// A file that keeps points apart where a body only touches itself has a reason for it, so a closed part stays as it is.
pub(crate) fn settled(part: &mut Triangles) -> usize {
    let is_done = |part: &Triangles| part.triangles.is_empty() || part.mesh().check().is_ok();
    let mut empty = without_empty(part);
    if !is_done(part) {
        empty += joined_points(part);
        if !is_done(part) {
            empty += close(part);
        }
    }
    empty
}
