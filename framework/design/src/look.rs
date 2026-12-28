// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What parts wear: a look, a material, an opacity. The model sets some of them and the user others, so both are kept.

use crate::{BodyId, ComponentId, OccurrenceId, Session, Thing};
use material::{By, Library, Origin};
use num::{Error, Result};

/// What can have a look of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wearer {
    /// All that is in a component, wherever it stands.
    Component(ComponentId),
    /// All that is in one place of a component.
    Occurrence(OccurrenceId),
    /// One body, wherever its component stands.
    Body(BodyId),
    /// By its number in the topology of the body. When the body gets another shape, its faces are other faces and wear
    /// nothing of their own, except with `Session::move_body`.
    Face(BodyId, u32),
}

/// What was set on one part itself. Looks and materials are ids of the library.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dress {
    /// The look.
    pub look: Option<String>,
    /// The material. Only on a component or a body.
    pub material: Option<String>,
    /// From 0, which nobody sees, to 1.
    pub opacity: Option<f64>,
}

/// The look or the material that counts on a part, by its id in the library.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    /// The id of the look or the material.
    pub id: String,
    /// The part on which it was set, or the material that brings the look.
    pub origin: Origin,
    /// Who has set it there.
    pub by: By,
}

/// Whose wishes go first.
const ORDER: [By; 2] = [By::User, By::Model];

#[derive(Clone, Debug)]
pub(crate) struct Worn {
    by: By,
    on: Wearer,
    /// The version of the body, for a face.
    version: Option<u32>,
    dress: Dress,
}

impl Session {
    /// The version of the body for a face. The error says that the part was deleted.
    fn version_worn(&self, on: Wearer) -> Result<Option<u32>> {
        let thing = match on {
            Wearer::Component(id) => Thing::Component(id),
            Wearer::Occurrence(id) => Thing::Occurrence(id),
            Wearer::Body(id) => Thing::Body(id),
            Wearer::Face(id, _) => return Ok(Some(self.body(id)?.version)),
        };
        self.owner(thing).map(|_| None)
    }

    /// None when nothing was set on this part itself.
    pub fn dress(&self, by: By, on: Wearer) -> Result<Option<&Dress>> {
        let version = self.version_worn(on)?;
        let worn = self.worn.iter().find(|worn| (worn.by, worn.on, worn.version) == (by, on, version));
        Ok(worn.map(|worn| &worn.dress))
    }

    /// The faces of a body that wear something of their own, by their numbers, with what was set on them.
    pub fn dressed_faces(&self, by: By, body: BodyId) -> Result<Vec<(u32, &Dress)>> {
        let version = Some(self.body(body)?.version);
        let worn = self.worn.iter().filter(|worn| worn.by == by && worn.version == version);
        let faces = worn.filter_map(|worn| match worn.on {
            Wearer::Face(id, face) if id == body => Some((face, &worn.dress)),
            _ => None,
        });
        Ok(faces.collect())
    }

    fn dress_mut(&mut self, by: By, on: Wearer) -> Result<&mut Dress> {
        let version = self.version_worn(on)?;
        let place = self.worn.iter().position(|worn| (worn.by, worn.on, worn.version) == (by, on, version));
        let place = place.unwrap_or_else(|| {
            self.worn.push(Worn { by, on, version, dress: Dress::default() });
            self.worn.len() - 1
        });
        Ok(&mut self.worn[place].dress)
    }

    /// None takes the look away again.
    pub fn set_look(&mut self, by: By, on: Wearer, look: Option<&str>) -> Result<()> {
        self.dress_mut(by, on)?.look = look.map(str::to_string);
        Ok(())
    }

    /// Only a component or a body is made of something.
    pub fn set_material(&mut self, by: By, on: Wearer, material: Option<&str>) -> Result<()> {
        if matches!(on, Wearer::Occurrence(_) | Wearer::Face(..)) {
            return Err(Error::refused("a material goes on a component or a body"));
        }
        self.dress_mut(by, on)?.material = material.map(str::to_string);
        Ok(())
    }

    /// From 0, which nobody sees, to 1. None takes it away again.
    pub fn set_opacity(&mut self, by: By, on: Wearer, opacity: Option<f64>) -> Result<()> {
        if opacity.is_some_and(|opacity| !(0.0..=1.0).contains(&opacity)) {
            return Err(Error::argument("an opacity lies between 0 and 1"));
        }
        self.dress_mut(by, on)?.opacity = opacity;
        Ok(())
    }

    /// Gives a body all that another one wears: a copy, or a piece of a body that was split. `faces`: both have the same
    /// faces with the same numbers.
    pub fn dress_like(&mut self, body: BodyId, other: BodyId, faces: bool) -> Result<()> {
        let (version, old) = (self.body(body)?.version, self.body(other)?.version);
        let new: Vec<Worn> = self
            .worn
            .iter()
            .filter_map(|worn| match worn.on {
                Wearer::Body(id) if id == other => Some(Worn { on: Wearer::Body(body), ..worn.clone() }),
                Wearer::Face(id, face) if faces && id == other && worn.version == Some(old) => {
                    Some(Worn { on: Wearer::Face(body, face), version: Some(version), ..worn.clone() })
                }
                _ => None,
            })
            .collect();
        self.worn.retain(|worn| match worn.on {
            Wearer::Body(id) | Wearer::Face(id, _) => id != body,
            _ => true,
        });
        self.worn.extend(new);
        Ok(())
    }

    /// Lets the faces of a body wear what they wore in an older version of it, in which they had the same numbers. The
    /// older version keeps its looks, because a step can be taken back.
    pub(crate) fn keep_faces_dressed(&mut self, body: BodyId, old: u32) -> Result<()> {
        let version = Some(self.body(body)?.version);
        let on = |worn: &&Worn| matches!(worn.on, Wearer::Face(id, _) if id == body) && worn.version == Some(old);
        let new: Vec<Worn> = self.worn.iter().filter(on).map(|worn| Worn { version, ..worn.clone() }).collect();
        self.worn.extend(new);
        Ok(())
    }

    /// The look that is seen on a body, or on one of its faces. `path` leads to the body; without one, no occurrence
    /// counts. All that the user has set goes before all that the model has set. Within each of them the face goes
    /// first, then the body, the occurrences around it, the components around it, both from the inside to the outside,
    /// and at last the look of the material, when that material was set by the same one.
    pub fn look_seen(
        &self,
        library: &Library,
        path: &[OccurrenceId],
        body: BodyId,
        face: Option<u32>,
    ) -> Result<Option<Seen>> {
        let mut parts: Vec<(Wearer, Origin)> =
            face.iter().map(|face| (Wearer::Face(body, *face), Origin::Face)).collect();
        parts.push((Wearer::Body(body), Origin::Body));
        parts.extend(path.iter().rev().map(|id| (Wearer::Occurrence(*id), Origin::Occurrence)));
        parts.extend(self.components_around(path, body)?);
        let material = self.material_seen(path, body)?;
        for by in ORDER {
            if let Some(look) = self.first_set(by, &parts, |dress| dress.look.as_ref())? {
                return Ok(Some(look));
            }
            if let Some(material) = material.as_ref().filter(|material| material.by == by) {
                let found = library.materials.find(&material.id);
                let found = found.map_err(|error| Error::refused(error.faults.join("; ")))?;
                if let Some(look) = &found.look {
                    return Ok(Some(Seen { id: look.clone(), origin: Origin::Material, by }));
                }
            }
        }
        Ok(None)
    }

    /// The material that a body is made of: what the user has set on it, then on the components around it from the
    /// inside to the outside, then the same for the model.
    pub fn material_seen(&self, path: &[OccurrenceId], body: BodyId) -> Result<Option<Seen>> {
        let mut parts = vec![(Wearer::Body(body), Origin::Body)];
        parts.extend(self.components_around(path, body)?);
        for by in ORDER {
            if let Some(material) = self.first_set(by, &parts, |dress| dress.material.as_ref())? {
                return Ok(Some(material));
            }
        }
        Ok(None)
    }

    /// What one of the two has set on the first of these parts that has something.
    fn first_set(
        &self,
        by: By,
        parts: &[(Wearer, Origin)],
        what: fn(&Dress) -> Option<&String>,
    ) -> Result<Option<Seen>> {
        for (part, origin) in parts {
            if let Some(id) = self.dress(by, *part)?.and_then(what) {
                return Ok(Some(Seen { id: id.clone(), origin: *origin, by }));
            }
        }
        Ok(None)
    }

    /// The components that a body lies in when it is seen through this path, the inner one first.
    fn components_around(&self, path: &[OccurrenceId], body: BodyId) -> Result<Vec<(Wearer, Origin)>> {
        let body = self.body(body)?;
        let mut around = if body.temporary { Vec::new() } else { vec![body.component] };
        for id in path.iter().rev() {
            let occurrence = self.occurrence(*id)?;
            if around.last() != Some(&occurrence.component) {
                return Err(Error::broken("the path does not lead to the body"));
            }
            around.push(occurrence.parent);
        }
        Ok(around.into_iter().map(|id| (Wearer::Component(id), Origin::Component)).collect())
    }
}
