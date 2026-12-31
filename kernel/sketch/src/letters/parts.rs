// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::outline::{Contour, Outline, Piece};
use num::{Vec2, side_of_line};
use std::cmp::Ordering;

/// Below this size, in the font's units, two pieces count as touching.
const TOUCH: f64 = 1e-7;
/// So near to the corner between two neighbouring pieces, their touching is the corner itself.
const CORNER: f64 = 1e-3;

/// Whether every point of a contour is made of numbers.
fn numbers(contour: &Contour) -> bool {
    let number = |p: Vec2| p.x.is_finite() && p.y.is_finite();
    number(contour.start)
        && contour.pieces.iter().all(|piece| match *piece {
            Piece::Line(end) => number(end),
            Piece::Quadratic(one, end) => number(one) && number(end),
            Piece::Cubic(one, two, end) => number(one) && number(two) && number(end),
        })
}

/// The parts of a letter that don't hang together, each with its outer border counter-clockwise and then its holes
/// clockwise. `None` when contours cross or touch, so that they have to be joined first, and when a number in them is
/// none.
pub fn parts(outline: &Outline) -> Option<Vec<Vec<Contour>>> {
    if !outline.contours.iter().all(numbers) || touch(outline) {
        return None;
    }
    let (mut parts, mut holes) = (Vec::new(), Vec::new());
    for (i, contour) in outline.contours.iter().enumerate() {
        let left = contour.area() > 0.0;
        let around: i32 = (outline.contours.iter().enumerate())
            .filter(|&(j, _)| j != i)
            .map(|(_, other)| turns(other, contour.start))
            .sum();
        let inside = around + if left { 1 } else { -1 };
        match (around != 0, inside != 0) {
            (false, true) => parts.push(vec![if left { contour.clone() } else { contour.reversed() }]),
            (true, false) => holes.push(if left { contour.reversed() } else { contour.clone() }),
            // The letter is on both sides of it: no border.
            _ => {}
        }
    }
    for hole in holes {
        let part = parts
            .iter_mut()
            .filter(|part| turns(&part[0], hole.start) != 0)
            .min_by(|a, b| a[0].area().total_cmp(&b[0].area()))?;
        part.push(hole);
    }
    Some(parts)
}

/// How often a contour goes around a point that isn't on it, counter-clockwise.
fn turns(contour: &Contour, p: Vec2) -> i32 {
    let mut sum = 0;
    let mut open: Vec<(Vec2, Piece)> = contour.walk().collect();
    while let Some((start, piece)) = open.pop() {
        let (low, high) = hull(start, piece);
        let near = low.x <= p.x && p.x <= high.x && low.y <= p.y && p.y <= high.y;
        if near && !matches!(piece, Piece::Line(_)) && (high - low).length() > TOUCH {
            open.extend(halves(start, piece));
            continue;
        }
        // Seen from the point, the curve goes the same way around as the line between its ends.
        let end = piece.end();
        if start.y <= p.y && p.y < end.y && side_of_line(start, end, p) == Ordering::Greater {
            sum += 1;
        }
        if end.y <= p.y && p.y < start.y && side_of_line(start, end, p) == Ordering::Less {
            sum -= 1;
        }
    }
    sum
}

/// Do two pieces of the outline meet anywhere but at the corner between neighbours?
fn touch(outline: &Outline) -> bool {
    let mut pieces: Vec<(Vec2, Piece)> = Vec::new();
    // For each piece the number of the next one in its contour.
    let mut next = Vec::new();
    for contour in &outline.contours {
        let first = pieces.len();
        for (start, piece) in contour.walk() {
            pieces.extend(without_loops(start, piece));
        }
        next.extend(first + 1..pieces.len());
        next.push(first);
    }
    let boxes: Vec<(Vec2, Vec2)> = pieces.iter().map(|&(start, piece)| hull(start, piece)).collect();
    for i in 0..pieces.len() {
        for j in i + 1..pieces.len() {
            if !apart(boxes[i], boxes[j]) {
                let mut corners = Vec::new();
                if next[i] == j {
                    corners.push(pieces[j].0);
                }
                if next[j] == i {
                    corners.push(pieces[i].0);
                }
                if meet(pieces[i], pieces[j], &corners) {
                    return true;
                }
            }
        }
    }
    false
}

/// Do two pieces meet away from these corners?
fn meet(a: (Vec2, Piece), b: (Vec2, Piece), corners: &[Vec2]) -> bool {
    let mut open = vec![(a, b)];
    while let Some((a, b)) = open.pop() {
        let (box_a, box_b) = (hull(a.0, a.1), hull(b.0, b.1));
        if apart(box_a, box_b) {
            continue;
        }
        if let (Piece::Line(a_end), Piece::Line(b_end)) = (a.1, b.1) {
            if lines_meet([a.0, a_end], [b.0, b_end], corners) {
                return true;
            }
            continue;
        }
        let (size_a, size_b) = ((box_a.1 - box_a.0).length(), (box_b.1 - box_b.0).length());
        if size_a.max(size_b) < TOUCH {
            if corners.iter().all(|&corner| (corner - a.0).length() > CORNER) {
                return true;
            }
        } else if size_a > size_b {
            open.extend(halves(a.0, a.1).map(|half| (half, b)));
        } else {
            open.extend(halves(b.0, b.1).map(|half| (a, half)));
        }
    }
    false
}

fn lines_meet(a: [Vec2; 2], b: [Vec2; 2], corners: &[Vec2]) -> bool {
    let sides = [
        side_of_line(a[0], a[1], b[0]),
        side_of_line(a[0], a[1], b[1]),
        side_of_line(b[0], b[1], a[0]),
        side_of_line(b[0], b[1], a[1]),
    ];
    if sides == [Ordering::Equal; 4] {
        // On one line. Their boxes meet, so they do, but neighbours may do so in the corner only.
        let shared = |p: &Vec2| corners.contains(p);
        let Some(&corner) = a.iter().find(|p| shared(p)) else { return true };
        let other = |line: [Vec2; 2]| if line[0] == corner { line[1] } else { line[0] };
        return corners.len() > 1 || (other(a) - corner).dot(other(b) - corner) > 0.0;
    }
    corners.is_empty() && sides[0] != sides[1] && sides[2] != sides[3]
}

fn apart(a: (Vec2, Vec2), b: (Vec2, Vec2)) -> bool {
    a.1.x < b.0.x || b.1.x < a.0.x || a.1.y < b.0.y || b.1.y < a.0.y
}

/// A box around a piece: that of its points.
fn hull(start: Vec2, piece: Piece) -> (Vec2, Vec2) {
    let (a, b) = match piece {
        Piece::Line(end) => (end, end),
        Piece::Quadratic(a, end) => (a, end),
        Piece::Cubic(a, b, _) => (a, b),
    };
    let end = piece.end();
    let low = Vec2::new(start.x.min(a.x).min(b.x).min(end.x), start.y.min(a.y).min(b.y).min(end.y));
    let high = Vec2::new(start.x.max(a.x).max(b.x).max(end.x), start.y.max(a.y).max(b.y).max(end.y));
    (low, high)
}

fn halves(start: Vec2, piece: Piece) -> [(Vec2, Piece); 2] {
    split(start, piece, 0.5)
}

pub(super) fn split(start: Vec2, piece: Piece, t: f64) -> [(Vec2, Piece); 2] {
    let between = |a: Vec2, b: Vec2| a + (b - a) * t;
    match piece {
        Piece::Line(end) => {
            let middle = between(start, end);
            [(start, Piece::Line(middle)), (middle, piece)]
        }
        Piece::Quadratic(a, end) => {
            let (first, last) = (between(start, a), between(a, end));
            let middle = between(first, last);
            [(start, Piece::Quadratic(first, middle)), (middle, Piece::Quadratic(last, end))]
        }
        Piece::Cubic(a, b, end) => {
            let (first, second, last) = (between(start, a), between(a, b), between(b, end));
            let (left, right) = (between(first, second), between(second, last));
            let middle = between(left, right);
            [(start, Piece::Cubic(first, left, middle)), (middle, Piece::Cubic(right, last, end))]
        }
    }
}

/// Only a cubic curve can cross itself. Cut where it turns back in x, its pieces cannot.
fn without_loops(start: Vec2, piece: Piece) -> Vec<(Vec2, Piece)> {
    let Piece::Cubic(a, b, end) = piece else { return vec![(start, piece)] };
    // The slope in x is 3 (p + 2 q t + r t²).
    let (p, q, r) = (a.x - start.x, start.x - 2.0 * a.x + b.x, end.x - start.x + 3.0 * (a.x - b.x));
    let root = q * q - p * r;
    if root <= 0.0 {
        return vec![(start, piece)];
    }
    let s = -(q + if q < 0.0 { -root.sqrt() } else { root.sqrt() });
    let mut cuts = [s / r, p / s];
    cuts.sort_by(f64::total_cmp);
    let (mut out, mut rest, mut done) = (Vec::new(), (start, piece), 0.0);
    for t in cuts {
        if t > done && t < 1.0 {
            let [first, last] = split(rest.0, rest.1, (t - done) / (1.0 - done));
            out.push(first);
            (rest, done) = (last, t);
        }
    }
    out.push(rest);
    out
}
