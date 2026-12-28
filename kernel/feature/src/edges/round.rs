// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings: the surface that a ball leaves behind when it rolls along an edge and touches both faces.

use super::ball::Rest;
use super::corner::{Corners, Stop};
use super::cut::{Ball, Cut, crossing, too_large};
use super::halved::halve;
use super::path::Path;
use super::seam::Found;
use super::site::{Site, sharp};
use super::step::run;
use super::wall::touch;
use super::{SAME, inward, missing, seam, unequal};
use crate::{Radius, Rounding};
use body::{Body, Shapes, Topology};
use geom::{Curve, DISTANCE, Frame, Segment, Surface};
use num::{Error, Result, Vec2};

/// How near the points across a rounding follow its arc. Around an axis the points along it use up the rest.
const ACROSS: f64 = 0.8 * DISTANCE;

/// `ball` says that a ball rolls through the corners of three roundings. `found` keeps what `chosen` needs again.
pub(crate) fn round(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    roundings: &[Rounding],
    ball: bool,
    found: &mut Found,
) -> Result<Body> {
    let roundings = plain(topology, sharp(shapes, topology, roundings)?)?;
    if seam::needed(shapes, topology, &roundings) {
        return seam::round(shapes, body, topology, &roundings, &[], found);
    }
    let mut sites = Vec::new();
    let mut radii = Vec::new();
    for rounding in roundings {
        let Radius::Constant(radius) = rounding.radius else {
            return Err(Error::broken("a changing radius on the way of the constant ones"));
        };
        if rounding.smooth {
            return Err(missing("a rounding that bends as much as its neighbours"));
        }
        for edge in &rounding.edges {
            if sites.iter().any(|site: &Site| site.edge == *edge) {
                return Err(Error::argument(format!("edge {edge} is there twice")));
            }
            sites.push(Site::new(shapes, topology, *edge)?);
            radii.push(radius);
        }
    }
    if sites.is_empty() {
        return Err(Error::argument("a rounding needs an edge"));
    }
    let mut corners = Corners::new(shapes, topology, &sites)?;
    if !corners.tips.is_empty() && !ball {
        return Err(missing("a soft corner of three roundings"));
    }
    if unequal::needed(&radii, &corners) {
        return unequal::round_in_turn(shapes, body, topology, (&sites, &radii), &corners);
    }
    let mut cuts = Vec::new();
    for (number, (site, radius)) in sites.into_iter().zip(radii).enumerate() {
        let chained = corners.joints.iter().any(|joint| joint.ends.iter().any(|end| end.0 == number));
        cuts.push(cut(shapes, topology, site, radius, chained)?);
    }
    for number in halve(shapes, topology, &cuts, &mut corners) {
        let cut = &mut cuts[number];
        cut.between = cut.ball.map_or(Ok(Vec::new()), |ball| even(ball, cut.contact))?;
    }
    let rests = corners.tips.iter().map(|ends| Rest::new(shapes, topology, &cuts, *ends));
    let mut rests = rests.collect::<Result<Vec<Rest>>>()?;
    for rest in &rests {
        for ((number, end), at) in rest.ends.into_iter().zip(rest.stops) {
            corners.stops[number][end] = Stop::At(at);
        }
    }
    if !rests.is_empty() {
        // The balls and all roundings have the same points where they meet.
        let own = cuts.iter().map(|cut| cut.between.len() + 1).fold(1, usize::max);
        let steps = rests.iter().fold(own, |steps, rest| rest.needs(steps));
        rests.iter_mut().for_each(|rest| rest.steps = steps);
        for cut in &mut cuts {
            cut.between = cut.ball.map_or(Vec::new(), |ball| divided(ball, cut.contact, steps));
        }
    }
    inward::tips(&mut cuts, &corners, &mut rests)?;
    run(shapes, body, topology, &cuts, &corners, Vec::new(), &rests)
}

/// The same roundings with their radii checked. One that has the same radius at all places does not change.
pub(super) fn plain(topology: &Topology, mut roundings: Vec<Rounding>) -> Result<Vec<Rounding>> {
    for rounding in &mut roundings {
        if let Radius::Along(places) = &rounding.radius {
            seam::check(topology, &rounding.edges, places)?;
            if places.iter().all(|(_, radius)| *radius == places[0].1) {
                rounding.radius = Radius::Constant(places[0].1);
            }
        }
        if let Radius::Constant(radius) = rounding.radius
            && !(radius > SAME && radius.is_finite())
        {
            return Err(Error::refused(format!("a rounding with a radius of {radius} mm")));
        }
    }
    Ok(roundings)
}

/// Does a rounding of this step run around a corner whose radius is smaller than its own? What cannot be made does not
/// count.
pub(super) fn turns_inward(shapes: &Shapes, topology: &Topology, roundings: &[Rounding]) -> bool {
    let mut own = shapes.clone();
    roundings.iter().any(|rounding| {
        let Radius::Constant(radius) = rounding.radius else { return false };
        rounding.edges.iter().any(|edge| {
            let known = Site::new(shapes, topology, *edge);
            known.and_then(|site| cut(&mut own, topology, site, radius, true)).is_ok_and(|cut| inward::needed(&cut))
        })
    })
}

/// The cross-section of a rounding. `chained` says that other roundings go on from its ends.
fn cut(shapes: &mut Shapes, topology: &Topology, site: Site, radius: f64, chained: bool) -> Result<Cut> {
    let bent = [0, 1].map(|side| !site.straight(shapes, topology, side));
    for side in 0..2 {
        if bent[side] && !site.wall(shapes, topology, side) {
            return Err(missing("a rounding beside a face that bends away from the edge"));
        }
        if site.almost_flat(shapes, topology, side) {
            return Err(missing("a rounding beside a cone that is almost flat"));
        }
    }
    // At an outer edge the ball lies in the material, at an inner one in the air.
    let way = if site.outer { radius } else { -radius };
    let around = matches!(site.path, Path::Circle(_));
    let (centre, mut contact) = if bent == [false; 2] {
        let mut centre = crossing(&site, [-way; 2])?;
        if around && centre.x.abs() < SAME {
            centre.x = 0.0;
        }
        (centre, site.out.map(|out| centre + out * way))
    } else {
        touch(shapes, topology, &site, way)?
    };
    let reach = contact.map(|q| (q - site.at).length());
    if around {
        for q in &mut contact {
            if q.x.abs() < SAME {
                q.x = 0.0;
            }
        }
        if centre.x < 0.0 || contact.iter().any(|q| q.x < 0.0) {
            if site.corners.is_none() {
                return Err(too_large(&site, reach));
            }
            inward::check(shapes, topology, &site, contact)?;
        }
    }
    let ball = Ball { centre, radius };
    let surface = shapes.number(surface(&site, ball)?);
    let between = if chained || around { even(ball, contact)? } else { shared(&site.path, ball, contact)? };
    Ok(Cut { site, reach, contact, between, ball: Some(ball), surface })
}

/// The cylinder, torus or sphere along which the ball rolls.
fn surface(site: &Site, ball: Ball) -> Result<Surface> {
    let Ball { centre, radius } = ball;
    Ok(match &site.path {
        Path::Line(_) => Surface::Cylinder { frame: across(&site.path, centre)?, radius },
        Path::Circle(frame) => {
            let frame = Frame { origin: frame.origin + frame.z * centre.y, ..*frame };
            if centre.x == 0.0 {
                Surface::Sphere { frame, radius }
            } else if centre.x > 0.0 {
                Surface::Torus { frame, major: centre.x, minor: radius }
            } else {
                // Beyond the axis the tube is that of a ring on this side, seen from the other half. The angle 0 lies
                // opposite to the face: OpenCascade reads a face wrongly that has it as a border and a tip.
                let (sin, cos) = ((site.ends[0] + site.ends[1]) / 2.0).sin_cos();
                let (x, y) = (frame.x * cos + frame.y * sin, frame.y * cos - frame.x * sin);
                Surface::Torus { frame: Frame { x, y, ..frame }, major: -centre.x, minor: radius }
            }
        }
    })
}

/// The frame of the cross-section of a straight edge, moved to a point in it.
fn across(path: &Path, centre: Vec2) -> Result<Frame> {
    let frame = path.frame();
    Frame::new(path.point(0.0, centre), frame.z, frame.x).ok_or_else(|| Error::broken("an edge has no direction"))
}

/// The angle of the first contact seen from the centre, and how far it is from there to the second.
pub(super) fn sweep(ball: Ball, contact: [Vec2; 2]) -> (f64, f64) {
    let [from, to] = contact.map(|q| q - ball.centre);
    (from.y.atan2(from.x), from.cross(to).atan2(from.dot(to)))
}

pub(super) fn on(ball: Ball, angle: f64) -> Vec2 {
    let (sin, cos) = angle.sin_cos();
    ball.centre + Vec2::new(cos, sin) * ball.radius
}

/// Points in equal steps, so that roundings that go on into each other have the same ones where they meet. The first
/// step is never short: next to a round face, whose facets lie a little inside of it, a short one would run above them.
fn even(ball: Ball, contact: [Vec2; 2]) -> Result<Vec<Vec2>> {
    let (_, width) = sweep(ball, contact);
    let whole =
        Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: ball.radius }, start: 0.0, end: width.abs() };
    Ok(divided(ball, contact, whole.facets(ACROSS, &[])?.len() - 1))
}

fn divided(ball: Ball, contact: [Vec2; 2], steps: usize) -> Vec<Vec2> {
    let (start, width) = sweep(ball, contact);
    (1..steps).map(|i| on(ball, start + width * i as f64 / steps as f64)).collect()
}

/// The points that every other body has on this cylinder.
fn shared(path: &Path, ball: Ball, contact: [Vec2; 2]) -> Result<Vec<Vec2>> {
    let (start, width) = sweep(ball, contact);
    let whole = Segment {
        curve: Curve::Circle { frame: across(path, ball.centre)?, radius: ball.radius },
        start,
        end: start + width,
    };
    let at = whole.facets(DISTANCE, &[])?;
    Ok(at[1..at.len() - 1].iter().map(|angle| on(ball, *angle)).collect())
}
