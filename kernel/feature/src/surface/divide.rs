// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! One face divided along curves on it.
//!
//! The borders of the face, the curves and the rims of the map are laid out on a `Chart`, and `area2d` finds the areas
//! between them. An area belongs to the face when it lies on the left of a border, or when only a curve or a seam is
//! between it and one that does. Areas that a seam parts are one piece. The borders of the pieces go back to the curves
//! in space from which they came, so nothing gets less exact on the way.

use super::chart::{Chart, Drawn, Rim, turned};
use super::parts::Part;
use area2d::{Area, enclosed};
use geom::Segment;
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

/// Ends on two sides of a seam that lie this close together are one, in millimetres.
const MEET: f64 = 1e-3;

/// Where a side of a piece comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Source {
    /// A curve of the face's borders: the border and the place in it.
    Border(usize, usize),
    /// The curve with this number.
    Cut(usize),
}

/// A side of a piece, with its curve in the direction in which the piece lies on its left.
#[derive(Clone, Debug)]
pub(super) struct Side {
    pub source: Source,
    pub segment: Segment,
}

/// A piece of the face that no curve divides further.
#[derive(Clone, Debug)]
pub(super) struct Region {
    pub part: Part,
    /// The sides along each of its borders, as in `part.borders`.
    pub sides: Vec<Vec<Side>>,
}

/// What a curve of the map is.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Own(Source),
    Rim(Rim),
}

/// A step along the border of an area: the curve of the map, and its parameters in the order of the walk.
#[derive(Clone, Copy)]
struct Step {
    curve: usize,
    from: f64,
    to: f64,
}

/// The pieces of a face between its borders and the curves. A curve that ends inside of the face divides it only as far
/// as others go on. Curves may reach beyond the face and run along its borders.
pub(super) fn divide(part: &Part, cuts: &[Segment]) -> Result<Vec<Region>> {
    let borders: Vec<&Segment> = part.borders.iter().flatten().collect();
    let extra: Vec<&Segment> = cuts.iter().collect();
    let every: Vec<&Segment> = borders.iter().chain(&extra).copied().collect();
    let surface = turned(&part.surface, &every);
    let chart = Chart::new(&surface, &borders, &extra)?;
    let mut kinds = Vec::new();
    let mut drawn: Vec<Drawn> = Vec::new();
    let sources =
        part.borders.iter().enumerate().flat_map(|(i, own)| (0..own.len()).map(move |k| Source::Border(i, k)));
    // The borders first: where a curve runs along one, the border counts
    for (source, curve) in sources.chain((0..cuts.len()).map(Source::Cut)).zip(&every) {
        for piece in chart.draw(curve)? {
            kinds.push(Kind::Own(source));
            drawn.push(piece);
        }
    }
    for (rim, flat) in chart.rims() {
        kinds.push(Kind::Rim(rim));
        drawn.push(Drawn { from: flat.start, to: flat.end, flat });
    }
    let flat: Vec<(u32, Segment)> = drawn.iter().enumerate().map(|(i, own)| (i as u32, own.flat.clone())).collect();
    let areas = enclosed(&flat)?;
    let map = Map { part, cuts, kinds, drawn, steps: areas.iter().map(steps).collect() };
    let groups = map.groups()?;
    let mut result = Vec::new();
    for group in groups {
        result.push(map.region(&group)?);
    }
    Ok(result)
}

fn steps(area: &Area) -> Vec<Vec<Step>> {
    let step = |(curve, piece): &(u32, Segment)| Step { curve: *curve as usize, from: piece.start, to: piece.end };
    area.borders.iter().map(|border| border.iter().map(step).collect()).collect()
}

struct Map<'a> {
    part: &'a Part,
    cuts: &'a [Segment],
    kinds: Vec<Kind>,
    drawn: Vec<Drawn>,
    /// The borders of each area.
    steps: Vec<Vec<Vec<Step>>>,
}

fn root(group: &mut [usize], mut i: usize) -> usize {
    while group[i] != i {
        group[i] = group[group[i]];
        i = group[i];
    }
    i
}

impl Map<'_> {
    /// The areas of each piece of the face.
    fn groups(&self) -> Result<Vec<Vec<usize>>> {
        let count = self.steps.len();
        let mut on_curve: BTreeMap<usize, Vec<(usize, Step)>> = BTreeMap::new();
        for (area, step) in
            self.steps.iter().enumerate().flat_map(|(i, own)| own.iter().flatten().map(move |s| (i, *s)))
        {
            on_curve.entry(step.curve).or_default().push((area, step));
        }
        // `piece` joins what only a seam parts, `room` also what a curve parts
        let mut piece: Vec<usize> = (0..count).collect();
        let mut room = piece.clone();
        let join = |group: &mut Vec<usize>, a: usize, b: usize| {
            let (a, b) = (root(group, a), root(group, b));
            group[a.max(b)] = a.min(b);
        };
        for (curve, own) in &on_curve {
            match self.kinds[*curve] {
                Kind::Own(Source::Cut(_)) => {
                    for (i, (a, one)) in own.iter().enumerate() {
                        for (b, other) in &own[i + 1..] {
                            if (one.to > one.from) != (other.to > other.from) && shared(one, other) > 0.0 {
                                join(&mut room, *a, *b);
                            }
                        }
                    }
                }
                Kind::Rim(Rim::Seam(axis, false)) => {
                    let other = self.kinds.iter().position(|kind| *kind == Kind::Rim(Rim::Seam(axis, true)));
                    let across = other.and_then(|other| on_curve.get(&other)).map_or(&[][..], |own| own);
                    for (a, one) in own {
                        for (b, other) in across {
                            if shared(one, other) > MEET * 0.1 {
                                join(&mut room, *a, *b);
                                join(&mut piece, *a, *b);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        // Which rooms belong to the face
        let mut inside: Vec<Option<bool>> = vec![None; count];
        for (curve, own) in &on_curve {
            let Kind::Own(Source::Border(border, at)) = self.kinds[*curve] else { continue };
            let walked = &self.part.borders[border][at];
            for (area, step) in own {
                let left = (step.to > step.from) == (walked.end > walked.start);
                let room = root(&mut room, *area);
                if inside[room].is_some_and(|known| known != left) {
                    return Err(Error::broken("a face lies on both sides of its border on the map"));
                }
                inside[room] = Some(left);
            }
        }
        let whole = self.part.borders.is_empty();
        let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for area in 0..count {
            if inside[root(&mut room, area)].unwrap_or(whole) {
                groups.entry(root(&mut piece, area)).or_default().push(area);
            }
        }
        Ok(groups.into_values().collect())
    }

    /// The piece that some areas make together.
    fn region(&self, areas: &[usize]) -> Result<Region> {
        // Rows of sides between two rims, and whole borders without one
        let mut rows: Vec<Vec<Side>> = Vec::new();
        let mut done: Vec<Vec<Side>> = Vec::new();
        let mut tip = 0;
        for border in areas.iter().flat_map(|area| &self.steps[*area]) {
            let is_rim = |step: &Step| matches!(self.kinds[step.curve], Kind::Rim(_));
            tip += border.iter().filter(|step| self.kinds[step.curve] == Kind::Rim(Rim::Tip)).count();
            let Some(first) = border.iter().position(is_rim) else {
                done.push(border.iter().filter_map(|step| self.side(step)).collect());
                continue;
            };
            let mut row = Vec::new();
            for step in border[first..].iter().chain(&border[..first]) {
                match self.side(step) {
                    Some(side) => row.push(side),
                    None if !row.is_empty() => rows.push(std::mem::take(&mut row)),
                    None => {}
                }
            }
            rows.extend((!row.is_empty()).then_some(row));
        }
        // Over the seam, or around a tip, each row goes on where another one begins
        while let Some(mut border) = rows.pop() {
            loop {
                let end = border[border.len() - 1].segment.end_point();
                let far = |side: &Side| (side.segment.start_point() - end).length();
                let next = (0..rows.len()).min_by(|a, b| far(&rows[*a][0]).total_cmp(&far(&rows[*b][0])));
                let back = far(&border[0]);
                match next.filter(|next| far(&rows[*next][0]) < back) {
                    Some(next) if far(&rows[next][0]) <= MEET => border.extend(rows.swap_remove(next)),
                    _ if back <= MEET => break,
                    _ => return Err(Error::broken("the border of a piece of a face is open")),
                }
            }
            done.push(border);
        }
        let mut sides: Vec<Vec<Side>> = done.into_iter().map(|border| self.whole(border)).collect();
        sides.retain(|border| !border.is_empty());
        let borders: Vec<Vec<Segment>> =
            sides.iter().map(|border| border.iter().map(|side| side.segment.clone()).collect()).collect();
        let point = super::parts::tip(&self.part.surface).filter(|_| tip > 0);
        let near = |p: Vec3| point.is_some_and(|tip| (p - tip).length() < 1e-5);
        let ends = borders.iter().flatten().any(|side| near(side.start_point()) || near(side.end_point()));
        let part = Part { tip: point.filter(|_| !ends), borders, ..self.part.clone() };
        Ok(Region { part, sides })
    }

    /// A step with its curve in space; none for a rim.
    fn side(&self, step: &Step) -> Option<Side> {
        let Kind::Own(source) = self.kinds[step.curve] else { return None };
        let drawn = &self.drawn[step.curve];
        let curve = match source {
            Source::Border(border, at) => &self.part.borders[border][at],
            Source::Cut(cut) => &self.cuts[cut],
        };
        let segment = Segment { curve: curve.curve.clone(), start: drawn.back(step.from), end: drawn.back(step.to) };
        Some(Side { source, segment })
    }

    /// The sides of a closed border, those that go on along the same curve put together.
    fn whole(&self, border: Vec<Side>) -> Vec<Side> {
        let mut result: Vec<Side> = Vec::new();
        for side in border {
            if let Some(last) = result.last_mut()
                && let Some(end) = goes_on(last, &side)
            {
                last.segment.end = end;
            } else {
                result.push(side);
            }
        }
        while result.len() > 1 {
            let last = result.len() - 1;
            let Some(end) = goes_on(&result[last], &result[0]) else { break };
            let start = result[last].segment.start;
            result[0].segment = Segment { start, end, ..result[0].segment.clone() };
            result.pop();
        }
        // All of a closed curve begins where it was given
        if let [side] = &mut result[..]
            && side.segment.curve.period().is_some()
            && ((side.segment.end - side.segment.start).abs() - TAU).abs() < 1e-9
        {
            let given = match side.source {
                Source::Border(border, at) => &self.part.borders[border][at],
                Source::Cut(cut) => &self.cuts[cut],
            };
            if ((given.end - given.start).abs() - TAU).abs() < 1e-9 {
                let same = (given.end > given.start) == (side.segment.end > side.segment.start);
                side.segment = if same { given.clone() } else { given.reversed() };
            }
        }
        result
    }
}

/// How far two walks along one line run beside each other, on the map.
fn shared(one: &Step, other: &Step) -> f64 {
    one.from.max(one.to).min(other.from.max(other.to)) - one.from.min(one.to).max(other.from.min(other.to))
}

/// Where the first side ends when the second one goes on along its curve.
fn goes_on(one: &Side, next: &Side) -> Option<f64> {
    let (a, b) = (&one.segment, &next.segment);
    if one.source != next.source || (a.end > a.start) != (b.end > b.start) {
        return None;
    }
    let jump = a.end - b.start;
    let small = 1e-9 * (1.0 + a.end.abs());
    let turns = a.curve.period().map_or(0.0, |period| (jump / period).round() * period);
    ((jump - turns).abs() <= small).then_some(b.end + turns)
}
