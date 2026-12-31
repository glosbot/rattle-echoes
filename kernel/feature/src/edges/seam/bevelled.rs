// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bevels along a chain of edges of any shape, beside faces of any shape.
//!
//! In place of a ball two places move along the edges, one on each face. They lie in the plane that stands square to the
//! edge, each at its distance, straight from the edge. The lines between them are the cross-sections of the band. All else
//! is as for a ball whose radius changes: both go by the length walked on the edges.

use super::super::super::BevelSize;
use super::super::missing;
use super::ball::{Place, Side};
use super::band::Band;
use super::law::Law;
use super::ring::{Ring, rings};
use super::roll::{Touch, Way};
use super::trace::{Slope, common};
use super::{Finders, Rolled, patch};
use body::{Body, Shapes, Topology};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Error, Fault, Result, Vec3};
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

/// The size of a bevel on the left and on the right of the way.
#[derive(Clone, Copy, Debug)]
pub(super) enum Size {
    /// The distances from the edge.
    Two([f64; 2]),
    /// The distance on the side with this number, and the angle there.
    Angle { side: usize, first: f64, angle: f64 },
}

impl Size {
    /// `side` is where the first distance lies.
    fn new(size: BevelSize, side: usize) -> Size {
        match size {
            BevelSize::Equal(distance) => Size::Two([distance; 2]),
            BevelSize::Two { first, second, .. } if side == 0 => Size::Two([first, second]),
            BevelSize::Two { first, second, .. } => Size::Two([second, first]),
            BevelSize::Angle { first, angle, .. } => Size::Angle { side, first, angle },
        }
    }

    /// The same size on the way back.
    pub fn turned(self) -> Size {
        match self {
            Size::Two([left, right]) => Size::Two([right, left]),
            Size::Angle { side, first, angle } => Size::Angle { side: 1 - side, first, angle },
        }
    }

    /// The larger distance, or the only one.
    fn largest(self) -> f64 {
        match self {
            Size::Two([left, right]) => left.max(right),
            Size::Angle { first, .. } => first,
        }
    }

    /// The two places at a length walked. `sign` is 1 where they lie in the air, and -1 in the material. None where a
    /// face has no such place.
    pub fn place(self, law: &Law, sides: &mut [Side; 2], length: f64, sign: f64) -> Option<Place> {
        let (edge, along) = law.at(length)?;
        let touch = self.touch(sides, (edge, along), sign)?;
        let (left, right) = (sides[0].look(touch[0])?.1, sides[1].look(touch[1])?.1);
        // On the other side of the bevel than the edge, as the centre of a ball
        let centre = touch[0] + touch[1] - edge;
        Some(Place { centre, out: [left, right], touch, radius: self.largest(), at: law.inside(length) })
    }

    /// The two places beside a place on the edge, with the way of the edge there.
    fn touch(self, sides: &mut [Side; 2], (edge, along): (Vec3, Vec3), sign: f64) -> Option<[Vec3; 2]> {
        let mut looks = [None; 2];
        for (side, look) in sides.iter_mut().zip(&mut looks) {
            *look = Some(side.look(edge)?.1);
        }
        let out = [looks[0]?, looks[1]?];
        let into = [0, 1].map(|side| {
            let way = out[side].cross(along);
            if way.dot(out[1 - side]) * sign < 0.0 { -way } else { way }
        });
        match self {
            Size::Two(reach) => {
                let [left, right] = sides;
                Some([far(left, edge, along, into[0], reach[0])?, far(right, edge, along, into[1], reach[1])?])
            }
            Size::Angle { side, first, angle } => {
                let one = far(&mut sides[side], edge, along, into[side], first)?;
                let up = out[side] * out[side].dot(into[1 - side]).signum();
                let way = up * angle.sin() - into[side] * angle.cos();
                let between = into[0].dot(into[1]).clamp(-1.0, 1.0).acos();
                if angle + between > PI - 1e-6 {
                    return None;
                }
                let guess = edge + into[1 - side] * (first * angle.sin() / (angle + between).sin());
                let across = way.cross(along);
                let other = &mut sides[1 - side];
                let other = common(guess, |p| {
                    Some([other.look(p)?, ((p - edge).dot(along), along), ((p - one).dot(across), across)])
                })?;
                Some(if side == 0 { [one, other] } else { [other, one] })
            }
        }
    }

    /// How far the end of a face is behind the place on one side, seen from the edge.
    pub fn beyond(self, law: &Law, place: &Place, side: usize, border: Vec3) -> Option<f64> {
        let (edge, _) = law.at(place.at)?;
        let far = match self {
            Size::Two(reach) => reach[side],
            Size::Angle { .. } => (place.touch[side] - edge).length(),
        };
        Some((border - edge).length() - far)
    }
}

/// The place on a face at a straight distance from the edge, in the plane square to it.
fn far(side: &mut Side, edge: Vec3, along: Vec3, into: Vec3, distance: f64) -> Option<Vec3> {
    let found = common(edge + into * distance, |p| {
        let way = p - edge;
        Some([side.look(p)?, (way.dot(along), along), (way.length() - distance, way.unit()?)])
    });
    found.filter(|p| (*p - edge).dot(into) > 0.0)
}

/// The ends of a bevel beside one place of an edge, given with the way of the edge there. The first distance lies on the
/// face with this number of the two.
pub(crate) fn beside(
    shapes: &Shapes,
    topology: &Topology,
    faces: [u32; 2],
    outer: bool,
    edge: (Vec3, Vec3),
    (size, first): (BevelSize, usize),
) -> Result<[Vec3; 2]> {
    let finders = Finders::default();
    let mut sides = faces.map(|face| Side::new(shapes, topology, &finders, Touch::Face(face), outer));
    let sign = if outer { -1.0 } else { 1.0 };
    let found = Size::new(size, first).touch(&mut sides, edge, sign);
    found.ok_or_else(|| {
        Error::refused("a bevel that does not end on a face beside its edge, because that bends back before")
    })
}

/// The way across a band: a line.
pub(super) fn across([from, to]: [Vec3; 2]) -> Result<Segment> {
    let direction = (to - from).unit().ok_or_else(|| Error::broken("a bevel has no width"))?;
    Ok(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: (to - from).length() })
}

/// The same as a spline from 0 to 1.
pub(super) fn section(touch: [Vec3; 2]) -> Spline {
    Spline { degree: 1, knots: vec![0.0, 0.0, 1.0, 1.0], points: touch.to_vec(), weights: Vec::new() }
}

/// How far a place lies outside of the bevel, on the side of the edge.
pub(super) fn gap(place: &Place, p: Vec3) -> Option<Slope> {
    let [from, to] = place.touch;
    let way = (to - from).unit()?;
    let back = (from + to) * 0.5 - place.centre;
    let out = (back - way * back.dot(way)).unit()?;
    Some(((p - from).dot(out), out))
}

/// Between flat faces, and between faces around the axis of a round edge, a bevel is flat or a part of a cone or a
/// cylinder.
pub(super) fn plain(ring: &Ring, law: &Law, places: &[Place], whole: bool) -> Option<Band> {
    /// No place lies farther than this beside such a surface, in millimetres.
    const BESIDE: f64 = 1e-9;
    let (first, last) = (places.first()?, places.last()?);
    let outwards = |place: &Place| gap(place, place.centre).map(|(_, out)| if ring.outer { out } else { -out });
    let way = last.touch[0] - first.touch[0];
    if let Some(along) = way.unit() {
        let straight = |place: &Place| {
            let moved = along * (place.touch[0] - first.touch[0]).dot(along);
            (0..2).all(|side| (first.touch[side] + moved - place.touch[side]).length() < BESIDE)
        };
        if places.iter().all(straight) {
            let lines = first.touch.map(|origin| Segment {
                curve: Curve::Line { origin, direction: along },
                start: 0.0,
                end: way.length(),
            });
            let frame = Frame::new(first.touch[0], outwards(first)?, along)?;
            return Some(Band { surface: Surface::Plane { frame }, flipped: false, lines });
        }
    }
    let axis = law.circle(places[places.len() / 2].at)?;
    let axis = Frame::new(axis.origin, axis.z, first.touch[0] - axis.origin)?;
    let of = |p: Vec3| {
        let local = axis.local(p);
        (local.x.hypot(local.y), local.z, local.y.atan2(local.x))
    };
    let known = first.touch.map(of);
    let same = |place: &Place| {
        (0..2).all(|side| {
            let (radius, height, _) = of(place.touch[side]);
            (radius - known[side].0).abs() < BESIDE && (height - known[side].1).abs() < BESIDE
        }) && {
            let ([a, b], turn) = (place.touch.map(of), |a: f64, b: f64| (a - b + PI).rem_euclid(TAU) - PI);
            (turn(a.2, b.2) * a.0.min(b.0)).abs() < BESIDE
        }
    };
    if known.iter().any(|(radius, _, _)| *radius < 1e-3) || !places.iter().all(same) {
        return None;
    }
    let forward = {
        let next = axis.local(places[1].touch[0]);
        if next.y > 0.0 { 1.0 } else { -1.0 }
    };
    let turned = if whole {
        TAU
    } else {
        let end = (of(last.touch[0]).2 * forward).rem_euclid(TAU);
        if end < 1e-9 { TAU } else { end }
    };
    let [(one, low, _), (other, high, _)] = known;
    let lines = [(one, low), (other, high)].map(|(radius, height)| Segment {
        curve: Curve::Circle {
            frame: Frame { origin: axis.origin + axis.z * height, y: axis.y * forward, z: axis.z * forward, ..axis },
            radius,
        },
        start: 0.0,
        end: turned,
    });
    let frame = Frame { origin: axis.origin + axis.z * low, ..axis };
    let surface = if (high - low).abs() < BESIDE {
        Surface::Plane { frame }
    } else if (one - other).abs() < BESIDE {
        Surface::Cylinder { frame, radius: one }
    } else {
        Surface::Cone { frame, radius: one, half_angle: ((other - one) / (high - low)).atan() }
    };
    let middle = (first.touch[0] + first.touch[1]) * 0.5;
    let foot = surface.nearest(middle);
    let flipped = surface.normal(foot.u, foot.v)?.dot(outwards(first)?) < 0.0;
    Some(Band { surface, flipped, lines })
}

impl Way<'_, '_> {
    /// Where a bevel begins: the places on both faces at one of the edges, and the way from there.
    pub fn start_flat(&self, law: &Law, size: Size) -> Result<([Touch; 2], Place, Vec3)> {
        let mut found = false;
        for part in [0.5, 0.25, 0.75, 0.125, 0.375, 0.625, 0.875] {
            for (number, faces) in self.ring.faces.iter().enumerate() {
                let (at, along) = self.ring.at(self.topology, number, part)?;
                let length = law.near(at).ok_or_else(|| Error::broken("an edge is not on its chain"))?;
                let touches = faces.map(Touch::Face);
                let mut sides = self.sides(touches);
                let Some(place) = size.place(law, &mut sides, length, self.ring.sign()) else { continue };
                found = true;
                if self.inside(faces[0], place.touch[0])? && self.inside(faces[1], place.touch[1])? {
                    return Ok((touches, place, self.onwards(&place, along)?));
                }
            }
        }
        if found {
            return Err(wide(&self.ring.edges));
        }
        if let Size::Angle { angle, .. } = size {
            return Err(Error::refused(format!(
                "a bevel at {:.3} degrees never reaches the other face",
                angle.to_degrees()
            )));
        }
        Err(Error::refused("a face beside the edge bends back before the bevel ends on it"))
    }
}

pub(super) fn wide(edges: &[(u32, bool)]) -> Error {
    let edge = edges.first().map_or(0, |(edge, _)| *edge);
    Error::refused(format!("a bevel is larger than a face beside edge {edge} and those that follow it"))
}

/// Edges that go on into each other, in their order, and their bevel.
pub(crate) struct Chain {
    pub edges: Vec<u32>,
    pub size: BevelSize,
    /// The edge and its face on which the first distance lies.
    pub first: (u32, u32),
}

/// Bevels along chains that do not meet each other.
pub(crate) fn bevel(shapes: &mut Shapes, body: &Body, topology: &Topology, chains: &[Chain]) -> Result<Body> {
    made(shapes, body, topology, chains).map_err(named)
}

fn made(shapes: &mut Shapes, body: &Body, topology: &Topology, chains: &[Chain]) -> Result<Body> {
    let rings = rings_of(shapes, topology, chains)?;
    let finders = Finders::default();
    let rolled =
        rings.into_iter().map(|ring| Rolled::new(shapes, topology, &finders, ring)).collect::<Result<Vec<_>>>()?;
    drop(finders);
    let result = patch::patch(shapes, body, topology, &rolled)?;
    crate::walls::cross::alone(&result)
        .map_err(|_| missing("a bevel that runs into another part of the body beside its edges"))?;
    Ok(result)
}

/// The chains in walking order, each with the law of its bevel.
pub(super) fn rings_of(shapes: &Shapes, topology: &Topology, chains: &[Chain]) -> Result<Vec<Ring>> {
    let (mut sizes, mut laws) = (Vec::new(), Vec::new());
    for chain in chains {
        let radius = match chain.size {
            BevelSize::Equal(distance) => distance,
            BevelSize::Two { first, second, .. } => first.max(second),
            BevelSize::Angle { first, .. } => first,
        };
        sizes.extend(chain.edges.iter().map(|edge| (*edge, radius)));
        laws.push((chain.edges.clone(), Law::even(topology, &chain.edges, radius)?));
    }
    let mut rings = rings(shapes, topology, &sizes, laws)?;
    for chain in chains {
        let is_own = |ring: &Ring| ring.edges.iter().any(|(edge, _)| chain.edges.contains(edge));
        let left = rings.iter().filter(|ring| is_own(ring)).find_map(|ring| {
            let number = ring.edges.iter().position(|(edge, _)| *edge == chain.first.0)?;
            Some(ring.faces[number][0] == chain.first.1)
        });
        let left = left.ok_or_else(|| Error::broken("an edge is not on its chain"))?;
        let size = Size::new(chain.size, usize::from(!left));
        for ring in rings.iter_mut().filter(|ring| is_own(ring)) {
            ring.law = ring.law.as_ref().map(|law| Rc::new(law.with_bevel(size)));
        }
    }
    Ok(rings)
}

/// The same error in the words of a bevel.
pub(super) fn named(error: Error) -> Error {
    if !matches!(error.fault, Fault::Missing | Fault::Refused) || error.text.contains("bevel") {
        return error;
    }
    let text = error.text.replace("a rounding", "a bevel").replace("whose radius changes", "of this size");
    Error { text: text.replace("a ball", "a bevel").replace("its ball", "it"), ..error }
}
