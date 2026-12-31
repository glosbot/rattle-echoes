// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What two triangles have in common: nothing, a point, a piece of a line, or a part of one plane.

use super::place::{Flat, Places, Plane, Whole};
use std::cmp::Ordering::{self, Equal, Greater, Less};

/// A triangle whose corners are on the grid.
pub struct Triangle {
    /// The numbers of its corners in `Places`.
    pub corners: [u32; 3],
    pub whole: [Whole; 3],
    pub plane: Plane,
}

/// What two triangles have in common beside a corner or a side of both.
pub enum Common {
    Nothing,
    /// They lie in one plane and touch or cover each other there.
    Plane,
    Point(u32),
    Line(u32, u32),
}

/// Looks at two triangles. New points get a number in `places`.
pub fn common(places: &mut Places, a: &Triangle, b: &Triangle) -> Common {
    let shared = a.corners.iter().filter(|corner| b.corners.contains(corner)).count();
    let above = b.whole.map(|p| a.plane.side(p));
    if above == [Equal; 3] {
        return if in_plane(places, a, b, shared) { Common::Plane } else { Common::Nothing };
    }
    // Two planes cross in one line, and a side of both lies on it
    if shared >= 2 || above == [Greater; 3] || above == [Less; 3] {
        return Common::Nothing;
    }
    let own = a.whole.map(|p| b.plane.side(p));
    if own == [Greater; 3] || own == [Less; 3] {
        return Common::Nothing;
    }
    // With a common corner, and the rest of one of them on one side of the other, there is nothing more
    let apart = |sides: &[_; 3]| {
        sides.iter().filter(|side| **side == Equal).count() == 1 && !(sides.contains(&Greater) && sides.contains(&Less))
    };
    if shared == 1 && (apart(&above) || apart(&own)) {
        return Common::Nothing;
    }
    let (Some(first), Some(second)) = (ends(places, b, &above, &a.plane), ends(places, a, &own, &b.plane)) else {
        return Common::Nothing;
    };
    // Both pieces lie on the line in which the planes cross
    let Some((axis, _)) = a.plane.crossing(&b.plane) else { return Common::Nothing };
    let sorted = |[p, q]: [u32; 2]| if places.order(p, q, axis).is_gt() { [q, p] } else { [p, q] };
    let ([p, q], [r, s]) = (sorted(first), sorted(second));
    let low = if places.order(p, r, axis).is_lt() { r } else { p };
    let high = if places.order(q, s, axis).is_gt() { s } else { q };
    match places.order(low, high, axis) {
        Greater => Common::Nothing,
        Equal if a.corners.contains(&low) && b.corners.contains(&low) => Common::Nothing,
        Equal => Common::Point(low),
        Less => Common::Line(low, high),
    }
}

/// Where a triangle meets a plane, given the sides on which its corners lie: a piece of a line or twice one point.
fn ends(places: &mut Places, t: &Triangle, sides: &[Ordering; 3], plane: &Plane) -> Option<[u32; 2]> {
    let mut found = Vec::with_capacity(2);
    for k in 0..3 {
        let next = (k + 1) % 3;
        if sides[k] == Equal {
            found.push(t.corners[k]);
        } else if sides[next] != Equal && sides[next] != sides[k] {
            // Always from the corner with the smaller number, although the quotient would be the same place anyway
            let (from, to) = if t.corners[k] < t.corners[next] { (k, next) } else { (next, k) };
            found.push(places.on_plane(t.whole[from], t.whole[to], plane)?);
        }
    }
    Some([*found.first()?, *found.last()?])
}

/// Whether two triangles of one plane have more in common than a corner or a side of both.
fn in_plane(places: &Places, a: &Triangle, b: &Triangle, shared: usize) -> bool {
    if shared == 3 {
        return true;
    }
    let flat = a.plane.flat();
    // All counter-clockwise, seen in the same way
    let own = a.corners;
    let mut other = b.corners;
    if places.turn(flat, other).is_lt() {
        other.reverse();
    }
    // Two triangles are apart when a side of one of them has all of the other on its far side. When it has only corners
    // of the other on it that are its own ends, too, they have no more than these in common.
    let parts = |t: &[u32; 3], other: &[u32; 3]| {
        (0..3).any(|k| {
            let side = [t[k], t[(k + 1) % 3]];
            let turns = other.map(|p| places.turn(flat, [side[0], side[1], p]));
            let on: Vec<u32> = (0..3).filter(|&i| turns[i] == Equal).map(|i| other[i]).collect();
            if turns.contains(&Greater) {
                return false;
            }
            // What else lies on its line must begin where the side ends
            on.iter().all(|p| side.contains(p)) || beyond(places, flat, side, &on)
        })
    };
    !(parts(&own, &other) || parts(&other, &own))
}

/// Whether points on the line of a side all lie at or behind one end of it. At the end itself it is the same point.
fn beyond(places: &Places, flat: Flat, side: [u32; 2], on: &[u32]) -> bool {
    let axis = if places.order(side[0], side[1], flat.u) == Equal { flat.v } else { flat.u };
    let (low, high) =
        if places.order(side[0], side[1], axis).is_lt() { (side[0], side[1]) } else { (side[1], side[0]) };
    on.iter().all(|&p| places.order(p, low, axis).is_le()) || on.iter().all(|&p| places.order(p, high, axis).is_ge())
}
