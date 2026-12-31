// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Screw bosses: posts for a screw, with ribs and a rounded foot, one alone or two halves that meet.

use super::fill::{Fill, ON, added, filled, lean, least, removed, size, solid};
use super::foot::{Post, footed};
use super::rib::{Rib, rib};
use crate::extrude::straight;
use crate::hole::{Depth, Hole, Mouth, hole};
use crate::outline::SAME;
use crate::primitive::polygon;
use crate::turned::turned;
use crate::{Axis, Radius, Rounding, fillet, turn};
use body::measure::bounds;
use body::{Body, Shapes, pieces, topology};
use geom::Frame;
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;
use std::f64::consts::TAU;

/// A post with a hole for a screw. Lengths are in millimetres, and depths count from its upper end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boss {
    /// At the upper end.
    pub diameter: f64,
    /// How far its side leans outwards on the way down, as an angle in radians.
    pub draft: f64,
    /// The radius of the rounding between the post and the body; 0 for none.
    pub foot: f64,
    /// Ribs around the post.
    pub ribs: Option<BossRibs>,
    /// What centres the other half.
    pub step: Step,
    /// From the upper end down. Not up to a face, whose number the boss would change.
    pub hole: Option<Hole>,
    /// From the other side of the wall on which the post stands, along the same axis: where the head of the screw goes.
    pub back: Option<Hole>,
}

/// Ribs that lean against a post like the spokes of a wheel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossRibs {
    /// Evenly around; the first one along x of the place, turned by `turn` in radians.
    pub count: u32,
    /// Of each rib, in millimetres.
    pub thickness: f64,
    /// How far below the upper end of the post they begin, in millimetres.
    pub below: f64,
    /// Between the free edge of a rib and the axis, as an angle in radians below a quarter turn. The edge goes on down
    /// to the body.
    pub slope: f64,
    /// Turns all ribs around the axis.
    pub turn: f64,
}

/// The upper end of a post.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Flat.
    None,
    /// A collar stands on it, thinner than the post.
    Collar {
        /// In millimetres.
        diameter: f64,
        /// In millimetres.
        height: f64,
    },
    /// A recess for a collar.
    Recess {
        /// In millimetres, larger than the hole.
        diameter: f64,
        /// In millimetres.
        depth: f64,
    },
}

impl Boss {
    /// A straight round post and nothing else.
    pub fn new(diameter: f64) -> Boss {
        Boss { diameter, draft: 0.0, foot: 0.0, ribs: None, step: Step::None, hole: None, back: None }
    }
}

/// The two halves of a screw joint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrewBoss {
    /// On the lower body, mostly with the hole for the thread.
    pub lower: Boss,
    /// On the upper body, mostly with a `back` hole for the head.
    pub upper: Boss,
    /// Between the two posts, in millimetres, so that the screw presses the rims of the housing together; may be 0.
    pub gap: f64,
}

/// The body with a boss. `place` is the middle of the upper end with its normal out of the body; the post goes down to
/// the body from there and fills what is free below it.
///
/// The rounding at the foot of a post on a flat face runs out over the edge of an opening beside it or of the face
/// itself: the upright walls over the borders of the face cut it off. Where the post stands on anything else, or
/// something of the body stands where the rounding would be, the edge at the foot is rounded as `fillet` does it.
///
/// Refused: a post that does not stand on the body with its whole width, a hole as wide as the post or its collar, ribs
/// without the post, and whatever `hole` and `fillet` refuse.
pub fn boss(shapes: &mut Shapes, body: &Body, place: &Frame, boss: &Boss) -> Result<Body> {
    solid("boss", body)?;
    let radius = size("the diameter of a boss", boss.diameter)? / 2.0;
    let draft = lean("the draft of a boss", boss.draft)?;
    checked(boss)?;
    let low = bounds(&body.mesh, place)?.min.z - 1.0;
    if low >= 0.0 {
        return Err(Error::refused("the boss begins below the body"));
    }
    let foot = radius - low * draft.tan();
    let post = turned(shapes, place, &[polygon(&[(0.0, low), (foot, low), (radius, 0.0), (0.0, 0.0)])], None, true)?;
    let height = |p: Vec3| place.local(p).z;
    let open = |p: Vec3| (height(p) <= low + ON).then_some("with its whole width");
    let begins = |p: Vec3| height(p) >= -ON;
    let fill =
        Fill { what: "boss", whole: vec![post.clone()], given: vec![post.clone()], begins: &begins, open: &open };
    let parts = filled(shapes, body, &fill)?;
    let mut footing = None;
    if boss.foot > SAME {
        footing = footed(shapes, body, &Post { place, radius, draft }, &parts, boss.foot)?;
    }
    // Where the foot cannot be built directly, the edge at it is rounded.
    let mut whole = added(shapes, body, "boss", footing.as_ref().unwrap_or(&parts))?;
    if boss.foot > SAME && footing.is_none() {
        whole = rounded(shapes, body, &whole, &post, boss.foot)?;
    }
    if let Step::Collar { diameter, height } = boss.step {
        let edge = diameter / 2.0;
        let corners = [(0.0, 0.0), (edge, 0.0), (edge, height), (0.0, height)];
        let collar = turned(shapes, place, &[polygon(&corners)], None, true)?;
        whole = body::join(shapes, &[&whole, &collar])?;
    }
    if let Some(ribs) = &boss.ribs {
        whole = with_ribs(shapes, &whole, place, radius, draft, ribs)?;
    }
    if let Step::Recess { diameter, depth } = boss.step {
        let edge = diameter / 2.0;
        let corners = [(0.0, -depth), (edge, -depth), (edge, 0.0), (0.0, 0.0)];
        let recess = turned(shapes, place, &[polygon(&corners)], None, true)?;
        whole = removed(shapes, &whole, "recess", &[recess])?;
    }

    let count = pieces(&whole)?.len();
    // The far side of the wall, before a hole opens it
    let back = boss.back.map(|back| far_side(shapes, &whole, place, boss).map(|origin| (back, origin))).transpose()?;
    if let Some(kind) = &boss.hole {
        // A recess already took the upper end of the hole; its depth still counts from the end of the post.
        whole = drilled(shapes, &whole, Axis { origin: place.origin, direction: -place.z }, kind)?;
    }
    if let Some((kind, origin)) = &back {
        whole = drilled(shapes, &whole, Axis { origin: *origin, direction: place.z }, kind)?;
    }
    if pieces(&whole)?.len() != count {
        return Err(Error::refused("the holes of the boss cut the body apart"));
    }
    Ok(whole)
}

fn drilled(shapes: &mut Shapes, body: &Body, place: Axis, kind: &Hole) -> Result<Body> {
    let parts = topology(shapes, body)?;
    hole(shapes, body, &parts, &[place], kind)
}

/// The widest place of a hole.
fn widest(hole: &Hole) -> f64 {
    match hole.mouth {
        Mouth::Plain => hole.diameter,
        Mouth::Bore { diameter, .. } | Mouth::Sink { diameter, .. } => diameter.max(hole.diameter),
    }
}

fn checked(boss: &Boss) -> Result<()> {
    least("the foot of a boss", boss.foot)?;
    let wide = boss.hole.as_ref().map_or(0.0, widest);
    let room = match boss.step {
        Step::Collar { diameter, height } => {
            size("the height of a collar", height)?;
            size("the diameter of a collar", diameter)?
        }
        _ => boss.diameter,
    };
    if room > boss.diameter - SAME && boss.step != Step::None && !matches!(boss.step, Step::Recess { .. }) {
        return Err(Error::refused("the collar is not thinner than its boss"));
    }
    if wide > room - SAME {
        return Err(Error::refused(format!("a hole {wide} mm wide leaves nothing of a boss of {room} mm")));
    }
    if let Step::Recess { diameter, depth } = boss.step {
        size("the depth of a recess", depth)?;
        if diameter <= wide + SAME || diameter >= boss.diameter - SAME {
            return Err(Error::refused("a recess has to be wider than the hole and thinner than the boss"));
        }
    }
    if let Some(back) = &boss.back
        && back.diameter > boss.diameter - SAME
    {
        return Err(Error::refused("the hole from the other side is as wide as the boss"));
    }
    if [&boss.hole, &boss.back].iter().any(|hole| matches!(hole, Some(Hole { depth: Depth::Face(_), .. }))) {
        return Err(Error::argument(
            "a hole of a boss cannot end at a face: the boss changes the numbers of the faces",
        ));
    }
    Ok(())
}

/// Rounds the edges where the side of the post meets the old body.
fn rounded(shapes: &mut Shapes, old: &Body, whole: &Body, post: &Body, radius: f64) -> Result<Body> {
    let known: BTreeSet<u32> = old.mesh.surfaces.iter().copied().collect();
    let flat = |number: &u32| matches!(shapes.surfaces[*number as usize], geom::Surface::Plane { .. });
    let side: BTreeSet<u32> = post.mesh.surfaces.iter().copied().filter(|number| !flat(number)).collect();
    let parts = topology(shapes, whole)?;
    let is_foot = |edge: &body::Edge| {
        let [a, b] = edge.faces[..] else { return false };
        let [a, b] = [a, b].map(|face| parts.faces[face as usize].surface);
        (side.contains(&a) && known.contains(&b)) || (side.contains(&b) && known.contains(&a))
    };
    let edges: Vec<u32> = (0..).zip(&parts.edges).filter(|(_, edge)| is_foot(edge)).map(|(i, _)| i).collect();
    if edges.is_empty() {
        return Err(Error::refused("the boss has no edge at its foot that could be rounded"));
    }
    fillet(shapes, whole, &parts, &[Rounding { edges, radius: Radius::Constant(radius), smooth: false }], false)
}

fn with_ribs(
    shapes: &mut Shapes,
    body: &Body,
    place: &Frame,
    radius: f64,
    draft: f64,
    ribs: &BossRibs,
) -> Result<Body> {
    if ribs.count == 0 || ribs.count > 100 {
        return Err(Error::refused(format!("a boss with {} ribs", ribs.count)));
    }
    let half = size("the thickness of a rib", ribs.thickness)? / 2.0;
    let below = least("the begin of a rib", ribs.below)?;
    let slope = lean("the slope of a rib", ribs.slope)?;
    if slope <= draft + 1e-6 {
        return Err(Error::refused("the ribs lean less than the side of the boss"));
    }
    // The plate also has to begin inside the post at its corners.
    let wall = radius + below * draft.tan();
    if half >= wall - SAME {
        return Err(Error::refused("the ribs are as thick as the boss"));
    }
    let at = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    // The free edge leaves the round post where the sides of the rib do. It comes from further up inside of the post, so
    // that nothing of its level part shows.
    let leaves = at((wall * wall - half * half).sqrt(), -below);
    let way = at(slope.sin(), -slope.cos());
    let begin = leaves - way * (below / slope.cos()).min(leaves.x / slope.sin()) / 2.0;
    let line = [(0, straight([at(0.0, begin.y), begin])?), (1, straight([begin, leaves + way])?)];
    let axis = Axis { origin: place.origin, direction: place.z };
    let mut whole = body.clone();
    for i in 0..ribs.count {
        let way = turn(&axis, ribs.turn + TAU * f64::from(i) / f64::from(ribs.count))?.vector(place.x);
        let plane = Frame { origin: place.origin, x: way, y: place.z, z: way.cross(place.z) };
        let one =
            Rib { place: plane, line: &line, towards: at(0.0, -1.0), sides: [half; 2], depth: None, extend: true };
        whole = rib(shapes, &whole, &one)?;
    }
    Ok(whole)
}

/// Where the axis leaves the material on the other side of the wall.
fn far_side(shapes: &Shapes, body: &Body, place: &Frame, boss: &Boss) -> Result<Vec3> {
    let top = if let Step::Recess { depth, .. } = boss.step { -depth } else { 0.0 };
    let missed = || Error::refused("the axis of the boss does not come out on the other side of the body");
    let mut first: Option<(f64, u32)> = None;
    for (corners, surface) in body.mesh.triangles.iter().zip(&body.mesh.surfaces) {
        let [a, b, c] = corners.map(|i| place.local(body.mesh.points[i as usize]));
        let turn = |a: Vec3, b: Vec3| a.x * b.y - a.y * b.x;
        let shares = [turn(b, c), turn(c, a), turn(a, b)];
        let area: f64 = shares.iter().sum();
        // Downwards out of the material: the triangle is seen from below.
        if area > -1e-12 || shares.iter().any(|share| *share > 1e-9 * area.abs()) {
            continue;
        }
        let z = (shares[0] * a.z + shares[1] * b.z + shares[2] * c.z) / area;
        if z < top - SAME && first.is_none_or(|(known, _)| z > known) {
            first = Some((z, *surface));
        }
    }
    let (mut z, surface) = first.ok_or_else(missed)?;
    // From the facet onto the surface itself
    let surface = &shapes.surfaces[surface as usize];
    for _ in 0..20 {
        let p = place.point(Vec3::Z * z);
        let foot = surface.nearest(p);
        let (on, normal) = surface.point_and_normal(foot.u, foot.v);
        let Some(normal) = normal.filter(|normal| normal.dot(place.z).abs() > 1e-6) else { break };
        let step = (on - p).dot(normal) / normal.dot(place.z);
        z += step;
        if step.abs() < 1e-12 {
            break;
        }
    }
    Ok(place.point(Vec3::Z * z))
}

/// Two bodies with the bosses of one screw. `place` lies on the axis at the upper end of the lower boss, with its normal
/// towards the upper body. The upper boss ends `gap` above it.
///
/// A collar on one of them needs a recess in the other that is wide and deep enough for it; otherwise it is refused.
pub fn screw_boss(
    shapes: &mut Shapes,
    [lower, upper]: [&Body; 2],
    place: &Frame,
    joint: &ScrewBoss,
) -> Result<[Body; 2]> {
    let gap = least("the gap between two bosses", joint.gap)?;
    let fits = match (joint.lower.step, joint.upper.step) {
        (Step::Collar { diameter, height }, Step::Recess { diameter: wide, depth })
        | (Step::Recess { diameter: wide, depth }, Step::Collar { diameter, height }) => {
            wide >= diameter && depth + gap >= height - SAME
        }
        (Step::Collar { height, .. }, _) | (_, Step::Collar { height, .. }) => gap >= height,
        _ => true,
    };
    if !fits {
        return Err(Error::refused("the collar of one boss does not fit into the other"));
    }
    let above = Frame { origin: place.origin + place.z * gap, y: -place.y, z: -place.z, ..*place };
    Ok([boss(shapes, lower, place, &joint.lower)?, boss(shapes, upper, &above, &joint.upper)?])
}
