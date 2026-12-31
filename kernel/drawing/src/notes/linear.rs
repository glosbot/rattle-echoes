// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Dimensions along a straight line: single ones, chains, from a base, from an origin and half ones at a symmetry axis.

use super::arrow::{angle_of, extension, head, is_long, left, reading, unit};
use super::block::{Block, words};
use super::{Head, Label, Style, TINY, places};
use crate::ink::{Ink, Pen};
use num::{Error, Result, Vec2};

/// Which way a linear dimension measures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Direction {
    /// Along x.
    Horizontal,
    /// Along y.
    Vertical,
    /// At this angle in radians from the x axis.
    Angle(f64),
    /// From the first point to the second one.
    Aligned,
}

fn way(direction: Direction, from: Vec2, to: Vec2) -> Result<Vec2> {
    match direction {
        Direction::Horizontal => Ok(Vec2::new(1.0, 0.0)),
        Direction::Vertical => Ok(Vec2::new(0.0, 1.0)),
        Direction::Angle(a) if a.is_finite() => Ok(unit(a)),
        Direction::Angle(_) => Err(Error::argument("the direction of a dimension is a number")),
        Direction::Aligned => {
            (to - from).unit().ok_or_else(|| Error::argument("an aligned dimension needs two different points"))
        }
    }
}

/// The place on the line through `through` in the way `u` that lies beside `point`.
fn foot(point: Vec2, through: Vec2, u: Vec2) -> Vec2 {
    through + u * (point - through).dot(u)
}

/// The dimension line between two feet with its ends and words. Words and ends go outside when there is no room;
/// outside words go to the side of `toward`, else to the end of the reading way.
pub(super) fn dimension_line(
    one: Vec2,
    two: Vec2,
    block: &Block,
    heads: [Head; 2],
    toward: Option<Vec2>,
    style: &Style,
) -> Result<Ink> {
    let Some(mut along) = (two - one).unit() else {
        return Err(Error::argument("a dimension of no length"));
    };
    let (mut a, mut b, mut heads) = (one, two, heads);
    let angle = reading(angle_of(along));
    let r = unit(angle);
    if r.dot(along) < 0.0 {
        (a, b) = (b, a);
        heads.swap(0, 1);
        along = r;
    }
    let length = (b - a).length();
    let arrow = style.arrow;
    let styles = heads.map(|head| Style { head, ..*style });
    let long = [is_long(&styles[0]), is_long(&styles[1])];
    let inside = length >= 2.0 * arrow + 1.0 || long == [false, false];
    let slack = if style.head == Head::Oblique { arrow } else { 1.0 };
    let fits = length >= block.width + slack;

    let mut ink = Ink::default();
    let (mut low, mut high) = (0.0, length);
    let mut outer = [0.0f64; 2];
    for (k, (end, sign)) in [(a, -1.0), (b, 1.0)].into_iter().enumerate() {
        let points = if inside || !long[k] { along * sign } else { along * -sign };
        ink.add(head(end, points, &styles[k]));
        if !inside && long[k] {
            outer[k] = 2.0 * arrow;
        }
    }
    low -= outer[0];
    high += outer[1];
    let centre = if fits {
        length / 2.0
    } else {
        let before = toward.is_some_and(|t| t.dot(along) < 0.0);
        let k = usize::from(!before);
        let start = if inside || !long[k] { (arrow / 2.0).max(1.0) } else { arrow + 0.5 };
        if before {
            low = low.min(-start - block.width);
            -start - block.width / 2.0
        } else {
            high = high.max(length + start + block.width);
            length + start + block.width / 2.0
        }
    };
    ink.line(a + along * low, a + along * high, Pen::Thin);
    let base = a + along * centre + left(along) * (style.text_gap - block.bottom);
    ink.add(block.centred(base, angle)?);
    Ok(ink)
}

/// The distance of two points in one direction, on a dimension line through `through`, with extension lines.
pub fn linear(from: Vec2, to: Vec2, direction: Direction, through: Vec2, label: &Label, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[from, to, through])?;
    let u = way(direction, from, to)?;
    let length = (to - from).dot(u).abs();
    if length < TINY {
        return Err(Error::argument("the two points of a dimension have no distance in its direction"));
    }
    let block = words("", length / style.scale, "", label, style)?;
    let feet = [foot(from, through, u), foot(to, through, u)];
    let mut ink = extension(from, feet[0], style);
    ink.add(extension(to, feet[1], style));
    ink.add(dimension_line(feet[0], feet[1], &block, [style.head; 2], None, style)?);
    Ok(ink)
}

/// The points sorted along `u`; two that lie beside each other are an argument.
fn sorted(points: &[Vec2], u: Vec2) -> Result<Vec<Vec2>> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.dot(u).total_cmp(&b.dot(u)));
    if sorted.windows(2).any(|two| (two[1] - two[0]).dot(u) < TINY) {
        return Err(Error::argument("two points of a chain have no distance in its direction"));
    }
    Ok(sorted)
}

/// Dimensions from each point to the next one, all on one line through `through`. Where there is no room for arrows,
/// the ends between two dimensions are dots, and words that do not fit stand one line higher with a short leader.
pub fn chain(points: &[Vec2], direction: Direction, through: Vec2, label: &Label, style: &Style) -> Result<Ink> {
    style.check()?;
    places(points)?;
    places(&[through])?;
    if points.len() < 2 {
        return Err(Error::argument("a chain needs two points"));
    }
    let u = way(direction, points[0], points[1])?;
    let angle = reading(angle_of(u));
    let r = unit(angle);
    let points = sorted(points, r)?;
    let feet: Vec<Vec2> = points.iter().map(|&p| foot(p, through, r)).collect();
    let mut ink = Ink::default();
    for (point, foot) in points.iter().zip(&feet) {
        ink.add(extension(*point, *foot, style));
    }
    let count = feet.len() - 1;
    // Where the words that were raised end, for each level
    let mut taken: Vec<f64> = Vec::new();
    for i in 0..count {
        let (a, b) = (feet[i], feet[i + 1]);
        let length = (b - a).length();
        let block = words("", length / style.scale, "", label, style)?;
        let short = length < 2.0 * style.arrow + 1.0 && is_long(style);
        let heads = [(i > 0, style.head), (i + 1 < count, style.head)]
            .map(|(shared, head)| if short && shared { Head::Dot } else { head });
        let fits = length >= block.width + 1.0;
        let outermost = i == 0 || i + 1 == count;
        if fits || (count == 1) {
            ink.add(dimension_line(a, b, &block, heads, None, style)?);
            continue;
        }
        // The line without words, with its ends
        for (k, (end, sign, other)) in [(a, -1.0, i == 0), (b, 1.0, i + 1 == count)].into_iter().enumerate() {
            let at_end = Style { head: heads[k], ..*style };
            let outside = short && other && is_long(&at_end);
            ink.add(head(end, r * if outside { -sign } else { sign }, &at_end));
            if outside {
                ink.line(end, end + r * (sign * 2.0 * style.arrow), Pen::Thin);
            }
        }
        ink.line(a, b, Pen::Thin);
        let middle = (a + b) / 2.0;
        let at = (middle - feet[0]).dot(r);
        let start = at - block.width / 2.0;
        let level = taken.iter().position(|&end| end + 1.0 < start).unwrap_or(taken.len());
        if level == taken.len() {
            taken.push(0.0);
        }
        taken[level] = at + block.width / 2.0;
        // The outermost words leave their end free of the neighbours' arrows just as the others
        let rise = style.text_gap + (style.height + 2.0) * (level as f64 + 1.0) + if outermost { 0.5 } else { 0.0 };
        let base = middle + left(r) * (rise - block.bottom);
        ink.line(middle, middle + left(r) * (rise - 0.5), Pen::Thin);
        ink.add(block.centred(base, angle)?);
    }
    Ok(ink)
}

/// Dimensions from one base point to each of the others, one line above the other, the shortest nearest to the part:
/// the first line runs through `through`, each next one [`Style::spacing`] farther from the base point.
pub fn baseline(
    base: Vec2,
    points: &[Vec2],
    direction: Direction,
    through: Vec2,
    label: &Label,
    style: &Style,
) -> Result<Ink> {
    style.check()?;
    places(points)?;
    places(&[base, through])?;
    let Some(&first) = points.first() else {
        return Err(Error::argument("a baseline dimension needs a point beside its base"));
    };
    let u = way(direction, base, first)?;
    let mut ordered: Vec<(f64, Vec2)> = points.iter().map(|&p| ((p - base).dot(u), p)).collect();
    ordered.sort_by(|a, b| a.0.abs().total_cmp(&b.0.abs()).then(a.0.total_cmp(&b.0)));
    if ordered.iter().any(|p| p.0.abs() < TINY) || ordered.windows(2).any(|two| (two[1].0 - two[0].0).abs() < TINY) {
        return Err(Error::argument("two points of a baseline dimension have no distance in its direction"));
    }
    let side = if (through - base).dot(left(u)) < 0.0 { -1.0 } else { 1.0 };
    let normal = left(u) * side;
    let mut ink = Ink::default();
    let mut top = through;
    for (i, &(along, point)) in ordered.iter().enumerate() {
        top = through + normal * (style.spacing * i as f64);
        let ends = [foot(base, top, u), foot(point, top, u)];
        let block = words("", along.abs() / style.scale, "", label, style)?;
        ink.add(extension(point, ends[1], style));
        ink.add(dimension_line(ends[0], ends[1], &block, [style.head; 2], Some(u * along), style)?);
    }
    ink.add(extension(base, foot(base, top, u), style));
    Ok(ink)
}

/// Running dimensions (ISO 129-1): a small circle at the origin, one dimension line with an arrow at each point, and at
/// the end of each extension line the distance from the origin, negative against the direction. Words that would touch
/// are moved along with a kink in their extension line.
pub fn ordinate(origin: Vec2, points: &[Vec2], direction: Direction, through: Vec2, style: &Style) -> Result<Ink> {
    style.check()?;
    places(points)?;
    places(&[origin, through])?;
    let Some(&first) = points.first() else {
        return Err(Error::argument("ordinate dimensions need a point beside their origin"));
    };
    let u = way(direction, origin, first)?;
    let angle = reading(angle_of(u));
    let u = unit(angle);
    let zero = foot(origin, through, u);
    let mut found: Vec<(f64, Vec2)> = points.iter().map(|&p| ((p - origin).dot(u), p)).collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    if found.iter().any(|p| p.0.abs() < TINY) || found.windows(2).any(|two| two[1].0 - two[0].0 < TINY) {
        return Err(Error::argument("two points of an ordinate dimension lie at the same distance"));
    }
    // The words stand beyond the dimension line, on the side away from the part
    let outward = if (zero - origin).dot(left(u)) < -TINY { -left(u) } else { left(u) };
    let mut all: Vec<(f64, Vec2)> = found.clone();
    all.push((0.0, origin));
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let apart = style.height * 1.3;
    let mut shown: Vec<f64> = Vec::with_capacity(all.len());
    for &(along, _) in &all {
        shown.push(shown.last().map_or(along, |&last| along.max(last + apart)));
    }
    let mut ink = Ink::default();
    let radius = style.arrow / 3.0;
    ink.circle(zero, radius, Pen::Thin);
    for (ends, sign) in [(found.first(), -1.0), (found.last(), 1.0)] {
        if let Some(&(along, _)) = ends.filter(|e| e.0 * sign > 0.0) {
            ink.line(zero + u * (sign * radius), zero + u * along, Pen::Thin);
        }
    }
    let text_angle = reading(angle_of(outward));
    for (i, (&(along, point), &shown)) in all.iter().zip(&shown).enumerate() {
        let at = zero + u * along;
        ink.add(extension(point, at, style));
        if along != 0.0 {
            // An arrow that would reach over its neighbour towards the origin is a dot
            let towards = if along > 0.0 { i.checked_sub(1) } else { Some(i + 1) };
            let near = towards.and_then(|j| all.get(j)).is_some_and(|n| (along - n.0).abs() < style.arrow + 0.5);
            let kind = if near && is_long(style) { Head::Dot } else { style.head };
            ink.add(head(at, u * along.signum(), &Style { head: kind, ..*style }));
        }
        let mut end = at + outward * style.overshoot;
        if (shown - along).abs() > TINY {
            let jog = at + outward * (style.overshoot + style.arrow) + u * (shown - along);
            ink.line(end, jog, Pen::Thin);
            end = jog;
        }
        let block = words("", along / style.scale, "", &Label::default(), style)?;
        let middle = end + outward * (style.text_gap + block.width / 2.0);
        // Words stand with their middle height on the line of the extension line
        let up = left(unit(text_angle));
        let base = middle - up * (style.height / 2.0);
        ink.add(block.centred(base, text_angle)?);
    }
    Ok(ink)
}

/// The size across a symmetry axis of a part of which one half is drawn: from a point to a little past the axis, with
/// one arrow, and as number twice the distance of the point from the axis.
pub fn symmetrical(point: Vec2, axis: [Vec2; 2], through: Vec2, label: &Label, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[point, axis[0], axis[1], through])?;
    let along = (axis[1] - axis[0]).unit().ok_or_else(|| Error::argument("an axis needs two different points"))?;
    let across = left(along);
    let distance = (point - axis[0]).dot(across);
    if distance.abs() < TINY {
        return Err(Error::argument("the point of a half dimension lies beside the axis"));
    }
    // From the point to the axis
    let u = across * -distance.signum();
    let distance = distance.abs();
    let block = words("", 2.0 * distance / style.scale, "", label, style)?;
    let end = foot(point, through, u);
    let past = end + u * (distance + style.arrow.max(3.0));
    let inside = distance >= style.arrow + 1.0 || !is_long(style);
    let mut ink = extension(point, end, style);
    ink.add(head(end, if inside { -u } else { u }, style));
    let angle = reading(angle_of(u));
    let fits = distance >= block.width + 1.0;
    let (mut start, centre) = if fits {
        (end, end + u * (distance / 2.0))
    } else {
        let off = style.arrow + 0.5;
        (end - u * (off + block.width), end - u * (off + block.width / 2.0))
    };
    if !inside && fits {
        start = end - u * (2.0 * style.arrow);
    }
    ink.line(start, past, Pen::Thin);
    let base = centre + left(unit(angle)) * (style.text_gap - block.bottom);
    ink.add(block.centred(base, angle)?);
    Ok(ink)
}
