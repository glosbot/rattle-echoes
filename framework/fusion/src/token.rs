// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The tokens of faces and edges. Other things keep one token as long as they live; see `design::Thing::token`. Faces and
//! edges get new numbers with every change of their body, so their tokens name the version of the body too. Two parts of
//! a body have one token when they are the same part, which is what designs compare.
//!
//! The token of an edge also says where the edge runs. By that it is found again after its body was changed elsewhere.

use crate::collection::pick;
use crate::{BRepEdge, BRepFace, Base, Design, Item, Object, Result};
use body::Edge;
use design::{BodyId, OccurrenceId, Thing};
use geom::Segment;
use num::Vec3;

/// How far, in millimetres, an edge may lie beside the place that a token names. Where faces are bent, an edge is a
/// spline through places on both, and a change of its body lays that spline anew.
const BESIDE: f64 = 1e-3;

/// The smallest cosine between the direction of an edge and the one that a token names.
const ALONG: f64 = 0.999;

impl BRepFace {
    /// A text that finds the same thing again later in this design.
    pub fn entity_token(&self) -> Result<String> {
        self.token_of_part()
    }
}

impl BRepEdge {
    /// A text that finds the same thing again later in this design.
    pub fn entity_token(&self) -> Result<String> {
        self.token_of_part()
    }
}

impl Base {
    /// `edge-000003.2.17/occurrence-000001/at=1,2,3,0,0,1`: the body, its version, the number of the edge, the
    /// occurrences through which it is seen, and for an edge some of its points, each with the direction there. Refused
    /// when the body has changed since the part was asked for.
    fn token_of_part(&self) -> Result<String> {
        let (id, version, topology) = self.shape()?;
        let (word, number, places) = match *self.item() {
            Item::Face(_, _, number) => ("face", number, Vec::new()),
            Item::Edge(_, _, number) => ("edge", number, places(&pick(&topology.edges, number as usize)?.curve)),
            _ => return Err(self.strange()),
        };
        let seen: String = self.through().iter().map(|&way| format!("/{}", Thing::Occurrence(way).token())).collect();
        let places: String = places.iter().map(Place::text).collect();
        Ok(self.app()?.token_here(format!("{word}-{:06}.{version}.{number}{seen}{places}", id.0 + 1)))
    }
}

/// A point of an edge, in the coordinates of its component in millimetres, and the direction of the edge there.
struct Place {
    point: Vec3,
    along: Vec3,
}

impl Place {
    fn text(&self) -> String {
        let (p, a) = (self.point, self.along);
        format!("/at={},{},{},{},{},{}", p.x, p.y, p.z, a.x, a.y, a.z)
    }

    fn read(text: &str) -> Option<Place> {
        let numbers: Vec<f64> = text.split(',').map(|number| number.parse().ok()).collect::<Option<_>>()?;
        let [x, y, z, a, b, c] = numbers[..] else {
            return None;
        };
        Some(Place { point: Vec3::new(x, y, z), along: Vec3::new(a, b, c) })
    }

    fn is_on(&self, edge: &Segment) -> bool {
        let at = edge.nearest(self.point);
        let is_along = |along: Vec3| along.dot(self.along).abs() >= ALONG;
        (edge.curve.point(at) - self.point).length() <= BESIDE && edge.curve.tangent(at).is_some_and(is_along)
    }
}

/// Five places on the edge, away from its ends: another change may shorten it there. A piece that is left between two of
/// them is not found.
fn places(edge: &Segment) -> Vec<Place> {
    let at = |part: f64| edge.start + (edge.end - edge.start) * part;
    let parts = [0.1_f64, 0.3, 0.5, 0.7, 0.9].map(at);
    let place = |t: f64| Some(Place { point: edge.curve.point(t), along: edge.curve.tangent(t)? });
    parts.into_iter().filter_map(place).collect()
}

/// What the token of a face or an edge says.
struct Token {
    body: BodyId,
    version: u32,
    number: u32,
    is_face: bool,
    through: Vec<OccurrenceId>,
    places: Vec<Place>,
}

impl Token {
    /// `None` for any other text.
    fn read(text: &str) -> Option<Token> {
        let mut words = text.split('/');
        let (word, part) = words.next()?.split_once('-')?;
        let is_face = match word {
            "face" => true,
            "edge" => false,
            _ => return None,
        };
        let mut numbers = part.split('.').map(|number| number.parse::<u32>().ok());
        let (body, version, number) = (numbers.next()??.checked_sub(1)?, numbers.next()??, numbers.next()??);
        let (mut through, mut places) = (Vec::new(), Vec::new());
        for word in words {
            if let Some(place) = word.strip_prefix("at=") {
                places.push(Place::read(place)?);
            } else {
                let way = word.strip_prefix("occurrence-")?.parse::<u32>().ok()?;
                through.push(OccurrenceId(way.checked_sub(1)?));
            }
        }
        Some(Token { body: BodyId(body), version, number, is_face, through, places })
    }

    fn finds(&self, edge: &Edge) -> bool {
        self.places.iter().any(|place| place.is_on(&edge.curve))
    }
}

impl Design {
    /// The face or the edges with this token, or `None` when the text is not such a token. Nothing is left of a part
    /// whose body was deleted. An edge of a body that was changed is found where it was: in pieces, or shorter, or not
    /// at all when the change took it away.
    pub(crate) fn parts_by_token(&self, token: &str) -> Result<Option<Vec<Base>>> {
        let Some(token) = Token::read(token) else {
            return Ok(None);
        };
        let app = self.app()?;
        if !app.read(|session| Ok(session.is_alive(Thing::Body(token.body))))? {
            return Ok(Some(Vec::new()));
        }
        let version = app.read(|session| Ok(session.body(token.body)?.version))?;
        if token.is_face {
            if token.version != version {
                return Err(self.missing("a face by its token after its body was changed", "fusion"));
            }
            let face = self.other::<BRepFace>(Item::Face(token.body, version, token.number))?;
            return Ok(Some(vec![face.base().seen_through(&token.through)]));
        }
        let numbers = match token.version == version {
            true => vec![token.number],
            false => app.change(|session| {
                let topology = session.topology(token.body)?;
                let found: Vec<u32> =
                    (0_u32..).zip(&topology.edges).filter(|(_, edge)| token.finds(edge)).map(|(i, _)| i).collect();
                if found.is_empty() {
                    let name = session.body(token.body)?.name.clone();
                    session.report.assume(format!("an edge of '{name}' is gone: nothing runs where its token says"));
                }
                Ok(found)
            })?,
        };
        let edge = |number: u32| {
            let edge = self.other::<BRepEdge>(Item::Edge(token.body, version, number))?;
            Ok(edge.base().seen_through(&token.through))
        };
        numbers.into_iter().map(edge).collect::<Result<_>>().map(Some)
    }
}
