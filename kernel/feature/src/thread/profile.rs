// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The line that a thread shows in a plane through its axis.

use super::size::{Shape, Side, Size, Tip};
use crate::outline::SAME;
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::FRAC_PI_2;

/// One lead of the solid inside of a thread: the bolt itself, or what a nut leaves free.
#[derive(Clone, Debug)]
pub(crate) struct Profile {
    /// From the foot of one ridge to that of the next but the starts between them. x is the distance from the axis, y
    /// the height along it; the middle of the first ridge is at the height 0.
    pub pieces: Vec<Segment>,
    /// Piece i goes on from the one before without a corner.
    pub smooth: Vec<bool>,
    /// By how much the radius grows per millimetre of height.
    pub grows: f64,
    /// How far one turn climbs.
    pub lead: f64,
    /// The largest and the smallest distance from the axis, at the height 0.
    pub radii: [f64; 2],
}

/// A corner of the sharp profile, and the radius that rounds it.
type Corner = (Vec2, f64);

impl Profile {
    /// `air` is a gap in millimetres that both flanks, the crest and the root get on this side, at right angles to
    /// them: the bolt gets thinner, the nut wider. `raised` lets the ridges of a bolt, or the grooves of a nut seen from
    /// the air in it, go on by so much beyond the tips on the side of the body: for tools.
    pub fn new(size: &Size, side: Side, shape: &Shape, air: f64, raised: f64) -> Result<Profile> {
        let refused = |text: &str| Error::refused(format!("{}: {text}", size.name));
        let numbers = [shape.major, shape.pitch, shape.minor, size.pitch, size.ridge, size.taper, air, raised];
        if numbers.iter().any(|x| !x.is_finite()) || size.pitch <= SAME || size.starts == 0 || air < 0.0 {
            return Err(refused("a size of the thread is no number, or no size"));
        }
        if !(shape.minor > SAME && shape.pitch > shape.minor && shape.major > shape.pitch) {
            return Err(refused("the diameters are not in their order"));
        }
        // Seen from its opening, a nut has the flanks of the bolt in the other order and gets narrower
        let (flanks, grows, swell) = match side {
            Side::Outside => (size.flanks, size.taper, -air),
            Side::Inside => ([size.flanks[1], size.flanks[0]], -size.taper, air),
        };
        if flanks.iter().any(|angle| !(0.0..1.4).contains(angle)) || grows.abs() > 0.5 {
            return Err(refused("the angle of a flank or of the cone is out of range"));
        }
        let half = size.ridge / 2.0;
        // Points on the two flanks at the pitch diameter, and the ways along them away from the axis
        let feet = [(-half, -1.0, flanks[0]), (half, 1.0, flanks[1])].map(|(height, up, angle)| {
            let out: f64 = shape.pitch / 2.0 + grows * height;
            (Vec2::new(out, height + up * swell / angle.cos()), Vec2::new(angle.cos(), -up * angle.sin()))
        });
        let (outer, inner) = match side {
            Side::Outside => (raised, 0.0),
            Side::Inside => (0.0, -raised),
        };
        // Along a flank to the distance from the axis that a tip has there
        let at_tip = |(foot, way): &(Vec2, Vec2), radius: f64| {
            let t = (radius + grows * foot.y - foot.x) / (way.x - grows * way.y);
            *foot + *way * t
        };
        let step = Vec2::new(grows * size.pitch, size.pitch);
        let next = (feet[0].0 + step, feet[0].1);
        // The two corners of a tip between two flanks, or the one where both flanks meet
        let tip =
            |tip: Tip, radius: f64, rounder: f64, one: &(Vec2, Vec2), two: &(Vec2, Vec2)| -> Result<Vec<Corner>> {
                if let Tip::Full(round) = tip {
                    let across = one.1.cross(two.1);
                    if across.abs() < 1e-9 {
                        return Err(refused("parallel flanks have no common arc"));
                    }
                    let t = (two.0 - one.0).cross(two.1) / across;
                    return Ok(vec![(one.0 + one.1 * t, (round + rounder).max(0.0))]);
                }
                let round = if let Tip::Eased(round) = tip { (round + rounder).max(0.0) } else { 0.0 };
                let ends = [at_tip(one, radius), at_tip(two, radius)];
                let wide = ends[1].y - ends[0].y;
                if wide < -1e-9 {
                    return Err(refused("the flanks cross before they reach the tip"));
                }
                // A sharp tip
                if wide < SAME { Ok(vec![(ends[0], round)]) } else { Ok(vec![(ends[0], round), (ends[1], round)]) }
            };
        // A gap outside of the bolt makes its crest sharper and its root rounder; for a nut it is the other way round
        let crest = tip(shape.at_major, shape.major / 2.0 + swell + outer, swell, &feet[0], &feet[1])?;
        let root = tip(shape.at_minor, shape.minor / 2.0 + swell + inner, -swell, &feet[1], &next)?;
        let mut corners: Vec<Corner> = Vec::new();
        for start in 0..size.starts {
            let by = step * f64::from(start);
            corners.extend(crest.iter().chain(&root).map(|(p, round)| (*p + by, *round)));
        }
        let lead = step * f64::from(size.starts);
        let (pieces, smooth) =
            rounded(&corners, lead).ok_or_else(|| refused("the roundings do not fit beside each other"))?;
        let level = |p: Vec3| p.x - grows * p.y;
        let ends = pieces.iter().flat_map(|piece| {
            let middle = (piece.start + piece.end) / 2.0;
            [piece.start_point(), piece.curve.point(middle), piece.end_point()].map(level)
        });
        let radii = ends.fold([0.0, f64::INFINITY], |[most, least]: [f64; 2], r| [most.max(r), least.min(r)]);
        if radii[1] <= SAME {
            return Err(refused("the thread reaches its axis"));
        }
        Ok(Profile { pieces, smooth, grows, lead: lead.y, radii })
    }
}

/// The lines between corners and the arcs in them, from the end of the last corner before `corners` on. The chain goes
/// on with the same corners moved by `lead`.
fn rounded(corners: &[Corner], lead: Vec2) -> Option<(Vec<Segment>, Vec<bool>)> {
    let count = corners.len();
    let at = |i: isize| {
        let turn = i.div_euclid(count as isize) as f64;
        let (p, round) = corners[i.rem_euclid(count as isize) as usize];
        (p + lead * turn, round)
    };
    // Where the arc of each corner begins and ends, and its middle
    let arc = |i: isize| -> Option<[Vec2; 3]> {
        let (p, round) = at(i);
        let (back, on) = ((at(i - 1).0 - p).unit()?, (at(i + 1).0 - p).unit()?);
        let half = back.cross(on).abs().atan2(back.dot(on)) / 2.0;
        if round == 0.0 || half > FRAC_PI_2 - 1e-6 {
            return Some([p; 3]);
        }
        let along = round / half.tan();
        Some([p + back * along, p + on * along, p + (back + on).unit()? * (round / half.sin())])
    };
    let space = |p: Vec2| Vec3::new(p.x, p.y, 0.0);
    let (mut pieces, mut smooth) = (Vec::new(), Vec::new());
    let mut from = arc(-1)?[1];
    let mut after_arc = at(-1).1 > 0.0;
    for i in 0..count as isize {
        let [start, end, middle] = arc(i)?;
        let way = start - from;
        let ahead = at(i).0 - at(i - 1).0;
        if way.dot(ahead) < -1e-9 * ahead.length() {
            return None;
        }
        if way.length() > SAME {
            let curve = Curve::Line { origin: space(from), direction: space(way / way.length()) };
            pieces.push(Segment { curve, start: 0.0, end: way.length() });
            smooth.push(after_arc);
            after_arc = false;
        }
        let round = (start - middle).length();
        if round > SAME {
            let (one, two) = (start - middle, end - middle);
            let angle = one.cross(two).atan2(one.dot(two));
            let up = Vec3::Z * angle.signum();
            let frame = Frame::new(space(middle), up, space(one))?;
            pieces.push(Segment { curve: Curve::Circle { frame, radius: round }, start: 0.0, end: angle.abs() });
            smooth.push(true);
            after_arc = true;
        }
        from = end;
    }
    Some((pieces, smooth))
}
