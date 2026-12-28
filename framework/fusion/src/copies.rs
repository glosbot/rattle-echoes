// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies that are copied.

use crate::base::class;
use crate::collection::several;
use crate::feature::FEATURE;
use crate::table::table;
use crate::table::{Class, call};
use crate::{BASE, BRepBody, Base, Error, Feature, Give, Item, Object, Result};
use body::Body;

class!(CopyPasteBodies: Base, COPY_PASTE_BODIES);

pub static COPY_PASTE_BODIES: Class = table!(
    fusion,
    "CopyPasteBodies",
    Some(&BASE),
    &[call("add", &["sourceBody"], |o, a| CopyPasteBodies::of(o).add(&a.at::<Base>(0)?).give())],
);

impl CopyPasteBodies {
    /// Copies one body or a collection of bodies into this component. A copy stands where its original does, and wears
    /// what it wears.
    pub fn add(&self, source_body: &impl Object) -> Result<CopyPasteBody> {
        let component = self.component_id()?;
        let mut sources = Vec::new();
        for body in several(source_body.base())? {
            let copied = BRepBody::cast(&body);
            sources.push(copied.ok_or_else(|| Error::argument(format!("a {} is not a body", body.class().name)))?);
        }
        let feature = self.app()?.change(|session| {
            session.step(component, "CopyPasteBodies", |session, feature| {
                let mut bodies = Vec::new();
                for source in &sources {
                    let id = source.body_id()?;
                    let place = session.between(session.component_of(id)?, source.through(), component)?;
                    let shape = session.shape_at(id, &place)?;
                    let copy = session.add_body(component, Body::clone(&shape))?;
                    session.dress_like(copy, id, true)?;
                    bodies.push(copy);
                }
                session.feature_mut(feature)?.bodies = bodies;
                Ok(())
            })
        })?;
        self.other(Item::Feature(feature))
    }
}

class!(CopyPasteBody: Feature, COPY_PASTE_BODY);

pub static COPY_PASTE_BODY: Class = table!(fusion, "CopyPasteBody", Some(&FEATURE), &[]);
