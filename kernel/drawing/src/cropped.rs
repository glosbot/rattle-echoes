// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Parts of a view: cut at a closed outline of exact curves, shown larger as a detail (ISO 128-34), and long parts
//! shortened by taking strips out (ISO 128-34, broken and interrupted views).

use crate::flat;
use crate::hatch::{Region, check_borders};
use crate::ink::{Anchor, Fill, Ink, Pen, Stroke, Words, arc, line};
use geom::{Curve, Segment, Spline};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// A point this close to an outline counts as on it, in millimetres.
const ON: f64 = 1e-6;

/// Lies within the loops by odd and even, or on them.
fn is_in(region: &Region, outline: &[Segment], p: Vec2) -> bool {
    let at = Vec3::new(p.x, p.y, 0.0);
    region.has(p) || outline.iter().any(|edge| (edge.curve.point(edge.nearest(at)) - at).length() <= ON)
}

/// Ink cut at a closed outline: what lies inside of it (`inside`), or outside. The outline is made of loops of lines,
/// arcs, ellipses and splines, taken by odd and even. Lines end exactly on it; what runs along it counts as inside. Words
/// stay when their anchor point is on the wanted side. Black areas are cut with it.
pub fn clipped(ink: &Ink, outline: &[Segment], inside: bool) -> Result<Ink> {
    if outline.is_empty() {
        return Err(Error::argument("an outline needs curves"));
    }
    let region = Region::new(outline.iter());
    let mut result = Ink::default();
    for stroke in &ink.strokes {
        let cuts = flat::stops(&stroke.curve, outline.iter())?;
        for piece in flat::cut_at(&stroke.curve, &cuts) {
            if (piece.end - piece.start).abs() > 0.0 && is_in(&region, outline, flat::middle(&piece)) == inside {
                result.strokes.push(Stroke { curve: piece, pen: stroke.pen });
            }
        }
    }
    let kept = |w: &&Words| is_in(&region, outline, w.at) == inside;
    result.words = ink.words.iter().filter(kept).cloned().collect();
    let numbered = |border: &[Segment]| -> Vec<(u32, Segment)> { border.iter().map(|s| (0, s.clone())).collect() };
    let cutter = loops(outline)?;
    for fill in &ink.fills {
        let own: Vec<_> = fill.borders.iter().map(|b| numbered(b)).collect();
        let tool: Vec<_> = cutter.iter().map(|b| numbered(b)).collect();
        let areas = if inside { area2d::common(&own, &tool)? } else { area2d::cut(&own, &tool)? };
        result.fills.extend(areas.into_iter().map(|area| Fill {
            borders: area.borders.into_iter().map(|b| b.into_iter().map(|(_, s)| s).collect()).collect(),
        }));
    }
    Ok(result)
}

/// The curves of an outline sorted into closed loops, each beginning where the one before it ends.
fn loops(outline: &[Segment]) -> Result<Vec<Vec<Segment>>> {
    let mut left: Vec<Segment> = outline.to_vec();
    let mut found = Vec::new();
    while let Some(first) = left.pop() {
        let mut ring = vec![first];
        loop {
            let end = ring.last().expect("one piece at least").end_point();
            if (end - ring[0].start_point()).length() < 1e-4 {
                break;
            }
            let next = left.iter().position(|s| (s.start_point() - end).length() < 1e-4);
            let back = left.iter().position(|s| (s.end_point() - end).length() < 1e-4);
            let piece = match (next, back) {
                (Some(i), _) => left.swap_remove(i),
                (None, Some(i)) => left.swap_remove(i).reversed(),
                (None, None) => return Err(Error::argument("the outline is not closed")),
            };
            ring.push(piece);
        }
        found.push(ring);
    }
    check_borders(&found)?;
    Ok(found)
}

/// The place of a detail on its view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outline {
    /// Inside a circle.
    Circle {
        /// The middle, in millimetres on the view.
        centre: Vec2,
        /// Above 0.
        radius: f64,
    },
    /// Inside a rectangle along the axes.
    Box {
        /// The lower left corner.
        low: Vec2,
        /// The upper right corner.
        high: Vec2,
    },
}

impl Outline {
    fn check(&self) -> Result<()> {
        let good = match *self {
            Outline::Circle { centre, radius } => radius > 0.0 && radius.is_finite() && centre.length().is_finite(),
            Outline::Box { low, high } => low.x < high.x && low.y < high.y && (high - low).length().is_finite(),
        };
        if good { Ok(()) } else { Err(Error::argument("a detail needs a circle or a rectangle with room inside")) }
    }

    /// Its closed border.
    pub fn border(&self) -> Result<Vec<Segment>> {
        self.check()?;
        Ok(match *self {
            Outline::Circle { centre, radius } => vec![arc(centre, radius, 0.0, TAU)],
            Outline::Box { low, high } => {
                let c = [low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y)];
                (0..4).filter_map(|i| line(c[i], c[(i + 1) % 4])).collect()
            }
        })
    }

    /// The middle of it.
    pub fn centre(&self) -> Vec2 {
        match *self {
            Outline::Circle { centre, .. } => centre,
            Outline::Box { low, high } => (low + high) * 0.5,
        }
    }

    /// The farthest a point of the border lies from the middle.
    fn reach(&self) -> f64 {
        match *self {
            Outline::Circle { radius, .. } => radius,
            Outline::Box { low, high } => (high - low).length() / 2.0,
        }
    }
}

/// A detail and the sign that belongs to it on the parent view.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Detail {
    /// The piece of the view, larger, with its border and its title, at its own place.
    pub view: Ink,
    /// The border and the letter on the parent view.
    pub sign: Ink,
}

/// The piece of a view inside of `outline`, `scale` times larger, with its middle at `at`, its border, and the title
/// "B (5:1)" above it; `letter` is "B" here. The sign on the parent view is the same border with the letter beside it.
/// Words of the view keep their height. Refused when the outline holds nothing of the view.
pub fn detail(ink: &Ink, outline: &Outline, scale: f64, letter: &str, at: Vec2) -> Result<Detail> {
    outline.check()?;
    if !(scale > 0.0 && scale.is_finite() && at.length().is_finite()) || letter.is_empty() {
        return Err(Error::argument("a detail needs a scale above 0, a letter and a place"));
    }
    let border = outline.border()?;
    let inside = clipped(ink, &border, true)?;
    if inside.strokes.is_empty() && inside.fills.is_empty() {
        return Err(Error::refused("the outline of the detail holds nothing of the view"));
    }
    let middle = outline.centre();
    let to = at - middle * scale;
    let mut view = inside.placed(scale, 0.0, to)?;
    for words in &mut view.words {
        words.height /= scale;
    }
    for edge in &border {
        let edge = edge.moved(&place_matrix(scale, to)).ok_or_else(|| Error::broken("a border does not grow"))?;
        view.draw(edge, Pen::Thin);
    }
    let reach = outline.reach();
    let top = match *outline {
        Outline::Circle { radius, .. } => radius,
        Outline::Box { low, high } => (high.y - low.y) / 2.0,
    };
    view.write(
        at + Vec2::new(0.0, top * scale + 4.0),
        5.0,
        Anchor::Middle,
        format!("{letter} ({})", crate::sheet::scale_text(scale)?),
    );
    let mut sign = Ink::default();
    for edge in border {
        sign.draw(edge, Pen::Thin);
    }
    let way = Vec2::new(0.5f64.sqrt(), 0.5f64.sqrt());
    let edge = middle + way * reach;
    sign.line(edge, edge + way * 4.0, Pen::Thin);
    sign.write(edge + way * 5.0, 5.0, Anchor::Left, letter);
    Ok(Detail { view, sign })
}

fn place_matrix(scale: f64, to: Vec2) -> num::Matrix {
    num::Matrix { x: Vec3::X * scale, y: Vec3::Y * scale, z: Vec3::Z * scale, origin: Vec3::new(to.x, to.y, 0.0) }
}

/// Along which axis of a view a strip is taken out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Along {
    /// The strip lies between two x.
    X,
    /// The strip lies between two y.
    Y,
}

/// A strip of a view that is left out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    /// The axis along which the view becomes shorter.
    pub along: Along,
    /// Its first edge, in millimetres on the view.
    pub from: f64,
    /// Its second edge, above `from`.
    pub to: f64,
}

/// How the edges of a strip are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakLine {
    /// A smooth line by a shaky hand (ISO 128-2 type 01.1).
    Freehand,
    /// A straight line with sharp kinks.
    Zigzag,
}

/// A view that was shortened, and how to find a place of the full view on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Broken {
    /// What is left, moved together, with the break lines.
    pub ink: Ink,
    strips: Vec<Strip>,
    gap: f64,
}

impl Broken {
    /// Where a point of the full view comes on the shortened one: for dimensions, which keep the true length. An argument
    /// for a point inside of a strip.
    pub fn point(&self, p: Vec2) -> Result<Vec2> {
        let shift = |v: f64, along: Along| -> Result<f64> {
            let mut moved = v;
            for strip in self.strips.iter().filter(|s| s.along == along) {
                if v > strip.from && v < strip.to {
                    return Err(Error::argument(format!("the point lies in a strip that was left out, at {v}")));
                }
                if v >= strip.to {
                    moved -= strip.to - strip.from - self.gap;
                }
            }
            Ok(moved)
        };
        Ok(Vec2::new(shift(p.x, Along::X)?, shift(p.y, Along::Y)?))
    }
}

/// Takes strips out of a view along x, y or both and moves the rest together, with `gap` millimetres between them, and
/// draws break lines on both edges of each strip. Refused: a strip that does not cross the view, strips along one axis that
/// overlap or touch, a gap below 0.
pub fn broken(ink: &Ink, strips: &[Strip], gap: f64, style: BreakLine) -> Result<Broken> {
    if strips.is_empty() || !(gap >= 0.0 && gap.is_finite()) {
        return Err(Error::argument("a broken view needs strips and a gap of 0 mm or more"));
    }
    let Some([low, high]) = stroke_bounds(ink) else { return Err(Error::refused("there is nothing to shorten")) };
    let mut sorted = strips.to_vec();
    sorted.sort_by(|a, b| a.from.total_cmp(&b.from));
    for strip in &sorted {
        let (a, b) = match strip.along {
            Along::X => (low.x, high.x),
            Along::Y => (low.y, high.y),
        };
        if !(strip.from < strip.to && strip.from.is_finite() && strip.to.is_finite()) {
            return Err(Error::argument("a strip goes from a smaller to a larger place"));
        }
        if !(strip.from > a && strip.to < b) {
            return Err(Error::refused(format!(
                "the strip from {} to {} does not lie inside of the view",
                strip.from, strip.to
            )));
        }
    }
    let kept = |along: Along, low: f64, high: f64| -> Result<Vec<(f64, f64)>> {
        let mut at = low - 10.0;
        let mut spans = Vec::new();
        for strip in sorted.iter().filter(|s| s.along == along) {
            if strip.from <= at + 1e-9 {
                return Err(Error::refused("two strips along one axis overlap or touch"));
            }
            spans.push((at, strip.from));
            at = strip.to;
        }
        spans.push((at, high + 10.0));
        Ok(spans)
    };
    let (xs, ys) = (kept(Along::X, low.x, high.x)?, kept(Along::Y, low.y, high.y)?);
    let mut result = Broken { ink: Ink::default(), strips: sorted.clone(), gap };
    for &(x0, x1) in &xs {
        for &(y0, y1) in &ys {
            let cell = Outline::Box { low: Vec2::new(x0, y0), high: Vec2::new(x1, y1) };
            let piece = clipped(ink, &cell.border()?, true)?;
            let middle = Vec2::new((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            let shift = result.point(middle)? - middle;
            result.ink.add(piece.placed(1.0, 0.0, shift)?);
        }
    }
    for strip in &sorted {
        let (other, spans) = match strip.along {
            Along::X => (Along::Y, &ys),
            Along::Y => (Along::X, &xs),
        };
        for &(a, b) in spans {
            for edge in [strip.from, strip.to] {
                let Some((from, to)) = crossing_reach(ink, strip.along, edge, (a, b))? else { continue };
                let (from, to) = (from - 1.5, to + 1.5);
                let place = |t: f64, side: f64| match other {
                    Along::Y => Vec2::new(edge + side, t),
                    Along::X => Vec2::new(t, edge + side),
                };
                let shape = break_curve(from, to, style, place)?;
                // The shift of this cell is that of a point just inside of what is kept
                let inward = if edge == strip.from { -1e-6 } else { 1e-6 };
                let probe = match other {
                    Along::Y => Vec2::new(edge + inward, (a + b) / 2.0),
                    Along::X => Vec2::new((a + b) / 2.0, edge + inward),
                };
                let shift = result.point(probe)? - probe;
                for piece in shape {
                    let moved = piece.moved(&place_matrix(1.0, shift));
                    result.ink.draw(moved.ok_or_else(|| Error::broken("a break line does not move"))?, Pen::Break);
                }
            }
        }
    }
    Ok(result)
}

fn stroke_bounds(ink: &Ink) -> Option<[Vec2; 2]> {
    let curves = ink.strokes.iter().map(|s| &s.curve).chain(ink.fills.iter().flat_map(|f| f.borders.iter().flatten()));
    curves
        .map(flat::bounds)
        .reduce(|[a, b], [c, d]| [Vec2::new(a.x.min(c.x), a.y.min(c.y)), Vec2::new(b.x.max(d.x), b.y.max(d.y))])
}

/// The lowest and the highest place along the line `edge` at which the lines of the view go through it, within a span.
fn crossing_reach(ink: &Ink, along: Along, edge: f64, span: (f64, f64)) -> Result<Option<(f64, f64)>> {
    let (from, to) = span;
    let probe = match along {
        Along::X => line(Vec2::new(edge, from), Vec2::new(edge, to)),
        Along::Y => line(Vec2::new(from, edge), Vec2::new(to, edge)),
    };
    let Some(probe) = probe else { return Ok(None) };
    let value = |p: Vec3| match along {
        Along::X => p.y,
        Along::Y => p.x,
    };
    let mut reach: Option<(f64, f64)> = None;
    for stroke in &ink.strokes {
        let common = flat::crossings(&probe, &stroke.curve)?;
        let mut places: Vec<f64> = common.places.iter().map(|m| m.t).collect();
        places.extend(common.along.iter().flat_map(|piece| [piece.0, piece.1]));
        for t in places {
            let v = value(probe.curve.point(t));
            reach = Some(reach.map_or((v, v), |(a, b)| (a.min(v), b.max(v))));
        }
    }
    Ok(reach)
}

/// The break line from `from` to `to` along the edge; `place(t, side)` puts it at `t` along it and `side` beside it.
fn break_curve(from: f64, to: f64, style: BreakLine, place: impl Fn(f64, f64) -> Vec2) -> Result<Vec<Segment>> {
    let length = to - from;
    match style {
        BreakLine::Zigzag => {
            // A kink about every 25 mm, at least one
            let kinks = (length / 25.0).floor().max(1.0) as usize;
            let height = (length / 12.0).clamp(0.8, 2.0);
            let mut points = vec![place(from, 0.0)];
            for k in 0..kinks {
                let c = from + length * (k as f64 + 0.5) / kinks as f64;
                points.extend([
                    place(c - height, 0.0),
                    place(c - height / 3.0, height),
                    place(c + height / 3.0, -height),
                    place(c + height, 0.0),
                ]);
            }
            points.push(place(to, 0.0));
            Ok(points.windows(2).filter_map(|p| line(p[0], p[1])).collect())
        }
        BreakLine::Freehand => {
            // The same offsets for each line, so that both edges of a strip run beside each other
            const SHAKE: [f64; 8] = [0.0, 0.9, 0.3, -0.7, -0.4, 0.8, -0.9, 0.2];
            let count = ((length / 3.0).ceil() as usize).max(4);
            let amplitude = (length / 25.0).min(0.9);
            let points: Vec<Vec3> = (0..=count)
                .map(|i| {
                    let side = if i == 0 || i == count { 0.0 } else { SHAKE[i % 8] * amplitude };
                    let p = place(from + length * i as f64 / count as f64, side);
                    Vec3::new(p.x, p.y, 0.0)
                })
                .collect();
            // A clamped spline of degree 3 with even knots
            let inner = count - 2;
            let mut knots = vec![0.0; 4];
            knots.extend((1..inner).map(|i| i as f64));
            knots.extend([inner as f64; 4]);
            let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
            Ok(vec![Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: inner as f64 }])
        }
    }
}
