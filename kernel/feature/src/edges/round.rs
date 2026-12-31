// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings: the surface that a ball leaves behind when it rolls along an edge and touches both faces.

use super::ball::Rest;
use super::corner::{Corners, End, Stop};
use super::cut::{Ball, Cut, crossing, too_large};
use super::ending;
use super::halved::halve;
use super::path::Path;
use super::resting::{Dome, ruled};
use super::seam::Found;
use super::site::{Site, sharp};
use super::smooth::Profile;
use super::soft::Soft;
use super::step::run;
use super::touching::settled;
use super::wall::touch;
use super::{SAME, inward, missing, seam, soft, unequal, wide};
use crate::{Radius, Rounding, Setback};
use body::{Body, Shapes, Topology};
use geom::{Curve, DISTANCE, Frame, Segment, Surface};
use num::{Error, Fault, Result, Vec2};

/// How near the points across a rounding follow its arc. Around an axis the points along it use up the rest.
const ACROSS: f64 = 0.8 * DISTANCE;

/// What becomes of a corner in which three or more roundings meet.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Tip<'a> {
    /// The ball rolls through it.
    Ball,
    /// A patch that is tangent to everything around it, with the distances that the caller chose.
    Soft(&'a [Setback]),
}

/// `tip` says what becomes of corners of three and more roundings. `found` keeps what `chosen` needs again.
pub(crate) fn round(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    roundings: &[Rounding],
    tip: Tip,
    found: &mut Found,
) -> Result<Body> {
    let roundings = plain(topology, sharp(shapes, topology, roundings)?)?;
    if seam::is_only_way(shapes, topology, &roundings) {
        if matches!(tip, Tip::Soft(_)) && seam::branches(shapes, topology, &roundings)? {
            return Err(missing("a soft corner of three roundings"));
        }
        return seam::round(shapes, body, topology, &roundings, &[], found);
    }
    if matches!(tip, Tip::Soft(_)) || !seam::rests_on_round(shapes, topology, &roundings) {
        return by_tools(shapes, body, topology, roundings, tip, found);
    }
    // In a corner beside a round face the tools here give exact faces, but some of them are missing
    let (mut own, mut tried) = (shapes.clone(), Found::default());
    let made = by_tools(&mut own, body, topology, roundings.clone(), tip, &mut tried);
    let Err(error) = made.as_ref() else {
        (*shapes, *found) = (own, tried);
        return made;
    };
    match seam::round(shapes, body, topology, &roundings, &[], found) {
        Err(other) if other.fault == Fault::Missing => {
            *found = tried;
            Err(error.clone())
        }
        made => made,
    }
}

/// Roundings whose tools are cut off or put on. Each is a prism along its edge, and the corners get their own.
fn by_tools(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    roundings: Vec<Rounding>,
    tip: Tip,
    found: &mut Found,
) -> Result<Body> {
    let again = roundings.clone();
    let mut sites = Vec::new();
    let mut radii = Vec::new();
    let mut smooth = Vec::new();
    for rounding in roundings {
        let Radius::Constant(radius) = rounding.radius else {
            return Err(Error::broken("a changing radius on the way of the constant ones"));
        };
        for edge in &rounding.edges {
            if sites.iter().any(|site: &Site| site.edge == *edge) {
                return Err(Error::argument(format!("edge {edge} is there twice")));
            }
            sites.push(Site::new(shapes, topology, *edge)?);
            radii.push(radius);
            smooth.push(rounding.smooth);
        }
    }
    if sites.is_empty() {
        return Err(Error::argument("a rounding needs an edge"));
    }
    let sizes = radii.into_iter().zip(smooth).collect();
    let (sites, sizes) = wide::bridged(shapes, topology, sites, sizes);
    let (radii, smooth): (Vec<f64>, Vec<bool>) = sizes.iter().copied().unzip();
    if let Some(body) = covered(shapes, body, topology, (&sites, &sizes), tip, found)? {
        return Ok(body);
    }
    let mut corners = Corners::new(shapes, topology, &sites)?;
    if let Some((body, topology)) = settled(shapes, body, topology, &sites, &corners) {
        return round(shapes, &body, &topology, &again, tip, found);
    }
    if matches!(tip, Tip::Ball) && !smooth.contains(&true) && unequal::needed(&radii, &corners) {
        return unequal::round_in_turn(shapes, body, topology, (&sites, &radii), &corners);
    }
    corners.halve_bends(shapes, topology, &sites, &sizes);
    let mut cuts = Vec::new();
    for (number, (site, radius)) in sites.into_iter().zip(radii).enumerate() {
        let chained = corners.joints.iter().any(|joint| joint.ends.iter().any(|end| end.0 == number));
        cuts.push(cut(shapes, topology, site, (radius, smooth[number]), chained)?);
    }
    for number in halve(shapes, topology, &cuts, &mut corners) {
        let cut = &mut cuts[number];
        if let (Some(ball), None) = (cut.ball, cut.smooth) {
            cut.between = even(ball, cut.contact)?;
        }
    }
    ending::steps(shapes, &cuts, &mut corners)?;
    let mut rests = Vec::new();
    let mut crowns = std::mem::take(&mut corners.crowns);
    let setbacks = if let Tip::Soft(setbacks) = tip { setbacks } else { &[] };
    // No ball fits into a corner of roundings that have the bend of their neighbours.
    let soft = |ends: &[End]| matches!(tip, Tip::Soft(_)) || ends.iter().any(|(number, _)| smooth[*number]);
    let tips: Vec<Vec<End>> = corners.tips.iter().map(|ends| ends.to_vec()).chain(crowns.drain(..)).collect();
    for ends in tips.iter().filter(|ends| soft(ends)) {
        corners.softs.push(Soft::new(shapes, topology, &cuts, ends, setbacks)?);
    }
    soft::checked(&cuts, &corners.softs, setbacks)?;
    for ends in tips.iter().filter(|ends| !soft(ends)) {
        let Ok(three) = <[End; 3]>::try_from(ends.as_slice()) else {
            crowns.push(ends.clone());
            continue;
        };
        match Rest::new(shapes, topology, &cuts, three) {
            Err(error) if error.fault == Fault::Missing => crowns.push(ends.clone()),
            rest => rests.push(rest?),
        }
    }
    let domes = crowns.iter().map(|ends| Dome::new(shapes, topology, &cuts, ends));
    corners.domes = domes.collect::<Result<Vec<Dome>>>()?;
    for rest in &rests {
        for ((number, end), at) in rest.ends.into_iter().zip(rest.stops) {
            corners.stops[number][end] = Stop::At(at);
        }
    }
    for dome in &corners.domes {
        for ((number, end), at) in dome.ends.iter().zip(&dome.stops) {
            corners.stops[*number][*end] = Stop::At(*at);
        }
    }
    for soft in &corners.softs {
        for ((number, end), at) in soft.ends.iter().zip(&soft.stops) {
            corners.stops[*number][*end] = Stop::At(*at);
        }
    }
    if !rests.is_empty() || !corners.domes.is_empty() || !corners.softs.is_empty() {
        // The balls and all roundings have the same points where they meet.
        let own = cuts.iter().map(|cut| cut.between.len() + 1).fold(1, usize::max);
        let steps = rests.iter().fold(own, |steps, rest| rest.needs(steps));
        let steps = corners.domes.iter().fold(steps, |steps, dome| dome.needs(shapes, topology, steps));
        let steps = corners.softs.iter().fold(steps, |steps, soft| soft.needs(steps));
        rests.iter_mut().for_each(|rest| rest.steps = steps);
        for cut in &mut cuts {
            cut.between = cut.divided(steps);
        }
    }
    inward::tips(&mut cuts, &corners, &mut rests)?;
    let mut places = ending::places(shapes, topology, &cuts, &corners);
    places.extend(corners.domes.iter().flat_map(Dome::touches));
    let ruled = ruled(shapes, body, topology, &places)?;
    let (body, topology) = ruled.as_ref().map_or((body, topology), |(body, topology)| (body, topology));
    let (result, spared) = run(shapes, body, topology, &cuts, &corners, Vec::new(), &rests)?;
    if spared {
        found.wide.insert(wide::SPARED);
    }
    Ok(result)
}

/// The step on the body without the faces that its balls cover as a whole. Each time one more face is gone, so this comes
/// to an end. `None` if there is no such face, or if something of it would be left, and for soft corners with distances of
/// their own: these name edges of the body as it is.
fn covered(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    step: (&[Site], &[(f64, bool)]),
    tip: Tip,
    found: &mut Found,
) -> Result<Option<Body>> {
    if matches!(tip, Tip::Soft(setbacks) if !setbacks.is_empty()) {
        return Ok(None);
    }
    let mut table = shapes.clone();
    let Some(healed) = wide::covered(&mut table, body, topology, step)? else { return Ok(None) };
    let mut own = Found::default();
    let Ok(result) = round(&mut table, &healed.body, &healed.topology, &healed.roundings, tip, &mut own) else {
        return Ok(None);
    };
    if !healed.gone(&table, &result)? {
        return Ok(None);
    }
    *shapes = table;
    found.wide.extend(own.wide);
    found.wide.insert(wide::COVERED);
    Ok(Some(result))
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
            known
                .and_then(|site| cut(&mut own, topology, site, (radius, false), true))
                .is_ok_and(|cut| inward::needed(&cut))
        })
    })
}

/// The cross-section of a rounding. `smooth` gives it the bend of its neighbours. `chained` says that other roundings go on from its ends.
fn cut(
    shapes: &mut Shapes,
    topology: &Topology,
    site: Site,
    (radius, smooth): (f64, bool),
    chained: bool,
) -> Result<Cut> {
    let bent = [0, 1].map(|side| !site.straight(shapes, topology, side));
    for side in 0..2 {
        if bent[side] && !site.wall(shapes, topology, side) {
            return Err(missing("a rounding beside a face that bends away from the edge"));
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
    if smooth {
        let profile = Profile::new(shapes, topology, &site, ball, contact)?;
        let surface = shapes.number(profile.surface(topology, &site)?);
        let between = profile.divided(profile.steps());
        return Ok(Cut { site, reach, contact, between, ball: Some(ball), smooth: Some(profile), surface });
    }
    let surface = shapes.number(surface(&site, ball)?);
    let between = if chained || around { even(ball, contact)? } else { shared(&site.path, ball, contact)? };
    Ok(Cut { site, reach, contact, between, ball: Some(ball), smooth: None, surface })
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

pub(super) fn divided(ball: Ball, contact: [Vec2; 2], steps: usize) -> Vec<Vec2> {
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
