// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The curves of an outline as a sweep carries them, and with a taper how they are offset.

use crate::checks::missing;
use crate::outline::SAME;
use crate::skin::Outline;
use crate::skin::carried::{Strand, along, strands};
use area2d::check_area;
use geom::{Curve, Segment, Spline};
use num::{Error, Result, Vec3};
use sketch::Border;

pub(super) struct Thread {
    pub strand: Strand,
    /// Where the control points of its curve go for each millimetre by which the outline is offset outwards.
    pub lean: Option<Spline>,
}

/// A point of the outline in its plane.
#[derive(Clone, Copy, Debug)]
pub(super) struct Dot {
    pub at: Vec3,
    pub lean: Vec3,
}

impl AsRef<Strand> for Thread {
    fn as_ref(&self) -> &Strand {
        &self.strand
    }
}

impl AsRef<Strand> for Strand {
    fn as_ref(&self) -> &Strand {
        self
    }
}

impl Thread {
    pub fn dot(&self, share: f64) -> Dot {
        let at = along(&self.strand.segment, &self.strand.curve, share);
        let lean = match (&self.lean, &self.strand.segment.curve) {
            (None, _) => Vec3::ZERO,
            // Away from the centre or towards it
            (Some(lean), Curve::Circle { frame, radius }) => {
                let out = lean.points[0].dot(self.strand.curve.points[0] - frame.origin);
                (at - frame.origin) * (out.signum() / radius)
            }
            (Some(lean), _) => lean.point(share),
        };
        Dot { at, lean }
    }
}

/// The threads of each ring. `far` is by how much the outline is offset in the end, None without a taper.
pub(super) fn threads(outline: &Outline, far: Option<f64>) -> Result<Vec<Vec<Thread>>> {
    let rings: Vec<Vec<Strand>> = outline.rings.iter().map(strands).collect();
    let Some(far) = far else {
        let plain = |ring: Vec<Strand>| ring.into_iter().map(|strand| Thread { strand, lean: None }).collect();
        return Ok(rings.into_iter().map(plain).collect());
    };
    let mut result = Vec::new();
    let mut ends: Vec<Border> = Vec::new();
    for (number, (ring, own)) in rings.into_iter().zip(&outline.rings).enumerate() {
        if !own.closed {
            return Err(missing("a taper of an open outline that is swept"));
        }
        // The outside lies to the right of a border that runs counter-clockwise, and of a hole that runs the other way
        let right = (area(&ring) > 0.0) == (number == 0);
        let leans = leans(&ring, if right { 1.0 } else { -1.0 })?;
        ends.push(grown(&ring, &leans, far)?);
        result.push(ring.into_iter().zip(leans).map(|(strand, lean)| Thread { strand, lean: Some(lean) }).collect());
    }
    check_area(&ends)
        .map_err(|_| missing("a taper with which sides of the outline meet before the end of the path"))?;
    Ok(result)
}

/// The border that threads make when a taper has offset them by so many millimetres.
pub(super) fn border(ring: &[Thread], by: f64) -> Result<Border> {
    let segment = |thread: &Thread| thread.strand.segment.clone();
    let leans: Option<Vec<Spline>> = ring.iter().map(|thread| thread.lean.clone()).collect();
    match leans {
        Some(leans) => grown(ring, &leans, by),
        None => Ok(ring.iter().map(segment).enumerate().map(|(i, segment)| (i as u32, segment)).collect()),
    }
}

/// Is an outline as good as ever when a taper has offset it by so many millimetres?
pub(super) fn is_good(ring: &[Thread], by: f64) -> bool {
    ring.iter().all(|thread| thread.lean.is_none()) || border(ring, by).is_ok_and(|ring| check_area(&[ring]).is_ok())
}

fn area(ring: &[Strand]) -> f64 {
    let count = 64;
    let points: Vec<Vec3> = ring
        .iter()
        .flat_map(|strand| (0..count).map(|i| along(&strand.segment, &strand.curve, i as f64 / count as f64)))
        .collect();
    (0..points.len()).map(|i| points[i].cross(points[(i + 1) % points.len()]).z / 2.0).sum()
}

fn way(strand: &Strand, end: bool) -> Vec3 {
    let Segment { curve, start, end: last } = &strand.segment;
    let way = curve.tangent(if end { *last } else { *start }).unwrap_or(Vec3::ZERO);
    if last < start { -way } else { way }
}

fn leans(ring: &[Strand], side: f64) -> Result<Vec<Spline>> {
    let out = |way: Vec3| Vec3::new(way.y, -way.x, 0.0) * side;
    let count = ring.len();
    let corner = |i: usize| {
        let (one, two) = (out(way(&ring[(i + count - 1) % count], true)), out(way(&ring[i % count], false)));
        (one + two) / (1.0 + one.dot(two)).max(1e-6)
    };
    let mut result = Vec::new();
    for (i, strand) in ring.iter().enumerate() {
        let points = match &strand.segment.curve {
            Curve::Line { .. } => vec![corner(i), corner(i + 1)],
            Curve::Circle { frame, radius } => {
                let ends = [(corner(i), out(way(strand, false))), (corner(i + 1), out(way(strand, true)))];
                if ends.iter().any(|(corner, own)| (*corner - *own).length() > 1e-6) {
                    return Err(missing("a taper of a swept outline with an arc in a sharp corner"));
                }
                let from = strand.segment.start_point() - frame.origin;
                let sign = ends[0].1.dot(from).signum();
                strand.curve.points.iter().map(|p| (*p - frame.origin) * (sign / radius)).collect()
            }
            _ => return Err(missing("a taper of a swept outline with ellipses or splines")),
        };
        result.push(Spline { points, ..strand.curve.clone() });
    }
    Ok(result)
}

/// The border as large as it is in the end.
fn grown<S: AsRef<Strand>>(ring: &[S], leans: &[Spline], by: f64) -> Result<Border> {
    let gone = || missing("a taper with which a side of the outline vanishes before the end of the path");
    let mut border = Vec::new();
    for (i, (strand, lean)) in ring.iter().zip(leans).enumerate() {
        let strand = strand.as_ref();
        let Segment { curve, start, end } = &strand.segment;
        let segment = match curve {
            Curve::Circle { frame, radius } => {
                let out = lean.points[0].dot(strand.curve.points[0] - frame.origin).signum();
                let radius = radius + by * out;
                if radius <= SAME {
                    return Err(gone());
                }
                Segment { curve: Curve::Circle { frame: *frame, radius }, start: *start, end: *end }
            }
            _ => {
                let [a, b] = [0, 1].map(|i| strand.curve.points[i] + lean.points[i] * by);
                let direction = (b - a).unit().filter(|way| way.dot(self::way(strand, false)) > 0.0);
                let direction = direction.filter(|_| (b - a).length() > SAME).ok_or_else(gone)?;
                Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
            }
        };
        border.push((i as u32, segment));
    }
    if border.is_empty() { Err(Error::broken("an outline without curves")) } else { Ok(border) }
}
