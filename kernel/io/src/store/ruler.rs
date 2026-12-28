// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::{Stored, StoredItem, StoredPart};
use body::measure::{Thing, Tree, Value, values, values_between};
use num::{Error, Matrix, Result, Vec3};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

/// What is measured of a body in a scene. The numbers are those of the `body::Topology` that is stored with
/// the body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    /// All of it.
    Body,
    /// The face with this number.
    Face(usize),
    /// The edge with this number.
    Edge(usize),
    /// A place on it or anywhere else, in the coordinates of the scene.
    Point(Vec3),
}

/// Measures in a scene that stays as it is. What a person picks has the name of an [`Item`](super::StoredItem).
///
/// The first question about a whole body takes a moment, about a second for half a million triangles. It pays to keep the
/// ruler for the next one.
#[derive(Debug)]
pub struct Ruler {
    stored: Stored,
    /// Those of the bodies that were picked as a whole.
    trees: BTreeMap<usize, Tree>,
}

impl Ruler {
    /// A ruler for this scene. An error when it was changed after `read` and no longer holds together.
    pub fn new(stored: Stored) -> Result<Ruler> {
        stored.check()?;
        Ok(Ruler { stored, trees: BTreeMap::new() })
    }

    /// The scene.
    pub fn stored(&self) -> &Stored {
        &self.stored
    }

    /// What there is to say of one pick: [`values`]. The points of a value are in the coordinates of the scene.
    ///
    /// `argument` for a name or a number that is not there, `refused` for a point, which has no size, and `limit` for a
    /// body that is in the store without its faces: nothing is ever measured on the facets instead.
    pub fn one(&mut self, (name, pick): (&str, Pick)) -> Result<Vec<Value>> {
        let item = self.item(name, pick)?;
        let (thing, place) = self.thing(item, pick)?;
        values(&thing, &place)
    }

    /// What there is to say between two picks: [`values_between`]. Errors as for `one`, only that a point is fine.
    pub fn between(&mut self, [one, other]: [(&str, Pick); 2]) -> Result<Vec<Value>> {
        let items = [self.item(one.0, one.1)?, self.item(other.0, other.1)?];
        let (one, here) = self.thing(items[0], one.1)?;
        let (other, there) = self.thing(items[1], other.1)?;
        values_between([(&one, &here), (&other, &there)])
    }

    /// The number of the item with this name. Afterwards there is a tree for a whole body.
    fn item(&mut self, name: &str, pick: Pick) -> Result<usize> {
        let item = self.stored.items.iter().position(|item| item.name == name);
        let item = item.ok_or_else(|| Error::argument(format!("there is no body {name}")))?;
        let part = self.stored.items[item].part;
        if let (Pick::Body, Entry::Vacant(place)) = (pick, self.trees.entry(part)) {
            place.insert(Tree::new(&self.stored.parts[part].body.mesh)?);
        }
        Ok(item)
    }

    /// The thing, and where it stands.
    fn thing(&self, item: usize, pick: Pick) -> Result<(Thing<'_>, Matrix)> {
        let StoredItem { name, part, place } = &self.stored.items[item];
        let StoredPart { body, topology, .. } = &self.stored.parts[*part];
        let (shapes, mesh) = (&self.stored.shapes, &body.mesh);
        let unknown = || Error::limit(format!("the exact faces of {name} are not known, so nothing on it is measured"));
        let topology = || topology.as_ref().ok_or_else(unknown);
        let missing = |what: &str| Error::argument(format!("the body {name} has no {what}"));
        let thing = match pick {
            Pick::Body => Thing::Body { shapes, mesh, topology: topology()?, tree: &self.trees[part] },
            Pick::Face(face) if face < topology()?.faces.len() => {
                Thing::Face { shapes, mesh, topology: topology()?, face }
            }
            Pick::Face(face) => return Err(missing(&format!("face {face}"))),
            Pick::Edge(edge) => {
                let found = topology()?.edges.get(edge).ok_or_else(|| missing(&format!("edge {edge}")))?;
                Thing::Edge(found.curve.clone())
            }
            Pick::Point(point) => return Ok((Thing::Point(point), Matrix::IDENTITY)),
        };
        Ok((thing, place.unwrap_or(Matrix::IDENTITY)))
    }
}
