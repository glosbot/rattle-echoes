// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Appearances and materials.

use crate::calls::*;

classes! {
    MaterialLibraries: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> MaterialLibrary;
        call item_by_name "itemByName"(name: &str) -> Option<MaterialLibrary>;
        each items "items" -> Vec<MaterialLibrary>;
    }

    MaterialLibrary: Thing {
        read appearances "appearances" -> Appearances;
        read materials "materials" -> Materials;
        read name "name" -> String;
    }

    /// The looks of a library or of the design.
    Appearances: Thing {
        /// A look of the design's own that starts as a copy.
        call add_by_copy "addByCopy"(appearance_to_copy: &Appearance, name: &str) -> Appearance;
        read count "count" -> usize;
        /// None when there are not so many.
        call find "item"(index: usize) -> Option<Appearance>;
        call item "item"(index: usize) -> Appearance;
        call item_by_name "itemByName"(name: &str) -> Option<Appearance>;
    }

    Appearance: Thing {
        read appearance_properties "appearanceProperties" -> Properties;
        read name "name" -> String;
    }

    /// What can be set on a look or a material.
    Properties: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> Property;
        /// By the name that Autodesk's files use, for example `opaque_albedo`.
        call item_by_id "itemById"(id: &str) -> Option<Property>;
        each items "items" -> Vec<Property>;
    }

    Property: Thing {
        read is_read_only "isReadOnly" -> bool;
        read name "name" -> String;
    }

    AppearanceTexture: Thing {}

    AppearanceTextureProperty: Property {
        read value "value" -> AppearanceTexture;
    }

    BooleanProperty: Property {
        read value "value" -> bool;
    }

    ChoiceProperty: Property {
        read value "value" -> String;
    }

    ColorProperty: Property {
        read has_connected_texture "hasConnectedTexture" -> bool;
        read value "value" -> Color;
        set set_value "value"(value: &Color);
    }

    FilenameProperty: Property {
        read value "value" -> String;
    }

    FloatProperty: Property {
        read units "units" -> String;
        read value "value" -> f64;
        set set_value "value"(value: f64);
    }

    IntegerProperty: Property {
        read value "value" -> i64;
    }

    StringProperty: Property {
        read value "value" -> String;
        set set_value "value"(value: &str);
    }

    /// The materials of a library or of the design.
    Materials: Thing {
        call add_by_copy "addByCopy"(material_to_copy: &Material, name: &str) -> Material;
        read count "count" -> usize;
        call item "item"(index: usize) -> Material;
        call item_by_name "itemByName"(name: &str) -> Option<Material>;
    }

    Material: Thing {
        read material_properties "materialProperties" -> Properties;
        read name "name" -> String;
    }
}
