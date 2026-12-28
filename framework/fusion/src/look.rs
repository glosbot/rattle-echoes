// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::collection::{inside, pick};
use crate::palette::{Kept, Named, Palette};
use crate::table::table;
use crate::table::{Class, call, call_class, get, get_set};
use crate::{BASE, Base, Collection, Error, Give, Item, Object, Properties, Result};
use material::Look;

/// The names of the libraries that the designs ask for. All three hold the whole of our library.
const LIBRARIES: [&str; 3] = ["Fusion Appearance Library", "Fusion 360 Appearance Library", "Fusion Material Library"];

class!(MaterialLibraries: Base, MATERIAL_LIBRARIES);

pub static MATERIAL_LIBRARIES: Class = table!(
    core,
    "MaterialLibraries",
    Some(&BASE),
    &[
        get("count", |o| MaterialLibraries::of(o).count().give()),
        call("item", &["index"], |o, a| MaterialLibraries::of(o).at(a.at(0)?).give()),
        call("itemByName", &["name"], |o, a| MaterialLibraries::of(o).item_by_name(&a.at::<String>(0)?).give()),
    ],
);

impl Collection for MaterialLibraries {
    type Part = MaterialLibrary;

    fn count(&self) -> Result<usize> {
        Ok(LIBRARIES.len())
    }

    fn item(&self, index: usize) -> Result<MaterialLibrary> {
        inside(index, LIBRARIES.len())?;
        self.other(Item::Library(index))
    }
}

impl MaterialLibraries {
    /// The one with this name, if there is one.
    pub fn item_by_name(&self, name: &str) -> Result<Option<MaterialLibrary>> {
        LIBRARIES.iter().position(|library| *library == name).map(|index| self.item(index)).transpose()
    }
}

class!(MaterialLibrary: Base, MATERIAL_LIBRARY);

pub static MATERIAL_LIBRARY: Class = table!(
    core,
    "MaterialLibrary",
    Some(&BASE),
    &[
        get("appearances", |o| MaterialLibrary::of(o).appearances().give()),
        get("materials", |o| MaterialLibrary::of(o).materials().give()),
        get("name", |o| MaterialLibrary::of(o).name().give())
    ],
);

impl MaterialLibrary {
    /// The name of the library.
    pub fn name(&self) -> Result<String> {
        match self.item() {
            Item::Library(index) => pick(&LIBRARIES, *index).map(str::to_string),
            _ => Err(self.strange()),
        }
    }

    /// The looks.
    pub fn appearances(&self) -> Result<Appearances> {
        self.same()
    }
}

class!(
    /// The looks of a library or of the design.
    Appearances: Base, APPEARANCES
);

pub static APPEARANCES: Class = table!(
    core,
    "Appearances",
    Some(&BASE),
    &[
        call("addByCopy", &["appearanceToCopy", "name"], |o, a| {
            Appearances::of(o).add_by_copy(&a.at(0)?, &a.at::<String>(1)?).give()
        }),
        get("count", |o| Appearances::of(o).count().give()),
        call("item", &["index"], |o, a| Appearances::of(o).at(a.at(0)?).give()),
        call("itemByName", &["name"], |o, a| Appearances::of(o).item_by_name(&a.at::<String>(0)?).give()),
    ],
);

impl Collection for Appearances {
    type Part = Appearance;

    fn count(&self) -> Result<usize> {
        self.app()?.palette(|palette| Ok(self.held::<Look>(palette)?.len()))
    }

    /// Which look of a library comes first is assumed; the order of the others is that of our library.
    fn item(&self, index: usize) -> Result<Appearance> {
        let look = self.app()?.change_palette(|palette| {
            let look = pick(&self.held::<Look>(palette)?, index)?;
            palette.found(&look, true);
            Ok(look)
        })?;
        self.other(Item::Look(look))
    }
}

impl Appearances {
    /// None when the design has no look of this name. For a library it is an error, because Fusion's own library may well
    /// have the look: then ours lacks an entry.
    pub fn item_by_name(&self, name: &str) -> Result<Option<Appearance>> {
        let look = self.app()?.change_palette(|palette| {
            let look = self.held_by_name::<Look>(palette, name)?;
            look.iter().for_each(|look| palette.found(look, false));
            Ok(look)
        })?;
        look.map(|look| self.other(Item::Look(look))).transpose()
    }

    /// A look of the design's own that starts as a copy. Refused when the design has one of this name already.
    pub fn add_by_copy(&self, appearance_to_copy: &Appearance, name: &str) -> Result<Appearance> {
        self.of_design()?;
        let look = appearance_to_copy.look()?;
        let copy = self.app()?.change_palette(|palette| palette.copy_look(look, name))?;
        self.uses(look)?;
        self.other(Item::Look(copy))
    }
}

class!(Appearance: Base, APPEARANCE);

pub static APPEARANCE: Class = table!(
    core,
    "Appearance",
    Some(&BASE),
    &[
        get("appearanceProperties", |o| Appearance::of(o).appearance_properties().give()),
        get("name", |o| Appearance::of(o).name().give()),
    ],
);

impl Appearance {
    /// The name of the look.
    pub fn name(&self) -> Result<String> {
        Ok(self.look()?.name.to_string())
    }

    pub(crate) fn look(&self) -> Result<&Named> {
        match self.item() {
            Item::Look(look) => Ok(look),
            _ => Err(self.strange()),
        }
    }

    /// Its colour, roughness and the like.
    pub fn appearance_properties(&self) -> Result<Properties> {
        self.same()
    }
}

/// Collections of looks and of materials are those of a library or those of the design.
impl Base {
    pub(crate) fn held<E: Kept>(&self, palette: &Palette) -> Result<Vec<Named>> {
        match self.item() {
            Item::Library(_) => Ok(palette.listed::<E>().to_vec()),
            Item::Design => Ok(palette.copies::<E>().to_vec()),
            _ => Err(self.strange()),
        }
    }

    pub(crate) fn held_by_name<E: Kept>(&self, palette: &Palette, name: &str) -> Result<Option<Named>> {
        let found = self.held::<E>(palette)?.into_iter().find(|named| *named.name == *name);
        match (found, self.item()) {
            (None, Item::Library(_)) => Err(Error::refused(format!(
                "our library of materials and looks has no {} that stands for Fusion's '{name}'",
                E::kind()
            ))),
            (found, _) => Ok(found),
        }
    }

    /// Writes into the report what is only assumed about a look that the design copies or puts on a part.
    pub(crate) fn uses(&self, look: &Named) -> Result<()> {
        let app = self.app()?;
        match app.palette(|palette| Ok(palette.assumed(look)))? {
            Some(what) => app.change(|session| {
                session.report.assume(what);
                Ok(())
            }),
            None => Ok(()),
        }
    }

    pub(crate) fn of_design(&self) -> Result<()> {
        match self.item() {
            Item::Design => Ok(()),
            Item::Library(_) => Err(Error::refused("a library cannot be changed, only the design's own list")),
            _ => Err(self.strange()),
        }
    }
}

class!(
    /// Four numbers from 0 to 255.
    Color: Base, COLOR
);

pub static COLOR: Class = table!(
    core,
    "Color",
    Some(&BASE),
    &[
        get_set("blue", |o| Color::of(o).blue().give(), |o, a| Color::of(o).set_blue(a.at(0)?)),
        call_class("create", &["red", "green", "blue", "opacity"], |_, _, a| {
            Color::create(a.at(0)?, a.at(1)?, a.at(2)?, a.at(3)?).give()
        }),
        get_set("green", |o| Color::of(o).green().give(), |o, a| Color::of(o).set_green(a.at(0)?)),
        get_set("opacity", |o| Color::of(o).opacity().give(), |o, a| Color::of(o).set_opacity(a.at(0)?)),
        get_set("red", |o| Color::of(o).red().give(), |o, a| Color::of(o).set_red(a.at(0)?)),
    ],
);

impl Color {
    /// How much red, from 0 to 255.
    pub fn red(&self) -> Result<i64> {
        self.field("red")
    }

    /// Sets how much red, from 0 to 255.
    pub fn set_red(&self, red: i64) -> Result<()> {
        self.set_field("red", red)
    }

    /// How much green, from 0 to 255.
    pub fn green(&self) -> Result<i64> {
        self.field("green")
    }

    /// Sets how much green, from 0 to 255.
    pub fn set_green(&self, green: i64) -> Result<()> {
        self.set_field("green", green)
    }

    /// How much blue, from 0 to 255.
    pub fn blue(&self) -> Result<i64> {
        self.field("blue")
    }

    /// Sets how much blue, from 0 to 255.
    pub fn set_blue(&self, blue: i64) -> Result<()> {
        self.set_field("blue", blue)
    }

    /// How much the colour covers what lies behind, from 0 to 255.
    pub fn opacity(&self) -> Result<i64> {
        self.field("opacity")
    }

    /// Sets how much the colour covers what lies behind, from 0 to 255.
    pub fn set_opacity(&self, opacity: i64) -> Result<()> {
        self.set_field("opacity", opacity)
    }

    /// A colour of red, green, blue and how much it covers, each from 0 to 255.
    pub fn create(red: i64, green: i64, blue: i64, opacity: i64) -> Result<Color> {
        let color = Color::of(&Base::free::<Color>(Item::no_fields()));
        color.set_red(red)?;
        color.set_green(green)?;
        color.set_blue(blue)?;
        color.set_opacity(opacity)?;
        Ok(color)
    }
}
