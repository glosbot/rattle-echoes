// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::collection::pick;
use crate::palette::Named;
use crate::table::table;
use crate::table::{Class, call, get};
use crate::{BASE, Base, Collection, Give, Item, MaterialLibrary, Object, Properties, Result};
use material::Material as Stuff;

impl MaterialLibrary {
    /// The materials.
    pub fn materials(&self) -> Result<Materials> {
        self.same()
    }
}

class!(
    /// The materials of a library or of the design.
    Materials: Base, MATERIALS
);

pub static MATERIALS: Class = table!(
    core,
    "Materials",
    Some(&BASE),
    &[
        call("addByCopy", &["materialToCopy", "name"], |o, a| Materials::of(o)
            .add_by_copy(&a.at(0)?, &a.at::<String>(1)?)
            .give()),
        get("count", |o| Materials::of(o).count().give()),
        call("item", &["index"], |o, a| Materials::of(o).at(a.at(0)?).give()),
        call("itemByName", &["name"], |o, a| Materials::of(o).item_by_name(&a.at::<String>(0)?).give())
    ]
);

impl Collection for Materials {
    type Part = Material;

    fn count(&self) -> Result<usize> {
        self.app()?.palette(|palette| Ok(self.held::<Stuff>(palette)?.len()))
    }

    fn item(&self, index: usize) -> Result<Material> {
        let material = self.app()?.palette(|palette| pick(&self.held::<Stuff>(palette)?, index))?;
        self.other(Item::Material(material))
    }
}

impl Materials {
    /// A material of the design's own that starts as a copy. Refused when the design has one of this name already.
    pub fn add_by_copy(&self, material_to_copy: &Material, name: &str) -> Result<Material> {
        self.of_design()?;
        let material = material_to_copy.material()?;
        self.other(Item::Material(self.app()?.change_palette(|palette| palette.copy_material(material, name))?))
    }

    /// None when the design has no material of this name. For a library it is an error, as with looks.
    pub fn item_by_name(&self, name: &str) -> Result<Option<Material>> {
        let material = self.app()?.palette(|palette| self.held_by_name::<Stuff>(palette, name))?;
        material.map(|material| self.other(Item::Material(material))).transpose()
    }
}

class!(Material: Base, MATERIAL);

pub static MATERIAL: Class = table!(
    core,
    "Material",
    Some(&BASE),
    &[
        get("materialProperties", |o| Material::of(o).material_properties().give()),
        get("name", |o| Material::of(o).name().give())
    ]
);

impl Material {
    /// Its weight, strength and the like, by name.
    pub fn material_properties(&self) -> Result<Properties> {
        self.same()
    }

    /// The name of the material.
    pub fn name(&self) -> Result<String> {
        Ok(self.material()?.name.to_string())
    }

    pub(crate) fn material(&self) -> Result<&Named> {
        match self.item() {
            Item::Material(material) => Ok(material),
            _ => Err(self.strange()),
        }
    }
}
