// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! In which order Fusion lists the areas of a sketch. Designs take areas by their number.
//!
//! Nobody has written it down. Three meshes and a report that came out of Fusion show it: two grids of nine squares that
//! touch, whose heights tell the number of each square, a ring around a ring around a disc, and a plate with a hole. One
//! walk explains them all:
//!
//! - It begins in the largest area, in the last one of equal size.
//! - From there it steps into a neighbour, an area on the other side of an edge. It looks for one along the border,
//!   clockwise from the edge over which it came, and takes the first in which it has not been. When there is none, it goes
//!   back until there is.
//! - The list is this walk from its end to its beginning.
//!
//! Assumed is what the files do not show: that areas which do not touch follow one another from small to large, where the
//! first step begins when the area has not one stretch outside but several or none, and that the border with the edge of
//! entry is looked along before the others. [`in_known_order`] tells whether any of that matters.

use crate::area::{Area, Border};
use geom::{Frame, Segment};
use num::Vec3;
use std::collections::{BTreeSet, HashMap};

/// A stretch that is shorter than this part of its piece is none.
const SHORT: f64 = 1e-8;

/// A stretch of a border, seen from the area inside it.
#[derive(Clone, Copy)]
struct Side {
    /// The area on the other side. None at the outside.
    next: Option<usize>,
    /// Its middle. The neighbour sees the same one.
    middle: Vec3,
}

/// Puts the areas of one plane in Fusion's order. They are given from small to large, those of equal size as they were
/// drawn.
pub(crate) fn in_order(areas: Vec<Area>) -> Vec<Area> {
    let order = order(&areas);
    let mut areas: Vec<Option<Area>> = areas.into_iter().map(Some).collect();
    order.into_iter().filter_map(|number| areas[number].take()).collect()
}

/// The numbers of these areas in the order of `in_order`.
pub(crate) fn order(areas: &[Area]) -> Vec<usize> {
    let mut order = walk(areas);
    order.reverse();
    order
}

/// Of which areas files of Fusion show whether they come before or after this one, all by their numbers in the list of
/// [`areas`](crate::areas). They do when the walk leads from one to the other without a choice that no file shows.
pub fn in_known_order(areas: &[Area], one: usize) -> BTreeSet<usize> {
    let Some(place) = areas.get(one).map(|area| area.place) else { return BTreeSet::new() };
    let along = along(areas, &place);
    let sides =
        |area: usize| areas[area].borders.iter().map(|border| clockwise(border, area, &along)).collect::<Vec<_>>();
    let (mut group, mut new) = (BTreeSet::new(), vec![one]);
    while let Some(area) = new.pop() {
        if group.insert(area) {
            new.extend(sides(area).iter().flatten().filter_map(|side| side.next));
        }
    }
    // The walk came to them from the last number down to the first.
    let start = group.last().copied().unwrap_or(one);
    if one != start && group.iter().any(|&area| is_open(area, &sides(area))) {
        return BTreeSet::from([one, start]);
    }
    group
}

/// Whether the walk had to choose between neighbours of this area in a way that no file shows.
fn is_open(area: usize, borders: &[Vec<Side>]) -> bool {
    let is_new = |side: &Side| side.next.is_some_and(|next| next < area);
    let new: BTreeSet<_> = borders.iter().flatten().filter(|side| is_new(side)).map(|side| side.next).collect();
    if new.len() < 2 {
        return false;
    }
    let mut with_new = borders.iter().filter(|sides| sides.iter().any(is_new));
    let (Some(border), None) = (with_new.next(), with_new.next()) else { return true };
    // Of the neighbours where it was before, it came from the one where it was last.
    let door = borders.iter().flatten().filter_map(|side| side.next).filter(|&next| next > area).min();
    let is_door = |side: &Side| side.next == door;
    let stretches = (0..border.len()).filter(|&at| is_door(&border[at]) && !is_door(&border[(at + 1) % border.len()]));
    stretches.count() != 1
}

/// The areas of one plane as the walk comes to them. They are given from small to large.
fn walk(areas: &[Area]) -> Vec<usize> {
    let Some(first) = areas.first() else { return Vec::new() };
    let along = along(areas, &first.place);
    let mut walk = Vec::with_capacity(areas.len());
    let mut seen = vec![false; areas.len()];
    // The largest one that is left is the last one.
    for start in (0..areas.len()).rev() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        walk.push(start);
        let mut path = vec![(start, onwards(&areas[start], start, None, &along).into_iter())];
        while let Some((here, ways)) = path.last_mut() {
            let (here, Some((next, door))) = (*here, ways.next()) else {
                path.pop();
                continue;
            };
            if !seen[next] {
                seen[next] = true;
                walk.push(next);
                path.push((next, onwards(&areas[next], next, Some((here, door)), &along).into_iter()));
            }
        }
    }
    walk
}

/// The neighbours of an area with the places where they are, clockwise from the door, which is the area and the place
/// from which the walk came. Without one it begins at the outside.
fn onwards(area: &Area, number: usize, door: Option<(usize, Vec3)>, along: &Along) -> Vec<(usize, Vec3)> {
    let mut borders: Vec<Vec<Side>> = area.borders.iter().map(|border| clockwise(border, number, along)).collect();
    let mut first = (0, 0, f64::INFINITY);
    for (border, sides) in borders.iter().enumerate() {
        for (place, side) in sides.iter().enumerate().filter(|(_, side)| side.next == door.map(|door| door.0)) {
            let far = door.map_or(0.0, |door| (side.middle - door.1).length());
            if far < first.2 {
                first = (border, place, far);
            }
        }
    }
    if first.0 < borders.len() {
        let mut sides = borders.remove(first.0);
        sides.rotate_left(first.1);
        borders.insert(0, sides);
    }
    borders.into_iter().flatten().filter_map(|side| Some((side.next?, side.middle))).collect()
}

/// The areas along each curve, by the number of the curve: which one, and from where to where.
type Along = HashMap<u32, Vec<(usize, f64, f64)>>;

fn along(areas: &[Area], place: &Frame) -> Along {
    let mut along = Along::new();
    for (number, area) in areas.iter().enumerate().filter(|(_, area)| area.place == *place) {
        for (curve, piece) in area.borders.iter().flatten() {
            let (low, high) = ends(piece);
            along.entry(*curve).or_default().push((number, low, high));
        }
    }
    along
}

/// What lies beside a border of an area, clockwise.
fn clockwise(border: &Border, number: usize, along: &Along) -> Vec<Side> {
    let mut all = Vec::with_capacity(border.len());
    for (curve, piece) in border.iter().rev() {
        let (low, high) = ends(piece);
        let is_long = |from: f64, to: f64| to - from > SHORT * (high - low);
        let mut shared = Vec::new();
        for &(next, from, to) in along.get(curve).into_iter().flatten().filter(|side| side.0 != number) {
            let mut meet = |by: f64| {
                let (from, to) = (low.max(from + by), high.min(to + by));
                if is_long(from, to) {
                    shared.push((from, to, next));
                }
            };
            meet(0.0);
            // The other area may count the angles of a circle from another turn on.
            if let Some(turn) = piece.curve.period() {
                let nearest = ((low - from) / turn).round();
                let turns = [nearest - 1.0, nearest, nearest + 1.0].into_iter().filter(|turns| *turns != 0.0);
                turns.for_each(|turns| meet(turns * turn));
            }
        }
        shared.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut sides, mut done) = (Vec::new(), low);
        for (from, to, next) in shared {
            if is_long(done, from) {
                sides.push((done, from, None));
            }
            sides.push((from, to, Some(next)));
            done = to;
        }
        if is_long(done, high) {
            sides.push((done, high, None));
        }
        if piece.start < piece.end {
            sides.reverse();
        }
        let middle = |from: f64, to: f64| piece.curve.point((from + to) / 2.0);
        all.extend(sides.into_iter().map(|(from, to, next)| Side { next, middle: middle(from, to) }));
    }
    all
}

/// The lower and the higher end of a piece.
fn ends(piece: &Segment) -> (f64, f64) {
    (piece.start.min(piece.end), piece.start.max(piece.end))
}
