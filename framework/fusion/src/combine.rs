// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::app::Gone;
use crate::apply::combine;
use crate::base::class;
use crate::entity::not_lost;
use crate::feature::FEATURE;
use crate::loft::assume;
use crate::table::table;
use crate::table::{Class, call, get, get_set};
use crate::{
    BASE, BRepBody, Base, Collection, Error, Feature, FeatureOperations, Give, Item, Object, ObjectCollection, Result,
};
use body::Body;
use design::{ComponentId, Session};
use num::Matrix;

class!(BaseFeatures: Base, BASE_FEATURES);

pub static BASE_FEATURES: Class = table!(
    fusion,
    "BaseFeatures",
    Some(&BASE),
    &[
        call("add", &[], |o, _| BaseFeatures::of(o).add().give()),
        get("count", |o| BaseFeatures::of(o).count().give()),
        call("item", &["index"], |o, a| BaseFeatures::of(o).at(a.at(0)?).give()),
    ],
);

impl Collection for BaseFeatures {
    type Part = BaseFeature;

    fn count(&self) -> Result<usize> {
        Ok(self.steps("BaseFeature")?.len())
    }

    fn item(&self, index: usize) -> Result<BaseFeature> {
        self.step("BaseFeature", index)
    }
}

impl BaseFeatures {
    /// One without bodies. `BRepBodies.add` puts them into it.
    pub fn add(&self) -> Result<BaseFeature> {
        let component = self.component_id()?;
        let feature = self.app()?.change(|session| session.step(component, "BaseFeature", |_, _| Ok(())))?;
        self.other(Item::Feature(feature))
    }
}

class!(
    /// A box in the history for bodies that were made without history.
    BaseFeature: Feature, BASE_FEATURE
);

pub static BASE_FEATURE: Class = table!(
    fusion,
    "BaseFeature",
    Some(&FEATURE),
    &[
        call("finishEdit", &[], |o, _| BaseFeature::of(o).finish_edit().give()),
        call("startEdit", &[], |o, _| BaseFeature::of(o).start_edit().give()),
    ],
);

impl BaseFeature {
    /// Nothing depends on it: a body goes into the base feature that is named when it is added.
    pub fn start_edit(&self) -> Result<bool> {
        let id = self.feature_id()?;
        self.app()?.read(|session| session.feature(id).map(|_| true))
    }

    /// From here on features do not find the bodies by what `BRepBodies.add` has answered.
    pub fn finish_edit(&self) -> Result<bool> {
        self.start_edit()?;
        self.app()?.finish(self.feature_id()?);
        Ok(true)
    }
}

class!(BossFeature: Feature, BOSS_FEATURE);

pub static BOSS_FEATURE: Class = table!(fusion, "BossFeature", Some(&FEATURE), &[]);

class!(CombineFeatures: Base, COMBINE_FEATURES);

pub static COMBINE_FEATURES: Class = table!(
    fusion,
    "CombineFeatures",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| CombineFeatures::of(o).add(&a.at(0)?).give()),
        call("createInput", &["targetBody", "toolBodies"], |o, a| {
            CombineFeatures::of(o).create_input(&a.at(0)?, &a.at(1)?).give()
        }),
    ],
);

impl CombineFeatures {
    /// Which body is changed, and with which tools. By itself it joins them.
    pub fn create_input(&self, target_body: &BRepBody, tool_bodies: &ObjectCollection) -> Result<CombineFeatureInput> {
        if tool_bodies.count()? == 0 {
            return Err(Error::refused("a combine needs a target and tools"));
        }
        let input: CombineFeatureInput = self.other(Item::no_fields())?;
        input.set_field("isKeepToolBodies", false)?;
        input.set_field("isNewComponent", false)?;
        input.set_field("operation", FeatureOperations::JoinFeatureOperation)?;
        input.set_field("targetBody", target_body.clone())?;
        input.set_field("toolBodies", tool_bodies.clone())?;
        Ok(input)
    }

    /// Joins, cuts or keeps the common part.
    pub fn add(&self, input: &CombineFeatureInput) -> Result<CombineFeature> {
        if input.is_new_component()? {
            return Err(self.missing("a combine that makes a new component", "fusion"));
        }
        let (component, operation, keep) = (self.component_id()?, input.operation()?, input.is_keep_tool_bodies()?);
        let target = input.target_body()?;
        let mut tools: Vec<BRepBody> = Vec::new();
        for tool in input.tool_bodies()?.all()? {
            let tool = BRepBody::cast(&tool)
                .ok_or_else(|| Error::argument(format!("a combine takes bodies, not a {}", tool.class().name)))?;
            if tool == target {
                return Err(Error::refused("a combine cannot use its target as a tool"));
            }
            if !tools.contains(&tool) {
                tools.push(tool);
            }
        }
        let app = self.app()?;
        let lost = tools.iter().map(|tool| tool.is_lost()).collect::<Result<Vec<_>>>()?;
        if !lost.is_empty() && lost.iter().all(|lost| *lost) {
            return app.change(|session| Err(tools_lost(session, component)));
        }
        std::iter::once(&target).chain(&tools).try_for_each(|body| not_lost(body))?;
        let (feature, tools) = app.change(|session| {
            let (mut ids, mut shapes) = (Vec::new(), Vec::new());
            for tool in &tools {
                let id = tool.body_id()?;
                let to_target = between(session, tool, &target)?;
                shapes.push(Body::clone(&*session.shape_at(id, &to_target)?));
                ids.push(id);
            }
            let used_up = if keep { &[] } else { &ids[..] };
            let mut names = Vec::new();
            for id in used_up {
                let body = session.body(*id)?;
                names.push(body.name.clone());
                app.keep_gone(*id, Gone { name: body.name.clone(), shape: Some(body.shape.clone()) });
            }
            let (feature, left) = combine(session, component, target.body_id()?, &shapes, used_up, operation)?;
            if operation == FeatureOperations::JoinFeatureOperation && left > 1 && !keep {
                let tools = used_up.iter().zip(&names).map(|(id, name)| match session.body(*id) {
                    Ok(body) => format!("'{name}' stays valid as '{}'", body.name),
                    Err(_) => format!("'{name}' is used up"),
                });
                let tools = tools.collect::<Vec<_>>().join(", ");
                let kept = session.body(target.body_id()?)?.name.clone();
                assume(session, &format!("after a join of '{kept}' that leaves {left} bodies apart {tools}"));
            }
            Ok((feature, shapes))
        })?;
        app.keep_made(feature, tools);
        self.other(Item::Feature(feature))
    }
}

/// Fusion's own words, with the name that the combine would have got.
fn tools_lost(session: &mut Session, component: ComponentId) -> Error {
    let refuse = |session: &mut Session, feature| {
        let name = &session.feature(feature)?.name;
        Err(Error::refused(format!(
            "{name} / Compute Failed // ALL_TOOL_BODY_REFERENCE_LOST - All tool bodies are lost, try editing this feature \
             to reselect tool bodies."
        )))
    };
    match session.step(component, "Combine", refuse) {
        Err(error) => error,
        Ok(_) => Error::broken("a combine without tools"),
    }
}

/// Takes the coordinates of one body to those of another one. Each is meant where it is seen.
fn between(session: &Session, from: &BRepBody, to: &BRepBody) -> Result<Matrix> {
    let component = |body: &BRepBody| match session.body(body.body_id()?) {
        Ok(_) => session.component_of(body.body_id()?),
        Err(_) => Err(Error::refused("InternalValidationError : a body of the combine is no longer valid")),
    };
    session.between_seen(component(from)?, from.through(), component(to)?, to.through())
}

class!(CombineFeatureInput: Base, COMBINE_FEATURE_INPUT);

pub static COMBINE_FEATURE_INPUT: Class = table!(
    fusion,
    "CombineFeatureInput",
    Some(&BASE),
    &[
        get_set(
            "isKeepToolBodies",
            |o| CombineFeatureInput::of(o).is_keep_tool_bodies().give(),
            |o, a| CombineFeatureInput::of(o).set_is_keep_tool_bodies(a.at(0)?),
        ),
        get_set(
            "isNewComponent",
            |o| CombineFeatureInput::of(o).is_new_component().give(),
            |o, a| CombineFeatureInput::of(o).set_is_new_component(a.at(0)?),
        ),
        get_set(
            "operation",
            |o| CombineFeatureInput::of(o).operation().give(),
            |o, a| CombineFeatureInput::of(o).set_operation(a.at(0)?),
        ),
        get_set(
            "targetBody",
            |o| CombineFeatureInput::of(o).target_body().give(),
            |o, a| CombineFeatureInput::of(o).set_target_body(&a.at(0)?),
        ),
        get_set(
            "toolBodies",
            |o| CombineFeatureInput::of(o).tool_bodies().give(),
            |o, a| CombineFeatureInput::of(o).set_tool_bodies(&a.at(0)?),
        ),
    ],
);

impl CombineFeatureInput {
    /// Whether the tools stay as bodies of their own.
    pub fn is_keep_tool_bodies(&self) -> Result<bool> {
        self.field("isKeepToolBodies")
    }

    /// Sets whether the tools stay as bodies of their own.
    pub fn set_is_keep_tool_bodies(&self, is_keep_tool_bodies: bool) -> Result<()> {
        self.set_field("isKeepToolBodies", is_keep_tool_bodies)
    }

    /// What happens with bodies that are there already: join, cut, common part, or a new body.
    pub fn operation(&self) -> Result<FeatureOperations> {
        self.field("operation")
    }

    /// Sets what happens with bodies that are there already: join, cut, common part, or a new body.
    pub fn set_operation(&self, operation: FeatureOperations) -> Result<()> {
        self.set_field("operation", operation)
    }

    /// The body that is changed.
    pub fn target_body(&self) -> Result<BRepBody> {
        self.field("targetBody")
    }

    /// Sets the body that is changed.
    pub fn set_target_body(&self, target_body: &BRepBody) -> Result<()> {
        self.set_field("targetBody", target_body.clone())
    }

    /// The bodies that it is joined with or cut by.
    pub fn tool_bodies(&self) -> Result<ObjectCollection> {
        self.field("toolBodies")
    }

    /// Sets the bodies that it is joined with or cut by.
    pub fn set_tool_bodies(&self, tool_bodies: &ObjectCollection) -> Result<()> {
        self.set_field("toolBodies", tool_bodies.clone())
    }

    /// Whether the result comes into a component of its own.
    pub fn is_new_component(&self) -> Result<bool> {
        self.field("isNewComponent")
    }

    /// Sets whether the result comes into a component of its own.
    pub fn set_is_new_component(&self, is_new_component: bool) -> Result<()> {
        self.set_field("isNewComponent", is_new_component)
    }
}

class!(CombineFeature: Feature, COMBINE_FEATURE);

pub static COMBINE_FEATURE: Class = table!(fusion, "CombineFeature", Some(&FEATURE), &[]);

class!(MirrorFeatures: Base, MIRROR_FEATURES);

pub static MIRROR_FEATURES: Class = table!(
    fusion,
    "MirrorFeatures",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| MirrorFeatures::of(o).add(&a.at(0)?).give()),
        call("createInput", &["inputEntities", "mirrorPlane"], |o, a| {
            MirrorFeatures::of(o).create_input(&a.at(0)?, &a.at::<Base>(1)?).give()
        }),
    ],
);

impl MirrorFeatures {
    /// What is mirrored, and on which plane.
    pub fn create_input(
        &self,
        input_entities: &ObjectCollection,
        mirror_plane: &impl Object,
    ) -> Result<MirrorFeatureInput> {
        let input: MirrorFeatureInput = self.other(Item::no_fields())?;
        input.set_field("isCombine", false)?;
        input.set_field("inputEntities", input_entities.clone())?;
        input.set_field("mirrorPlane", mirror_plane.base().clone())?;
        Ok(input)
    }

    /// Mirrors. Missing here: it ends the build.
    pub fn add(&self, _input: &MirrorFeatureInput) -> Result<MirrorFeature> {
        Err(self.missing("MirrorFeatures.add", "fusion"))
    }
}

class!(MirrorFeatureInput: Base, MIRROR_FEATURE_INPUT);

pub static MIRROR_FEATURE_INPUT: Class = table!(
    fusion,
    "MirrorFeatureInput",
    Some(&BASE),
    &[
        get_set(
            "inputEntities",
            |o| MirrorFeatureInput::of(o).input_entities().give(),
            |o, a| MirrorFeatureInput::of(o).set_input_entities(&a.at(0)?),
        ),
        get_set(
            "isCombine",
            |o| MirrorFeatureInput::of(o).is_combine().give(),
            |o, a| MirrorFeatureInput::of(o).set_is_combine(a.at(0)?),
        ),
        get_set(
            "mirrorPlane",
            |o| MirrorFeatureInput::of(o).mirror_plane().give(),
            |o, a| MirrorFeatureInput::of(o).set_mirror_plane(&a.at::<Base>(0)?),
        ),
    ],
);

impl MirrorFeatureInput {
    /// What it is done with.
    pub fn input_entities(&self) -> Result<ObjectCollection> {
        self.field("inputEntities")
    }

    /// Sets what it is done with.
    pub fn set_input_entities(&self, input_entities: &ObjectCollection) -> Result<()> {
        self.set_field("inputEntities", input_entities.clone())
    }

    /// The plane that mirrors.
    pub fn mirror_plane(&self) -> Result<Base> {
        self.field("mirrorPlane")
    }

    /// Sets the plane that mirrors.
    pub fn set_mirror_plane(&self, mirror_plane: &impl Object) -> Result<()> {
        self.set_field("mirrorPlane", mirror_plane.base().clone())
    }

    /// Whether the mirrored bodies are joined with the first ones.
    pub fn is_combine(&self) -> Result<bool> {
        self.field("isCombine")
    }

    /// Sets whether the mirrored bodies are joined with the first ones.
    pub fn set_is_combine(&self, is_combine: bool) -> Result<()> {
        self.set_field("isCombine", is_combine)
    }
}

class!(MirrorFeature: Feature, MIRROR_FEATURE);

pub static MIRROR_FEATURE: Class = table!(fusion, "MirrorFeature", Some(&FEATURE), &[]);
