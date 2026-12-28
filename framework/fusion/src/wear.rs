// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the model puts on parts: a look, a material, an opacity. What the user puts on them in the program is kept apart
//! and never changes what a model reads here.

use crate::palette::Named;
use crate::{Appearance, BRepBody, BRepFace, Base, Component, Item, Material, Occurrence, OccurrenceId, Result};
use ::material::{Look, Material as Stuff};
use design::{BodyId, By, Dress, Session, Wearer};
use num::Error;

/// Fusion makes every new body of its material Steel, so a model gets that as the answer when it has set nothing. The
/// program shows such a body as one without a material.
const UNSET: (&str, &str) = ("steel", "Steel");

impl BRepBody {
    /// What the model has set: on the body, on the occurrences and the components around it, or by a material.
    pub fn appearance(&self) -> Result<Appearance> {
        let id = self.body_id()?;
        let worn = self.app()?.read(|session| Worn::by_model(session, id, self.through()))?;
        self.look_of(worn)
    }

    /// None takes it away again. A look of a library does not become one of the design's own list by this, as it does
    /// in Fusion.
    pub fn set_appearance(&self, appearance: Option<&Appearance>) -> Result<()> {
        self.put_on(Wearer::Body(self.body_id()?), appearance)
    }

    /// From 0 for clear to 1, of the body alone. What one sees also depends on the components around it.
    pub fn opacity(&self) -> Result<f64> {
        self.own_opacity(Wearer::Body(self.body_id()?))
    }

    /// Sets how much it covers, from 0 for clear to 1, of the body alone.
    pub fn set_opacity(&self, opacity: f64) -> Result<()> {
        let id = self.body_id()?;
        self.app()?.change(|session| session.set_opacity(By::Model, Wearer::Body(id), Some(opacity)))
    }

    /// What the model has set on the body or on a component around it.
    pub fn material(&self) -> Result<Material> {
        let id = self.body_id()?;
        let worn = self.app()?.read(|session| Worn::by_model(session, id, self.through()))?;
        self.other(Item::Material(self.stuff(worn.material)?))
    }

    /// Sets what it is made of.
    pub fn set_material(&self, material: &Material) -> Result<()> {
        self.make_of(Wearer::Body(self.body_id()?), material)
    }
}

impl BRepFace {
    /// Its own look, or that of the body.
    pub fn appearance(&self) -> Result<Appearance> {
        let (body, face) = self.numbers()?;
        let worn = self.app()?.read(|session| {
            let own = session.dress(By::Model, Wearer::Face(body, face))?.and_then(|dress| dress.look.clone());
            let below = Worn::by_model(session, body, self.through())?;
            Ok(Worn { look: own.or(below.look), ..below })
        })?;
        self.look_of(worn)
    }

    /// None takes it away again. When the body gets another shape, its faces lose their looks. In Fusion they keep them.
    pub fn set_appearance(&self, appearance: Option<&Appearance>) -> Result<()> {
        let (body, face) = self.numbers()?;
        self.put_on(Wearer::Face(body, face), appearance)
    }

    /// Its body and its number there. Refused when the body has changed since then.
    fn numbers(&self) -> Result<(BodyId, u32)> {
        let (body, _, _) = self.shape()?;
        match *self.item() {
            Item::Face(_, _, face) => Ok((body, face)),
            _ => Err(self.strange()),
        }
    }
}

impl Occurrence {
    /// None when the model has set nothing on this occurrence.
    pub fn appearance(&self) -> Result<Option<Appearance>> {
        let on = Wearer::Occurrence(self.number()?);
        let look =
            self.app()?.read(|session| Ok(session.dress(By::Model, on)?.and_then(|dress| dress.look.clone())))?;
        look.map(|look| self.look_of(Worn { look: Some(look), material: None })).transpose()
    }

    /// None takes it away again.
    pub fn set_appearance(&self, appearance: Option<&Appearance>) -> Result<()> {
        self.put_on(Wearer::Occurrence(self.number()?), appearance)
    }

    fn number(&self) -> Result<design::OccurrenceId> {
        match self.item() {
            Item::Occurrence(id) => Ok(design::OccurrenceId(id.0)),
            _ => Err(self.strange()),
        }
    }
}

impl Component {
    /// What it is made of.
    pub fn material(&self) -> Result<Material> {
        let on = Wearer::Component(self.component_id()?);
        let set = |session: &Session| Ok(session.dress(By::Model, on)?.and_then(|dress| dress.material.clone()));
        self.other(Item::Material(self.stuff(self.app()?.read(set)?)?))
    }

    /// For all bodies in it that have none of their own.
    pub fn set_material(&self, material: &Material) -> Result<()> {
        self.make_of(Wearer::Component(self.component_id()?), material)
    }

    /// From 0 for clear to 1, of the component alone.
    pub fn opacity(&self) -> Result<f64> {
        self.own_opacity(Wearer::Component(self.component_id()?))
    }

    /// Sets how much it covers, from 0 for clear to 1, of the component alone.
    pub fn set_opacity(&self, opacity: f64) -> Result<()> {
        let on = Wearer::Component(self.component_id()?);
        self.app()?.change(|session| session.set_opacity(By::Model, on, Some(opacity)))
    }
}

/// The ids of the look and of the material that a body has from the model.
struct Worn {
    look: Option<String>,
    material: Option<String>,
}

impl Worn {
    /// The order is that of `Session::look_seen`: the body, the occurrences around it, the components around it.
    fn by_model(session: &Session, body: BodyId, through: &[OccurrenceId]) -> Result<Worn> {
        let mut nearest = vec![Wearer::Body(body)];
        let node = session.body(body)?;
        let mut components = if node.temporary { Vec::new() } else { vec![Wearer::Component(node.component)] };
        for id in through.iter().rev().map(|id| design::OccurrenceId(id.0)) {
            nearest.push(Wearer::Occurrence(id));
            components.push(Wearer::Component(session.occurrence(id)?.parent));
        }
        nearest.extend(components);
        let first = |what: fn(&Dress) -> Option<&String>| -> Result<Option<String>> {
            for part in &nearest {
                if let Some(id) = session.dress(By::Model, *part)?.and_then(what) {
                    return Ok(Some(id.clone()));
                }
            }
            Ok(None)
        };
        Ok(Worn { look: first(|dress| dress.look.as_ref())?, material: first(|dress| dress.material.as_ref())? })
    }
}

impl Base {
    fn put_on(&self, on: Wearer, look: Option<&Appearance>) -> Result<()> {
        let look = look.map(Appearance::look).transpose()?;
        self.app()?.change(|session| session.set_look(By::Model, on, look.map(|look| &*look.id)))?;
        look.map_or(Ok(()), |look| self.uses(look))
    }

    fn make_of(&self, on: Wearer, material: &Material) -> Result<()> {
        let id = &material.material()?.id;
        self.app()?.change(|session| session.set_material(By::Model, on, Some(id)))
    }

    fn own_opacity(&self, on: Wearer) -> Result<f64> {
        self.app()?.read(|session| Ok(session.dress(By::Model, on)?.and_then(|dress| dress.opacity).unwrap_or(1.0)))
    }

    /// The look, or else that of the material.
    fn look_of(&self, worn: Worn) -> Result<Appearance> {
        let id = match worn.look {
            Some(id) => id,
            None => {
                let material = self.stuff(worn.material)?;
                let look = self.app()?.palette(|palette| Ok(palette.entry::<Stuff>(&material.id)?.look.clone()))?;
                look.ok_or_else(|| Error::refused(format!("the material '{}' has no look", material.name)))?
            }
        };
        self.other(Item::Look(self.app()?.palette(|palette| palette.named::<Look>(&id))?))
    }

    fn stuff(&self, material: Option<String>) -> Result<Named> {
        match material {
            Some(id) => self.app()?.palette(|palette| palette.named::<Stuff>(&id)),
            None => Ok(Named { id: UNSET.0.into(), name: UNSET.1.into() }),
        }
    }
}
