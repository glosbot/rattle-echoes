// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::collection::pick;
use crate::table::table;
use crate::table::{Class, call, get};
use crate::{BASE, Base, Collection, Give, Item, Object, Occurrence, Result};

class!(
    /// The joints that move parts into place.
    Joints: Base, JOINTS
);

pub static JOINTS: Class = table!(
    fusion,
    "Joints",
    Some(&BASE),
    &[
        get("count", |o| Joints::of(o).count().give()),
        call("item", &["index"], |o, a| Joints::of(o).at(a.at(0)?).give())
    ]
);

impl Collection for Joints {
    type Part = Joint;

    fn count(&self) -> Result<usize> {
        Ok(self.joint_ids(false)?.len())
    }

    fn item(&self, index: usize) -> Result<Joint> {
        self.other(Item::Joint(pick(&self.joint_ids(false)?, index)?))
    }
}

class!(
    /// It has moved its parts to where it wants them.
    Joint: Base, JOINT
);

pub static JOINT: Class = table!(
    fusion,
    "Joint",
    Some(&BASE),
    &[
        get("name", |o| Joint::of(o).name().give()),
        get("occurrenceOne", |o| Joint::of(o).occurrence_one().give()),
        get("occurrenceTwo", |o| Joint::of(o).occurrence_two().give())
    ]
);

impl Joint {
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
