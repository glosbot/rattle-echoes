// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

pub(crate) mod crossing;
mod fit;
mod frames;
mod glue;
mod joined;
mod legs;
mod local;
mod meet;
mod net;
mod rail;
mod road;
mod thread;
mod ways;

pub use ways::{Fit, PathCorners, Stand, Ways};

use frames::{Frames, sharp};
use joined::{Bend, Runs};
use legs::{Leg, Motion};
use meet::Meet;
use net::{Corner, Plan};
use road::{Road, Stretch};
use thread::{Thread, threads};

use crate::checks::drawn;
use crate::checks::missing;
use crate::outline::SAME;
use crate::skin::motion::STRAIGHT;
use crate::skin::ring::{Piece, SMOOTH};
use crate::skin::{Outline, carried::carried};
use body::{Body, Shapes};
use geom::{Curve, Frame, Segment};
use num::{Error, Fault, Result, Vec3};
use sketch::Border;
use std::f64::consts::FRAC_PI_2;

/// An outline carried along a path.
#[derive(Clone, Debug, PartialEq)]
pub struct Sweep<'a> {
    /// The plane of the outline, in the coordinates of the component. The path begins in it, at any place and angle;
    /// when only its end lies there, it is walked backwards.
    pub place: Frame,
    /// The borders of one area, or open outlines when `solid` is false.
    pub borders: &'a [Border],
    /// Pieces of curves in walking order, in the coordinates of the component. Between two lines there can be a corner;
    /// the body is cut half way between their directions there.
    pub path: &'a [Segment],
    /// The outline keeps its direction in space. Otherwise it turns with the path and keeps its angle to it.
    pub keeps_direction: bool,
    /// By how much the outline turns around the path on its way, in radians: positive is clockwise for somebody who
    /// looks along the path. It turns evenly with the length.
    pub twist: f64,
    /// The size of the outline at the end of the path, compared to its start. It grows evenly with the length, away from
    /// the point of the path.
    pub scale: f64,
    /// Closes the ends with flat faces. Otherwise the result is a surface body.
    pub solid: bool,
}

/// The swept body. The module `skin` says how the outline moves. A path that leads the body through itself or makes it
/// touch itself at another place is refused, with the place (the module `crossing` says how closely), and so is one that
/// bends more tightly than the outline is wide. So are outlines that cross themselves or each other, and for a surface
/// body those that touch.
pub fn sweep(shapes: &mut Shapes, step: &Sweep) -> Result<Body> {
    sweep_by(shapes, step, &Ways::default())
}

/// The same with a say in the corners, in how the outline stands, in a taper and in the part of the path.
pub fn sweep_by(shapes: &mut Shapes, step: &Sweep, ways: &Ways) -> Result<Body> {
    if !(ways.taper.is_finite() && ways.taper.abs() < FRAC_PI_2) {
        return Err(Error::refused("a taper is an angle below a quarter turn"));
    }
    if !step.twist.is_finite() || !(step.scale.is_finite() && step.scale > SAME) {
        return Err(Error::refused("a sweep needs a twist that is a number and a scale greater than 0"));
    }
    if step.keeps_direction && step.twist != 0.0 {
        return Err(Error::refused("an outline that keeps its direction cannot turn around the path"));
    }
    if !drawn(&step.place, step.borders) {
        return Err(Error::argument("a sweep needs an outline and a plane with numbers below 1e9 mm"));
    }
    let outline = Outline::new(&step.place, step.borders, step.solid)?;
    if outline.rings.is_empty() {
        return Err(Error::refused("a sweep needs an outline"));
    }
    // An outline whose parts touch in a point makes walls that touch all along the path, and nothing is wrong with that
    let touching = step.solid && area2d::check_lines(step.borders).is_err();
    let body = built(shapes, &outline, step, ways, touching)?;
    crossing::apart(shapes, &body, touching)?;
    Ok(body)
}

fn built(shapes: &mut Shapes, outline: &Outline, step: &Sweep, ways: &Ways, touching: bool) -> Result<Body> {
    if *ways == Ways::default() {
        // The simple way, which knows neither corners beside curves nor any way to stand but the first two
        match carried(shapes, outline, step) {
            Err(error) if error.fault == Fault::Missing => {}
            result => return result,
        }
    }
    planned(shapes, outline, step, ways, touching)
}

/// The greatest distance of the outline from the origin of its plane.
fn reach(threads: &[Vec<Thread>], far: f64) -> f64 {
    let of = |thread: &Thread| {
        let lean = thread.lean.as_ref().map(|lean| lean.points.iter().map(|p| p.length()).fold(0.0, f64::max));
        thread.strand.curve.points.iter().map(|p| p.length()).fold(0.0, f64::max) + lean.unwrap_or(0.0) * far
    };
    threads.iter().flatten().map(of).fold(0.0, f64::max)
}

/// Are all rings circles around the path that stand across it?
fn is_round(outline: &Outline, road: &Road, way: Vec3) -> Result<bool> {
    let point = road.stretches[road.from.0].spot(road.from.1)?.point;
    let own = |piece: &Piece| {
        let Curve::Circle { frame, .. } = &piece.segment.curve else { return false };
        let place = &outline.place;
        (place.point(frame.origin) - point).length() <= SAME && place.vector(frame.z).cross(way).length() <= 1e-9
    };
    Ok(outline.rings.iter().all(|ring| ring.closed && ring.pieces.iter().all(own)))
}

/// The same closed path from the middle of its first line on, and the plane there. None without a line.
fn halfway(road: &Road, place: &Frame) -> Result<Option<(Vec<Segment>, Frame)>> {
    let Some(k) = road.stretches.iter().position(Stretch::is_line) else { return Ok(None) };
    let line = &road.stretches[k].piece.segment;
    let middle = (line.start + line.end) / 2.0;
    let mut path = vec![Segment { start: middle, ..line.clone() }];
    let count = road.stretches.len();
    path.extend((1..count).map(|i| road.stretches[(k + i) % count].piece.segment.clone()));
    path.push(Segment { end: middle, ..line.clone() });
    let start = road.stretches[0].spot(0.0)?;
    let centre = place.local(start.point);
    let way = road.stretches[k].spot(0.0)?.way * start.way.dot(place.z).signum();
    let side = if way.dot(place.x).abs() < 0.9 { place.x } else { place.y };
    let there = Frame::new(path[0].start_point(), way, side).ok_or_else(|| Error::broken("a line without a plane"))?;
    let origin = there.origin - there.x * centre.x - there.y * centre.y - there.z * centre.z;
    Ok(Some((path, Frame { origin, ..there })))
}

fn planned(shapes: &mut Shapes, outline: &Outline, step: &Sweep, ways: &Ways, touching: bool) -> Result<Body> {
    let road = Road::new(step.path, &step.place, [ways.behind, ways.ahead])?;
    let (stands, turns) = (road.stands(), step.twist != 0.0 || step.scale != 1.0 || ways.taper != 0.0);
    if stands > SAME && turns {
        return Err(missing("an outline that turns or grows to both sides of its plane"));
    }
    if road.closed && (step.scale != 1.0 || ways.taper != 0.0) {
        return Err(Error::refused("an outline that changes its size cannot come back to its start"));
    }
    let way = road.stretches[road.from.0].spot(road.from.1)?.way;
    if way.dot(step.place.z).abs() < STRAIGHT {
        return Err(Error::refused("the path begins in the plane of the outline and does not leave it"));
    }
    let far = ways.taper.tan() * road.length;
    let threads = threads(outline, (ways.taper != 0.0).then_some(far))?;
    let reach = reach(&threads, far.abs());
    let frames = Frames::new(&road, ways, step.keeps_direction)?;
    // Nobody sees circles around the path turn
    let round = is_round(outline, &road, way)?;
    let twist = if round { 0.0 } else { step.twist };
    let mut motion = Motion::new(&road, frames, &step.place, [twist, step.scale, ways.taper])?;
    let mut back = None;
    if road.closed && step.twist == 0.0 && motion.frames.is_carried() && ways.corners != PathCorners::Carried {
        let off = motion.off(reach)?;
        // A turn that no point of the outline notices is left alone
        if off.abs() * reach > SAME {
            back = Some(off);
        }
    }
    let count = road.stretches.len();
    // Circles need no turning back. They close best on a line, away from the corners
    let mut round = round && back.is_some();
    if let Some(off) = back {
        let corners = (0..count).any(|k| matches!(sharp(&road, k), Ok(Some((.., angle))) if angle >= STRAIGHT));
        round &= corners;
        if !round {
            motion.settled(-off);
        } else if sharp(&road, 0)?.is_some_and(|corner| corner.2 >= STRAIGHT)
            && let Some((path, place)) = halfway(&road, &step.place)?
        {
            let outline = Outline::new(&place, step.borders, step.solid)?;
            return planned(shapes, &outline, &Sweep { place, path: &path, ..*step }, ways, touching);
        }
    }
    let legs = (0..count).map(|k| motion.leg(k, reach)).collect::<Result<Vec<Leg>>>()?;
    let (mut smooth, mut bends) = (Vec::new(), Vec::new());
    for k in 0..count {
        let Some((one, two, angle)) = sharp(&road, k)? else {
            smooth.push(false);
            continue;
        };
        smooth.push(angle < SMOOTH);
        let goes_on = step.keeps_direction || ways.corners == PathCorners::Carried && motion.frames.is_carried();
        if angle < STRAIGHT || goes_on {
            continue;
        }
        if ways.corners == PathCorners::Carried {
            return Err(Error::refused("an outline that follows something has to turn in a corner of the path"));
        }
        let axis = one.cross(two).unit().ok_or_else(|| Error::broken("a corner without a plane"))?;
        let corner = road.stretches[k].spot(0.0)?;
        bends.push(Bend {
            behind: k,
            point: corner.point,
            ways: [one, two],
            axis,
            angle,
            rounded: ways.corners == PathCorners::Rounded,
        });
    }
    // Point by point, when the outline keeps its size and direction beside every corner
    let before = |k: usize| (k + count - 1) % count;
    let apart = round && sharp(&road, 0)?.is_some_and(|corner| corner.2 >= STRAIGHT);
    if !apart && bends.iter().all(|bend| legs[before(bend.behind)].rigid && legs[bend.behind].rigid) {
        let mut corners = Vec::new();
        for bend in &bends {
            let speed = |k: usize, v: f64| road.stretches[k].spot(v).map(|spot| spot.speed);
            let speeds = [speed(before(bend.behind), 1.0)?, speed(bend.behind, 0.0)?];
            let meet = Meet { corner: bend.point, ways: bend.ways, axis: bend.axis, angle: bend.angle, speeds };
            corners.push(Corner { meet, behind: bend.behind, rounded: bend.rounded });
        }
        let rings_closed = outline.rings.iter().map(|ring| ring.closed).collect();
        let (legs, smooth) = (legs.clone(), smooth.clone());
        let plan = Plan {
            threads: &threads,
            rings_closed,
            legs,
            smooth,
            corners,
            closed: road.closed,
            solid: step.solid,
            round,
        };
        match net::body(shapes, plan) {
            Ok(None) => {}
            Err(error) if error.fault == Fault::Missing => {}
            Ok(Some(body)) => return Ok(body),
            Err(error) => return Err(error),
        }
    }
    if !step.solid {
        return Err(missing(
            "a surface body with a corner in which the outline turns or grows, or that leaves its plane",
        ));
    }
    let runs = Runs {
        motion: &motion,
        threads: &threads,
        legs: &legs,
        smooth: &smooth,
        bends: &bends,
        closed: road.closed,
        reach,
    };
    joined::body(shapes, &runs, touching)
}
