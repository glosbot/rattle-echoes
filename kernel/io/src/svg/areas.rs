// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From outlines to sketches and their areas.

use super::path::{TOUCH, line};
use super::{Drawn, Path, Rule, Svg};
use geom::{Curve as Whole, DISTANCE, Segment};
use num::{Error, Result, Vec2, Vec3};
use sketch::{Area, Border, Curve, CurveKind, Drawing};
use std::f64::consts::TAU;

impl Path {
    /// Its pieces with a line from the end to the beginning where it is open, as a painter closes it.
    fn around(&self) -> Vec<Segment> {
        let mut pieces = self.pieces.clone();
        if let (false, Some(first), Some(last)) = (self.closed, self.pieces.first(), self.pieces.last()) {
            let [from, to] = [last.end_point(), first.start_point()].map(|p| Vec2::new(p.x, p.y));
            if (to - from).length() > TOUCH {
                pieces.extend(line(from, to));
            }
        }
        pieces
    }
}

impl Svg {
    /// A sketch of all curves, one drawn on the other. Neighbours of a path share a point, and lines, circles, arcs and
    /// ellipses are curves of their own kind, so that dimensions and constraints can be put on them.
    pub fn drawing(&self) -> Drawing {
        let mut drawing = Drawing::default();
        for path in self.shapes.iter().flat_map(|shape| &shape.paths) {
            add(&mut drawing, &path.pieces, path.closed);
        }
        drawing
    }
}

impl Drawn {
    /// What the shape paints by its rule, also when its outlines cross themselves or each other, or are open. Parts
    /// that touch along a line are one area. Empty where nothing is painted or enclosed.
    pub fn areas(&self) -> Result<Vec<Area>> {
        let borders: Vec<Vec<Segment>> = self.paths.iter().map(Path::around).collect();
        let mut drawing = Drawing::default();
        for border in &borders {
            add(&mut drawing, border, true);
        }
        let areas = sketch::areas(&drawing)?;
        let around: Vec<Vec<Vec2>> = borders.iter().map(|border| corners(border)).collect::<Result<_>>()?;
        let mut wanted = Vec::new();
        for (number, area) in areas.iter().enumerate() {
            let times: i32 = {
                let place = inside(area)?;
                around.iter().map(|border| winding(border, place)).sum()
            };
            let is_inside = match self.rule {
                Rule::NonZero => times != 0,
                Rule::EvenOdd => times % 2 != 0,
            };
            if is_inside {
                wanted.push(number);
            }
        }
        if wanted.is_empty() { Ok(Vec::new()) } else { sketch::areas_together(&drawing, &wanted) }
    }

    /// A black shape of these areas, for a file: their borders with the rule that leaves the holes open.
    pub fn of(name: &str, areas: &[Area]) -> Drawn {
        let path = |border: &Border| {
            let pieces = border.iter().map(|(_, piece)| piece.clone()).collect();
            Path { pieces, closed: true }
        };
        Drawn {
            name: name.to_string(),
            fill: Some([0, 0, 0, 255]),
            rule: Rule::EvenOdd,
            paths: areas.iter().flat_map(|area| &area.borders).map(path).collect(),
            ..Drawn::default()
        }
    }
}

/// Draws pieces that hang together.
fn add(drawing: &mut Drawing, pieces: &[Segment], closed: bool) {
    let mut kinds = Vec::new();
    let starts: Vec<u32> = pieces.iter().map(|piece| drawing.point(piece.start_point())).collect();
    for (i, piece) in pieces.iter().enumerate() {
        let start = starts[i];
        let end = match starts.get(i + 1) {
            Some(&next) => next,
            None if closed => starts[0],
            None => drawing.point(piece.end_point()),
        };
        let turn = piece.end - piece.start;
        let is_whole = (turn.abs() - TAU).abs() < 1e-9;
        // In a sketch arcs go around counter-clockwise, seen from above
        let ends = |up: f64| if (turn > 0.0) == (up > 0.0) { [start, end] } else { [end, start] };
        kinds.push(match &piece.curve {
            Whole::Line { .. } => CurveKind::Line { start, end },
            Whole::Circle { frame, radius } => {
                let centre = drawing.point(frame.origin);
                if is_whole {
                    CurveKind::Circle { centre, radius: *radius }
                } else {
                    let [start, end] = ends(frame.z.z);
                    CurveKind::Arc { centre, start, end }
                }
            }
            Whole::Ellipse { frame, major, minor } => CurveKind::Ellipse {
                centre: drawing.point(frame.origin),
                major: Vec3 { z: 0.0, ..frame.x * *major },
                minor: *minor,
                ends: (!is_whole).then(|| ends(frame.z.z)),
            },
            Whole::Spline(_) => CurveKind::Exact { curve: piece.clone(), start, end },
        });
    }
    let curve = |kind| Curve { kind, construction: false, reference: false };
    drawing.curves.extend(kinds.into_iter().map(curve));
}

/// The corners of a border whose curves have become lines within 0.002 mm.
fn corners(border: &[Segment]) -> Result<Vec<Vec2>> {
    let mut found = Vec::new();
    for piece in border {
        let stops = piece.facets(DISTANCE, &[])?;
        found.extend(stops[..stops.len() - 1].iter().map(|&t| piece.curve.point(t)).map(|p| Vec2::new(p.x, p.y)));
    }
    Ok(found)
}

/// Where a level line crosses a closed border: the place, and 1 where the border goes up there, otherwise -1.
fn crossings(border: &[Vec2], level: f64) -> impl Iterator<Item = (f64, i32)> + '_ {
    (0..border.len()).filter_map(move |i| {
        let (a, b) = (border[i], border[(i + 1) % border.len()]);
        let crosses = (a.y > level) != (b.y > level);
        crosses.then(|| (a.x + (b.x - a.x) * (level - a.y) / (b.y - a.y), if b.y > a.y { 1 } else { -1 }))
    })
}

/// How often a border goes around a point counter-clockwise.
fn winding(border: &[Vec2], p: Vec2) -> i32 {
    crossings(border, p.y).filter(|(x, _)| *x > p.x).map(|(_, way)| way).sum()
}

/// A point in an area that is as far from its border as a few level lines can find.
fn inside(area: &Area) -> Result<Vec2> {
    let borders: Vec<Vec<Vec2>> = area
        .borders
        .iter()
        .map(|border| corners(&border.iter().map(|(_, piece)| piece.clone()).collect::<Vec<_>>()))
        .collect::<Result<_>>()?;
    let heights = || borders.iter().flatten().map(|p| p.y);
    let (low, high) = (heights().fold(f64::INFINITY, f64::min), heights().fold(f64::NEG_INFINITY, f64::max));
    let mut best = (0.0, Vec2::ZERO);
    // No fraction with a small number below, so that no line meets the corners of an even drawing
    for i in 0..16 {
        let level = low + (high - low) * ((f64::from(i) + 0.4871) / 16.0);
        let mut across: Vec<f64> = borders.iter().flat_map(|border| crossings(border, level)).map(|(x, _)| x).collect();
        across.sort_by(f64::total_cmp);
        for [from, to] in across.as_chunks::<2>().0 {
            // A wide place in a low strip is still near its border
            if to - from > best.0 {
                best = (to - from, Vec2::new((from + to) / 2.0, level));
            }
        }
    }
    if best.0 > 0.0 { Ok(best.1) } else { Err(Error::refused("an area of the drawing is too thin")) }
}
