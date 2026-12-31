// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The borders as rings of pieces: outer borders counter-clockwise, holes clockwise.

use crate::outline::SAME;
use geom::{Curve, Segment};
use num::{Error, Result, Vec2};
use sketch::Border;

/// How many places of each piece stand for it when the direction and the nesting of borders are found.
const LOOKS: usize = 32;

/// One border.
pub(super) struct Ring {
    /// In walking order, the area on the left.
    pub pieces: Vec<Segment>,
    /// Whether it is a hole.
    pub hole: bool,
    /// For a hole, the number of the border around it.
    pub around: usize,
}

/// The borders, checked and turned the right way.
pub(super) fn rings(borders: &[Border]) -> Result<Vec<Ring>> {
    let borders = borders.iter().map(|b| area2d::closed(b)).collect::<Result<Vec<Border>>>()?;
    area2d::check_lines(&borders)?;
    let mut pieces: Vec<Vec<Segment>> = borders
        .iter()
        .map(|b| b.iter().map(|(_, piece)| piece.clone()).filter(|piece| piece.length() > 4.0 * SAME).collect())
        .collect();
    pieces.retain(|border: &Vec<Segment>| !border.is_empty());
    if pieces.is_empty() {
        return Err(Error::refused("a twisted extrusion needs an outline"));
    }
    if pieces.iter().flatten().any(|p| {
        let (from, to) = (p.start_point(), p.end_point());
        from.z.abs() > SAME || to.z.abs() > SAME
    }) {
        return Err(Error::refused("the outline leaves its plane"));
    }
    let shapes: Vec<Vec<Vec2>> = pieces
        .iter()
        .map(|border| {
            let places = |p: &Segment| {
                let p = p.clone();
                (0..LOOKS).map(move |i| {
                    let t = p.start + (p.end - p.start) * i as f64 / LOOKS as f64;
                    let at = p.curve.point(t);
                    Vec2::new(at.x, at.y)
                })
            };
            border.iter().flat_map(places).collect()
        })
        .collect();
    // How many borders lie around each one, and the nearest of them
    let inside: Vec<Vec<usize>> = (0..shapes.len())
        .map(|i| {
            let p = shapes[i][LOOKS / 2];
            (0..shapes.len()).filter(|&j| j != i && contains(&shapes[j], p)).collect()
        })
        .collect();
    let mut rings = Vec::new();
    for (i, mut border) in pieces.into_iter().enumerate() {
        let hole = inside[i].len() % 2 == 1;
        let area = shoelace(&shapes[i]);
        if (area < 0.0) != hole {
            border.reverse();
            border.iter_mut().for_each(|p: &mut Segment| std::mem::swap(&mut p.start, &mut p.end));
        }
        let around = inside[i].iter().copied().find(|&j| inside[j].len() + 1 == inside[i].len()).unwrap_or(i);
        rings.push(Ring { pieces: border, hole, around });
    }
    Ok(rings)
}

/// Twice the area inside a ring of points, above 0 when it runs counter-clockwise.
fn shoelace(points: &[Vec2]) -> f64 {
    let next = points.iter().cycle().skip(1);
    points.iter().zip(next).map(|(a, b)| a.x * b.y - b.x * a.y).sum()
}

fn contains(ring: &[Vec2], p: Vec2) -> bool {
    let next = ring.iter().cycle().skip(1);
    ring.iter()
        .zip(next)
        .filter(|(a, b)| (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x))
        .count()
        % 2
        == 1
}

/// Cuts pieces where `value` of their points turns back, so that each rises or falls along it.
pub(super) fn split(pieces: Vec<Segment>, along: Vec2) -> Vec<Segment> {
    let mut result = Vec::new();
    for piece in pieces {
        let mut stops = Vec::new();
        match &piece.curve {
            Curve::Line { .. } => {}
            _ => {
                let slope = |t: f64| {
                    let d = piece.curve.derivatives(t)[1];
                    d.x * along.x + d.y * along.y
                };
                let at = |i: usize| piece.start + (piece.end - piece.start) * i as f64 / 256.0;
                for i in 0..256 {
                    let (mut low, mut high) = (at(i), at(i + 1));
                    if slope(low) * slope(high) < 0.0 {
                        for _ in 0..60 {
                            let middle = 0.5 * (low + high);
                            if slope(low) * slope(middle) <= 0.0 {
                                high = middle;
                            } else {
                                low = middle;
                            }
                        }
                        stops.push(low);
                    } else if i > 0 && slope(low) == 0.0 {
                        stops.push(low);
                    }
                }
            }
        }
        let mut from = piece.start;
        for stop in stops {
            if (stop - from).abs() > 1e-9 && (piece.end - stop).abs() > 1e-9 {
                result.push(Segment { curve: piece.curve.clone(), start: from, end: stop });
                from = stop;
            }
        }
        result.push(Segment { start: from, ..piece });
    }
    result
}
