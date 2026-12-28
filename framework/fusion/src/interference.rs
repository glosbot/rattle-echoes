// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::apply::note_rough;
use crate::base::class;
use crate::collection::pick;
use crate::loft::assume;
use crate::table::table;
use crate::table::{Class, call, get, get_set};
use crate::{BASE, BRepBody, Base, Collection, Error, Give, Item, Object, ObjectCollection, Occurrence, Result, Take};
use ::body::Body;
use ::body::measure::{Overlap, Tree};
use design::Session;
use std::rc::Rc;

class!(InterferenceInput: Base, INTERFERENCE_INPUT);

pub static INTERFERENCE_INPUT: Class = table!(
    fusion,
    "InterferenceInput",
    Some(&BASE),
    &[get_set(
        "areCoincidentFacesIncluded",
        |o| InterferenceInput::of(o).are_coincident_faces_included().give(),
        |o, a| InterferenceInput::of(o).set_are_coincident_faces_included(a.at(0)?),
    )],
);

impl InterferenceInput {
    /// Faces that only touch count too.
    pub fn are_coincident_faces_included(&self) -> Result<bool> {
        self.field("areCoincidentFacesIncluded")
    }

    /// Sets whether two bodies that only touch count too.
    pub fn set_are_coincident_faces_included(&self, are_coincident_faces_included: bool) -> Result<()> {
        self.set_field("areCoincidentFacesIncluded", are_coincident_faces_included)
    }
}

class!(InterferenceResults: Base, INTERFERENCE_RESULTS);

pub static INTERFERENCE_RESULTS: Class = table!(
    fusion,
    "InterferenceResults",
    Some(&BASE),
    &[
        get("count", |o| InterferenceResults::of(o).count().give()),
        call("item", &["index"], |o, a| InterferenceResults::of(o).at(a.at(0)?).give()),
    ],
);

impl Collection for InterferenceResults {
    type Part = InterferenceResult;

    fn count(&self) -> Result<usize> {
        Ok(self.list()?.borrow().len())
    }

    fn item(&self, index: usize) -> Result<InterferenceResult> {
        InterferenceResult::take(&pick(&self.list()?.borrow(), index)?)
    }
}

class!(InterferenceResult: Base, INTERFERENCE_RESULT);

pub static INTERFERENCE_RESULT: Class = table!(
    fusion,
    "InterferenceResult",
    Some(&BASE),
    &[
        get("entityOne", |o| InterferenceResult::of(o).entity_one().give()),
        get("entityTwo", |o| InterferenceResult::of(o).entity_two().give()),
        get("interferenceBody", |o| InterferenceResult::of(o).interference_body().give()),
    ],
);

impl InterferenceResult {
    /// The first of the two bodies.
    pub fn entity_one(&self) -> Result<Base> {
        self.field("entityOne")
    }

    /// The second of the two bodies.
    pub fn entity_two(&self) -> Result<Base> {
        self.field("entityTwo")
    }

    /// The shared room as a body of its own. For two that only touch it is a surface body: the faces at which they do.
    pub fn interference_body(&self) -> Result<BRepBody> {
        self.field("interferenceBody")
    }
}

/// A body among those that are compared.
struct Solid {
    /// The body that was given, or the occurrence through which it came.
    entity: Base,
    /// Where it is seen.
    shape: Rc<Body>,
    tree: Tree,
}

/// Every pair of the given bodies and occurrences that takes up the same room, in the order in which they were given.
/// Bodies of one occurrence are not compared with each other. Faces that only touch count when the input says so; an
/// edge or a corner that does never counts.
pub(crate) fn analyze(input: &InterferenceInput) -> Result<InterferenceResults> {
    let with_faces = input.are_coincident_faces_included()?;
    let app = input.app()?;
    let mut solids: Vec<Solid> = Vec::new();
    for entity in input.field::<ObjectCollection>("_entities")?.all()? {
        for body in bodies(&entity)? {
            let id = body.body_id()?;
            let shape = app.change(|session| session.shape_at(id, &body.outwards(session)?))?;
            solids.push(Solid { entity: entity.clone(), tree: Tree::new(&shape.mesh)?, shape });
        }
    }
    let mut results = Vec::new();
    for (i, one) in solids.iter().enumerate() {
        for two in solids[i + 1..].iter().filter(|two| two.entity != one.entity) {
            if let Some(common) = app.change(|session| common(session, one, two, with_faces))? {
                let body: BRepBody = app
                    .change(|session| Ok(session.add_temporary_body(common)))
                    .and_then(|id| input.other(Item::Body(id)))?;
                let result: InterferenceResult = input.other(Item::no_fields())?;
                result.set_field("entityOne", one.entity.clone())?;
                result.set_field("entityTwo", two.entity.clone())?;
                result.set_field("interferenceBody", body)?;
                results.push(result.give()?);
            }
        }
    }
    input.other(Item::list(results))
}

/// The bodies of an occurrence are those of all that it holds.
fn bodies(entity: &Base) -> Result<Vec<BRepBody>> {
    if let Some(body) = BRepBody::cast(entity) {
        return Ok(vec![body]);
    }
    let Some(occurrence) = Occurrence::cast(entity) else {
        let class = entity.class().name;
        return Err(Error::argument(format!("an interference takes bodies and occurrences, not a {class}")));
    };
    let mut all = occurrence.b_rep_bodies()?.all()?;
    for inside in occurrence.child_occurrences()?.all()? {
        all.extend(bodies(inside.base())?);
    }
    Ok(all)
}

/// The room that two bodies share, if there is any. Otherwise the faces at which they touch, if these count.
fn common(session: &mut Session, one: &Solid, two: &Solid, with_faces: bool) -> Result<Option<Body>> {
    let mut shared = None;
    let overlap = one.tree.overlap(&two.tree, || {
        let body = session.kernel.intersect(&session.shapes, &one.shape, &two.shape)?;
        let mesh = body.mesh.clone();
        shared = Some(body);
        Ok::<_, num::Error>(mesh)
    })?;
    match overlap {
        Overlap::Common { .. } => {
            if let Some(body) = &shared {
                note_rough(session, &[&one.shape, &two.shape], body);
            }
            Ok(shared)
        }
        Overlap::Touching if with_faces => {
            let faces = ::body::contact(&session.shapes, &one.shape, &two.shape)?;
            if faces.mesh.triangles.is_empty() {
                return Ok(None);
            }
            assume(session, "bodies that touch interfere in a surface body, the faces that they share");
            Ok(Some(faces))
        }
        Overlap::Touching | Overlap::Apart => Ok(None),
    }
}
