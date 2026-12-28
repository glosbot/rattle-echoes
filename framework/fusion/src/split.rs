// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies that are split.

use crate::apply::{give, largest_first};
use crate::base::class;
use crate::collection::several;
use crate::entity::{flat, lies_in};
use crate::feature::FEATURE;
use crate::table::table;
use crate::table::{Class, call, get_set};
use crate::{BASE, Base, Error, Feature, Give, Item, Object, Result};
use design::{BodyId, ComponentId};
use feature::Knife;
use geom::Frame;
use num::{Fault, Matrix};

class!(SplitBodyFeatures: Base, SPLIT_BODY_FEATURES);

pub static SPLIT_BODY_FEATURES: Class = table!(
    fusion,
    "SplitBodyFeatures",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| SplitBodyFeatures::of(o).add(&a.at(0)?).give()),
        call("createInput", &["splitBodies", "splittingTool", "isSplittingToolExtended"], |o, a| {
            SplitBodyFeatures::of(o).create_input(&a.at::<Base>(0)?, &a.at::<Base>(1)?, a.at(2)?).give()
        }),
    ],
);

impl SplitBodyFeatures {
    /// Which bodies are cut, and by what.
    pub fn create_input(
        &self,
        split_bodies: &impl Object,
        splitting_tool: &impl Object,
        is_splitting_tool_extended: bool,
    ) -> Result<SplitBodyFeatureInput> {
        let input: SplitBodyFeatureInput = self.other(Item::no_fields())?;
        input.set_field("splitBodies", split_bodies.base().clone())?;
        input.set_field("splittingTool", splitting_tool.base().clone())?;
        input.set_field("isSplittingToolExtended", is_splitting_tool_extended)?;
        Ok(input)
    }

    /// Splits bodies with a plane or with another body, which stays. The largest piece stays the body that it was. Of
    /// pieces with one size the one in front of a plane comes first; which one Fusion takes at a body was not looked up.
    /// A body that the tool misses stays whole, also when the tool may be extended.
    pub fn add(&self, input: &SplitBodyFeatureInput) -> Result<SplitBodyFeature> {
        let (component, tool) = (self.component_id()?, input.splitting_tool()?);
        let extend = input.is_splitting_tool_extended()?;
        let tool = match *tool.item() {
            Item::Plane(_) => Tool::behind(&tool, component)?,
            Item::Face(..) if extend => Tool::behind(&tool, component)?,
            Item::Face(..) => return Err(self.missing("splitting with a face that is not extended", "fusion")),
            Item::Body(id) => {
                lies_in(&tool, component)?;
                Tool::Body(id)
            }
            _ => return Err(self.missing(&format!("splitting with a {}", tool.class().name), "fusion")),
        };
        let mut targets = Vec::new();
        for body in several(&input.split_bodies()?)? {
            let Item::Body(id) = *body.item() else {
                return Err(Error::argument(format!("a {} is not a body", body.class().name)));
            };
            lies_in(&body, component)?;
            if matches!(tool, Tool::Body(tool) if tool == id) {
                return Err(Error::refused("a body cannot split itself"));
            }
            targets.push(id);
        }
        let feature = self.app()?.change(|session| {
            session.step(component, "SplitBody", |session, feature| {
                let mut bodies = Vec::new();
                for id in targets {
                    let shape = session.shape_at(id, &Matrix::IDENTITY)?;
                    let kernel = session.kernel.clone();
                    let pieces = match &tool {
                        Tool::Plane(plane) => kernel.split(&mut session.shapes, &shape, Knife::Plane(plane))?,
                        Tool::Body(tool) => {
                            let body = session.shape_at(*tool, &Matrix::IDENTITY)?;
                            let knife = |extend| Knife::Body { body: &body, extend };
                            match kernel.split(&mut session.shapes, &shape, knife(false)) {
                                Err(error) if extend && !body.solid && error.fault == Fault::Refused => {
                                    let pieces = kernel.split(&mut session.shapes, &shape, knife(true))?;
                                    session.report.assume(GOES_ON);
                                    pieces
                                }
                                pieces => {
                                    let pieces = pieces?;
                                    if extend && !body.solid && pieces.len() == 1 {
                                        session.report.assume(DIVIDES_NOTHING);
                                    }
                                    pieces
                                }
                            }
                        }
                    };
                    bodies.extend(if pieces.len() > 1 { give(session, id, largest_first(pieces))? } else { vec![id] });
                }
                session.feature_mut(feature)?.bodies = bodies;
                Ok(())
            })
        })?;
        self.other(Item::Feature(feature))
    }
}

/// How `isSplittingToolExtended` is understood. Fusion says that the tool becomes longer, not in which shape.
const GOES_ON: &str = "a surface body that ends inside the body it splits goes on in its own shape";

const DIVIDES_NOTHING: &str =
    "a surface body that misses the body it splits divides nothing, also when it may be extended";

/// What bodies are split with.
enum Tool {
    Plane(Frame),
    Body(BodyId),
}

impl Tool {
    /// The back of a plane or a flat face: the kernel begins with the pieces behind it, Fusion with those in front.
    fn behind(entity: &Base, component: ComponentId) -> Result<Tool> {
        let front = flat(entity, component)?;
        Ok(Tool::Plane(Frame { origin: front.origin, x: front.x, y: -front.y, z: -front.z }))
    }
}

class!(SplitBodyFeatureInput: Base, SPLIT_BODY_FEATURE_INPUT);

pub static SPLIT_BODY_FEATURE_INPUT: Class = table!(
    fusion,
    "SplitBodyFeatureInput",
    Some(&BASE),
    &[
        get_set(
            "isSplittingToolExtended",
            |o| SplitBodyFeatureInput::of(o).is_splitting_tool_extended().give(),
            |o, a| SplitBodyFeatureInput::of(o).set_is_splitting_tool_extended(a.at(0)?),
        ),
        get_set(
            "splitBodies",
            |o| SplitBodyFeatureInput::of(o).split_bodies().give(),
            |o, a| SplitBodyFeatureInput::of(o).set_split_bodies(&a.at::<Base>(0)?),
        ),
        get_set(
            "splittingTool",
            |o| SplitBodyFeatureInput::of(o).splitting_tool().give(),
            |o, a| SplitBodyFeatureInput::of(o).set_splitting_tool(&a.at::<Base>(0)?),
        ),
    ],
);

impl SplitBodyFeatureInput {
    /// The bodies that are cut in pieces.
    pub fn split_bodies(&self) -> Result<Base> {
        self.field("splitBodies")
    }

    /// Sets the bodies that are cut in pieces.
    pub fn set_split_bodies(&self, split_bodies: &impl Object) -> Result<()> {
        self.set_field("splitBodies", split_bodies.base().clone())
    }

    /// What cuts them: a plane, a face or a body.
    pub fn splitting_tool(&self) -> Result<Base> {
        self.field("splittingTool")
    }

    /// Sets what cuts them: a plane, a face or a body.
    pub fn set_splitting_tool(&self, splitting_tool: &impl Object) -> Result<()> {
        self.set_field("splittingTool", splitting_tool.base().clone())
    }

    /// Whether the tool goes on past its own edges.
    pub fn is_splitting_tool_extended(&self) -> Result<bool> {
        self.field("isSplittingToolExtended")
    }

    /// Sets whether the tool goes on past its own edges.
    pub fn set_is_splitting_tool_extended(&self, is_splitting_tool_extended: bool) -> Result<()> {
        self.set_field("isSplittingToolExtended", is_splitting_tool_extended)
    }
}

class!(SplitBodyFeature: Feature, SPLIT_BODY_FEATURE);

pub static SPLIT_BODY_FEATURE: Class = table!(fusion, "SplitBodyFeature", Some(&FEATURE), &[]);
