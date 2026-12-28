// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Which look and which material count on a part, and what an edit makes of the user's list.

use crate::assign::{Assignment, On, Spot};
use crate::entry::Entry;
use crate::error::{Error, Why};
use crate::library::Library;
use crate::look::Look;
use crate::material::Material;
use crate::scene_look::SceneLook;
use crate::scene_material::SceneMaterial;

/// The look of a part when nothing is set.
pub const NONE: &str = "none";

/// Who has set something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum By {
    /// The user, by hand. It goes before everything that the model sets.
    User,
    /// The program that builds the design.
    Model,
}

impl By {
    /// All that the user sets goes before all that the model sets.
    const ORDER: [By; 2] = [By::User, By::Model];

    /// The word in the JSON of a scene.
    pub fn key(self) -> &'static str {
        match self {
            By::User => "user",
            By::Model => "model",
        }
    }
}

/// Where a look or a material comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Origin {
    /// Set on the face.
    Face,
    /// Set on the body.
    Body,
    /// Set on a place of the component.
    Occurrence,
    /// Set on the component.
    Component,
    /// It is the look of the material.
    Material,
    /// Nothing is set: plain grey.
    None,
}

impl Origin {
    /// The word in the JSON of a scene.
    pub fn key(self) -> &'static str {
        match self {
            Origin::Face => "face",
            Origin::Body => "body",
            Origin::Occurrence => "occurrence",
            Origin::Component => "component",
            Origin::Material => "material",
            Origin::None => "none",
        }
    }
}

/// The look that is seen on a part.
#[derive(Clone, Debug)]
pub struct Shown<'l> {
    /// The look itself.
    pub look: &'l Look,
    /// Where it comes from.
    pub origin: Origin,
    /// Nobody, when nothing is set.
    pub by: Option<By>,
    /// Something to say beside the look: why it is only plain grey.
    pub remark: Option<&'static str>,
}

/// The material of a body.
#[derive(Clone, Debug)]
pub struct Chosen<'l> {
    /// The material itself.
    pub material: &'l Material,
    /// The body or a component.
    pub origin: Origin,
    /// Who has set it.
    pub by: By,
}

/// A component as it is placed.
#[derive(Clone, Debug, PartialEq)]
pub struct Occurrence {
    /// Names this place and no other.
    pub path: String,
    /// The name of the component.
    pub component: String,
    /// The path of the occurrence that this one lies in.
    pub parent: Option<String>,
}

/// A body of the last build.
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    /// Names this body and no other.
    pub id: String,
    /// The path of its occurrence, empty for a body of the root.
    pub path: String,
}

/// What the last build has. Its ids, paths and names are those that assignments use.
pub trait Parts {
    /// Every place of a component. Parents come first.
    fn occurrences(&self) -> &[Occurrence];
    /// Every body.
    fn bodies(&self) -> &[Body];
    /// The number of the face of a body that has this kind and is at this point, in the coordinates of the document.
    fn face(&self, body: &str, spot: &Spot) -> Option<usize>;
    /// The looks that the design has made for itself.
    fn looks(&self) -> &[SceneLook] {
        &[]
    }
    /// The materials that the design has made for itself.
    fn materials(&self) -> &[SceneMaterial] {
        &[]
    }
}

/// What an edit exchanges.
#[derive(Clone, Copy, PartialEq)]
enum What {
    Material,
    Look,
}

impl What {
    fn kind(self) -> &'static str {
        match self {
            What::Material => Material::kind(),
            What::Look => Look::kind(),
        }
    }

    fn of(self, assignment: &Assignment) -> Option<&str> {
        match self {
            What::Material => assignment.material.as_deref(),
            What::Look => assignment.look.as_deref(),
        }
    }

    fn put(self, assignment: &mut Assignment, id: &str) {
        match self {
            What::Material => assignment.material = Some(id.to_string()),
            What::Look => assignment.look = Some(id.to_string()),
        }
    }
}

/// An id that is set, where, and by whom.
type Set<'a> = (&'a str, Origin, By);

/// All that is set on the parts of one document. It says which of it counts, and makes the user's new list for an edit.
/// It never changes a list, so undo only has to bring back the former one.
pub struct Assigned<'a, P: Parts> {
    parts: &'a P,
    user: &'a [Assignment],
    model: &'a [Assignment],
    /// The number of the face for each assignment of the two lists, as far as it is on a face that the build has.
    user_faces: Vec<Option<usize>>,
    model_faces: Vec<Option<usize>>,
}

impl<'a, P: Parts> Assigned<'a, P> {
    /// `user` are the assignments that the document keeps, `model` those that the last build has made. If the model sets
    /// a part twice, the later one counts.
    pub fn new(user: &'a [Assignment], model: &'a [Assignment], parts: &'a P) -> Assigned<'a, P> {
        let faces = |list: &[Assignment]| list.iter().map(|one| face_of(one, parts)).collect();
        Assigned { parts, user, model, user_faces: faces(user), model_faces: faces(model) }
    }

    /// The user's list, and in it which parts the last build does not have.
    pub fn user(&self) -> Vec<Assignment> {
        let mut list = self.user.to_vec();
        for (one, face) in list.iter_mut().zip(&self.user_faces) {
            let id = &one.id;
            one.lost = match one.on {
                On::Face => face.is_none(),
                On::Body => !self.parts.bodies().iter().any(|body| body.id == *id),
                On::Occurrence => !self.parts.occurrences().iter().any(|other| other.path == *id),
                On::Component => !self.parts.occurrences().iter().any(|other| other.component == *id),
            };
        }
        list
    }

    /// The material of a body: what the user sets on it, then on its component, then what the model sets on both. An id
    /// that neither the design nor the library has is an error, and no other material stands in for it.
    pub fn material<'l>(&self, library: &'l Library, body: &str) -> Result<Option<Chosen<'l>>, Error>
    where
        'a: 'l,
    {
        match self.material_id(body, &self.around(body)?) {
            Some((id, origin, by)) => Ok(Some(Chosen { material: self.find_material(library, id)?, origin, by })),
            None => Ok(None),
        }
    }

    /// A material that the design has made, or an entry of the library.
    fn find_material<'l>(&self, library: &'l Library, id: &str) -> Result<&'l Material, Error>
    where
        'a: 'l,
    {
        match self.parts.materials().iter().find(|made| made.material().head.id == id) {
            Some(made) => Ok(made.material()),
            None => library.materials.find(id),
        }
    }

    /// The look of a body, or of one of its faces. An id that neither the design nor the library has is an error, and the
    /// next one does not stand in for it.
    pub fn look<'l>(&self, library: &'l Library, body: &str, face: Option<usize>) -> Result<Shown<'l>, Error>
    where
        'a: 'l,
    {
        if let Some((id, origin, by)) = self.look_id(library, body, face)? {
            let look = match self.made(id) {
                Some(made) => made.look(),
                None => library.looks.find(id)?,
            };
            return Ok(Shown { look, origin, by: Some(by), remark: None });
        }
        let has_material = self.material_id(body, &self.around(body)?).is_some();
        let remark = if has_material { "the material has no look" } else { "no material" };
        Ok(Shown { look: library.looks.find(NONE)?, origin: Origin::None, by: None, remark: Some(remark) })
    }

    /// The complete look with this id, for its row in the tree: one that the design has made, or an entry of the library.
    pub fn scene_look(&self, library: &Library, id: &str) -> Result<SceneLook, Error> {
        self.made(id).map_or_else(|| SceneLook::of(library, id), |made| Ok(made.clone()))
    }

    fn made(&self, id: &str) -> Option<&'a SceneLook> {
        self.parts.looks().iter().find(|made| made.look().head.id == id)
    }

    /// The faces of a body on which a look of their own is seen, by their numbers.
    pub fn faces<'l>(&self, library: &'l Library, body: &str) -> Result<Vec<(usize, Shown<'l>)>, Error>
    where
        'a: 'l,
    {
        let mut faces: Vec<usize> = Vec::new();
        for (list, numbers) in [(self.user, &self.user_faces), (self.model, &self.model_faces)] {
            let here = list.iter().zip(numbers).filter(|(one, _)| one.id == body && one.look.is_some());
            faces.extend(here.filter_map(|(_, number)| *number));
        }
        faces.sort_unstable();
        faces.dedup();
        let mut shown = Vec::new();
        for face in faces {
            let look = self.look(library, body, Some(face))?;
            if look.origin == Origin::Face {
                shown.push((face, look));
            }
        }
        Ok(shown)
    }

    /// The user's list with a new assignment. It takes the place of the one on the same part. One without a material and
    /// a look only takes the other one away.
    pub fn assign(&self, library: &Library, new: Assignment) -> Result<Vec<Assignment>, Error> {
        for what in [What::Material, What::Look] {
            if let Some(id) = what.of(&new) {
                check(library, what, id)?;
            }
        }
        let face = face_of(&new, self.parts);
        let is_same = |other: &Assignment, number: &Option<usize>| {
            other.on == new.on && other.id == new.id && (other.face == new.face || (face.is_some() && *number == face))
        };
        let others = self.user.iter().zip(&self.user_faces).filter(|(other, number)| !is_same(other, number));
        let mut list: Vec<Assignment> = others.map(|(other, _)| other.clone()).collect();
        if new.material.is_some() || new.look.is_some() {
            list.push(Assignment { lost: false, ..new });
        }
        Ok(list)
    }

    /// The user's list after one material has taken the place of another everywhere.
    pub fn replace_material(&self, library: &Library, old: &str, new: &str) -> Result<Vec<Assignment>, Error> {
        self.replace(library, What::Material, old, new)
    }

    /// The user's list after one look has taken the place of another everywhere.
    pub fn replace_look(&self, library: &Library, old: &str, new: &str) -> Result<Vec<Assignment>, Error> {
        self.replace(library, What::Look, old, new)
    }

    /// First in the user's assignments, also in those that wait for their part to come back. Then on each body and face
    /// that still has the old one, because the model or a material brings it: these get an assignment. No other part
    /// changes its look when a look is replaced. A material brings its look along, as always.
    fn replace(&self, library: &Library, what: What, old: &str, new: &str) -> Result<Vec<Assignment>, Error> {
        check(library, what, new)?;
        let mut list = self.user.to_vec();
        for one in list.iter_mut().filter(|one| what.of(one) == Some(old)) {
            what.put(one, new);
        }
        let own = list.clone();
        let now = Assigned::new(&own, self.model, self.parts);
        for body in self.parts.bodies() {
            let set = match what {
                What::Material => now.material_id(&body.id, &now.around(&body.id)?),
                What::Look => now.look_id(library, &body.id, None)?,
            };
            if set.is_some_and(|(id, _, _)| id == old) {
                match list.iter_mut().find(|one| one.on == On::Body && one.id == body.id) {
                    Some(one) => what.put(one, new),
                    None => list.push(on_part(what, On::Body, &body.id, None, new)),
                }
            }
        }
        // A face with a look of the model's own can still have the old one. Or it has another one, which the new look of its
        // body would now hide.
        let own = list.clone();
        let now = Assigned::new(&own, self.model, self.parts);
        let mut done = Vec::new();
        for (one, face) in self.model.iter().zip(&self.model_faces) {
            if what != What::Look || face.is_none() || done.contains(&(&one.id, face)) {
                continue;
            }
            done.push((&one.id, face));
            if let Some((before, Origin::Face, By::Model)) = self.look_id(library, &one.id, *face)? {
                let wanted = if before == old { new } else { before };
                if now.look_id(library, &one.id, *face)?.is_none_or(|(id, _, _)| id != wanted) {
                    list.push(on_part(what, On::Face, &one.id, one.face.clone(), wanted));
                }
            }
        }
        if old == new || list == self.user {
            let kind = what.kind();
            return Err(Error::new(Why::Assign(kind), format!("no part has the {kind} {old:?} to replace")));
        }
        Ok(list)
    }

    /// The occurrences that a body lies in, the inner one first.
    fn around(&self, body: &str) -> Result<Vec<&'a Occurrence>, Error> {
        let Some(found) = self.parts.bodies().iter().find(|other| other.id == body) else {
            return Err(Error::new(Why::Missing, format!("the last build has no body {body:?}")));
        };
        let mut around = Vec::new();
        let mut path = Some(&found.path);
        // A parent stands before its children.
        let mut rest = self.parts.occurrences();
        while let Some(at) = path.and_then(|path| rest.iter().position(|other| other.path == *path)) {
            around.push(&rest[at]);
            path = rest[at].parent.as_ref();
            rest = &rest[..at];
        }
        Ok(around)
    }

    fn material_id(&self, body: &str, around: &[&Occurrence]) -> Option<Set<'a>> {
        By::ORDER.into_iter().find_map(|by| {
            let set = |on: On, id: &str| self.set(What::Material, by, on, id, None);
            let on_body = set(On::Body, body).map(|id| (id, Origin::Body, by));
            on_body.or_else(|| {
                let id = around.iter().find_map(|other| set(On::Component, &other.component));
                id.map(|id| (id, Origin::Component, by))
            })
        })
    }

    /// The id has the lifetime of the lists or of the library.
    fn look_id<'s>(&self, library: &'s Library, body: &str, face: Option<usize>) -> Result<Option<Set<'s>>, Error>
    where
        'a: 's,
    {
        let around = self.around(body)?;
        let material = self.material_id(body, &around);
        for by in By::ORDER {
            let set = |on: On, id: &str, face: Option<usize>| self.set(What::Look, by, on, id, face);
            let on_face = || face.and_then(|_| set(On::Face, body, face)).map(|id| (id, Origin::Face));
            let on_body = || set(On::Body, body, None).map(|id| (id, Origin::Body));
            let on_occurrence = || {
                let id = around.iter().find_map(|other| set(On::Occurrence, &other.path, None));
                id.map(|id| (id, Origin::Occurrence))
            };
            let on_component = || {
                let id = around.iter().find_map(|other| set(On::Component, &other.component, None));
                id.map(|id| (id, Origin::Component))
            };
            let found = on_face().or_else(on_body).or_else(on_occurrence).or_else(on_component);
            if let Some((id, origin)) = found {
                return Ok(Some((id, origin, by)));
            }
            if let Some((id, _, _)) = material.filter(|(_, _, other)| *other == by)
                && let Some(look) = &self.find_material(library, id)?.look
            {
                return Ok(Some((look, Origin::Material, by)));
            }
        }
        Ok(None)
    }

    /// The id that one of the two has set on one part.
    fn set(&self, what: What, by: By, on: On, id: &str, face: Option<usize>) -> Option<&'a str> {
        let (list, faces) = match by {
            By::User => (self.user, &self.user_faces),
            By::Model => (self.model, &self.model_faces),
        };
        let mut here =
            list.iter().zip(faces).rev().filter(|(one, number)| one.on == on && one.id == id && **number == face);
        here.find_map(|(one, _)| what.of(one))
    }
}

fn face_of(one: &Assignment, parts: &impl Parts) -> Option<usize> {
    one.face.as_ref().and_then(|spot| parts.face(&one.id, spot))
}

fn on_part(what: What, on: On, id: &str, face: Option<Spot>, new: &str) -> Assignment {
    let mut one = Assignment { on, id: id.to_string(), face, material: None, look: None, lost: false };
    what.put(&mut one, new);
    one
}

/// Whether the library has what an edit names.
fn check(library: &Library, what: What, id: &str) -> Result<(), Error> {
    let found = match what {
        What::Material => library.materials.find(id).map(|_| ()),
        What::Look => library.looks.find(id).map(|_| ()),
    };
    found.map_err(|error| Error { why: Why::Assign(what.kind()), ..error })
}
