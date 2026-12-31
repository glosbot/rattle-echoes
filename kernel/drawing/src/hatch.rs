// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Fills cut faces with hatch lines that end exactly on their borders (ISO 128-50).
//!
//! The borders are turned so that the hatch lines run along x. Each border curve is cut where it turns back in y, so that
//! every piece is crossed at most once by a line; then the usual rule of odd and even gives the parts that lie inside.

use crate::flat;
use crate::ink::{Fill, Ink, Pen};
use geom::Segment;
use num::{Error, Matrix, Result, Vec2, Vec3, root};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

/// A line this close to the end of a piece of a border goes through it, in millimetres.
const AT_END: f64 = 1e-9;
/// The smallest spacing of hatch lines, in millimetres.
const NARROWEST: f64 = 0.05;
/// So many lines at most for one area.
const LINES: usize = 20_000;

/// How a cut face is filled. The patterns after the usual custom for materials (ISO 128-50 gives the general one).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pattern {
    /// Evenly spaced thin lines, for any material.
    General,
    /// Lines in pairs, a quarter of the spacing apart, the pairs half as wide again apart.
    Steel,
    /// Whole and dashed lines in turn, for brass and bronze.
    Brass,
    /// Two families of lines at right angles, for plastic and rubber.
    Plastic,
    /// Zigzag bands, for insulation.
    Insulation,
    /// Black all over, for thin parts.
    Black,
}

/// How an area is hatched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hatching {
    /// The way of the lines from the x axis, in radians. ISO 128-50 takes 45°.
    pub angle: f64,
    /// The distance between the lines in millimetres. `None`: chosen by the size of the area, see [`spacing_for`].
    pub spacing: Option<f64>,
    /// The lines lie this many millimetres beside those that go through the origin.
    pub offset: f64,
    /// The pattern.
    pub kind: Pattern,
    /// An area whose mean width (twice the area over the length of its borders) is below this, in mm, is filled black.
    /// 0 never fills.
    pub thin: f64,
}

impl Default for Hatching {
    fn default() -> Hatching {
        Hatching { angle: FRAC_PI_4, spacing: None, offset: 0.0, kind: Pattern::General, thin: 1.0 }
    }
}

/// The spacing for an area in mm², after ISO 128-50, which asks for a spacing in proportion to its size: a tenth of the
/// side of a square of the same area, in steps of 0.5 mm, at least 1 and at most 6 mm.
pub fn spacing_for(area: f64) -> f64 {
    ((area.max(0.0).sqrt() / 10.0 * 2.0).round() / 2.0).clamp(1.0, 6.0)
}

/// A piece of a border on which y only rises or only falls.
struct Piece {
    segment: Segment,
    ends: [f64; 2],
    y: [f64; 2],
}

/// The inside of closed borders by the rule of odd and even, ready to be crossed by lines along x.
pub(crate) struct Region {
    pieces: Vec<Piece>,
}

impl Region {
    /// Takes the borders as they are.
    pub(crate) fn new<'a>(curves: impl IntoIterator<Item = &'a Segment>) -> Region {
        let mut pieces = Vec::new();
        for segment in curves {
            let mut at = flat::turns(segment, Vec3::Y);
            let (low, high) = (segment.start.min(segment.end), segment.start.max(segment.end));
            at.retain(|t| *t >= low && *t <= high);
            at.sort_by(f64::total_cmp);
            at.dedup();
            for two in at.windows(2) {
                let y = [segment.curve.point(two[0]).y, segment.curve.point(two[1]).y];
                pieces.push(Piece { segment: segment.clone(), ends: [two[0], two[1]], y });
            }
        }
        Region { pieces }
    }

    /// The x of all places where the line at this height crosses the borders, rising. An end of a piece within a hair of
    /// the height counts as on it, and so below: a line along a lower edge is inside, one along an upper edge outside.
    pub(crate) fn crossed(&self, height: f64) -> Vec<f64> {
        let below = |end: f64| end <= height + AT_END;
        let mut found: Vec<f64> = self
            .pieces
            .iter()
            .filter(|p| below(p.y[0]) != below(p.y[1]))
            .filter_map(|p| {
                let end = (0..2).find(|&i| (p.y[i] - height).abs() <= AT_END);
                let t = match end {
                    Some(i) => p.ends[i],
                    None => {
                        let value = |t: f64| {
                            let [point, first, _] = p.segment.curve.derivatives(t);
                            (point.y - height, first.y)
                        };
                        root(value, p.ends[0], p.ends[1])?
                    }
                };
                Some(p.segment.curve.point(t).x)
            })
            .collect();
        found.sort_by(f64::total_cmp);
        found
    }

    /// Whether a point lies inside.
    pub(crate) fn has(&self, p: Vec2) -> bool {
        self.crossed(p.y).iter().filter(|x| **x > p.x).count() % 2 == 1
    }
}

/// The matrix that turns by an angle about the origin.
fn turned(angle: f64) -> Matrix {
    let (sin, cos) = angle.sin_cos();
    Matrix { x: Vec3::new(cos, sin, 0.0), y: Vec3::new(-sin, cos, 0.0), z: Vec3::Z, origin: Vec3::ZERO }
}

fn moved(segment: &Segment, by: &Matrix) -> Result<Segment> {
    segment.moved(by).ok_or_else(|| Error::broken("a border does not follow its turn"))
}

/// Refuses borders that are not closed or do not lie in the plane z = 0.
pub(crate) fn check_borders(borders: &[Vec<Segment>]) -> Result<()> {
    if borders.is_empty() || borders.iter().any(Vec::is_empty) {
        return Err(Error::argument("an area needs borders"));
    }
    for border in borders {
        for (i, piece) in border.iter().enumerate() {
            let next = &border[(i + 1) % border.len()];
            let gap = (piece.end_point() - next.start_point()).length();
            let flat = piece.start_point().z.abs() < 1e-6 && piece.end_point().z.abs() < 1e-6;
            if !(gap < 1e-4 && flat) {
                return Err(Error::argument("the border of an area has to be closed and lie in the plane z = 0"));
            }
        }
    }
    Ok(())
}

/// Area and length of one closed border: Green's rule with Gauss points on eight stretches of each piece.
fn measured(border: &[Segment]) -> (f64, f64) {
    const GAUSS: [(f64, f64); 5] = [
        (0.0, 0.568_888_888_888_888_9),
        (-0.538_469_310_105_683, 0.478_628_670_499_366_5),
        (0.538_469_310_105_683, 0.478_628_670_499_366_5),
        (-0.906_179_845_938_664, 0.236_926_885_056_189_1),
        (0.906_179_845_938_664, 0.236_926_885_056_189_1),
    ];
    let (mut area, mut length) = (0.0, 0.0);
    for segment in border {
        let step = (segment.end - segment.start) / 8.0;
        for k in 0..8 {
            let middle = segment.start + step * (f64::from(k) + 0.5);
            for (at, weight) in GAUSS {
                let [p, d, _] = segment.curve.derivatives(middle + at * step / 2.0);
                area += weight * step / 2.0 * (p.x * d.y - p.y * d.x) / 2.0;
                length += weight * (step / 2.0).abs() * d.length();
            }
        }
    }
    (area, length)
}

/// Area of the inside by odd and even, and the length of all borders; and the borders as a [`Fill`] needs them: the outer
/// ones counter-clockwise and holes clockwise.
pub(crate) fn measure(borders: &[Vec<Segment>]) -> (f64, f64, Vec<Vec<Segment>>) {
    let (mut area, mut length, mut kept) = (0.0, 0.0, Vec::new());
    for (i, border) in borders.iter().enumerate() {
        let p = flat::middle(&border[0]);
        let others = borders.iter().enumerate().filter(|other| other.0 != i);
        let depth = others.filter(|(_, other)| Region::new(other.iter()).has(p)).count();
        let (size, long) = measured(border);
        let sign = if depth % 2 == 0 { 1.0 } else { -1.0 };
        area += sign * size.abs();
        length += long;
        kept.push(if size * sign >= 0.0 {
            border.clone()
        } else {
            border.iter().rev().map(Segment::reversed).collect()
        });
    }
    (area, length, kept)
}

/// The pieces of a line at height `y` from the region, with the boxes that stay free taken away.
fn inside(region: &Region, free: &[Region], y: f64) -> Vec<(f64, f64)> {
    let mut spans: Vec<(f64, f64)> = region.crossed(y).chunks_exact(2).map(|c| (c[0], c[1])).collect();
    for hole in free {
        for two in hole.crossed(y).chunks_exact(2) {
            spans = spans
                .into_iter()
                .flat_map(|(a, b)| [(a, b.min(two[0])), (a.max(two[1]), b)])
                .filter(|(a, b)| b - a > 0.0)
                .collect();
        }
    }
    spans.retain(|(a, b)| b - a > 1e-6);
    spans
}

/// One family of lines: at the heights `offset + first + k step`, drawn whole or dashed.
struct Family {
    angle: f64,
    offset: f64,
    step: f64,
    first: f64,
    /// Lengths of a dash and a gap; `None` for a whole line.
    dashed: Option<(f64, f64)>,
}

/// Borders and free boxes, turned so that the lines of a family run along x.
struct Turned {
    region: Region,
    free: Vec<Region>,
    low: f64,
    high: f64,
    back: Matrix,
}

fn turn_all(borders: &[Vec<Segment>], free: &[[Vec2; 2]], angle: f64) -> Result<Turned> {
    let by = turned(-angle);
    let pieces = borders.iter().flatten().map(|s| moved(s, &by)).collect::<Result<Vec<_>>>()?;
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for piece in &pieces {
        let [a, b] = flat::bounds(piece);
        (low, high) = (low.min(a.y), high.max(b.y));
    }
    let boxes = free.iter().map(|[a, b]| {
        let corners = [*a, Vec2::new(b.x, a.y), *b, Vec2::new(a.x, b.y)];
        let at = |p: Vec2| {
            let q = by.point(Vec3::new(p.x, p.y, 0.0));
            Vec2::new(q.x, q.y)
        };
        let sides = (0..4).filter_map(|i| crate::ink::line(at(corners[i]), at(corners[(i + 1) % 4])));
        Region::new(sides.collect::<Vec<_>>().iter())
    });
    Ok(Turned { region: Region::new(pieces.iter()), free: boxes.collect(), low, high, back: turned(angle) })
}

fn draw(ink: &mut Ink, turned: &Turned, a: Vec2, b: Vec2) -> Result<()> {
    if let Some(segment) = crate::ink::line(a, b) {
        ink.draw(moved(&segment, &turned.back)?, Pen::Hatch);
    }
    Ok(())
}

fn family(borders: &[Vec<Segment>], free: &[[Vec2; 2]], lines: &Family, ink: &mut Ink) -> Result<()> {
    let turned = turn_all(borders, free, lines.angle)?;
    let start = lines.offset + lines.first;
    let from = ((turned.low - start) / lines.step).floor();
    let count = ((turned.high - turned.low) / lines.step).ceil() + 1.0;
    if !(count < LINES as f64) {
        return Err(Error::limit("a hatching of more than 20000 lines"));
    }
    for k in 0..=count as usize {
        let y = start + (from + k as f64) * lines.step;
        for (a, b) in inside(&turned.region, &turned.free, y) {
            let Some((dash, gap)) = lines.dashed else {
                draw(ink, &turned, Vec2::new(a, y), Vec2::new(b, y))?;
                continue;
            };
            let every = dash + gap;
            let first = (a / every).floor();
            let many = ((b - a) / every).ceil() as usize + 1;
            for i in 0..many {
                let x = (first + i as f64) * every;
                let (p, q) = (x.max(a), (x + dash).min(b));
                if q - p > 0.05 {
                    draw(ink, &turned, Vec2::new(p, y), Vec2::new(q, y))?;
                }
            }
        }
    }
    Ok(())
}

/// Zigzag lines in bands `spacing` high, each cut at the borders.
fn zigzag(borders: &[Vec<Segment>], free: &[[Vec2; 2]], h: &Hatching, spacing: f64, ink: &mut Ink) -> Result<()> {
    let turned = turn_all(borders, free, h.angle)?;
    let low = h.offset + ((turned.low - h.offset) / (2.0 * spacing)).floor() * 2.0 * spacing;
    let bands = ((turned.high - low) / (2.0 * spacing)).ceil() as usize + 1;
    let (mut left, mut right) = (f64::INFINITY, f64::NEG_INFINITY);
    for piece in borders.iter().flatten() {
        let [a, b] = flat::bounds(&moved(piece, &self::turned(-h.angle))?);
        (left, right) = (left.min(a.x), right.max(b.x));
    }
    let teeth = ((right - left) / spacing).ceil() as usize + 2;
    if bands.saturating_mul(teeth) > LINES {
        return Err(Error::limit("a hatching of more than 20000 lines"));
    }
    let outline: Vec<Segment> =
        borders.iter().flatten().map(|s| moved(s, &self::turned(-h.angle))).collect::<Result<_>>()?;
    let start = (left / spacing).floor() * spacing;
    for band in 0..bands {
        let base = low + band as f64 * 2.0 * spacing;
        for i in 0..teeth {
            let at = |i: usize| {
                Vec2::new(start + i as f64 * spacing / 2.0, base + if i.is_multiple_of(2) { 0.0 } else { spacing })
            };
            for j in [2 * i, 2 * i + 1] {
                let Some(edge) = crate::ink::line(at(j), at(j + 1)) else { continue };
                let cuts = flat::stops(&edge, outline.iter())?;
                for piece in flat::cut_at(&edge, &cuts) {
                    let m = flat::middle(&piece);
                    let freed = turned.free.iter().any(|hole| hole.has(m));
                    if turned.region.has(m) && !freed {
                        ink.draw(moved(&piece, &turned.back)?, Pen::Hatch);
                    }
                }
            }
        }
    }
    Ok(())
}

/// Hatches the inside of closed borders, by the rule of odd and even: an outer border and its holes in any order and
/// direction. Borders are lines, arcs, ellipses or splines in the plane z = 0, and the lines end exactly on them. The
/// boxes `free` (lower left and upper right corner) stay empty, for words. Areas that are thinner than `how.thin` are
/// filled black (without the free boxes). Refused: open borders, a spacing below 0.05 mm, more than 20000 lines.
pub fn hatch(borders: &[Vec<Segment>], how: &Hatching, free: &[[Vec2; 2]]) -> Result<Ink> {
    check_borders(borders)?;
    let number = |p: &Vec2| p.x.is_finite() && p.y.is_finite();
    if !free.iter().flatten().all(number) {
        return Err(Error::argument("a box that stays free of hatching has corners that are numbers"));
    }
    let numbers = how.angle.is_finite() && how.offset.is_finite() && how.thin >= 0.0;
    if !numbers {
        return Err(Error::argument("a hatching needs an angle, an offset and a thinness that are numbers"));
    }
    if let Some(s) = how.spacing
        && !(s >= NARROWEST && s.is_finite())
    {
        return Err(Error::argument(format!("a spacing of {s} mm between hatch lines; it goes from {NARROWEST} mm")));
    }
    let mut ink = Ink::default();
    let (area, length, kept) = measure(borders);
    if !(area > 0.0) {
        return Ok(ink);
    }
    if how.kind == Pattern::Black || 2.0 * area / length < how.thin {
        ink.fills.push(Fill { borders: kept });
        return Ok(ink);
    }
    let s = how.spacing.unwrap_or_else(|| spacing_for(area));
    let plain = |angle, first, step, dashed| Family { angle, offset: how.offset, step, first, dashed };
    let families = match how.kind {
        Pattern::General => vec![plain(how.angle, 0.0, s, None)],
        Pattern::Steel => {
            vec![plain(how.angle, 0.0, 1.5 * s, None), plain(how.angle, s / 4.0, 1.5 * s, None)]
        }
        Pattern::Brass => vec![
            plain(how.angle, 0.0, 2.0 * s, None),
            plain(how.angle, s, 2.0 * s, Some((3.0f64.min(2.0 * s), 1.0f64.min(s / 2.0)))),
        ],
        Pattern::Plastic => vec![plain(how.angle, 0.0, s, None), plain(how.angle + FRAC_PI_2, 0.0, s, None)],
        Pattern::Insulation => {
            zigzag(borders, free, how, s, &mut ink)?;
            return Ok(ink);
        }
        Pattern::Black => Vec::new(),
    };
    for lines in &families {
        family(borders, free, lines, &mut ink)?;
    }
    Ok(ink)
}

/// Whether two sets of borders lie side by side somewhere: a place on one is within 0.01 mm of a curve of the other.
fn touching(one: &[Vec<Segment>], two: &[Vec<Segment>]) -> bool {
    let near = |a: &[Vec<Segment>], b: &[Vec<Segment>]| {
        a.iter().flatten().any(|piece| {
            (0..=8).any(|i| {
                let p = piece.curve.point(piece.start + (piece.end - piece.start) * (f64::from(i) + 0.5) / 9.0);
                b.iter().flatten().any(|other| (other.curve.point(other.nearest(p)) - p).length() < 0.01)
            })
        })
    };
    near(one, two) || near(two, one)
}

/// One hatching for each part of an assembly, so that parts which lie side by side differ (ISO 128-50): first 45° and
/// 135° in turn, then other angles and lines beside the first ones. `parts` holds all borders of each part; `base` gives
/// spacing, pattern and thinness, and its angle and offset are the first choice. When all choices are taken by the
/// neighbours, the choice used by the fewest of them is taken.
pub fn neighbours(parts: &[Vec<Vec<Segment>>], base: &Hatching) -> Vec<Hatching> {
    let spacing = base.spacing.unwrap_or(3.0);
    let choices: [(f64, f64); 6] = [
        (0.0, 0.0),
        (FRAC_PI_2, 0.0),
        (-FRAC_PI_4 / 3.0, spacing / 2.0),
        (FRAC_PI_2 + FRAC_PI_4 / 3.0, spacing / 2.0),
        (0.0, spacing / 2.0),
        (FRAC_PI_2, spacing / 2.0),
    ];
    let mut chosen: Vec<usize> = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let beside: Vec<usize> = (0..i).filter(|&j| touching(part, &parts[j])).map(|j| chosen[j]).collect();
        let used = |c: usize| beside.iter().filter(|&&b| b == c).count();
        let best = (0..choices.len()).min_by_key(|&c| (used(c), c)).expect("six choices");
        chosen.push(best);
    }
    let made = chosen.into_iter().map(|c| {
        let (turn, shift) = choices[c];
        Hatching { angle: base.angle + turn, offset: base.offset + shift, ..*base }
    });
    made.collect()
}
