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
//! `cap` finds what these faces cut off.

mod ball;
mod band;
mod branch;
mod cap;
mod growing;
mod hollow;
mod law;
mod meeting;
mod narrow;
mod patch;
mod ring;
mod roll;
mod spread;
mod trace;
mod track;
mod turned;

use super::round::{plain, turns_inward};
use super::site::sharp;
use super::{missing, turning, unequal};
use crate::{Radius, Rounding};
use ball::{Finders, Place};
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

/// Is there an edge that needs this way?
pub(super) fn needed(shapes: &Shapes, topology: &Topology, roundings: &[Rounding]) -> bool {
    if roundings.iter().any(|rounding| matches!(rounding.radius, Radius::Along(_))) {
        return true;
    }
    let bent = |edge: &u32| {
        let Some(known) = topology.edges.get(*edge as usize) else { return false };
        let spline = |face: &u32| {
            let surface = topology.faces[*face as usize].surface;
            matches!(shapes.surfaces[surface as usize], Surface::Spline(_))
        };
        match known.curve.curve {
            Curve::Ellipse { .. } | Curve::Spline(_) => true,
            Curve::Circle { .. } => known.faces.iter().any(spline),
            Curve::Line { .. } => false,
        }
    };
    roundings.iter().flat_map(|rounding| &rounding.edges).any(bent)
}

/// The ways of the ball, or why there are none, for whoever asks for them a second time.
#[derive(Default)]
pub(crate) struct Found(Option<Result<Vec<Rolled>>>);

/// `grown` are more roundings, whose radius grows evenly on each of their edges.
pub(super) fn round(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    roundings: &[Rounding],
    grown: &[Grown],
    found: &mut Found,
) -> Result<Body> {
    let rolled = found.0.insert(rolled(shapes, topology, roundings, grown)).as_ref().map_err(Clone::clone)?;
    ball::fits(body, rolled.iter().flat_map(Rolled::balls), &[])?;
    for (rolled, number) in rolled.iter().flat_map(|rolled| [(rolled, 0), (rolled, 1)]) {
        let (balls, across) = rolled.behind(topology, number);
        ball::fits(body, balls, &across)?;
    }
    patch::patch(shapes, body, topology, rolled)
}

/// The rule for an inner edge that meets an outer one at an angle.
const ACROSS: &str = "where an inner edge meets an outer one, each rounding ends at the third face as if the other one \
                      were not there: what the inner one adds is joined, then what the outer one takes away is cut";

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
    let mut rules = Vec::new();
    if count(&left) < count(roundings) {
        rules.push("edges that are smooth already are left out of a rounding, and the others are rounded");
    }
    if !needed(shapes, topology, &left) {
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
        rules.extend(across);
        return Ok(rules);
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
    let rolled = match found.0.unwrap_or_else(|| rolled(shapes, topology, &left, &[])) {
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
        let ends = self.caps.as_ref().map(|caps| caps.each_ref().map(|cap| cap.begin));
        let near = move |place: &Place| {
            let near = |end: &Place| {
                let way = place.centre - end.centre;
                match self.ring.law.as_ref().and_then(|law| law.at(end.at)) {
                    // A ball that grows also moves away from the edge
                    Some((_, along)) => way.dot(along).abs() < place.radius && way.length() < 2.0 * place.radius,
                    None => way.length() < place.radius,
                }
            };
            ends.iter().flatten().any(near)
        };
        let last = places.len().saturating_sub(behind[1]);
        let inside = places.into_iter().take(last).skip(behind[0]);
        inside.filter(move |place| !near(place)).map(|place| (place.centre, place.radius))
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
