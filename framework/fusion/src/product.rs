// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::application::PRODUCT;
use crate::base::{class, numbers};
use crate::collection::pick;
use crate::interference::analyze;
use crate::table::table;
use crate::table::{Class, call, get, get_set, number};
use crate::{
    Appearances, BASE, Base, Collection, Component, Components, Error, ExportManager, FusionUnitsManager, Give,
    InterferenceInput, InterferenceResults, Item, Object, ObjectCollection, Product, Result, Take, UserParameters,
    Value,
};
use design::{Bearer, GroupId, Intent, Session, Thing};

class!(Design: Product, DESIGN);

pub static DESIGN: Class = table!(
    fusion,
    "Design",
    Some(&PRODUCT),
    &[
        call("activateRootComponent", &[], |o, _| Design::of(o).activate_root_component().give()),
        get("allComponents", |o| Design::of(o).all_components().give()),
        call("analyzeInterference", &["input"], |o, a| Design::of(o).analyze_interference(&a.at(0)?).give()),
        get("appearances", |o| Design::of(o).appearances().give()),
        call("computeAll", &[], |o, _| Design::of(o).compute_all().give()),
        call("createInterferenceInput", &["entities"], |o, a| {
            Design::of(o).create_interference_input(&a.at(0)?).give()
        }),
        get_set(
            "designIntent",
            |o| Design::of(o).design_intent().give(),
            |o, a| Design::of(o).set_design_intent(a.at(0)?),
        ),
        get_set("designType", |o| Design::of(o).design_type().give(), |o, a| Design::of(o).set_design_type(a.at(0)?)),
        get("exportManager", |o| Design::of(o).export_manager().give()),
        call("findEntityByToken", &["entityToken"], |o, a| Design::of(o)
            .find_entity_by_token(&a.at::<String>(0)?)
            .give()),
        get("fusionUnitsManager", |o| Design::of(o).fusion_units_manager().give()),
        get("materials", |o| Design::of(o).materials().give()),
        get("rootComponent", |o| Design::of(o).root_component().give()),
        get("snapshots", |o| Design::of(o).snapshots().give()),
        get("timeline", |o| Design::of(o).timeline().give()),
        get("userParameters", |o| Design::of(o).user_parameters().give())
    ],
);

impl Design {
    /// The component that holds everything.
    pub fn root_component(&self) -> Result<Component> {
        self.app()?.root()
    }

    /// The looks that the design has copied for itself.
    pub fn appearances(&self) -> Result<Appearances> {
        self.same()
    }

    /// The steps of the design in their order.
    pub fn timeline(&self) -> Result<Timeline> {
        self.same()
    }

    /// The numbers with a name that a program has given the design.
    pub fn user_parameters(&self) -> Result<UserParameters> {
        self.same()
    }

    /// "A specialized UnitsManager that can set the default length units and work with parameters." `unitsManager` gives
    /// the same one.
    pub fn fusion_units_manager(&self) -> Result<FusionUnitsManager> {
        self.same()
    }

    /// Every component of the design, also the root.
    pub fn all_components(&self) -> Result<Components> {
        self.same()
    }

    /// What writes files.
    pub fn export_manager(&self) -> Result<ExportManager> {
        self.same()
    }

    /// Whether there is a history. Setting it to direct throws the history away, and what was made stays.
    pub fn design_type(&self) -> Result<DesignTypes> {
        let parametric = self.app()?.read(|session| Ok(session.is_parametric()))?;
        Ok(if parametric { DesignTypes::ParametricDesignType } else { DesignTypes::DirectDesignType })
    }

    /// Sets whether the design keeps its steps.
    pub fn set_design_type(&self, design_type: DesignTypes) -> Result<()> {
        self.app()?.change(|session| session.set_parametric(design_type == DesignTypes::ParametricDesignType))
    }

    /// The kind of the document. A new one says that it is a part and still takes components, until this is set.
    pub fn design_intent(&self) -> Result<DesignIntentTypes> {
        Ok(match self.app()?.read(|session| Ok(session.intent()))? {
            Intent::Open | Intent::Part => DesignIntentTypes::PartDesignIntentType,
            Intent::Assembly => DesignIntentTypes::AssemblyDesignIntentType,
            Intent::Hybrid => DesignIntentTypes::HybridDesignIntentType,
        })
    }

    /// A part refuses a second component from then on, and a design that has some cannot become one.
    pub fn set_design_intent(&self, design_intent: DesignIntentTypes) -> Result<()> {
        let intent = match design_intent {
            DesignIntentTypes::PartDesignIntentType => Intent::Part,
            DesignIntentTypes::AssemblyDesignIntentType => Intent::Assembly,
            DesignIntentTypes::HybridDesignIntentType => Intent::Hybrid,
        };
        self.app()?.change(|session| session.set_intent(intent))
    }

    /// The bodies that are tested for room that they share.
    pub fn create_interference_input(&self, entities: &ObjectCollection) -> Result<InterferenceInput> {
        let input: InterferenceInput = self.other(Item::no_fields())?;
        input.set_field("areCoincidentFacesIncluded", false)?;
        input.set_field("_entities", entities.clone())?;
        Ok(input)
    }

    /// The room that bodies take up twice.
    pub fn analyze_interference(&self, input: &InterferenceInput) -> Result<InterferenceResults> {
        analyze(input)
    }
}

numbers!(
    DesignIntentTypes, DESIGN_INTENT_TYPES, fusion {
        PartDesignIntentType = 0,
        AssemblyDesignIntentType = 1,
        HybridDesignIntentType = 2,
    }
);

numbers!(
    DesignTypes, DESIGN_TYPES, fusion {
        DirectDesignType = 0,
        ParametricDesignType = 1,
    }
);

class!(
    /// Texts that a model keeps on a thing, by group and name.
    Attributes: Base, ATTRIBUTES
);

pub static ATTRIBUTES: Class = table!(
    core,
    "Attributes",
    Some(&BASE),
    &[
        call("add", &["groupName", "name", "value"], |o, a| {
            Attributes::of(o).add(&a.at::<String>(0)?, &a.at::<String>(1)?, &a.at::<String>(2)?).give()
        }),
        get("count", |o| Attributes::of(o).count().give()),
        call("item", &["index"], |o, a| Attributes::of(o).at(a.at(0)?).give()),
        call("itemByName", &["groupName", "name"], |o, a| {
            Attributes::of(o).item_by_name(&a.at::<String>(0)?, &a.at::<String>(1)?).give()
        }),
    ],
);

impl Collection for Attributes {
    type Part = Attribute;

    fn count(&self) -> Result<usize> {
        let on = self.bearer()?;
        self.all_known(on)?;
        self.app()?.read(|session| Ok(session.attributes(on).len()))
    }

    fn item(&self, index: usize) -> Result<Attribute> {
        let on = self.bearer()?;
        self.all_known(on)?;
        let (group, name) = self.app()?.read(|session| {
            let attribute = pick(&session.attributes(on), index)?;
            Ok((attribute.group.as_str().into(), attribute.name.as_str().into()))
        })?;
        self.other(Item::Attribute(on, group, name))
    }
}

impl Attributes {
    /// What they are written on. Refused for a face whose body has changed since it was asked for.
    fn bearer(&self) -> Result<Bearer> {
        Ok(match *self.0.item() {
            Item::Face(id, version, face) => {
                self.shape()?;
                Bearer::Face(id, version, face)
            }
            _ => self.thing()?.into(),
        })
    }

    /// Stops when more may be written on a face than we know of: see `Session::faces_followed`.
    fn all_known(&self, on: Bearer) -> Result<()> {
        let is_face = matches!(on, Bearer::Face(..));
        if is_face && !self.app()?.read(|session| Ok(session.faces_followed()))? {
            return Err(
                self.missing("the attributes of faces after a body that had some on its faces was changed", "fusion")
            );
        }
        Ok(())
    }

    /// An attribute that is already there gets the new text. An empty text is not kept, and the answer is None.
    pub fn add(&self, group_name: &str, name: &str, value: &str) -> Result<Option<Attribute>> {
        let on = self.bearer()?;
        let kept = self.app()?.change(|session| session.set_attribute(on, group_name, name, value))?;
        let attribute = Item::Attribute(on, group_name.into(), name.into());
        kept.then(|| self.other(attribute)).transpose()
    }

    /// The text with this name in this group, if there is one.
    pub fn item_by_name(&self, group_name: &str, name: &str) -> Result<Option<Attribute>> {
        let on = self.bearer()?;
        let there = self.app()?.read(|session| Ok(session.attribute(on, group_name, name).is_some()))?;
        if !there {
            self.all_known(on)?;
        }
        let attribute = Item::Attribute(on, group_name.into(), name.into());
        there.then(|| self.other(attribute)).transpose()
    }
}

class!(Attribute: Base, ATTRIBUTE);

pub static ATTRIBUTE: Class = table!(
    core,
    "Attribute",
    Some(&BASE),
    &[
        get("groupName", |o| Attribute::of(o).group_name().give()),
        get("name", |o| Attribute::of(o).name().give()),
        get_set("value", |o| Attribute::of(o).value().give(), |o, a| Attribute::of(o).set_value(&a.at::<String>(0)?)),
    ],
);

impl Attribute {
    fn place(&self) -> Result<(Bearer, &str, &str)> {
        match self.0.item() {
            Item::Attribute(on, group, name) => Ok((*on, group, name)),
            _ => Err(self.strange()),
        }
    }

    /// The name of the group that it belongs to.
    pub fn group_name(&self) -> Result<String> {
        Ok(self.place()?.1.to_string())
    }

    /// Its name inside its group.
    pub fn name(&self) -> Result<String> {
        Ok(self.place()?.2.to_string())
    }

    /// Its text.
    pub fn value(&self) -> Result<String> {
        let (on, group, name) = self.place()?;
        let find = |session: &Session| Ok(session.attribute(on, group, name).map(|attribute| attribute.value.clone()));
        let value = if self.is_valid()? { self.app()?.read(find)? } else { None };
        value.ok_or_else(|| Error::refused("the attribute was deleted, or the body of its face was changed"))
    }

    /// Sets its text.
    pub fn set_value(&self, value: &str) -> Result<()> {
        let (on, group, name) = self.place()?;
        self.app()?.change(|session| {
            if session.set_attribute(on, group, name, value)? {
                return Ok(());
            }
            // Fusion drops an empty text when it adds one. What it does here nobody has tried.
            Err(Error::missing("an empty text for an attribute that is there", "fusion"))
        })
    }
}

class!(
    /// The history, step by step.
    Timeline: Base, TIMELINE
);

pub static TIMELINE: Class = table!(
    fusion,
    "Timeline",
    Some(&BASE),
    &[
        get("count", |o| Timeline::of(o).count().give()),
        call("deleteAllAfterMarker", &[], |o, _| Timeline::of(o).delete_all_after_marker().give()),
        call("item", &["index"], |o, a| Timeline::of(o).at(a.at(0)?).give()),
        get("markerPosition", |o| Timeline::of(o).marker_position().give()),
        call("moveToBeginning", &[], |o, _| Timeline::of(o).move_to_beginning().give()),
        get("timelineGroups", |o| Timeline::of(o).timeline_groups().give())
    ],
);

impl Collection for Timeline {
    type Part = TimelineObject;

    fn count(&self) -> Result<usize> {
        self.app()?.read(|session| Ok(session.history().len()))
    }

    fn item(&self, index: usize) -> Result<TimelineObject> {
        let entry = self.app()?.read(|session| pick(session.history(), index))?;
        self.other(Item::Step(entry.thing))
    }
}

impl Timeline {
    /// The groups in which steps are folded together.
    pub fn timeline_groups(&self) -> Result<TimelineGroups> {
        self.same()
    }
}

class!(TimelineObject: Base, TIMELINE_OBJECT);

pub static TIMELINE_OBJECT: Class = table!(
    fusion,
    "TimelineObject",
    Some(&BASE),
    &[
        get("entity", |o| TimelineObject::of(o).entity().give()),
        get("index", |o| TimelineObject::of(o).index().give()),
        get_set(
            "name",
            |o| TimelineObject::of(o).name().give(),
            |o, a| TimelineObject::of(o).set_name(&a.at::<String>(0)?),
        ),
        get("parentGroup", |o| TimelineObject::of(o).parent_group().give())
    ],
);

impl TimelineObject {
    pub(crate) fn step(&self) -> Result<Thing> {
        match self.0.item() {
            Item::Step(thing) => Ok(*thing),
            _ => Err(self.strange()),
        }
    }

    fn group(&self) -> Option<GroupId> {
        match self.0.item() {
            Item::Group(id) => Some(*id),
            _ => None,
        }
    }

    /// The feature, sketch or plane that this step made.
    pub fn entity(&self) -> Result<Base> {
        self.object_of(self.step()?)
    }

    /// Its name, as the browser shows it.
    pub fn name(&self) -> Result<String> {
        if let Some(id) = self.group() {
            return self.app()?.read(|session| Ok(session.group(id)?.name.clone()));
        }
        let thing = self.step()?;
        self.app()?.read(|session| session.name(thing))
    }

    /// Sets its name, as the browser shows it.
    pub fn set_name(&self, name: &str) -> Result<()> {
        if let Some(id) = self.group() {
            return self.app()?.change(|session| {
                session.group_mut(id)?.name = name.to_string();
                Ok(())
            });
        }
        let thing = self.step()?;
        self.app()?.change(|session| session.rename(thing, name))
    }

    /// The group that the step is folded into, if any.
    pub fn parent_group(&self) -> Result<Option<TimelineGroup>> {
        if self.group().is_some() {
            return Ok(None);
        }
        let thing = self.step()?;
        let group = self.app()?.read(|session| Ok(session.entry(thing).and_then(|entry| entry.group)))?;
        group.map(|id| self.other(Item::Group(id))).transpose()
    }
}

class!(TimelineGroups: Base, TIMELINE_GROUPS);

pub static TIMELINE_GROUPS: Class = table!(
    fusion,
    "TimelineGroups",
    Some(&BASE),
    &[
        call("add", &["startIndex", "endIndex"], |o, a| TimelineGroups::of(o).add(a.at(0)?, a.at(1)?).give()),
        get("count", |o| TimelineGroups::of(o).count().give()),
        call("item", &["index"], |o, a| TimelineGroups::of(o).at(a.at(0)?).give()),
    ],
);

impl Collection for TimelineGroups {
    type Part = TimelineGroup;

    fn count(&self) -> Result<usize> {
        self.app()?.read(|session| Ok(session.groups().len()))
    }

    fn item(&self, index: usize) -> Result<TimelineGroup> {
        let group = self.app()?.read(|session| pick(&session.groups(), index))?;
        self.other(Item::Group(group))
    }
}

impl TimelineGroups {
    /// Puts the steps from one number to another, both included, into a group.
    pub fn add(&self, start_index: i64, end_index: i64) -> Result<TimelineGroup> {
        let group = self.app()?.change(|session| match (usize::try_from(start_index), usize::try_from(end_index)) {
            (Ok(first), Ok(last)) => session.add_group(first, last),
            _ => Err(Error::refused("these entries of the history cannot be grouped")),
        })?;
        self.other(Item::Group(group))
    }
}

class!(TimelineGroup: TimelineObject, TIMELINE_GROUP);

pub static TIMELINE_GROUP: Class = table!(
    fusion,
    "TimelineGroup",
    Some(&TIMELINE_OBJECT),
    &[
        get("count", |o| TimelineGroup::of(o).count().give()),
        get_set(
            "isCollapsed",
            |o| TimelineGroup::of(o).is_collapsed().give(),
            |o, a| TimelineGroup::of(o).set_is_collapsed(a.at(0)?),
        )
    ],
);

impl TimelineGroup {
    pub(crate) fn group_id(&self) -> Result<GroupId> {
        match self.0.item() {
            Item::Group(id) => Ok(*id),
            _ => Err(self.strange()),
        }
    }

    /// Whether the group is folded together.
    pub fn is_collapsed(&self) -> Result<bool> {
        let id = self.group_id()?;
        self.app()?.read(|session| Ok(session.group(id)?.collapsed))
    }

    /// Sets whether the group is folded together.
    pub fn set_is_collapsed(&self, is_collapsed: bool) -> Result<()> {
        let id = self.group_id()?;
        self.app()?.change(|session| {
            session.group_mut(id)?.collapsed = is_collapsed;
            Ok(())
        })
    }
}
