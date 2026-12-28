// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rails: curves on the skin of a loft, through all its sections.
//!
//! One rail moves the whole outline. Two rails move and turn it, and stretch it in the direction from one to the other.
//! Three and more also stretch it across, as closely as one stretch of the whole can follow them. What it leaves over
//! is blended between neighbouring rails: straight between corners, flat at a rail on a smooth part of the outline, so
//! that no crease appears there.
//!
//! This is an assumption, and Fusion 360 does something else. One pair of bodies is known from there, through the same
//! 53 sections with and without two rails, both rails at the narrow ends of the outline. With them the middle of the
//! wide side lay 0.0084 mm beside its true shape (root mean square), without them 0.0049 mm; here rails at the ends
//! hardly move that middle. The body was 0.26 % larger with them, and is 0.005 % larger here. An edge of the two bodies
//! was rounded with different radii before they were measured, which explains at most 0.07 % of that. No file with the
//! faces of such a loft was there to measure the rule on.

use super::along::{Pose, across, between};
use super::course::Course;
use super::curves::FOLLOW;
use super::ends::Ends;
use super::guide::Shares;
use super::matching::{Joint, Stop, Track};
use super::motion::{STRAIGHT, angle};
use super::ring::{Ring, Side};
use crate::checks::missing;
use num::{Error, Result, Vec3};
use std::sync::Arc;

pub(crate) struct Rails {
    lines: Arc<Vec<Line>>,
    /// For each strip. None for a border without own rails: it follows the stretch of another one.
    blends: Vec<Blend>,
    /// For each section, None where the loft is a point.
    stretches: Arc<Vec<Option<Stretch>>>,
    /// One stretch of the whole outline is not enough to follow all rails.
    blended: bool,
    /// The loft leads back to its first section.
    around: bool,
    /// Where rails have corners between the first and the last section, or in one between them.
    pub breaks: Vec<f64>,
}

/// A rail beside the line that the loft would have without it.
struct Line {
    course: Course,
    /// The places at which its length is known, the sections and its corners, and how it rises with v.
    marks: Vec<f64>,
    paces: Vec<Pose>,
    own: Vec<Pose>,
    /// How far the rail is from the outlines, at most `FOLLOW`.
    gaps: Vec<Pose>,
    /// The loft without rails is somewhere else.
    moves: bool,
}

/// How the points of a section follow when its rails move: as one stretch, the closest one to all rails.
struct Stretch {
    middle: Vec3,
    /// By how much a point takes more of the way of a rail when it moves in the plane of the section.
    grows: Vec<Vec3>,
    /// The points of the rails.
    points: Vec<Vec3>,
}

/// Three and more rails stretch an outline in all directions when they are spread at least this well: the square of
/// their spread across is this part of the square of their spread along.
const SPREAD: f64 = 0.01;

impl Stretch {
    /// `whole` is false when the rails are on one line, or close to it, in some section.
    fn new(ring: &Ring, points: Vec<Vec3>, whole: bool) -> Stretch {
        let count = points.len();
        let middle = points.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / count as f64;
        let grows = match points.as_slice() {
            [one, two] => {
                let way = *two - *one;
                let square = way.dot(way);
                vec![way / -square, way / square]
            }
            _ if whole => {
                let Spreads { xx, xy, yy } = Spreads::new(ring, &points);
                let size = xx * yy - xy * xy;
                let turned = |p: &Vec3| {
                    let way = *p - middle;
                    let (a, b) = (way.dot(ring.place.x), way.dot(ring.place.y));
                    (ring.place.x * (yy * a - xy * b) + ring.place.y * (xx * b - xy * a)) / size
                };
                points.iter().map(turned).collect()
            }
            _ => vec![Vec3::ZERO; count],
        };
        Stretch { middle, grows, points }
    }

    fn shares(&self, point: Vec3) -> Vec<f64> {
        let even = 1.0 / self.grows.len() as f64;
        self.grows.iter().map(|grows| even + (point - self.middle).dot(*grows)).collect()
    }
}

/// How far points are spread in the plane of a section.
struct Spreads {
    xx: f64,
    xy: f64,
    yy: f64,
}

impl Spreads {
    fn new(ring: &Ring, points: &[Vec3]) -> Spreads {
        let middle = points.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / points.len() as f64;
        let mut sum = Spreads { xx: 0.0, xy: 0.0, yy: 0.0 };
        for point in points {
            let way = *point - middle;
            let (a, b) = (way.dot(ring.place.x), way.dot(ring.place.y));
            sum = Spreads { xx: sum.xx + a * a, xy: sum.xy + a * b, yy: sum.yy + b * b };
        }
        sum
    }

    fn is_wide(&self) -> bool {
        let (middle, half) = ((self.xx + self.yy) / 2.0, (self.xx - self.yy) / 2.0);
        let root = half.hypot(self.xy);
        middle - root >= SPREAD * (middle + root)
    }
}

impl Rails {
    /// None when the loft follows the rails without help.
    pub fn new(
        track: &Track,
        courses: Vec<Course>,
        places: &[f64],
        around: bool,
        ends: Option<&Ends>,
    ) -> Result<Option<Rails>> {
        if courses.is_empty() {
            return Ok(None);
        }
        let sections = track.stops.len();
        let (marks, breaks) = marks(&courses, places)?;
        let mut lines = Vec::new();
        let mut points = vec![Vec::new(); sections];
        for (rail, course) in courses.into_iter().enumerate() {
            let pin = track.pins.iter().find(|pin| pin.rail == rail);
            let pin = pin.ok_or_else(|| Error::broken("a rail without its place on the outline"))?;
            let own: Vec<Vec3> = (0..sections)
                .map(|section| match track.strips.get(pin.strip) {
                    Some(_) => track.at(section, pin.strip, 0.0).0,
                    None => track.at(section, pin.strip - 1, 1.0).0,
                })
                .collect();
            points.iter_mut().zip(&own).for_each(|(points, own)| points.push(*own));
            let gaps = (0..places.len()).map(|i| (course.point(i) - own[i % sections], Vec3::ZERO)).collect();
            let mut paces = course.paces(&marks[rail]);
            let mut line = across(&own, places, around);
            if let Some(ends) = ends {
                let (strip, share) =
                    if pin.strip < track.strips.len() { (pin.strip, 0.0) } else { (pin.strip - 1, 1.0) };
                line = ends.pinned(track, strip, share, &own, places, line);
                begin(&course, &mut paces, &marks[rail], &line, ends.given(), rail)?;
            }
            let mut line = Line { course, marks: marks[rail].clone(), paces, own: line, gaps, moves: false };
            line.moves = places.windows(2).any(|ends| {
                (1..8).any(|n| {
                    let v = ends[0] + (ends[1] - ends[0]) * n as f64 / 8.0;
                    line.off(places, v, Side::Ahead).0.length() > FOLLOW
                })
            });
            lines.push(line);
        }
        if !lines.iter().any(|line| line.moves) {
            return Ok(None);
        }
        let rings = || track.stops.iter().map(|stop| if let Stop::Ring(ring) = stop { Some(ring) } else { None });
        let wide = lines.len() > 2
            && rings().zip(&points).all(|(ring, points)| ring.is_none_or(|ring| Spreads::new(ring, points).is_wide()));
        let blended = lines.len() > 3 || (lines.len() == 3 && !wide);
        let stretches = rings().zip(points).map(|(ring, points)| Some(Stretch::new(ring?, points, wide))).collect();
        let (lines, stretches) = (Arc::new(lines), Arc::new(stretches));
        Ok(Some(Rails { lines, blends: blends(track), stretches, blended, around, breaks }))
    }

    /// What these rails do to a border of the same sections without rails of its own: it goes along with the stretch
    /// of the whole outline.
    pub fn followed(&self) -> Rails {
        let (lines, stretches) = (self.lines.clone(), self.stretches.clone());
        Rails { lines, blends: Vec::new(), stretches, blended: false, around: self.around, breaks: self.breaks.clone() }
    }

    /// See `Guide::leaves`.
    pub fn leaves(&self, strip: usize) -> bool {
        let Some(Blend { rails, range, slopes }) = self.blends.get(strip) else { return false };
        let whole = range[0] < 1e-9 && range[1] > 1.0 - 1e-9;
        whole && *slopes == [1.0, 1.0] && rails[0] != rails[1] && rails.iter().all(|&rail| !self.lines[rail].moves)
    }

    /// See `Guide::degree`.
    pub fn degree(&self, strip: usize) -> usize {
        if self.blended && self.blends[strip].slopes != [1.0, 1.0] { 3 } else { 1 }
    }

    /// See `Guide::needs_even`.
    pub fn needs_even(&self, track: &Track, run: &[usize]) -> bool {
        let pinned = |k: usize| track.pins.iter().any(|pin| pin.strip == k);
        self.blended && run.iter().any(|&k| track.strips[k].joint == Joint::Smooth && !pinned(k))
    }

    /// The way from the loft without rails to each rail at a place v.
    pub fn ways(&self, places: &[f64], v: f64, side: Side) -> Vec<Pose> {
        self.lines.iter().map(|line| line.off(places, v, side)).collect()
    }

    /// See `Guide::shares`.
    pub fn shares(&self, strip: usize, parts: &[f64], points: &[Vec3]) -> Shares {
        let blend = self.blends.get(strip).filter(|_| self.blended).map(|blend| (blend, blend.share(parts)));
        let own = |(stretch, point): (&Option<Stretch>, &Vec3)| -> Option<Vec<f64>> {
            let stretch = stretch.as_ref()?;
            let mut shares = stretch.shares(*point);
            if let Some((blend, part)) = blend {
                for (rail, part) in blend.rails.into_iter().zip([1.0 - part, part]) {
                    let there = stretch.shares(stretch.points[rail]);
                    shares.iter_mut().zip(there).for_each(|(share, there)| *share -= part * there);
                    shares[rail] += part;
                }
            }
            Some(shares)
        };
        let known: Vec<Option<Vec<f64>>> = self.stretches.iter().zip(points).map(own).collect();
        // Where the loft is a point, its lines are as in the section beside it
        let last = known.len() - 1;
        let at = |i: usize| match (&known[i], i) {
            (Some(shares), _) => shares.clone(),
            (None, 0) => known[1].clone().unwrap_or_default(),
            (None, _) => known[last - 1].clone().unwrap_or_default(),
        };
        (0..=last).chain(self.around.then_some(0)).map(at).collect()
    }
}

/// For each rail the places at which its length is known: the sections and its corners. A corner lies on an edge
/// across the whole skin, so rails have their corners between two sections together, one by one, or none. The places
/// inside of the loft come back a second time without repeats.
pub(super) fn marks(courses: &[Course], places: &[f64]) -> Result<(Vec<Vec<f64>>, Vec<f64>)> {
    let mut result = vec![vec![places[0]]; courses.len()];
    let mut breaks = Vec::new();
    for (section, ends) in places.windows(2).enumerate() {
        let shares: Vec<Vec<f64>> = courses.iter().map(|course| course.corners(section)).collect();
        let most = shares.iter().map(Vec::len).max().unwrap_or(0);
        if shares.iter().any(|own| !own.is_empty() && own.len() != most) {
            let text =
                format!("rails with different numbers of corners between section {} and the next one", section + 1);
            return Err(missing(&text));
        }
        let full: Vec<&Vec<f64>> = shares.iter().filter(|own| !own.is_empty()).collect();
        let mean = |n: usize| full.iter().map(|own| own[n]).sum::<f64>() / full.len() as f64;
        let own: Vec<f64> = (0..most).map(|n| ends[0] + (ends[1] - ends[0]) * mean(n)).collect();
        for (marks, shares) in result.iter_mut().zip(&shares) {
            if !shares.is_empty() {
                marks.extend(&own);
            }
            marks.push(ends[1]);
        }
        breaks.extend(own);
        if section + 2 < places.len() && courses.iter().any(|course| course.is_corner(section + 1)) {
            breaks.push(ends[1]);
        }
    }
    // A loft that is one band would meet itself in the edge at its start
    if breaks.is_empty() && courses.iter().any(Course::begins_in_corner) {
        breaks.push(places[1]);
    }
    Ok((result, breaks))
}

/// Lets a rail begin and end as fast as the skin that goes on in a given direction, which has to be its own.
fn begin(
    course: &Course,
    paces: &mut [Pose],
    marks: &[f64],
    line: &[Pose],
    given: [bool; 2],
    rail: usize,
) -> Result<()> {
    let last = paces.len() - 1;
    for (end, name) in [(0, "first"), (1, "last")] {
        if !given[end] {
            continue;
        }
        let (at, beside, side) = if end == 0 { (0, 1, Side::Ahead) } else { (last, last - 1, Side::Behind) };
        let way = if end == 0 { line[0].1 } else { line[line.len() - 1].1 };
        let own = course.at(paces[at].0.x, side).1;
        let off = angle(own, way);
        if off > STRAIGHT {
            let text = format!("rail {} passes the {name} section {:.3} degrees", rail + 1, off.to_degrees());
            return Err(Error::refused(format!("{text} beside the direction that is asked for there")));
        }
        let slope = (paces[beside].0.x - paces[at].0.x) / (marks[beside] - marks[at]);
        if way.length() > 3.0 * slope {
            return Err(Error::refused(format!("rail {} is too short for the weight at the {name} section", rail + 1)));
        }
        paces[at].1.x = way.length();
    }
    Ok(())
}

impl Line {
    /// The way from the loft without rails to the rail, nothing at the sections.
    fn off(&self, places: &[f64], v: f64, side: Side) -> Pose {
        let (length, speed) = between(&self.paces, &self.marks, v);
        let (point, way) = self.course.at(length.x, side);
        let own = between(&self.own, places, v);
        let gap = between(&self.gaps, places, v);
        (point - own.0 - gap.0, way * speed.x - own.1 - gap.1)
    }
}

/// How a strip shares the ways of the rails beside it.
struct Blend {
    rails: [usize; 2],
    /// Where the strip begins and ends between them, from 0 to 1.
    range: [f64; 2],
    /// How the blend begins and ends: 1 is straight, 0 is flat.
    slopes: [f64; 2],
}

fn blends(track: &Track) -> Vec<Blend> {
    let mut starts = vec![0.0];
    for strip in &track.strips {
        starts.push(starts[starts.len() - 1] + strip.share);
    }
    let whole = starts[track.strips.len()];
    let pins = &track.pins;
    let slope = |pin: usize| match track.strips.get(pins[pin].strip) {
        Some(strip) if strip.joint != Joint::Corner => 0.0,
        _ => 1.0,
    };
    let blend = |k: usize| {
        let next = pins.partition_point(|pin| pin.strip <= k);
        let (before, behind) = if track.closed {
            ((next + pins.len() - 1) % pins.len(), next % pins.len())
        } else {
            (next.max(1) - 1, next.min(pins.len() - 1))
        };
        let from = starts[pins[before].strip];
        let ahead = |to: f64| if to < 0.0 { to + whole } else { to };
        let long = ahead(starts[pins[behind].strip] - from);
        let long = if long == 0.0 { whole } else { long };
        let begin = ahead(starts[k] - from) / long;
        let range = [begin, begin + track.strips[k].share / long];
        Blend { rails: [pins[before].rail, pins[behind].rail], range, slopes: [slope(before), slope(behind)] }
    };
    (0..track.strips.len()).map(blend).collect()
}

impl Blend {
    /// The control point of the blend for the inner knots `parts` of a control point, as parts of the strip.
    fn share(&self, parts: &[f64]) -> f64 {
        // The means of all products of one, two and three knots are those control points for t, t² and t³
        let mut sums = [1.0, 0.0, 0.0, 0.0];
        for part in parts {
            let place = self.range[0] + (self.range[1] - self.range[0]) * part;
            for k in (1..4).rev() {
                sums[k] += sums[k - 1] * place;
            }
        }
        let count = parts.len() as f64;
        let [start, end] = self.slopes;
        let mean = |k: usize, ways: f64| if ways > 0.0 { sums[k] / ways } else { 0.0 };
        start * mean(1, count)
            + (3.0 - 2.0 * start - end) * mean(2, count * (count - 1.0) / 2.0)
            + (start + end - 2.0) * mean(3, count * (count - 1.0) * (count - 2.0) / 6.0)
    }
}
