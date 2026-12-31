// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The order of places along the curve in which two surfaces meet.
//!
//! A point of the mesh goes to this curve on the shortest way. Where the surfaces meet at a small angle, that is up to a
//! few hundredths of a millimetre, and where the curve turns within less than that, one point can come to lie behind the
//! next. A line through them would run back and forth and cross itself.

use super::SAME;
use super::ground::Ground;
use super::settle::{FAR, FINE, settle_above};
use num::Vec3;

/// The distance of two places that are one.
const ONE: f64 = 1e-9;
/// The curve turns by at most this much from one step to the next.
const TURN: f64 = 0.2;
/// The cosine of the angle up to which directions along a curve are one from a place to the next.
const STRAIGHT: f64 = 0.9;
/// So many times the steps between two places are halved at most.
const FINEST: usize = 12;
/// No step is shorter than this.
const LEAST: f64 = 1e-7;

/// A place on the curve, and the direction in which the surfaces cross there: along the curve, or everywhere against it.
/// Zero where that is not known.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stand {
    pub place: Vec3,
    pub way: Vec3,
}

/// Above zero when the curve leads from a to b, and below when it is known the other way around. As long as it turns by
/// less than half a circle, its directions at both ends have a part along the chord.
fn along(a: &Stand, b: &Stand) -> f64 {
    (b.place - a.place).dot(a.way + b.way)
}

/// The places at these points of the mesh. Those without one of their own get one on the curve between the last place before
/// them and the first one after them: in a tight turn, the mesh can be farther from the curve than its facets tell. `None`
/// where the curve does not lead from the one to the other.
///
/// Surfaces can touch at the corner in which their edge ends, so that nothing tells its direction there and too little
/// how it comes there. Then it is followed from the nearest place that is known.
pub(super) fn filled(surfaces: &[&Ground], points: &[Vec3], found: &[Option<Stand>]) -> Option<Vec<Stand>> {
    let mut found = found.to_vec();
    turn_behind_touches(points, &mut found);
    let known = |stand: &Option<Stand>| stand.is_some_and(|stand| stand.way != Vec3::ZERO);
    let (first, last) = (found.iter().position(known)?, found.iter().rposition(known)?);
    for (end, beside) in [(0, first), (found.len() - 1, last)] {
        let near = found[beside]?;
        if beside.abs_diff(end) > 1
            && let Some(corner) = &mut found[end]
        {
            corner.way = way_into(surfaces, near, corner.place)?;
        }
    }
    let mut stands: Vec<Stand> = Vec::with_capacity(found.len());
    while stands.len() < found.len() {
        let at = stands.len();
        if let Some(stand) = found[at] {
            stands.push(stand);
            continue;
        }
        let a = *stands.last()?;
        let count = found[at..].iter().take_while(|stand| stand.is_none()).count();
        let b = (*found.get(at + count)?)?;
        let forward = along(&a, &b).signum();
        let turned = |stand: Stand| Stand { way: stand.way * forward, ..stand };
        let long: f64 = points[at - 1..=at + count].windows(2).map(|step| (step[1] - step[0]).length()).sum();
        let new = between(surfaces, [turned(a), turned(b)], count, long + 2.0 * FAR)?;
        stands.extend(new.into_iter().map(turned));
    }
    Some(stands)
}

/// Two equal bars that cross touch in two points of each curve in which they meet. Behind such a point their sides have
/// changed places, and the direction in which they cross leads the other way along the same curve. It is turned around
/// there. Otherwise the places behind it would seem to run back, and on the way to them the other curve is as near.
fn turn_behind_touches(points: &[Vec3], found: &mut [Option<Stand>]) {
    let known: Vec<(usize, Stand)> = found
        .iter()
        .enumerate()
        .filter_map(|(i, stand)| stand.filter(|stand| stand.way != Vec3::ZERO).map(|stand| (i, stand)))
        .collect();
    let steps: Vec<Option<Vec3>> = known
        .windows(2)
        .map(|ends| {
            let [(a, from), (b, to)] = [ends[0], ends[1]];
            let (step, mesh) = (to.place - from.place, points[b] - points[a]);
            // Where the points have moved by less than their distance, they are in the order of the mesh
            ((step - mesh).length() < 0.5 * mesh.length()).then_some(step)
        })
        .collect();
    // In a tight turn the directions change, too, but there the places do not go straight on
    let touch = |i: usize| {
        let (one, two) = (known[i].1.way, known[i + 1].1.way);
        let goes_on = |along: Vec3| {
            let mut beside = steps[i.saturating_sub(1)..].iter().take(if i == 0 { 2 } else { 3 });
            one.dot(along).abs() > STRAIGHT * along.length()
                && beside.all(|step| step.is_some_and(|step| step.dot(along) > 0.0))
        };
        one.dot(two) < -STRAIGHT && steps[i].is_some_and(goes_on)
    };
    let mut turned = false;
    for (i, &(at, stand)) in known.iter().enumerate().skip(1) {
        turned ^= touch(i - 1);
        if turned {
            found[at] = Some(Stand { way: -stand.way, ..stand });
        }
    }
}

/// The direction in which the curve that begins at a place comes to a corner where its surfaces touch; against it if the
/// direction of the place is.
fn way_into(surfaces: &[&Ground], from: Stand, corner: Vec3) -> Option<Vec3> {
    let forward = from.way.dot(corner - from.place).signum();
    let (mut here, mut rest) = (Stand { way: from.way * forward, ..from }, corner - from.place);
    // Half of the way at a time, as long as the surfaces cross
    loop {
        if turn(here.way, rest) > 2.0 * TURN {
            return None;
        }
        let half = rest.length() / 2.0;
        let there = settle_above(FINE, surfaces, here.place + here.way * half, half);
        let Some(there) = there.filter(|there| there.sine > FINE && half > LEAST) else { break };
        (here, rest) = (Stand { place: there.point, way: along_with(there.way, here.way) }, corner - there.point);
    }
    // A short piece of a curve turns as much before its middle as behind it
    let chord = rest.unit()?;
    (chord * (2.0 * chord.dot(here.way)) - here.way).unit().map(|way| way * forward)
}

/// A direction, or the one against it: that which leads along with another one.
fn along_with(way: Vec3, other: Vec3) -> Vec3 {
    way * way.dot(other).signum()
}

/// Gives places that run back new ones on the curve, between the last place before them and the first one after them that
/// are in order. Where the curve does not lead from the one to the other, they stay as they are.
pub(super) fn put_in_order(surfaces: &[&Ground], stands: &mut [Stand]) {
    if stands.windows(2).map(|step| along(&step[0], &step[1])).sum::<f64>() < 0.0 {
        stands.iter_mut().for_each(|stand| stand.way = -stand.way);
    }
    let last = stands.len() - 1;
    let mut at = 0;
    while at < last {
        let [a, b] = [stands[at], stands[at + 1]];
        if along(&a, &b) > 0.0 || (b.place - a.place).length() <= ONE {
            at += 1;
            continue;
        }
        let (mut from, mut to) = (at, at + 1);
        while along(&stands[from], &stands[to]) <= 0.0 && (from > 0 || to < last) {
            from = from.saturating_sub(1);
            to = (to + 1).min(last);
        }
        let old: f64 = stands[from..=to].windows(2).map(|step| (step[1].place - step[0].place).length()).sum();
        if let Some(new) = between(surfaces, [stands[from], stands[to]], to - from - 1, 2.0 * old) {
            stands[from + 1..to].copy_from_slice(&new);
        }
        at = to;
    }
}

/// The same places and more between them where a spline through them would leave the curve by more than `SAME`. `None` when
/// it does not anywhere.
pub(super) fn finer(surfaces: &[&Ground], places: &[Vec3], ways: &[Vec3]) -> Option<(Vec<Vec3>, Vec<Vec3>)> {
    let stands: Vec<Stand> = places.iter().zip(ways).map(|(&place, &way)| Stand { place, way }).collect();
    let mut off = vec![0.0f64; stands.len() - 1];
    for (i, three) in stands.windows(3).enumerate() {
        let [before, after] = skipped(three);
        off[i] = off[i].max(before);
        off[i + 1] = off[i + 1].max(after);
    }
    let mut all = vec![stands[0]];
    for (ends, off) in stands.windows(2).zip(off) {
        // That is a rough number, but it tells where a closer look is worth it
        if off > 0.1 * SAME || stands.len() == 2 {
            all.extend(close(surfaces, [ends[0], ends[1]]).into_iter().flatten());
        }
        all.push(ends[1]);
    }
    (all.len() > places.len()).then(|| all.into_iter().map(|stand| (stand.place, stand.way)).unzip())
}

/// How far the two pieces of a spline between three places are about off the curve. It comes from the piece that leaves out
/// the place in the middle: how far a piece is off grows with the fourth power of its length.
fn skipped(three: &[Stand]) -> [f64; 2] {
    let [a, b, c] = [three[0], three[1], three[2]];
    let (one, two) = ((b.place - a.place).length(), (c.place - b.place).length());
    let t = one / (one + two);
    let long = (c.place - a.place).length();
    let at = a.place
        + (c.place - a.place) * (t * t * (3.0 - 2.0 * t))
        + (a.way * (1.0 - t) - c.way * t) * (long * t * (1.0 - t));
    let off = (at - b.place).cross(b.way).length() / 16.0;
    [off * (one / two).powi(2), off * (two / one).powi(2)]
}

/// Places between two others, so close together that a spline through them stays on the curve; often none.
fn close(surfaces: &[&Ground], ends: [Stand; 2]) -> Option<Vec<Stand>> {
    // A corner may lie about `SAME` beside the curve. Half of that is left in the middle of the piece that ends there, however
    // short it is
    let beside = |end: &Stand| {
        settle_above(FINE, surfaces, end.place, 0.0)
            .map_or(0.0, |found| (found.point - end.place).length().min(2.0 * SAME))
    };
    let own = [beside(&ends[0]), beside(&ends[1])];
    let leaves = |pair: &[Stand], own: f64| {
        let long = (pair[1].place - pair[0].place).length();
        let middle = (pair[0].place + pair[1].place) * 0.5 + (pair[0].way - pair[1].way) * (long / 8.0);
        // Beside its middle a piece can be a little farther off
        settle_above(FINE, surfaces, middle, long)
            .is_none_or(|found| (found.point - middle).length() > 0.5 * (SAME + own))
    };
    if ends.iter().any(|end| end.way == Vec3::ZERO) {
        return None;
    }
    let mut widest = (ends[1].place - ends[0].place).length();
    let most = 4.0 * widest;
    for _ in 0..FINEST {
        let mut row = vec![ends[0]];
        row.extend(walk(surfaces, ends, widest, most)?);
        row.push(ends[1]);
        let last = row.len() - 2;
        let at_end = |i: usize| if i == 0 { own[0] } else { 0.0 } + if i == last { own[1] } else { 0.0 };
        if !row.windows(2).enumerate().any(|(i, pair)| leaves(pair, at_end(i))) {
            return Some(row[1..row.len() - 1].to_vec());
        }
        widest /= 2.0;
    }
    None
}

/// The angle between two directions.
pub(super) fn turn(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}

/// So many places along the curve from the one to the other, closer together where it turns. `None` when it is longer than
/// `most` or does not come there.
fn between(surfaces: &[&Ground], ends: [Stand; 2], count: usize, most: f64) -> Option<Vec<Stand>> {
    let mut widest = (ends[1].place - ends[0].place).length() / (count + 1) as f64;
    if widest < LEAST || ends.iter().any(|end| end.way == Vec3::ZERO) {
        return None;
    }
    loop {
        let steps = walk(surfaces, ends, widest, most)?;
        if steps.len() >= count {
            return Some((1..=count).map(|i| steps[i * (steps.len() + 1) / (count + 1) - 1]).collect());
        }
        widest /= 2.0;
    }
}

/// The places after each step along the curve, without the two ends.
fn walk(surfaces: &[&Ground], [start, end]: [Stand; 2], widest: f64, most: f64) -> Option<Vec<Stand>> {
    let goes_on = |a: Vec3, b: Vec3| turn(a, b) < TURN;
    let (mut here, mut step, mut walked, mut steps) = (start, widest, 0.0, Vec::new());
    loop {
        let rest = end.place - here.place;
        if rest.length() <= step && rest.dot(here.way) >= 0.0 && goes_on(here.way, end.way) {
            return Some(steps);
        }
        step = step.min(rest.length() / 2.0);
        if step < LEAST {
            return None;
        }
        let there = settle_above(FINE, surfaces, here.place + here.way * step, step).filter(|there| there.sine > FINE);
        let there = there.map(|there| Stand { place: there.point, way: along_with(there.way, here.way) });
        match there.filter(|there| goes_on(here.way, there.way) && goes_on(here.way, there.place - here.place)) {
            None => step /= 2.0,
            Some(there) => {
                walked += (there.place - here.place).length();
                if walked > most {
                    return None;
                }
                steps.push(there);
                (here, step) = (there, (2.0 * step).min(widest));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::settle::{FLAT, settle};
    use super::*;
    use geom::{Frame, Surface};

    /// A bar along z, and a thin rod along x whose highest line lies this far under the side of the bar. The two meet in a
    /// curve that turns around that line with a radius of 0.0073 mm, at an angle of 0.07 there.
    const BAR: f64 = 1.5;
    const ROD: f64 = 0.1;
    const UNDER: f64 = 0.004;

    fn bodies() -> [Surface; 2] {
        let rod = Frame::around(Vec3::new(0.0, BAR - UNDER - ROD, 0.0), Vec3::X).unwrap();
        [Surface::Cylinder { frame: Frame::WORLD, radius: BAR }, Surface::Cylinder { frame: rod, radius: ROD }]
    }

    /// The place where the line of the rod at this angle from the highest one leaves the bar.
    fn leaves(under: f64, angle: f64) -> Vec3 {
        let y = BAR - under - ROD * (1.0 - angle.cos());
        Vec3::new((BAR * BAR - y * y).sqrt(), y, ROD * angle.sin())
    }

    fn angle(p: Vec3) -> f64 {
        p.z.atan2(p.y - (BAR - UNDER - ROD))
    }

    fn rises(stands: &[Stand]) -> bool {
        stands.windows(2).all(|step| angle(step[0].place) < angle(step[1].place))
    }

    #[test]
    fn points_that_changed_places() {
        let surfaces = bodies();
        let grounds: Vec<Ground> = surfaces.iter().map(Ground::new).collect();
        let grounds: Vec<&Ground> = grounds.iter().collect();
        for turned in [1.0, -1.0] {
            // The facets are up to 0.002 mm beside the surfaces, each point by another amount
            let beside = |i: i32| 0.0004 * f64::from((7 * i).rem_euclid(11) - 5);
            let mesh = (-30..=30).map(|i| leaves(UNDER + beside(i), turned * 0.02 * f64::from(i)));
            let mut stands: Vec<Stand> = mesh
                .map(|p| settle(&grounds, p, 0.0).unwrap())
                .map(|found| Stand { place: found.point, way: found.way })
                .collect();
            let order = |stands: &[Stand]| {
                let mut stands = stands.to_vec();
                if turned < 0.0 {
                    stands.reverse();
                }
                rises(&stands)
            };
            assert!(!order(&stands), "nothing to do");
            put_in_order(&grounds, &mut stands);
            assert!(order(&stands), "{:?}", stands.iter().map(|stand| angle(stand.place)).collect::<Vec<_>>());
            for stand in &stands {
                assert!((leaves(UNDER, angle(stand.place)) - stand.place).length() < 1e-9, "{stand:?}");
            }
            // What is in order does not move
            let old = stands.clone();
            put_in_order(&grounds, &mut stands);
            assert!(stands.iter().zip(&old).all(|(new, old)| new.place == old.place));
        }
    }

    #[test]
    fn a_curve_through_points_where_its_surfaces_touch() {
        // Two equal bars that cross at an angle meet in two ellipses, and those cross where the bars touch
        for (angle, begin) in [(1.0, 0.0), (1.6, 0.05), (0.4, 0.049), (2.5, 0.04)] {
            let (one, two) = (Vec3::X, Vec3::X * f64::cos(angle) + Vec3::Y * f64::sin(angle));
            let surfaces = [one, two].map(|axis| {
                let frame = Frame::around(Vec3::ZERO, axis).unwrap();
                Surface::Cylinder { frame, radius: 1.25 }
            });
            let grounds: Vec<Ground> = surfaces.iter().map(Ground::new).collect();
            let grounds: Vec<&Ground> = grounds.iter().collect();
            let across = (one - two) * (1.25 / f64::sin(angle));
            let place = |i: i32| {
                let t = begin + 0.1 * f64::from(i);
                across * t.cos() + Vec3::Z * (1.25 * t.sin())
            };
            let mesh: Vec<Vec3> = (0..=70).map(place).collect();
            // Close to where they touch no place is known
            let found = |p: &Vec3| settle(&grounds, *p, 0.0).filter(|found| found.sine > FLAT);
            let found = mesh.iter().map(|p| found(p).map(|found| Stand { place: found.point, way: found.way }));
            let found: Vec<Option<Stand>> = found.collect();
            let known: Vec<Stand> = found.iter().flatten().copied().collect();
            assert!(known.windows(2).any(|step| step[0].way.dot(step[1].way) < 0.0), "the bars do not touch");
            let mut stands = filled(&grounds, &mesh, &found).unwrap();
            put_in_order(&grounds, &mut stands);
            assert!(stands.windows(2).all(|step| along(&step[0], &step[1]) > 0.0));
            for ((stand, point), found) in stands.iter().zip(&mesh).zip(&found) {
                let most = if found.is_some() { 1e-9 } else { 0.05 };
                assert!((stand.place - *point).length() < most, "{stand:?} instead of {point:?}");
            }
        }
    }

    #[test]
    fn a_corner_that_lies_beside_its_curve() {
        // A quarter of the circle in which a ball and a plane cross; its first place lies 0.0000012 mm beside it
        let sides = [
            Surface::Sphere { frame: Frame::WORLD, radius: 10.0 },
            Surface::Plane { frame: Frame { origin: Vec3::Z * 3.0, ..Frame::WORLD } },
        ];
        let grounds: Vec<Ground> = sides.iter().map(Ground::new).collect();
        let grounds: Vec<&Ground> = grounds.iter().collect();
        let radius = 91.0f64.sqrt();
        let stand = |angle: f64, off: Vec3| {
            let (sin, cos) = angle.sin_cos();
            (Vec3::new(radius * cos, radius * sin, 3.0) + off, Vec3::new(-sin, cos, 0.0))
        };
        let count = |off: Vec3| {
            let (places, ways): (Vec<Vec3>, Vec<Vec3>) =
                [stand(0.0, off), stand(0.5, Vec3::ZERO), stand(1.0, Vec3::ZERO)].into_iter().unzip();
            finer(&grounds, &places, &ways).expect("more places").0.len()
        };
        let right = count(Vec3::ZERO);
        let beside = count(Vec3::Z * 1.2e-6);
        assert!(right > 20 && right.abs_diff(beside) <= 4, "{right} and {beside}");
    }
}
