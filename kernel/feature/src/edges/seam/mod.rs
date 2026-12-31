// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings along a chain of edges of any shape, beside faces of any shape.
//!
//! The other roundings have a cross-section that stays the same along the edge, and a tool with that cross-section. Here
//! it changes from place to place. So a ball is rolled along the edges (`ball` lets it rest at one place, `roll` moves it
//! all the way around), and the arcs between the two places that it touches are the cross-sections of a spline surface
//! (`band`). That surface touches both faces, and a cut between surfaces that touch has no clean border. But the border
//! is known: it is where the ball touches. So the faces get it as their new border, and the body is put together again
//! from its faces (`patch`).
//!
//! Where a face bends more sharply than the ball, the ball touches it in two places at once, and the rounding gets a
//! crease (`hollow`).
//!
//! The radius may change along the edges (`law`). Then the ball goes by the length walked on them (`growing`).
//!
//! A chain that does not come back to where it begins (`ring`) ends at other faces. There the ball rolls on a little, and
//! `cap` finds what these faces cut off. Where three chains meet, they end at a ball that rests there (`rest`).

mod ball;
mod band;
mod bevelled;
mod branch;
mod cap;
mod growing;
mod hollow;
mod law;
mod meeting;
mod narrow;
mod patch;
mod rest;
mod ring;
mod roll;
mod spread;
mod trace;
mod track;
mod tube;
mod turned;

use super::round::{plain, turns_inward};
use super::site::sharp;
use super::wall::runs_along;
use super::{ending, missing, turning, unequal};
use crate::{Radius, Rounding};
use ball::{Finders, Place};
pub(crate) use bevelled::{Chain, beside, bevel};
use body::{Body, Shapes, Topology};
use cap::Cap;
use geom::{Curve, Surface};
pub(super) use growing::Grown;
use growing::Laws;
use law::Law;
pub(super) use law::check;
use num::{Error, Result, Vec3};
use ring::Ring;
use roll::{Stretch, Touch, Way, roll};
use std::collections::BTreeSet;
pub(crate) use tube::tubes;

/// Is there an edge that needs this way?
pub(crate) fn needed(shapes: &Shapes, topology: &Topology, roundings: &[Rounding]) -> bool {
    is_only_way(shapes, topology, roundings) || rests_on_round(shapes, topology, roundings)
}

/// Is there an edge for which `super` has no tool? In a corner beside a round face it only lacks some.
pub(super) fn is_only_way(shapes: &Shapes, topology: &Topology, roundings: &[Rounding]) -> bool {
    if roundings.iter().any(|rounding| matches!(rounding.radius, Radius::Along(_))) {
        return true;
    }
    let bent = |edge: &u32| {
        let Some(known) = topology.edges.get(*edge as usize) else { return false };
        let spline = |face: &u32| {
            let surface = topology.faces[*face as usize].surface;
            matches!(shapes.surfaces[surface as usize], Surface::Spline(_))
        };
        let of = |face: &u32| &shapes.surfaces[topology.faces[*face as usize].surface as usize];
        // A face whose cross-section is bent, as beside the rim of a ball
        let round = |face: &u32| matches!(of(face), Surface::Sphere { .. } | Surface::Torus { .. });
        // One that turns along a straight edge, as a cone beside a line to its tip
        let turns = |face: &u32, way: Vec3| !matches!(of(face), Surface::Plane { .. }) && !runs_along(of(face), way);
        match known.curve.curve {
            Curve::Ellipse { .. } | Curve::Spline(_) => true,
            Curve::Circle { .. } => known.faces.iter().any(|face| spline(face) || round(face)),
            Curve::Line { direction, .. } => known.faces.iter().any(|face| turns(face, direction)),
        }
    };
    roundings.iter().flat_map(|rounding| &rounding.edges).any(bent)
}

/// Does a ball of one radius rest in a corner of three roundings beside a round face? Few tools of `super` end there.
pub(super) fn rests_on_round(shapes: &Shapes, topology: &Topology, roundings: &[Rounding]) -> bool {
    let round = |edge: &&body::Edge| {
        let flat = |face: &u32| {
            let surface = topology.faces[*face as usize].surface;
            matches!(shapes.surfaces[surface as usize], Surface::Plane { .. })
        };
        !edge.faces.iter().all(flat)
    };
    let corners = sizes(roundings).and_then(|edges| rest::corners(shapes, topology, &edges)).unwrap_or_default();
    let mut ends = topology.edges.iter().filter(round).flat_map(|edge| edge.corners.into_iter().flatten());
    !corners.is_empty() && ends.any(|corner| corners.contains(&corner))
}

/// The ways of the ball, or why there are none, for whoever asks for them a second time.
#[derive(Default)]
pub(crate) struct Found {
    rolled: Option<Result<Vec<Rolled>>>,
    /// The rules of wide roundings that were needed on the way.
    pub wide: BTreeSet<&'static str>,
}

/// Do these roundings meet in a corner where a ball has to rest?
pub(super) fn branches(shapes: &Shapes, topology: &Topology, roundings: &[Rounding]) -> Result<bool> {
    Ok(!rest::corners(shapes, topology, &sizes(roundings)?)?.is_empty())
}

/// `grown` are more roundings, whose radius grows evenly on each of their edges.
pub(super) fn round(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    roundings: &[Rounding],
    grown: &[Grown],
    found: &mut Found,
) -> Result<Body> {
    let rolled = found.rolled.insert(rolled(shapes, topology, roundings, grown)).as_ref().map_err(Clone::clone)?;
    for (balls, across) in rolled.iter().flat_map(|rolled| rolled.parted(topology)) {
        ball::fits(body, balls.into_iter(), &across)?;
    }
    for (rolled, number) in rolled.iter().flat_map(|rolled| [(rolled, 0), (rolled, 1)]) {
        let (balls, across) = rolled.behind(topology, number);
        ball::fits(body, balls, &across)?;
    }
    patch::patch(shapes, body, topology, rolled)
}

/// The rule for an inner edge that meets an outer one at an angle.
const ACROSS: &str = "where an inner edge meets an outer one, each rounding ends at the third face as if the other one \
                      were not there: what the inner one adds is joined, then what the outer one takes away is cut";

/// Along ellipses and splines the caller has to find out whether it holds.
pub(crate) const ENDS_FLAT: &str =
    "where an edge goes on without a rounding or with another radius, the rounding ends flat, square to the edge";

/// The rules for these roundings that nobody has compared with Fusion. `found` comes from `round` with the same roundings,
/// if that was called.
pub(crate) fn chosen(
    shapes: &Shapes,
    topology: &Topology,
    roundings: &[Rounding],
    found: Found,
) -> Result<Vec<&'static str>> {
    let count = |roundings: &[Rounding]| roundings.iter().map(|rounding| rounding.edges.len()).sum::<usize>();
    let left = plain(topology, sharp(shapes, topology, roundings)?)?;
    let edges: Vec<u32> = left.iter().flat_map(|rounding| &rounding.edges).copied().collect();
    let across = turning::across(shapes, topology, &edges)?.then_some(ACROSS);
    let mut rules: Vec<&'static str> = found.wide.iter().copied().collect();
    if count(&left) < count(roundings) {
        rules.push("edges that are smooth already are left out of a rounding, and the others are rounded");
    }
    let by_tools = |mut rules: Vec<&'static str>| {
        if turns_inward(shapes, topology, &left) {
            rules.push(
                "a rounding larger than the radius of the corner around which it runs follows the corner as far as its \
                 axis, and beyond that the roundings beside it meet in a mitre",
            );
        }
        if unequal::chosen(shapes, topology, &left) {
            rules.push(
                "in a corner of three roundings with different radii the largest one is made first, and the others run \
                 around it along an arc, on which the radius grows evenly from one to the other",
            );
        }
        if left.iter().any(|rounding| rounding.smooth) {
            rules.push(
                "a rounding with the bend of its neighbours has a cross-section of degree 5 that ends where the ball \
                 touches the faces and bends most in the middle, and where three meet there is a soft corner",
            );
        }
        if ending::ends_flat(shapes, topology, &left) {
            rules.push(ENDS_FLAT);
        }
        rules.extend(across);
        Ok(rules)
    };
    // Beside a round face the tools of `super` come first
    if found.rolled.is_none() && !is_only_way(shapes, topology, &left) {
        return by_tools(rules);
    }
    if branch::crowded(shapes, topology, &sizes(&left)?)? {
        rules.push(
            "roundings that meet and leave nothing of an edge between them are refused: four records of Fusion count no \
             rounded edge there, but not whether it refused them or found no edge",
        );
        return Ok(rules);
    }
    if narrow::swallowed(shapes, topology, &sizes(&left)?)? {
        rules.push(
            "an outer edge whose rounding is wider than the face between it and an inner edge is refused together with \
             that edge: Fusion rounded neither at such a place, without saying why",
        );
        return Ok(rules);
    }
    let rolled = match found.rolled.unwrap_or_else(|| rolled(shapes, topology, &left, &[])) {
        Err(error) if error.text == hollow::CROWDED => {
            rules.push(
                "a rounding is refused where its ball leaves less than 0.75 radii between two sharp creases: Fusion made \
                 two with 1.00 and 1.13 radii there and refused four with 0.57 and less, without saying why",
            );
            return Ok(rules);
        }
        rolled => rolled?,
    };
    rules.extend(across);
    if rolled.iter().any(|rolled| rolled.ring.law.is_some()) {
        rules.push(
            "a radius that changes along the edges follows the length walked on them, and at each place the rounding is \
             the arc of a ball of that size at rest; a ball that grows while it rolls would reach a little farther out",
        );
        rules.push(
            "where the radius grows or shrinks at a joint between a line and an arc, the rounding has a very slight \
             crease there",
        );
    }
    if rolled.iter().flat_map(|rolled| &rolled.stretches).any(|stretch| stretch.creases[0].is_some()) {
        rules.push("a rounding gets a sharp crease where a face beside it bends more sharply than its ball");
    }
    let mut touches = rolled.iter().flat_map(|rolled| &rolled.stretches).flat_map(|stretch| &stretch.touches);
    if touches.any(|touch| matches!(touch, Touch::Edge(_))) {
        rules.push("a rounding that is wider than a face goes on around the edge at its end");
    }
    Ok(rules)
}

/// The way of the ball along one chain.
struct Rolled {
    ring: Ring,
    /// Each begins where the one before ends.
    stretches: Vec<Stretch>,
    /// Where the chain begins and where it ends, each seen on the way out. None for a closed chain.
    caps: Option<[Cap; 2]>,
}

impl Rolled {
    fn new<'a>(shapes: &'a Shapes, topology: &'a Topology, finders: &Finders<'a>, ring: Ring) -> Result<Rolled> {
        let way = Way { shapes, topology, finders, ring: &ring };
        if ring.closed {
            let stretches = roll(&way)?;
            return Ok(Rolled { ring, stretches, caps: None });
        }
        // From one place on the chain to both of its ends
        let (touches, place, along) = way.start()?;
        let (there, last) = way.out(touches, place, along)?;
        let back = ring.turned();
        let [left, right] = touches;
        let (back, first) = Way { ring: &back, ..way }.out([right, left], place.turned(), -along)?;
        let mut stretches: Vec<Stretch> = back.iter().rev().map(Stretch::turned).collect();
        let mut there = there.into_iter();
        if let (Some(before), Some(after)) = (stretches.last_mut(), there.next()) {
            before.places.extend(&after.places[1..]);
            before.stops[1] = after.stops[1];
        }
        stretches.extend(there);
        Ok(Rolled { ring, stretches, caps: Some([first, last]) })
    }

    /// The balls that have to fit beside the edges, each with its radius. Closer than that to an end the ball reaches
    /// into the faces across, and there it is not asked.
    fn balls(&self) -> impl Iterator<Item = (Vec3, f64)> {
        let places = self.stretches.iter().flat_map(|stretch| &stretch.places);
        let places: Vec<Place> = places.copied().collect();
        let behind = self.caps.as_ref().map_or([0; 2], |caps| caps.each_ref().map(|cap| cap.behind));
        let ends = self.caps.as_ref().map(|caps| caps.each_ref().map(|cap| cap.rest.is_none().then_some(cap.begin)));
        let near = move |place: &Place| {
            let near = |end: &Place| {
                let way = place.centre - end.centre;
                match self.ring.law.as_ref().and_then(|law| law.at(end.at)) {
                    // A ball that grows also moves away from the edge
                    Some((_, along)) => way.dot(along).abs() < place.radius && way.length() < 2.0 * place.radius,
                    None => way.length() < place.radius,
                }
            };
            ends.iter().flatten().flatten().any(near)
        };
        let last = places.len().saturating_sub(behind[1]);
        let inside = places.into_iter().take(last).skip(behind[0]);
        inside.filter(move |place| !near(place)).map(|place| (place.centre, place.radius))
    }

    /// The same balls in two parts: those that lie so far from both ends that nothing may be in their way, and those that
    /// may reach into the faces across an end, because these stand slanted to the way.
    fn parted(&self, topology: &Topology) -> [Balls; 2] {
        const SLANTED: f64 = 4.0;
        let ends = self.caps.iter().flatten().filter(|cap| cap.rest.is_none());
        let ends: Vec<Vec3> = ends.map(|cap| cap.begin.centre).collect();
        let (near, far) = self
            .balls()
            .partition(|(centre, radius)| ends.iter().any(|end| (*centre - *end).length() < SLANTED * radius));
        let across = self.caps.iter().flatten().flat_map(|cap| &cap.cuts);
        [(far, Vec::new()), (near, across.map(|(face, _)| topology.faces[*face as usize].surface).collect())]
    }

    /// The balls behind the first or the last end, and the surfaces of the faces across, into which they reach.
    fn behind(&self, topology: &Topology, end: usize) -> (impl Iterator<Item = (Vec3, f64)>, Vec<u32>) {
        let cap = self.caps.as_ref().map(|caps| &caps[end]);
        let stretch = if end == 0 { self.stretches.first() } else { self.stretches.last() };
        let places = stretch.map_or(&[][..], |stretch| &stretch.places);
        let count = cap.map_or(0, |cap| cap.behind).min(places.len());
        let places = if end == 0 { &places[..count] } else { &places[places.len() - count..] };
        let across = cap.iter().flat_map(|cap| &cap.cuts).map(|(face, _)| topology.faces[*face as usize].surface);
        (places.iter().map(|place| (place.centre, place.radius)), across.collect())
    }
}

/// Centres with their radii, and the surfaces of the faces into which these balls may reach.
type Balls = (Vec<(Vec3, f64)>, Vec<u32>);

/// The way of the ball along each chain of edges.
fn rolled(shapes: &Shapes, topology: &Topology, roundings: &[Rounding], grown: &[Grown]) -> Result<Vec<Rolled>> {
    let mut sizes = sizes(roundings)?;
    let mut laws = Laws::new();
    for rounding in roundings {
        if let Radius::Along(places) = &rounding.radius {
            laws.push((rounding.edges.clone(), Law::along(topology, &rounding.edges, places)?));
        }
    }
    for grown in grown {
        let law = Law::grown(topology, grown)?;
        sizes.extend(grown.edges.iter().map(|edge| (*edge, law.largest())));
        laws.push((grown.edges.clone(), law));
    }
    let rings = ring::rings(shapes, topology, &sizes, laws)?;
    let finders = Finders::default();
    rings.into_iter().map(|ring| Rolled::new(shapes, topology, &finders, ring)).collect()
}

/// Each edge with its radius, or with the largest one where it changes.
fn sizes(roundings: &[Rounding]) -> Result<Vec<(u32, f64)>> {
    let mut edges = Vec::new();
    for rounding in roundings {
        let radius = match &rounding.radius {
            Radius::Constant(radius) => *radius,
            Radius::Along(places) => places.iter().map(|(_, radius)| *radius).fold(0.0, f64::max),
            Radius::Chord(_) => return Err(Error::broken("a chord that has no radius yet")),
        };
        if rounding.smooth {
            return Err(missing("a rounding that bends as much as its neighbours"));
        }
        for edge in &rounding.edges {
            if edges.iter().any(|(other, _)| other == edge) {
                return Err(Error::argument(format!("edge {edge} is there twice")));
            }
            edges.push((*edge, radius));
        }
    }
    Ok(edges)
}
