// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Lines that run around the sign at some distance from its outline, and how the seam cuts them into halves
//!.

use crate::plane::{Line, Point, along, contains, distance, distance_to_border, meeting, sides, signed_area};
use cad::python::{hypot, sum, text};
use cad::{Result, Stop};

/// Two lines that enclose less than this are parallel.
const PARALLEL: f64 = 1e-15;

/// A polygon whose sides all lie `by` further inside, with sharp corners. Corner i belongs to corner i of the polygon.
///
/// Stops when a side would turn around: then the polygon has a place that is narrower than twice the distance.
pub fn inset(polygon: &[Point], by: f64) -> Result<Vec<Point>> {
    let fault = |text: String| Stop::value(format!("offset_polygon_inward: {text}"));
    if polygon.len() < 3 {
        return Err(fault(format!("need >= 3 points, got {}", polygon.len())));
    }
    if by <= 0.0 {
        return Err(fault(format!("dist must be > 0, got {} mm", text(by))));
    }
    let area = signed_area(polygon);
    if area.abs() < 1e-9 {
        return Err(fault("degenerate (zero-area) polygon".to_string()));
    }
    // On the left of a side is the inside when the corners go anticlockwise.
    let to_inside = if area > 0.0 { by } else { -by };
    let mut to_left = Vec::new();
    for (index, (from, to)) in sides(polygon).enumerate() {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let length = hypot(dx, dy);
        if length <= 1e-9 {
            return Err(fault(format!("zero-length edge at index {index}")));
        }
        to_left.push((-dy / length, dx / length));
    }
    let mut moved = Vec::new();
    for (index, corner) in polygon.iter().enumerate() {
        let before = to_left[(index + polygon.len() - 1) % polygon.len()];
        let step = corner_step(before, to_left[index])
            .map_err(|why| fault(format!("{} at vertex {index}{}", why.0, why.1)))?;
        moved.push((corner.0 + to_inside * step.0, corner.1 + to_inside * step.1));
    }
    for (index, (old, new)) in sides(polygon).zip(sides(&moved)).enumerate() {
        let same_way = (new.1.0 - new.0.0) * (old.1.0 - old.0.0) + (new.1.1 - new.0.1) * (old.1.1 - old.0.1);
        if same_way <= 0.0 {
            return Err(fault(format!(
                "inward offset {} mm everted edge {index} (offset exceeds the local inradius); offset too large",
                text(by)
            )));
        }
    }
    let rest = signed_area(&moved);
    if rest * area <= 0.0 || rest.abs() >= area.abs() {
        return Err(fault(format!(
            "inward offset {} mm did not shrink the silhouette (area |{area:.3}| -> |{rest:.3}| mm^2)",
            text(by)
        )));
    }
    Ok(moved)
}

/// How far a corner moves when both of its sides move by one, given the directions in which they move. The error says why
/// it cannot: a text for before the number of the corner and one for after it.
fn corner_step(before: Point, after: Point) -> std::result::Result<Point, (&'static str, String)> {
    let sum = (before.0 + after.0, before.1 + after.1);
    let length = hypot(sum.0, sum.1);
    if length <= 1e-9 {
        return Err(("180-degree reversal", "; cannot mitre a spike".to_string()));
    }
    let middle = (sum.0 / length, sum.1 / length);
    let cos_half = middle.0 * after.0 + middle.1 * after.1;
    if cos_half < 1e-3 {
        return Err(("miter blow-up", format!(" (near-reversal, cos_half={cos_half:.4})")));
    }
    Ok((middle.0 / cos_half, middle.1 / cos_half))
}

/// The lines that run around the sign `by` inside of its outline, cut by the seam: those of half A and those of half B.
pub fn ring(outline: &[Point], seam: &[Point], halves: &[Vec<Point>; 2], by: f64) -> Result<[Vec<Vec<Point>>; 2]> {
    let mut lines = [Vec::new(), Vec::new()];
    for piece in cut_loop(&inset(outline, by)?, seam)? {
        let middle = middle_of(&piece);
        let half = match halves.each_ref().map(|half| contains(half, middle)) {
            [true, false] => 0,
            [false, true] => 1,
            // On the border between the halves: it belongs to the half in which it lies deeper.
            [true, true] => {
                let [in_a, in_b] = halves.each_ref().map(|half| distance_to_border(middle, half));
                if in_a >= in_b { 0 } else { 1 }
            }
            // Between two crossings that are almost the same place, outside of the sign.
            [false, false] => continue,
        };
        lines[half].push(piece);
    }
    for (name, lines) in ["A", "B"].iter().zip(&lines) {
        if lines.is_empty() {
            return Err(Stop::value(format!("groove_band_centerline: half {name} centerline empty after clip")));
        }
    }
    Ok(lines)
}

/// Cuts a closed line wherever another line crosses it. The pieces follow each other around the loop, and two neighbours
/// share the point between them.
fn cut_loop(closed: &[Point], across: &[Point]) -> Result<Vec<Vec<Point>>> {
    // The corners of the loop and the crossings, in their order. The crossings are marked.
    let mut walk: Vec<(Point, bool)> = Vec::new();
    for side in sides(closed) {
        walk.push((side.0, false));
        walk.extend(crossings(side, across).into_iter().map(|place| (place, true)));
    }
    let count = walk.iter().filter(|(_, crossing)| *crossing).count();
    let first = walk.iter().position(|(_, crossing)| *crossing).unwrap_or(0);
    if count < 2 {
        return Err(Stop::value(format!(
            "groove_band_centerline: centerline loop is crossed by the seam < 2 times ({count}); cannot split into halves"
        )));
    }
    walk.rotate_left(first);
    let start = walk[0].0;
    let mut pieces = Vec::new();
    let mut piece = vec![start];
    for (place, crossing) in walk.into_iter().skip(1) {
        piece.push(place);
        if crossing {
            pieces.push(std::mem::replace(&mut piece, vec![place]));
        }
    }
    piece.push(start);
    pieces.push(piece);
    Ok(pieces)
}

/// Where a line crosses a side of the loop, from the start of the side on, without its two corners.
fn crossings(side: Line, across: &[Point]) -> Vec<Point> {
    let mut places: Vec<(f64, Point)> = across
        .windows(2)
        .filter_map(|part| meeting(side, (part[0], part[1]), PARALLEL))
        .map(|meeting| {
            let (from, to) = side;
            let at = meeting.at;
            ((at.0 - from.0) * (to.0 - from.0) + (at.1 - from.1) * (to.1 - from.1), at)
        })
        .collect();
    places.sort_by(|a, b| a.0.total_cmp(&b.0));
    let at_corner = |place: Point| distance(place, side.0) <= 1e-6 || distance(place, side.1) <= 1e-6;
    places.into_iter().map(|(_, place)| place).filter(|place| !at_corner(*place)).collect()
}

/// How long an open line is.
pub fn length(line: &[Point]) -> f64 {
    sum(line.windows(2).map(|part| distance(part[1], part[0])))
}

/// The point halfway along an open line.
fn middle_of(line: &[Point]) -> Point {
    let whole = length(line);
    if whole <= 1e-9 {
        return line[0];
    }
    let half = whole / 2.0;
    let mut passed = 0.0;
    for (index, part) in line.windows(2).enumerate() {
        let step = distance(part[1], part[0]);
        if passed + step >= half || index + 2 == line.len() {
            let share = if step > 1e-12 { (half - passed) / step } else { 0.0 };
            return along((part[0], part[1]), share.clamp(0.0, 1.0));
        }
        passed += step;
    }
    line[line.len() - 1]
}

/// The longest of some open lines.
pub fn longest(lines: &[Vec<Point>]) -> Option<&Vec<Point>> {
    let mut best: Option<(&Vec<Point>, f64)> = None;
    for line in lines {
        let long = length(line);
        if best.is_none_or(|(_, most)| long > most) {
            best = Some((line, long));
        }
    }
    best.map(|(line, _)| line)
}

/// That many points at the same distance from each other along an open line, its ends included. A single one lies in the
/// middle.
pub fn spread(line: &[Point], count: usize) -> Result<Vec<Point>> {
    let steps: Vec<f64> = line.windows(2).map(|part| distance(part[1], part[0])).collect();
    // The original adds these in a loop, not with `sum`.
    let whole = steps.iter().fold(0.0, |all, step| all + step);
    if whole <= 1e-9 {
        return Err(Stop::value("_resample_by_arc: zero-length polyline"));
    }
    let at = |target: f64| {
        let (mut passed, mut part) = (0.0, 0);
        while part < steps.len() - 1 && passed + steps[part] < target - 1e-9 {
            passed += steps[part];
            part += 1;
        }
        let step = if steps[part] == 0.0 { 1.0 } else { steps[part] };
        along((line[part], line[part + 1]), ((target - passed) / step).clamp(0.0, 1.0))
    };
    if count == 1 {
        return Ok(vec![at(whole / 2.0)]);
    }
    let gap = whole / (count - 1) as f64;
    Ok((0..count).map(|index| at(index as f64 * gap)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: [Point; 4] = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)];

    #[test]
    fn a_square_shrinks_by_the_distance_on_every_side() {
        let small = inset(&SQUARE, 10.0).expect("there is room");
        assert!(distance(small[0], (10.0, 10.0)) < 1e-9 && distance(small[2], (90.0, 90.0)) < 1e-9);
        let clockwise: Vec<Point> = SQUARE.iter().rev().copied().collect();
        let small = inset(&clockwise, 10.0).expect("the other way around it is the same");
        assert!(distance(small[0], (10.0, 90.0)) < 1e-9);
    }

    #[test]
    fn an_inset_that_leaves_nothing_is_refused() {
        assert!(inset(&SQUARE, 60.0).is_err());
        assert!(inset(&SQUARE, 0.0).is_err());
        assert!(inset(&SQUARE[..2], 1.0).is_err());
    }

    #[test]
    fn the_seam_cuts_a_ring_into_halves() {
        let left = vec![(0.0, 0.0), (50.0, 0.0), (50.0, 100.0), (0.0, 100.0)];
        let right = vec![(50.0, 0.0), (100.0, 0.0), (100.0, 100.0), (50.0, 100.0)];
        let seam = [(50.0, 110.0), (50.0, -10.0)];
        let [a, b] = ring(&SQUARE, &seam, &[left, right], 10.0).expect("the seam crosses the ring twice");
        assert_eq!((a.len(), b.len()), (1, 1));
        assert!((length(&a[0]) - 160.0).abs() < 1e-9 && (length(&b[0]) - 160.0).abs() < 1e-9);
        assert!(contains(&SQUARE, middle_of(&a[0])) && (middle_of(&a[0]).0 - 10.0).abs() < 1e-9);
        let halves = [SQUARE.to_vec(), SQUARE.to_vec()];
        assert!(ring(&SQUARE, &[(200.0, 0.0), (200.0, 100.0)], &halves, 10.0).is_err());
    }

    #[test]
    fn points_are_spread_evenly() {
        let line = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)];
        assert_eq!(spread(&line, 3).expect("it is 20 long"), [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)]);
        assert_eq!(spread(&line, 1).expect("it is 20 long"), [(10.0, 0.0)]);
        assert!(spread(&[(1.0, 1.0), (1.0, 1.0)], 2).is_err());
        let lines = [line[..2].to_vec(), line.to_vec()];
        assert_eq!(longest(&lines).map(Vec::len), Some(3));
    }
}
