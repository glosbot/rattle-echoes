// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::collection::pick;
use crate::table::table;
use crate::table::{Class, call, get, get_set};
use crate::{Attributes, BASE, Base, Collection, Give, Item, Object, Occurrence, Result, Take};
use design::JointId;

class!(
    /// The joints that hold parts where they stood when the joint was made.
    AsBuiltJoints: Base, AS_BUILT_JOINTS
);

pub static AS_BUILT_JOINTS: Class = table!(
    fusion,
    "AsBuiltJoints",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| AsBuiltJoints::of(o).add(&a.at(0)?).give()),
        get("count", |o| AsBuiltJoints::of(o).count().give()),
        call("createInput", &["occurrenceOne", "occurrenceTwo", "geometry?"], |o, a| {
            AsBuiltJoints::of(o).create_input(&a.at(0)?, &a.at(1)?, a.option::<JointGeometry>(2)?.as_ref()).give()
        }),
        call("item", &["index"], |o, a| AsBuiltJoints::of(o).at(a.at(0)?).give())
    ],
);

impl AsBuiltJoints {
    /// What `add` needs: the two parts and, for a joint with a motion, the place where they meet.
    pub fn create_input(
        &self,
        occurrence_one: &Occurrence,
        occurrence_two: &Occurrence,
        geometry: Option<&JointGeometry>,
    ) -> Result<AsBuiltJointInput> {
        let input: AsBuiltJointInput = self.other(Item::no_fields())?;
        input.set_field("occurrenceOne", occurrence_one.clone())?;
        input.set_field("occurrenceTwo", occurrence_two.clone())?;
        input.set_field("geometry", geometry.cloned())?;
        Ok(input)
    }

    /// Always a rigid one, as Fusion makes it when nobody chose a motion.
    pub fn add(&self, input: &AsBuiltJointInput) -> Result<AsBuiltJoint> {
        self.not_through("AsBuiltJoints.add")?;
        if input.geometry()?.is_some() {
            return Err(self.missing("AsBuiltJoints.add with a geometry", "design"));
        }
        let component = self.component_id()?;
        let paths = [input.occurrence_one()?.path()?, input.occurrence_two()?.path()?];
        let id = self.app()?.change(|session| {
            let places = [session.path_matrix(&paths[0])?, session.path_matrix(&paths[1])?];
            let joint = design::Joint::as_built([0, 1], places, Vec::new())?;
            session.add_joint(component, "Rigid", paths, joint, true)
        })?;
        self.other(Item::Joint(id))
    }
}

impl Collection for AsBuiltJoints {
    type Part = AsBuiltJoint;

    fn count(&self) -> Result<usize> {
        Ok(self.joint_ids(true)?.len())
    }

    fn item(&self, index: usize) -> Result<AsBuiltJoint> {
        self.other(Item::Joint(pick(&self.joint_ids(true)?, index)?))
    }
}

/// What joints of both kinds have in common.
impl Base {
    /// The joints between the parts of this component that are as built, or those that are not.
    pub(crate) fn joint_ids(&self, as_built: bool) -> Result<Vec<JointId>> {
        let component = self.component_id()?;
        self.app()?.read(|session| {
            let mut ids = session.component(component)?.joints.clone();
            ids.retain(|id| session.joint(*id).is_ok_and(|node| node.as_built == as_built));
            Ok(ids)
        })
    }

    /// The first or the second part of a joint, seen from the component around it. None when it is that component.
    pub(crate) fn joint_part(&self, which: usize) -> Result<Option<Occurrence>> {
        let Item::Joint(id) = *self.item() else {
            return Err(self.strange());
        };
        let path = self.app()?.read(|session| Ok(session.joint(id)?.paths[which].clone()))?;
        if path.is_empty() { Ok(None) } else { Occurrence::at_end(self, &path).map(Some) }
    }
}

class!(AsBuiltJointInput: Base, AS_BUILT_JOINT_INPUT);

pub static AS_BUILT_JOINT_INPUT: Class = table!(
    fusion,
    "AsBuiltJointInput",
    Some(&BASE),
    &[
        get_set(
            "geometry",
            |o| AsBuiltJointInput::of(o).geometry().give(),
            |o, a| AsBuiltJointInput::of(o).set_geometry(&a.at(0)?),
        ),
        get_set(
            "occurrenceOne",
            |o| AsBuiltJointInput::of(o).occurrence_one().give(),
            |o, a| AsBuiltJointInput::of(o).set_occurrence_one(&a.at(0)?),
        ),
        get_set(
            "occurrenceTwo",
            |o| AsBuiltJointInput::of(o).occurrence_two().give(),
            |o, a| AsBuiltJointInput::of(o).set_occurrence_two(&a.at(0)?),
        ),
    ],
);

impl AsBuiltJointInput {
    /// The first of the two parts.
    pub fn occurrence_one(&self) -> Result<Occurrence> {
        self.field("occurrenceOne")
    }

    /// Takes another first part.
    pub fn set_occurrence_one(&self, occurrence_one: &Occurrence) -> Result<()> {
        self.set_field("occurrenceOne", occurrence_one.clone())
    }

    /// The second of the two parts.
    pub fn occurrence_two(&self) -> Result<Occurrence> {
        self.field("occurrenceTwo")
    }

    /// Takes another second part.
    pub fn set_occurrence_two(&self, occurrence_two: &Occurrence) -> Result<()> {
        self.set_field("occurrenceTwo", occurrence_two.clone())
    }

    /// The place where the parts meet. None for a rigid joint.
    pub fn geometry(&self) -> Result<Option<JointGeometry>> {
        self.field("geometry")
    }

    /// Sets the place where the parts meet.
    pub fn set_geometry(&self, geometry: &JointGeometry) -> Result<()> {
        self.set_field("geometry", geometry.clone())
    }
}

class!(
    /// The as-built joints that hold one occurrence.
    AsBuiltJointList: Base, AS_BUILT_JOINT_LIST
);

pub static AS_BUILT_JOINT_LIST: Class = table!(
    fusion,
    "AsBuiltJointList",
    Some(&BASE),
    &[
        get("count", |o| AsBuiltJointList::of(o).count().give()),
        call("item", &["index"], |o, a| AsBuiltJointList::of(o).at(a.at(0)?).give()),
    ],
);

impl Collection for AsBuiltJointList {
    type Part = AsBuiltJoint;

    fn count(&self) -> Result<usize> {
        Ok(self.list()?.borrow().len())
    }

    fn item(&self, index: usize) -> Result<AsBuiltJoint> {
        AsBuiltJoint::take(&pick(&self.list()?.borrow(), index)?)
    }
}

class!(
    /// It holds its parts where they stood when it was made.
    AsBuiltJoint: Base, AS_BUILT_JOINT
);

pub static AS_BUILT_JOINT: Class = table!(
    fusion,
    "AsBuiltJoint",
    Some(&BASE),
    &[
        get("attributes", |o| AsBuiltJoint::of(o).attributes().give()),
        get("name", |o| AsBuiltJoint::of(o).name().give()),
        get("occurrenceOne", |o| AsBuiltJoint::of(o).occurrence_one().give()),
        get("occurrenceTwo", |o| AsBuiltJoint::of(o).occurrence_two().give())
    ]
);

impl AsBuiltJoint {
    /// "The collection of attributes associated with this as-built joint."
    pub fn attributes(&self) -> Result<Attributes> {
        self.same()
    }

    /// The name in the browser, such as `Rigid1`.
    pub fn name(&self) -> Result<String> {
        self.thing_name()
    }

    /// None when it is the component around the joint.
    pub fn occurrence_one(&self) -> Result<Option<Occurrence>> {
        self.joint_part(0)
    }

    /// None when it is the component around the joint.
    pub fn occurrence_two(&self) -> Result<Option<Occurrence>> {
        self.joint_part(1)
    }
}

class!(JointGeometry: Base, JOINT_GEOMETRY);

pub static JOINT_GEOMETRY: Class = table!(fusion, "JointGeometry", Some(&BASE), &[]);
