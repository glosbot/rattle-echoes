// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Regular nets: rows of points between two borders that run around a surface, or between the four sides of a face.
//!
//! A row lies between two others, so its points are found without searching, and four neighbours are one four-sided piece.
//! Every net is checked before it is given away: when a piece looks the wrong way or lies too far from the surface, the
//! face gets a free net instead.

use super::chart::Border;
use super::found::off;
use super::knit::{Way, put_together};
use super::part::{Part, near, periods};
use super::refine::Wanted;
use super::wanted::{Pattern, size};
use super::work::pieces;
use crate::measure::Ground;
use geom::{Frame, Surface};
use num::Vec3;
use std::f64::consts::FRAC_PI_2;

/// The most rows, and points in a row.
const MOST: f64 = 2e6;
/// A corner of a four-sided face turns by more than this, and no other point of its border by more than half of it, in
/// radians.
const CORNER: f64 = 0.8;
/// Rows from this many points on are worked out on several processors.
const MANY: usize = 20_000;
/// The steps of an edge are measured by the bend beside it, so that the normals may turn a little more than wanted.
pub(super) const TURN: f64 = 1.02;

/// One end of a face that runs around its surface.
enum End {
    /// Its points with rising `a`; the last is the first one, a turn later.
    Ring(Vec<(f64, f64, u32)>),
    /// The surface shrinks to a point there.
    Tip(f64),
}

/// The regular net of a face, or `None` when it has none. `borders` have the face on their left, seen from the side to
/// which the normal points.
pub(super) fn grid(surface: &Surface, borders: &[Border], points: &[Vec3], wanted: &Wanted) -> Option<Part> {
    // Places with shorter sides need a free net
    if !wanted.fineness.finer.is_empty() || matches!(wanted.fineness.pattern, Pattern::Few) && is_flat(surface) {
        return None;
    }
    if let Some(part) = round(surface, borders, points, wanted) {
        return Some(part);
    }
    if borders.len() == 1 && !matches!(wanted.fineness.pattern, Pattern::Even { .. }) {
        return four_sided(surface, &borders[0], points, wanted);
    }
    None
}

fn is_flat(surface: &Surface) -> bool {
    matches!(surface, Surface::Plane { .. })
}

/// The places of a border along and across the rows, unrolled, and how far it runs around.
fn unrolled(surface: &Surface, border: &Border) -> (Vec<[f64; 2]>, [f64; 2]) {
    let ground = Ground::new(surface);
    let period = periods(surface);
    let mut at: Vec<[f64; 2]> = Vec::with_capacity(border.points.len());
    let mut last: Option<[f64; 2]> = None;
    let place = |p: Vec3, last: Option<[f64; 2]>| {
        let foot = ground.place(p);
        let at = [foot.u, foot.v];
        last.map_or(at, |last| [0, 1].map(|axis| near(at[axis], last[axis], period[axis])))
    };
    for (p, middle) in border.points.iter().zip(&border.between) {
        let here = place(*p, last);
        at.push(here);
        last = Some(place(*middle, Some(here)));
    }
    let end = place(border.points[0], last);
    let turn = [end[0] - at[0][0], end[1] - at[0][1]];
    (at, turn)
}

/// The surface of a ball with its poles over the middle of a round border, so that this border is one of its rows.
fn upright(surface: &Surface, borders: &[Border]) -> Option<Surface> {
    let Surface::Sphere { frame, radius } = surface else { return None };
    let border = borders.first()?;
    let count = border.points.len();
    let (a, b, c) = (border.points[0], border.points[count / 3], border.points[2 * count / 3]);
    let axis = (b - a).cross(c - a).unit()?;
    // All borders lie in planes across this axis
    for border in borders {
        let height = |p: &Vec3| (*p - frame.origin).dot(axis);
        let first = height(&border.points[0]);
        if border.points.iter().chain(&border.between).any(|p| (height(p) - first).abs() > 1e-6 * (1.0 + radius)) {
            return None;
        }
    }
    Some(Surface::Sphere { frame: Frame::around(frame.origin, axis)?, radius: *radius })
}

/// The net of a face that runs around its surface, between two borders or a border and a tip, or that covers all of it.
fn round(surface: &Surface, borders: &[Border], points: &[Vec3], wanted: &Wanted) -> Option<Part> {
    if borders.len() > 2 || is_flat(surface) {
        return None;
    }
    let turned = if borders.is_empty() { None } else { upright(surface, borders) };
    if matches!(surface, Surface::Sphere { .. }) && !borders.is_empty() && turned.is_none() {
        return None;
    }
    let own = turned.as_ref().unwrap_or(surface);
    let periods = periods(own);
    let unrolled: Vec<(Vec<[f64; 2]>, [f64; 2])> = borders.iter().map(|border| unrolled(own, border)).collect();
    let runs = |axis: usize| {
        periods[axis] > 0.0
            && unrolled.iter().all(|(_, turn)| {
                (turn[axis].abs() - periods[axis]).abs() < 1e-3 * periods[axis]
                    && turn[1 - axis].abs() < 1e-3 * periods[1 - axis].max(1.0)
            })
    };
    let along = (0..2).find(|axis| runs(*axis))?;
    let way = Way { surface: own, along, period: periods[along] };
    // Seen with a to the right and c upwards the normal points to us, or away when u and v change places
    let side = if along == 0 { 1.0 } else { -1.0 };
    let bulge = if along == 0 { bulge(surface) } else { None };
    let mut lower: Option<End> = None;
    let mut upper: Option<End> = None;
    for (border, (at, turn)) in borders.iter().zip(&unrolled) {
        let ring = ring(at, turn[along], along, way.period, &border.numbers)?;
        // The face lies on the left of its border
        let place = if turn[along] * side > 0.0 { &mut lower } else { &mut upper };
        if place.replace(End::Ring(ring)).is_some() {
            return None;
        }
    }
    if borders.is_empty() && periods[1 - along] > 0.0 && bulge.is_none() {
        return closed(&way, points, wanted, periods[1 - along], side);
    }
    let (lower, upper) = match (lower, upper) {
        (Some(lower), Some(upper)) => (lower, upper),
        (lower, upper) => {
            let (low, high) = match bulge {
                Some(tip) => (Some(-tip), Some(tip)),
                None => tips(&way)?,
            };
            (lower.or(low.map(End::Tip))?, upper.or(high.map(End::Tip))?)
        }
    };
    let mut part = Rows { way: &way, wanted, points, side }.make(&lower, &upper)?;
    if turned.is_some() {
        let feet: Vec<[f64; 2]> = (0..part.spots.len() as u32)
            .map(|spot| {
                let foot = surface.nearest(part.place(points, spot));
                [foot.u, foot.v]
            })
            .collect();
        part.seat(surface, &feet, wanted.fineness.threads);
    }
    Some(part)
}

/// A tube that reaches its own axis has two skins that meet in two points: how far from its middle, v = 0, each ends. The
/// inner one comes with a negative `major`.
fn bulge(surface: &Surface) -> Option<f64> {
    let Surface::Torus { major, minor, .. } = surface else { return None };
    (major <= minor).then(|| (-major / minor).acos())
}

/// The values of c at which the surface shrinks to a point, below and above.
fn tips(way: &Way) -> Option<(Option<f64>, Option<f64>)> {
    match way.surface {
        Surface::Sphere { .. } => Some((Some(-FRAC_PI_2), Some(FRAC_PI_2))),
        Surface::Cone { radius, half_angle, .. } => {
            let tip = -radius / half_angle.tan();
            Some(if *half_angle > 0.0 { (Some(tip), None) } else { (None, Some(tip)) })
        }
        Surface::Spline(spline) => {
            let (low, high) = if way.along == 0 { spline.domain_v() } else { spline.domain_u() };
            let shrinks = |c: f64| {
                let line = if way.along == 0 { spline.line_at_v(c) } else { spline.line_at_u(c) };
                line.points.iter().all(|p| size(*p - line.points[0]) < 1e-6)
            };
            Some((shrinks(low).then_some(low), shrinks(high).then_some(high)))
        }
        _ => None,
    }
}

/// A border that runs around as points with rising a. `None` when it turns back on its way.
fn ring(at: &[[f64; 2]], turn: f64, along: usize, period: f64, numbers: &[u32]) -> Option<Vec<(f64, f64, u32)>> {
    let mut ring: Vec<(f64, f64, u32)> =
        at.iter().zip(numbers).map(|(at, number)| (at[along], at[1 - along], *number)).collect();
    if turn < 0.0 {
        ring.reverse();
    }
    // The first point is the one with the smallest a in the first turn, the same turn for both borders
    for p in &mut ring {
        p.0 = p.0.rem_euclid(period);
        if p.0 > period * (1.0 - 1e-12) {
            p.0 -= period;
        }
    }
    let first = (0..ring.len()).fold(0, |best, i| if ring[i].0 < ring[best].0 { i } else { best });
    ring.rotate_left(first);
    ring.push((ring[0].0 + period, ring[0].1, ring[0].2));
    ring.windows(2).all(|p| p[1].0 - p[0].0 > 1e-9 * period).then_some(ring)
}

/// The height of a border at any place along it.
fn height(end: &End, a: f64) -> f64 {
    let ring = match end {
        End::Tip(c) => return *c,
        End::Ring(ring) => ring,
    };
    let period = ring[ring.len() - 1].0 - ring[0].0;
    let a = ring[0].0 + (a - ring[0].0).rem_euclid(period);
    let next = ring.partition_point(|p| p.0 <= a).clamp(1, ring.len() - 1);
    let (from, to) = (ring[next - 1], ring[next]);
    from.1 + (to.1 - from.1) * ((a - from.0) / (to.0 - from.0)).clamp(0.0, 1.0)
}

struct Rows<'a> {
    way: &'a Way<'a>,
    wanted: &'a Wanted<'a>,
    points: &'a [Vec3],
    side: f64,
}

/// The longest step in a parameter where the surface moves and bends like this.
fn step(wanted: &Wanted, [first, second]: [Vec3; 2], share: f64, circle: bool) -> f64 {
    let speed = size(first);
    if speed < 1e-12 {
        return f64::INFINITY;
    }
    let bend = size(first.cross(second)) / (speed * speed * speed);
    let longest = wanted.limits.longest;
    let step = if bend > 1e-12 { longest.min(wanted.limits.turn(1.0 / bend, share, circle) / bend) } else { longest };
    step / speed
}

impl Rows<'_> {
    fn share(&self) -> f64 {
        if matches!(self.way.surface, Surface::Cylinder { .. } | Surface::Cone { .. }) { 1.0 } else { 0.5 }
    }

    fn is_circle(&self) -> bool {
        !matches!(self.way.surface, Surface::Spline(_))
    }

    /// The fewest steps around at a part of the way from the lower to the upper border.
    fn around(&self, ends: [&End; 2], t: f64) -> f64 {
        let period = self.way.period;
        let count = if self.is_circle() { 8 } else { 32 };
        let mut least = f64::INFINITY;
        for i in 0..count {
            let a = period * i as f64 / count as f64;
            let c = height(ends[0], a) * (1.0 - t) + height(ends[1], a) * t;
            least = least.min(step(self.wanted, self.way.slopes(a, c)[0], self.share(), self.is_circle()));
        }
        (period / least).max(3.0)
    }

    /// The parts of the way from the lower border to the upper one at which rows lie, with both ends. `along` is how
    /// long a step along the rows is at a part, in millimetres, and `beside` how far apart rows of an even net lie.
    fn heights(
        &self,
        ends: [&End; 2],
        closer: f64,
        along: &dyn Fn(f64) -> f64,
        beside: Option<&dyn Fn(f64) -> f64>,
    ) -> Option<Vec<f64>> {
        const PARTS: usize = 64;
        let period = self.way.period;
        let count = if self.is_circle() { 8 } else { 24 };
        let mut density = [0.0f64; PARTS + 1];
        for (k, density) in density.iter_mut().enumerate() {
            let t = k as f64 / PARTS as f64;
            for i in 0..count {
                let a = period * i as f64 / count as f64;
                let (low, high) = (height(ends[0], a), height(ends[1], a));
                let slopes = self.way.slopes(a, low * (1.0 - t) + high * t)[1];
                let way = (high - low).abs();
                let mut longest = step(self.wanted, slopes, self.share(), self.is_circle());
                if self.wanted.limits.longest.is_finite() && matches!(self.wanted.fineness.pattern, Pattern::Few) {
                    // The way across between two rows is a side too
                    let most = self.wanted.limits.longest;
                    let left = (most * most - along(t) * along(t)).max(0.25 * most * most).sqrt();
                    longest = longest.min(left / size(slopes[0]).max(1e-12));
                }
                if let Some(beside) = beside {
                    longest = longest.min(beside(t) / size(slopes[0]).max(1e-12));
                }
                *density = density.max(way / longest);
            }
        }
        let mut sums = vec![0.0];
        for k in 0..PARTS {
            sums.push(sums[k] + (density[k] + density[k + 1]) * 0.5 / PARTS as f64);
        }
        let whole = sums[PARTS];
        let rows = (whole * closer - 1e-6).ceil().max(1.0);
        if !(rows <= MOST) {
            return None;
        }
        let rows = rows as usize;
        let mut result = vec![0.0];
        for row in 1..rows {
            let wanted = whole * row as f64 / rows as f64;
            let k = sums.partition_point(|sum| *sum <= wanted).clamp(1, PARTS);
            let part = (wanted - sums[k - 1]) / (sums[k] - sums[k - 1]).max(f64::MIN_POSITIVE);
            result.push((k as f64 - 1.0 + part) / PARTS as f64);
        }
        result.push(1.0);
        Some(result)
    }

    fn make(&self, lower: &End, upper: &End) -> Option<Part> {
        let ends = [lower, upper];
        // The borders must not cross
        for end in ends {
            if let End::Ring(ring) = end
                && ring.iter().any(|p| height(lower, p.0) >= height(upper, p.0) - 1e-9)
            {
                return None;
            }
        }
        let pattern = self.wanted.fineness.pattern;
        let mut closer = 1.0;
        for _ in 0..7 {
            let part = self.with(ends, closer, pattern)?;
            match fault(self.way.surface, &part, self.points, self.wanted) {
                Fault::None => return Some(part),
                Fault::Turned => return None,
                Fault::Far => closer *= 1.3,
            }
        }
        None
    }

    fn with(&self, ends: [&End; 2], closer: f64, pattern: Pattern) -> Option<Part> {
        let period = self.way.period;
        let counts = ends.map(|end| if let End::Ring(ring) = end { Some(ring.len() - 1) } else { None });
        let even = !matches!(pattern, Pattern::Few);
        // How long a step along the rows is when each row has this many
        let across = |count: f64, t: f64| {
            let mut least = f64::INFINITY;
            for i in 0..8 {
                let a = period * i as f64 / 8.0;
                let c = height(ends[0], a) * (1.0 - t) + height(ends[1], a) * t;
                least = least.min(size(self.way.slopes(a, c)[0][0]) * period / count);
            }
            least
        };
        let aligned = match ends {
            [End::Ring(a), End::Ring(b)] if a.len() == b.len() => aligned(a, b, period),
            _ => None,
        };
        let first = match (ends, &aligned) {
            ([End::Ring(ring), _], _) | ([_, End::Ring(ring)], _) => ring[0].0,
            _ => 0.0,
        };
        let mut most: f64 = 0.0;
        for k in 0..=16 {
            most = most.max(self.around(ends, k as f64 / 16.0));
        }
        let most = (most * closer - 1e-6).ceil();
        if !(most <= MOST) {
            return None;
        }
        let borders = counts.iter().flatten().copied().max();
        // Rows as long as the borders where that is fine enough, otherwise with their own count
        let full = match borders {
            Some(count) if count as f64 >= most => count,
            Some(count) => count * (most / count as f64).ceil() as usize,
            None => (most as usize).div_ceil(4) * 4,
        };
        if matches!(pattern, Pattern::Even { .. }) {
            // Rows of equal count whose steps differ much are no even net
            let widths: Vec<f64> = (0..=8).map(|k| across(full as f64, k as f64 / 8.0)).collect();
            let (low, high) = widths.iter().fold((f64::INFINITY, 0.0f64), |(l, h), w| (l.min(*w), h.max(*w)));
            let steady = high <= 1.5 * low && counts.iter().flatten().all(|count| *count == full);
            let level = ends.iter().all(|end| match end {
                End::Ring(ring) => ring.iter().all(|p| (p.1 - ring[0].1).abs() < 1e-6 * (1.0 + ring[0].1.abs())),
                End::Tip(_) => false,
            });
            if !steady || !level || aligned.is_none() {
                let whole = borders.is_none() && !matches!(self.way.surface, Surface::Sphere { .. });
                if !whole {
                    return None;
                }
            }
        }
        let beside = |t: f64| {
            across(full as f64, t) * if matches!(pattern, Pattern::Even { .. }) { 3f64.sqrt() * 0.5 } else { 1.0 }
        };
        let mut heights =
            self.heights(ends, closer, &|t| across(full as f64, t), even.then_some(&beside as &dyn Fn(f64) -> f64))?;
        if matches!(pattern, Pattern::Even { .. }) && heights.len().is_multiple_of(2) {
            // An even number of rows, so that both borders fit to their neighbours
            let count = heights.len();
            heights = (0..=count).map(|i| i as f64 / count as f64).collect();
        }
        let rows = heights.len() - 1;
        if (rows as f64) * (full as f64) > 2e8 {
            return None;
        }
        let mut nodes: Vec<Vec<(f64, f64)>> = Vec::with_capacity(rows + 1);
        for (row, &t) in heights.iter().enumerate() {
            let end = if row == 0 {
                Some(ends[0])
            } else if row == rows {
                Some(ends[1])
            } else {
                None
            };
            match end {
                Some(End::Ring(ring)) => {
                    nodes.push(ring.iter().map(|p| (p.0, p.1)).collect());
                    continue;
                }
                Some(End::Tip(c)) => {
                    nodes.push(vec![(first, *c)]);
                    continue;
                }
                None => {}
            }
            let shifted = matches!(pattern, Pattern::Even { .. }) && row % 2 == 1;
            let steps = |shift: f64| -> Vec<f64> {
                if let ([End::Ring(a), End::Ring(b)], Some(shifts)) = (ends, &aligned)
                    && a.len() - 1 == full
                {
                    let place = |i: usize| {
                        let (j, turn) = ((i + shifts) % full, ((i + shifts) / full) as f64 * period);
                        let own = near(b[j].0 + turn, a[i].0, period);
                        a[i].0 + (own - a[i].0) * t
                    };
                    let mut row: Vec<f64> = (0..full).map(place).collect();
                    row.push(row[0] + period);
                    if shift > 0.0 {
                        row = row.windows(2).map(|p| (p[0] + p[1]) * 0.5).collect();
                        row.push(row[0] + period);
                    }
                    return row;
                }
                // Towards a tip each row may have half as many points as the one before
                let mut count = full;
                if !even || counts.iter().any(Option::is_none) {
                    let least = if even {
                        // As long as the rows are apart
                        let all = across(1.0, t);
                        let gap = across(full as f64, 0.5).max(across(full as f64, 1.0)).max(across(full as f64, 0.0));
                        (all / gap).max(self.around(ends, t) * closer).max(3.0)
                    } else {
                        self.around(ends, t) * closer
                    };
                    while count.is_multiple_of(2) && count as f64 / 2.0 >= least - 1e-6 && count > 4 {
                        count /= 2;
                    }
                }
                let ring = if let [End::Ring(ring), _] | [_, End::Ring(ring)] = ends { Some(ring) } else { None };
                (0..=count)
                    .map(|i| {
                        if let Some(ring) = ring.filter(|ring| (ring.len() - 1).is_multiple_of(count)) {
                            return ring[i * ((ring.len() - 1) / count)].0;
                        }
                        if i == count { first + period } else { first + period * (i as f64 + shift) / count as f64 }
                    })
                    .collect()
            };
            let row: Vec<f64> = steps(if shifted { 0.5 } else { 0.0 });
            nodes.push(row.into_iter().map(|a| (a, height(ends[0], a) * (1.0 - t) + height(ends[1], a) * t)).collect());
        }
        let border = |row: usize, i: usize| {
            let end = if row == 0 {
                Some(ends[0])
            } else if row == rows {
                Some(ends[1])
            } else {
                None
            };
            if let Some(End::Ring(ring)) = end { Some(ring[i].2) } else { None }
        };
        Some(put_together(
            self.way,
            &nodes,
            &border,
            self.points,
            true,
            self.side,
            pattern,
            self.wanted.fineness.threads,
        ))
    }
}

/// By how many points the upper border is ahead of the lower one, when both have the same points along them.
fn aligned(a: &[(f64, f64, u32)], b: &[(f64, f64, u32)], period: f64) -> Option<usize> {
    let count = a.len() - 1;
    let mut best: Option<(f64, usize)> = None;
    // The nearest point of the other border to the first, and its neighbours
    let from = (0..count).fold(0, |best, i| {
        let away = |i: usize| (near(b[i].0, a[0].0, period) - a[0].0).abs();
        if away(i) < away(best) { i } else { best }
    });
    for shift in [from, (from + 1) % count, (from + count - 1) % count] {
        let off = (0..count).map(|i| (near(b[(i + shift) % count].0, a[i].0, period) - a[i].0).abs());
        let off = off.fold(0.0, f64::max);
        if best.is_none_or(|(least, _)| off < least) {
            best = Some((off, shift));
        }
    }
    best.filter(|(off, _)| *off < 0.3 * period / count as f64).map(|(_, shift)| shift)
}

/// A whole surface that closes in both directions.
fn closed(way: &Way, points: &[Vec3], wanted: &Wanted, across: f64, side: f64) -> Option<Part> {
    let pattern = wanted.fineness.pattern;
    let ends = [End::Tip(0.0), End::Tip(across)];
    let start = match way.surface {
        Surface::Spline(spline) => [spline.domain_u().0, spline.domain_v().0][1 - way.along],
        _ => 0.0,
    };
    let ends = ends.map(|end| if let End::Tip(c) = end { End::Tip(c + start) } else { end });
    let rows = Rows { way, wanted, points, side };
    let mut closer = 1.0;
    for _ in 0..7 {
        let ends = [&ends[0], &ends[1]];
        let most = (0..=16).map(|k| rows.around(ends, k as f64 / 16.0)).fold(0.0, f64::max);
        let count = (most * closer - 1e-6).ceil();
        if !(count <= MOST) {
            return None;
        }
        let count = (count as usize).div_ceil(4) * 4;
        let widths: Vec<f64> = (0..32)
            .map(|k| size(way.slopes(0.0, start + across * k as f64 / 32.0)[0][0]) * way.period / count as f64)
            .collect();
        let (low, high) = widths.iter().fold((f64::INFINITY, 0.0f64), |(l, h), w| (l.min(*w), h.max(*w)));
        let is_even = matches!(pattern, Pattern::Even { .. });
        if is_even && high > 1.6 * low {
            return None;
        }
        let beside = |_: f64| (low * high).sqrt() * if is_even { 3f64.sqrt() * 0.5 } else { 1.0 };
        let few = matches!(pattern, Pattern::Few);
        let heights =
            rows.heights(ends, closer, &|_| high, if few { None } else { Some(&beside as &dyn Fn(f64) -> f64) })?;
        let least = if wanted.limits.steps.is_some() { 3 } else { 4 };
        let mut heights =
            if heights.len() <= least { (0..=least).map(|i| i as f64 / least as f64).collect() } else { heights };
        if is_even && heights.len().is_multiple_of(2) {
            let count = heights.len();
            heights = (0..=count).map(|i| i as f64 / count as f64).collect();
        }
        if heights.len() as f64 * count as f64 > 2e8 {
            return None;
        }
        let nodes: Vec<Vec<(f64, f64)>> = heights
            .iter()
            .enumerate()
            .map(|(row, t)| {
                let shift = if is_even && row % 2 == 1 { 0.5 } else { 0.0 };
                (0..=count).map(|i| (way.period * (i as f64 + shift) / count as f64, start + across * t)).collect()
            })
            .collect();
        let part = put_together(way, &nodes, &|_, _| None, points, true, side, pattern, wanted.fineness.threads);
        match fault(way.surface, &part, points, wanted) {
            Fault::None => return Some(part),
            Fault::Turned => return None,
            Fault::Far => closer *= 1.3,
        }
    }
    None
}

/// The net of a face with four sides whose opposite ones have the same number of points.
fn four_sided(surface: &Surface, border: &Border, points: &[Vec3], wanted: &Wanted) -> Option<Part> {
    let (at, turn) = unrolled(surface, border);
    let count = at.len();
    if turn.iter().any(|turn| turn.abs() > 1e-3) || count < 4 {
        return None;
    }
    let corners = corners(surface, border, &at)?;
    // From corner to corner: below, right, above, left
    let lengths = [0, 1, 2, 3].map(|k| (corners[(k + 1) % 4] + count - corners[k]) % count);
    if lengths[0] != lengths[2] || lengths[1] != lengths[3] {
        return None;
    }
    let (n, m) = (lengths[0], lengths[1]);
    let on = |k: usize, i: usize| (corners[k] + i) % count;
    let place = |i: usize| at[i];
    let mut nodes: Vec<Vec<(f64, f64)>> = Vec::with_capacity(m + 1);
    // How far along each side its points lie, so that lines between uneven points stay smooth
    let along = |k: usize, length: usize| -> Vec<f64> {
        let mut sums = vec![0.0];
        for i in 0..length {
            let way = border.points[on(k, i + 1)] - border.points[on(k, i)];
            sums.push(sums[i] + size(way));
        }
        let whole = sums[length].max(f64::MIN_POSITIVE);
        sums.iter().map(|sum| sum / whole).collect()
    };
    let (below, right, above, left) = (along(0, n), along(1, m), along(2, n), along(3, m));
    for j in 0..=m {
        let mut row = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let (b, r) = (place(on(0, i)), place(on(1, j)));
            let (a, l) = (place(on(2, n - i)), place(on(3, m - j)));
            // Coons: the middle between the two pairs of sides, less what both have
            let (s0, s1) = (below[i], 1.0 - above[n - i]);
            let (t0, t1) = (1.0 - left[m - j], right[j]);
            let bend = (1.0 - (s1 - s0) * (t1 - t0)).max(1e-9);
            let s = (s0 + t0 * (s1 - s0)) / bend;
            let t = (t0 + s0 * (t1 - t0)) / bend;
            let corner = [0, 1, 2, 3].map(|k| place(corners[k]));
            let blend = |axis: usize| {
                b[axis] * (1.0 - t) + a[axis] * t + l[axis] * (1.0 - s) + r[axis] * s
                    - corner[0][axis] * (1.0 - s) * (1.0 - t)
                    - corner[1][axis] * s * (1.0 - t)
                    - corner[2][axis] * s * t
                    - corner[3][axis] * (1.0 - s) * t
            };
            let exact = if j == 0 {
                Some(b)
            } else if j == m {
                Some(a)
            } else if i == 0 {
                Some(l)
            } else if i == n {
                Some(r)
            } else {
                None
            };
            let [u, v] = exact.unwrap_or([blend(0), blend(1)]);
            row.push((u, v));
        }
        nodes.push(row);
    }
    let number = |j: usize, i: usize| {
        let on = if j == 0 {
            on(0, i)
        } else if j == m {
            on(2, n - i)
        } else if i == 0 {
            on(3, m - j)
        } else if i == n {
            on(1, j)
        } else {
            return None;
        };
        Some(border.numbers[on])
    };
    let way = Way { surface, along: 0, period: periods(surface)[0] };
    let part =
        put_together(&way, &nodes, &number, points, false, 1.0, wanted.fineness.pattern, wanted.fineness.threads);
    matches!(fault(surface, &part, points, wanted), Fault::None).then_some(part)
}

/// The four corners of a border, or `None` when it has fewer or more, or bends elsewhere.
fn corners(surface: &Surface, border: &Border, at: &[[f64; 2]]) -> Option<[usize; 4]> {
    let count = at.len();
    let mut found = Vec::new();
    for i in 0..count {
        let here = border.points[i];
        // Along the exact edges, so that a coarse circle does not look like a corner
        let before = here - border.between[(i + count - 1) % count];
        let after = border.between[i] - here;
        let normal = surface.normal(at[i][0], at[i][1])?;
        let turn = normal.dot(before.cross(after)).atan2(before.dot(after));
        let edge_ends = border.steps[i].0 != border.steps[(i + count - 1) % count].0;
        if edge_ends && turn > CORNER && turn < 2.4 {
            found.push(i);
        } else if edge_ends && turn.abs() > CORNER * 0.5 {
            return None;
        }
    }
    found.try_into().ok()
}

/// What is wrong with a net.
enum Fault {
    None,
    /// A piece is turned over or has no size.
    Turned,
    /// It lies too far from the surface.
    Far,
}

/// Looks at every piece: which way it looks, and how far its middle and the middles of its sides are from the surface.
fn fault(surface: &Surface, part: &Part, points: &[Vec3], wanted: &Wanted) -> Fault {
    let free = wanted.limits.steps.is_some() && !matches!(surface, Surface::Spline(_));
    let look = |corners: &[u32]| -> u8 {
        let places = [0, 1, 2].map(|k| part.place(points, corners[k]));
        let up = corners.iter().fold(Vec3::ZERO, |sum, i| sum + part.spots[*i as usize].normal);
        let way = (places[1] - places[0]).cross(places[2] - places[0]);
        if !(way.dot(up) > 0.05 * size(way) * size(up)) {
            return 2;
        }
        let mut far: f64 = 0.0;
        let mut small = wanted.limits.smallest > 0.0;
        let mut middle = Vec3::ZERO;
        let mut at = [0.0; 2];
        let share = 1.0 / corners.len() as f64;
        for (k, i) in corners.iter().enumerate() {
            let next = corners[(k + 1) % corners.len()];
            let (a, b) = (part.spots[*i as usize].at, part.spots[next as usize].at);
            let (p, q) = (part.place(points, *i), part.place(points, next));
            // Every side belongs to two pieces, one looks at it
            if size(q - p) > wanted.limits.longest * (1.0 + 1e-9) {
                far = f64::INFINITY;
            }
            let turn = |a: Vec3, b: Vec3| size(a.cross(b)).atan2(a.dot(b));
            // One that cannot be divided is as it is, and so is the middle between such sides
            let checks = !free && (i < &next || wanted.limits.smallest > 0.0);
            if checks {
                let off = off(surface, [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5], (p + q) * 0.5);
                let turn = turn(part.spots[*i as usize].normal, part.spots[next as usize].normal);
                if !wanted.limits.is_short(size(q - p), off, turn) {
                    small &= off < 1e-9 && turn < 1e-6;
                    far = far.max(if turn > wanted.limits.angle * TURN { f64::INFINITY } else { off });
                }
            }
            middle = middle + p * share;
            at = [at[0] + a[0] * share, at[1] + a[1] * share];
        }
        if corners.len() == 3 && wanted.fineness.ratio.is_finite() {
            let longest = (0..3).map(|k| size(places[(k + 1) % 3] - places[k])).fold(0.0, f64::max);
            // The height is twice the area through the longest side. A free net divides the needles
            if longest * longest > size(way) * wanted.fineness.ratio * (1.0 + 1e-9) {
                return 2;
            }
        }
        if free {
            return u8::from(far == f64::INFINITY);
        }
        if !small {
            far = far.max(off(surface, at, middle));
            // A twisted four-sided piece can be cut in two along either way across
            for k in 0..corners.len().saturating_sub(2) {
                let (a, b) = (part.spots[corners[k] as usize].at, part.spots[corners[k + 2] as usize].at);
                let middle = (part.place(points, corners[k]) + part.place(points, corners[k + 2])) * 0.5;
                far = far.max(off(surface, [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5], middle));
            }
        }
        u8::from(far > wanted.limits.distance * 1.000001)
    };
    let threads = wanted.fineness.threads;
    let mut worst = 0;
    let triangles = pieces(part.triangles.len(), MANY, threads, |range| {
        part.triangles[range].iter().map(|t| look(t)).max().unwrap_or(0)
    });
    let quads = pieces(part.quads.len(), MANY, threads, |range| {
        part.quads[range].iter().map(|q| look(q).max(look(&[q[2], q[3], q[0], q[1]]))).max().unwrap_or(0)
    });
    for found in triangles.into_iter().chain(quads) {
        worst = worst.max(found);
    }
    match worst {
        0 => Fault::None,
        1 => Fault::Far,
        _ => Fault::Turned,
    }
}

/// The edges of a four-sided face on opposite sides, for sides that are one edge each.
pub(super) fn opposite(surface: &Surface, border: &Border) -> Vec<[u32; 2]> {
    let (at, turn) = unrolled(surface, border);
    if turn.iter().any(|turn| turn.abs() > 1e-3) {
        return Vec::new();
    }
    let Some(corners) = corners(surface, border, &at) else { return Vec::new() };
    let count = at.len();
    let side = |k: usize| -> Option<u32> {
        let length = (corners[(k + 1) % 4] + count - corners[k]) % count;
        let edge = border.steps[corners[k]].0;
        (0..length).all(|i| border.steps[(corners[k] + i) % count].0 == edge).then_some(edge)
    };
    let pair = |k: usize| Some([side(k)?, side(k + 2)?]);
    [pair(0), pair(1)].into_iter().flatten().filter(|[a, b]| a != b).collect()
}
