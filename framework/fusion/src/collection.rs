// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::table::table;
use crate::table::{Class, call, call_class, get};
use crate::{BASE, Base, Error, Give, Item, Object, Result, Take};

/// Things that can be counted: the bodies of a component, the faces of a body, the lines of a sketch.
pub trait Collection: Object {
    /// What it is a collection of.
    type Part: Object;

    /// How many there are.
    fn count(&self) -> Result<usize>;

    /// The parts count from 0. A number past the end is an error here. By name Fusion gives None for it, see `at`.
    fn item(&self, index: usize) -> Result<Self::Part>;

    /// What `item` does when it is called by name.
    fn at(&self, index: i64) -> Result<Option<Self::Part>> {
        match usize::try_from(index) {
            Ok(index) if index < self.count()? => self.item(index).map(Some),
            _ => Ok(None),
        }
    }

    /// All of them, in their order.
    fn all(&self) -> Result<Vec<Self::Part>> {
        (0..self.count()?).map(|index| self.item(index)).collect()
    }
}

/// What a function was given that takes one object or a collection of them.
pub(crate) fn several(given: &Base) -> Result<Vec<Base>> {
    ObjectCollection::cast(given).map_or_else(|| Ok(vec![given.clone()]), |list| list.all())
}

/// Picks one from a list and says it when there are not that many.
pub(crate) fn pick<T: Clone>(list: &[T], index: usize) -> Result<T> {
    Ok(list[inside(index, list.len())? as usize].clone())
}

/// The same for things that are not in a list: their number, once it is known that there are that many.
pub(crate) fn inside(index: usize, count: usize) -> Result<u32> {
    if index < count {
        return Ok(index as u32);
    }
    Err(Error::refused(format!("there is no item {index}: there are {count}")))
}

class!(
    /// A list that is made by the model. It is no plain Python list: see `Take` for lists.
    ObjectCollection: Base, OBJECT_COLLECTION
);

pub static OBJECT_COLLECTION: Class = table!(
    core,
    "ObjectCollection",
    Some(&BASE),
    &[
        call("add", &["item"], |o, a| ObjectCollection::of(o).add(&a.at::<Base>(0)?).give()),
        get("count", |o| ObjectCollection::of(o).count().give()),
        call_class("create", &[], |_, _, _| ObjectCollection::create().give()),
        call("item", &["index"], |o, a| ObjectCollection::of(o).at(a.at(0)?).give()),
    ],
);

impl Collection for ObjectCollection {
    type Part = Base;

    fn count(&self) -> Result<usize> {
        Ok(self.list()?.borrow().len())
    }

    fn item(&self, index: usize) -> Result<Base> {
        Base::take(&pick(&self.list()?.borrow(), index)?)
    }
}

impl ObjectCollection {
    /// An empty list.
    pub fn create() -> Result<ObjectCollection> {
        Ok(ObjectCollection::of(&Base::free::<ObjectCollection>(Item::list(Vec::new()))))
    }

    /// True when it was added.
    pub fn add(&self, item: &impl Object) -> Result<bool> {
        self.list()?.borrow_mut().push(item.as_value());
        Ok(true)
    }
}
