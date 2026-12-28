// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Points inside a flat outline: in squares, in a hexagonal grid, and at random.

use crate::checks::finite;
use crate::outline::SAME;
use area2d::check_area;
use geom::{DISTANCE, Frame};
use num::{Error, Result, Vec2, Vec3, side_of_line};
use sketch::Border;
use std::cmp::Ordering::{Greater, Less};
use std::collections::BTreeMap;

/// More points than this are refused: it is a mistake in the distance.
const MOST: usize = 1_000_000;

/// The points of a square grid that lie inside an outline, row by row. `place` is the plane of `borders`, which go
/// around one area, with holes; one point of the grid is its origin. `spacing` is the distance of neighbours in
/// millimetres, `angle` turns the rows from x towards y, and `margin` is how far every point stays from the borders at
/// least, such as the radius of what is put there. With the margin 0 a point on the border counts as inside.
pub fn square(place: &Frame, borders: &[Border], spacing: f64, angle: f64, margin: f64) -> Result<Vec<Vec3>> {
    let (sin, cos) = angle.sin_cos();
    in_grid(place, borders, margin, [Vec2::new(cos, sin) * spacing, Vec2::new(-sin, cos) * spacing])
}

/// The same with every second row moved by half a step, so that each point has six neighbours at the same distance: the
/// densest way to put circles.
pub fn hexagonal(place: &Frame, borders: &[Border], spacing: f64, angle: f64, margin: f64) -> Result<Vec<Vec3>> {
    let (sin, cos) = angle.sin_cos();
    let (along, across) = (Vec2::new(cos, sin), Vec2::new(-sin, cos));
    let slanted = along * (spacing / 2.0) + across * (spacing * 3f64.sqrt() / 2.0);
    in_grid(place, borders, margin, [along * spacing, slanted])
}

/// Points at random places inside an outline, spread evenly over it. `distance` is the smallest distance between two of
/// them, and `margin` that from the borders. The same `seed` gives the same points: darts are thrown at the box around
/// the outline, x before y, with the numbers of the generator SplitMix64, and those that do not fit are thrown away.
/// Refused when 1000 darts for each point were not enough: then there is hardly room for so many.
pub fn random(
    place: &Frame,
    borders: &[Border],
    count: usize,
    distance: f64,
    margin: f64,
    seed: u64,
) -> Result<Vec<Vec3>> {
    let outline = Outline::new(place, borders, margin)?;
    if !(distance >= 0.0 && distance.is_finite()) || count > MOST {
        return Err(Error::argument("random points need a count up to a million and a distance from 0 on"));
    }
    let size = outline.high - outline.low;
    // With cells as wide as the distance only neighbours can be too near.
    let wide = distance.max(size.x.max(size.y) / 1000.0);
    let cell = |p: Vec2| (((p.x - outline.low.x) / wide) as i64, ((p.y - outline.low.y) / wide) as i64);
    let mut cells: BTreeMap<(i64, i64), Vec<Vec2>> = BTreeMap::new();
    let mut found = Vec::new();
    let mut state = seed;
    let mut thrown = 0;
    while found.len() < count {
        if thrown >= 1000 * count {
            let text =
                format!("only {} of {count} random points found room with {distance} mm between them", found.len());
            return Err(Error::refused(text));
        }
        thrown += 1;
        let (x, y) = (share(&mut state), share(&mut state));
        let p = outline.low + Vec2::new(size.x * x, size.y * y);
        let (i, j) = cell(p);
        let mut near = (-1..=1).flat_map(|a| (-1..=1).map(move |b| (i + a, j + b))).filter_map(|at| cells.get(&at));
        if near.any(|others| others.iter().any(|other| (*other - p).length() < distance)) || !outline.holds(p) {
            continue;
        }
        cells.entry((i, j)).or_default().push(p);
        found.push(p);
    }
    Ok(found.into_iter().map(|p| place.point(Vec3::new(p.x, p.y, 0.0))).collect())
}

/// The next number from 0 to 1, without 1. SplitMix64 is from Steele, Lea and Flood, "Fast Splittable Pseudorandom
/// Number Generators", 2014.
fn share(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// All sums of whole multiples of two steps that lie in the outline, in the order of the second, then the first.
fn in_grid(place: &Frame, borders: &[Border], margin: f64, [a, b]: [Vec2; 2]) -> Result<Vec<Vec3>> {
    let outline = Outline::new(place, borders, margin)?;
    let whole = a.cross(b);
    if !(whole.is_finite() && a.length() > SAME) {
        return Err(Error::argument("a grid needs a distance above 0 and an angle"));
    }
    let (low, high) = (outline.low, outline.high);
    let corners = [low, high, Vec2::new(low.x, high.y), Vec2::new(high.x, low.y)];
    // How many steps lead to a point.
    let range = |of: &dyn Fn(Vec2) -> f64| {
        let steps = corners.map(of);
        let (least, most) = (
            steps.iter().copied().fold(f64::INFINITY, f64::min),
            steps.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        );
        ((least - 1e-6).ceil(), (most + 1e-6).floor())
    };
    let first = range(&|p| p.cross(b) / whole);
    let second = range(&|p| a.cross(p) / whole);
    if (first.1 - first.0 + 1.0).max(0.0) * (second.1 - second.0 + 1.0).max(0.0) > MOST as f64 {
        return Err(Error::refused("a grid with more than a million points"));
    }
    let mut found = Vec::new();
    for j in second.0 as i64..=second.1 as i64 {
        for i in first.0 as i64..=first.1 as i64 {
            let p = a * i as f64 + b * j as f64;
            if outline.holds(p) {
                found.push(place.point(Vec3::new(p.x, p.y, 0.0)));
            }
        }
    }
    Ok(found)
}

/// The borders of an area with their facets.
struct Outline<'a> {
    borders: &'a [Border],
    margin: f64,
    lines: Vec<Vec<Vec2>>,
    low: Vec2,
    high: Vec2,
}

impl<'a> Outline<'a> {
    fn new(place: &Frame, borders: &'a [Border], margin: f64) -> Result<Outline<'a>> {
        if !finite(place.origin) || !(margin >= 0.0 && margin.is_finite()) {
            return Err(Error::argument("points inside an outline need a plane and a margin from 0 on"));
        }
        if borders.is_empty() {
            return Err(Error::argument("points inside an outline need an outline"));
        }
        check_area(borders)?;
        let (mut low, mut high) = (Vec2::new(f64::INFINITY, f64::INFINITY), Vec2::new(-f64::INFINITY, -f64::INFINITY));
        for (_, segment) in borders.iter().flatten() {
            let (a, b) = segment.bounds();
            low = Vec2::new(low.x.min(a.x), low.y.min(a.y));
            high = Vec2::new(high.x.max(b.x), high.y.max(b.y));
        }
        let lines = lines(borders, DISTANCE)?;
        Ok(Outline { borders, margin, lines, low, high })
    }

    /// Does a point lie inside, at least `margin` from every border?
    fn holds(&self, p: Vec2) -> bool {
        let at = Vec3::new(p.x, p.y, 0.0);
        let pieces = self.borders.iter().flatten();
        let far = pieces.map(|(_, s)| (s.curve.point(s.nearest(at)) - at).length()).fold(f64::INFINITY, f64::min);
        if far < self.margin - SAME {
            return false;
        }
        if far <= SAME {
            return true;
        }
        // Beside a border the facets have to be finer than the point is far from it.
        if far > DISTANCE {
            return inside(&self.lines, p);
        }
        lines(self.borders, far.max(2.0 * SAME)).is_ok_and(|lines| inside(&lines, p))
    }
}

fn lines(borders: &[Border], distance: f64) -> Result<Vec<Vec<Vec2>>> {
    let line = |border: &Border| -> Result<Vec<Vec2>> {
        let mut line = Vec::new();
        for (_, segment) in border {
            let stops = segment.facets(distance, &[])?;
            line.extend(stops[..stops.len() - 1].iter().map(|t| segment.curve.point(*t)).map(|p| Vec2::new(p.x, p.y)));
        }
        Ok(line)
    };
    borders.iter().map(line).collect()
}

/// Do the closed lines go around the point an odd number of times? The way of a border does not matter then.
fn inside(lines: &[Vec<Vec2>], p: Vec2) -> bool {
    let mut odd = false;
    for line in lines {
        for (i, &a) in line.iter().enumerate() {
            let b = line[(i + 1) % line.len()];
            // A ray towards +x: each side counts its lower end and not its upper one.
            let side = side_of_line(a, b, p);
            odd ^= (a.y <= p.y && p.y < b.y && side == Greater) || (b.y <= p.y && p.y < a.y && side == Less);
        }
    }
    odd
}
