// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::collection::pick;
use crate::palette::{Named, Palette};
use crate::table::table;
use crate::table::{Class, call, get, get_set};
use crate::{BASE, Base, Collection, Color, Error, Give, Item, Object, Result};
use material::{Absorption, Colour, Look, Material, Property as Physical, Sourced, Stated, Status};

/// After how many millimetres a clear look has its inner colour when our library says nothing about it. Fusion's own
/// clear looks have 50 cm.
const CLEAR_MM: f64 = 500.0;
const WHITE: Colour = Colour([255; 3]);

/// One property of a look or of a material. Fusion's looks have more than these: here are those that our looks can keep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Setting {
    /// The colour of the surface. Its name in Fusion depends on what the look is made of.
    Colour(Kind),
    /// The colour that light takes on inside something clear.
    InnerColour,
    /// In centimetres: how far light goes until it has the inner colour.
    Distance,
    /// How much light bends when it enters something clear.
    Bending,
    /// How much more the shine is spread in one direction than in the other.
    Anisotropy,
    /// From 0 for a mirror to 1 for chalk.
    Roughness,
    /// A number of a material, like its weight.
    Physical(Physical),
    /// Words about it.
    Comments,
}

/// What a look is made of. Fusion gives each kind other properties.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Bare metal.
    Metal,
    /// Metallic paint: the metal lies below a clear coat.
    Coated,
    /// What one can look through.
    Clear,
    /// Everything else, also what lets some light through.
    Opaque,
}

impl Kind {
    fn of(look: &Look) -> Kind {
        match look.head.category.split('/').collect::<Vec<_>>()[..] {
            ["metal", ..] => Kind::Metal,
            ["glass", ..] | ["plastic", "clear"] => Kind::Clear,
            _ if look.metalness > 0.0 => Kind::Coated,
            _ => Kind::Opaque,
        }
    }
}

impl Setting {
    /// In the order of Fusion, which is that of the ids.
    fn of_look(look: &Look) -> Vec<Setting> {
        let kind = Kind::of(look);
        let mut settings = vec![Setting::Colour(kind), Setting::Anisotropy, Setting::Roughness];
        if kind == Kind::Clear {
            settings.extend([Setting::InnerColour, Setting::Distance, Setting::Bending]);
        }
        settings
    }

    /// The physical values that a design sets, and the comment.
    const OF_MATERIAL: [Setting; 7] = [
        Setting::Comments,
        Setting::Physical(Physical::Density),
        Setting::Physical(Physical::UltimateTensileStrength),
        Setting::Physical(Physical::YieldStrength),
        Setting::Physical(Physical::PoissonsRatio),
        Setting::Physical(Physical::ShearModulus),
        Setting::Physical(Physical::YoungsModulus),
    ];

    /// Fusion's name for programs. That of the inner colour, the distance and the bending follow Fusion's pattern; no
    /// design asks for them, so nobody has compared them with Fusion.
    fn id(self) -> &'static str {
        match self {
            Setting::Colour(Kind::Metal) => "metal_f0",
            Setting::Colour(Kind::Coated) => "layered_bottom_f0",
            Setting::Colour(Kind::Clear) => "surface_albedo",
            Setting::Colour(Kind::Opaque) => "opaque_albedo",
            Setting::InnerColour => "transparent_color",
            Setting::Distance => "transparent_distance",
            Setting::Bending => "transparent_ior",
            Setting::Anisotropy => "surface_anisotropy",
            Setting::Roughness => "surface_roughness",
            Setting::Physical(property) => mechanical(property).map_or("", |(id, _, _)| id),
            Setting::Comments => "physmat_Comments",
        }
    }

    /// Fusion's name for people. For physical values it is that of our library.
    fn name(self) -> &'static str {
        match self {
            Setting::Colour(_) | Setting::InnerColour => "Color",
            Setting::Distance => "Transparent Distance",
            Setting::Bending => "IOR",
            Setting::Anisotropy => "Anisotropy",
            Setting::Roughness => "Roughness",
            Setting::Physical(property) => property.name(),
            Setting::Comments => "Comments",
        }
    }
}

/// Fusion's name of a physical value, Fusion's unit, and how many of those make one of our library's unit.
fn mechanical(property: Physical) -> Option<(&'static str, &'static str, f64)> {
    Some(match property {
        Physical::Density => ("structural_Density", "KilogramPerCubicMeter", 1e3),
        Physical::YoungsModulus => ("structural_Young_modulus", "Kilopascal", 1e6),
        Physical::ShearModulus => ("structural_Shear_modulus", "Kilopascal", 1e6),
        Physical::PoissonsRatio => ("structural_Poisson_ratio", "Unitless", 1.0),
        Physical::YieldStrength => ("structural_Minimum_yield_stress", "Kilopascal", 1e3),
        Physical::UltimateTensileStrength => ("structural_Minimum_tensile_strength", "Kilopascal", 1e3),
        _ => return None,
    })
}

class!(
    /// What can be set on a look or a material.
    Properties: Base, PROPERTIES
);

pub static PROPERTIES: Class = table!(
    core,
    "Properties",
    Some(&BASE),
    &[
        get("count", |o| Properties::of(o).count().give()),
        call("item", &["index"], |o, a| Properties::of(o).at(a.at(0)?).give()),
        call("itemById", &["id"], |o, a| Properties::of(o).item_by_id(&a.at::<String>(0)?).give()),
    ],
);

impl Collection for Properties {
    type Part = Property;

    fn count(&self) -> Result<usize> {
        Ok(self.settings()?.len())
    }

    fn item(&self, index: usize) -> Result<Property> {
        self.property(pick(&self.settings()?, index)?)
    }
}

impl Properties {
    /// By the name that Autodesk's files use, for example `opaque_albedo`.
    pub fn item_by_id(&self, id: &str) -> Result<Option<Property>> {
        let setting = self.settings()?.into_iter().find(|setting| setting.id() == id);
        setting.map(|setting| self.property(setting)).transpose()
    }

    fn settings(&self) -> Result<Vec<Setting>> {
        match self.base().item() {
            Item::Look(look) => self.app()?.palette(|palette| Ok(Setting::of_look(palette.entry(&look.id)?))),
            Item::Material(_) => Ok(Setting::OF_MATERIAL.to_vec()),
            _ => Err(self.strange()),
        }
    }

    fn property(&self, setting: Setting) -> Result<Property> {
        let (Item::Look(owner) | Item::Material(owner)) = self.base().item() else { return Err(self.strange()) };
        let item = Item::Setting(owner.clone(), setting);
        Ok(match setting {
            Setting::Colour(_) | Setting::InnerColour => Property::of(self.other::<ColorProperty>(item)?.base()),
            Setting::Comments => Property::of(self.other::<StringProperty>(item)?.base()),
            _ => Property::of(self.other::<FloatProperty>(item)?.base()),
        })
    }
}

class!(Property: Base, PROPERTY);

pub static PROPERTY: Class = table!(
    core,
    "Property",
    Some(&BASE),
    &[get("isReadOnly", |o| Property::of(o).is_read_only().give()), get("name", |o| Property::of(o).name().give())]
);

impl Property {
    /// Its name, as Fusion's libraries write it.
    pub fn name(&self) -> Result<String> {
        Ok(self.setting()?.1.name().to_string())
    }

    /// True for what a library holds. A copy in the design can be changed.
    pub fn is_read_only(&self) -> Result<bool> {
        let (owner, setting) = self.setting()?;
        self.app()?.palette(|palette| {
            Ok(match setting {
                Setting::Physical(_) | Setting::Comments => !palette.is_copy::<Material>(&owner.id),
                _ => !palette.is_copy::<Look>(&owner.id),
            })
        })
    }

    /// The look or the material that has the property, and which property it is.
    fn setting(&self) -> Result<(&Named, Setting)> {
        match self.item() {
            Item::Setting(owner, setting) => Ok((owner, *setting)),
            _ => Err(self.strange()),
        }
    }
}

class!(AppearanceTexture: Base, APPEARANCE_TEXTURE);

pub static APPEARANCE_TEXTURE: Class = table!(core, "AppearanceTexture", Some(&BASE), &[]);

class!(AppearanceTextureProperty: Property, APPEARANCE_TEXTURE_PROPERTY);

pub static APPEARANCE_TEXTURE_PROPERTY: Class = table!(
    core,
    "AppearanceTextureProperty",
    Some(&PROPERTY),
    &[get("value", |o| AppearanceTextureProperty::of(o).value().give())],
);

impl AppearanceTextureProperty {
    /// The picture. Missing here: it ends the build.
    pub fn value(&self) -> Result<AppearanceTexture> {
        Err(self.missing("AppearanceTextureProperty.value", "fusion"))
    }
}

class!(BooleanProperty: Property, BOOLEAN_PROPERTY);

pub static BOOLEAN_PROPERTY: Class =
    table!(core, "BooleanProperty", Some(&PROPERTY), &[get("value", |o| BooleanProperty::of(o).value().give())]);

impl BooleanProperty {
    /// Whether it is on. Missing here: it ends the build.
    pub fn value(&self) -> Result<bool> {
        Err(self.missing("BooleanProperty.value", "fusion"))
    }
}

class!(ChoiceProperty: Property, CHOICE_PROPERTY);

pub static CHOICE_PROPERTY: Class =
    table!(core, "ChoiceProperty", Some(&PROPERTY), &[get("value", |o| ChoiceProperty::of(o).value().give())]);

impl ChoiceProperty {
    /// Which of its choices counts. Missing here: it ends the build.
    pub fn value(&self) -> Result<String> {
        Err(self.missing("ChoiceProperty.value", "fusion"))
    }
}

class!(ColorProperty: Property, COLOR_PROPERTY);

pub static COLOR_PROPERTY: Class = table!(
    core,
    "ColorProperty",
    Some(&PROPERTY),
    &[
        get("hasConnectedTexture", |o| ColorProperty::of(o).has_connected_texture().give()),
        get_set("value", |o| ColorProperty::of(o).value().give(), |o, a| ColorProperty::of(o).set_value(&a.at(0)?))
    ],
);

impl ColorProperty {
    /// None when a picture gives the colour. The opacity is that of the last colour that the design has set.
    pub fn value(&self) -> Result<Option<Color>> {
        let (owner, setting) = self.setting()?;
        let found = self.app()?.palette(|palette| {
            let look = palette.entry::<Look>(&owner.id)?;
            Ok(match setting {
                Setting::InnerColour => Some((inner(look).colour, 255.0)),
                _ if look.textures.colour.is_some() => None,
                Setting::Colour(Kind::Clear) => Some((look.colour, 255.0)),
                _ => Some((look.colour, (255.0 * (1.0 - look.transmission)).round())),
            })
        })?;
        let Some((Colour(rgb), opacity)) = found else { return Ok(None) };
        let [red, green, blue] = rgb.map(i64::from);
        Ok(Some(Color::create(red, green, blue, opacity as i64)?))
    }

    /// A plain colour takes the place of a picture. An opacity below 255 lets as much light through the look; 255 says
    /// nothing, because designs write it on looks that are clear.
    pub fn set_value(&self, value: &Color) -> Result<()> {
        let (owner, setting) = self.setting()?;
        let share = |number: i64| {
            u8::try_from(number).map_err(|_| Error::argument(format!("a colour goes from 0 to 255, not to {number}")))
        };
        let colour = Colour([share(value.red()?)?, share(value.green()?)?, share(value.blue()?)?]);
        let opacity = share(value.opacity()?)?;
        self.app()?.change_palette(|palette| {
            palette.change_look(owner, |look, through| match setting {
                Setting::InnerColour => look.absorption = Stated::This(Absorption { colour, ..inner(look) }),
                _ => {
                    look.set_colour(colour);
                    match opacity {
                        255 => look.transmission = through,
                        _ => look.set_alpha(opacity),
                    }
                }
            })
        })
    }

    /// True when a picture gives the colour.
    pub fn has_connected_texture(&self) -> Result<bool> {
        let (owner, setting) = self.setting()?;
        let has_picture = |palette: &Palette| Ok(palette.entry::<Look>(&owner.id)?.textures.colour.is_some());
        Ok(setting != Setting::InnerColour && self.app()?.palette(has_picture)?)
    }
}

class!(FilenameProperty: Property, FILENAME_PROPERTY);

pub static FILENAME_PROPERTY: Class =
    table!(core, "FilenameProperty", Some(&PROPERTY), &[get("value", |o| FilenameProperty::of(o).value().give())]);

impl FilenameProperty {
    /// The file, with its folder. Missing here: it ends the build.
    pub fn value(&self) -> Result<String> {
        Err(self.missing("FilenameProperty.value", "fusion"))
    }
}

class!(FloatProperty: Property, FLOAT_PROPERTY);

pub static FLOAT_PROPERTY: Class = table!(
    core,
    "FloatProperty",
    Some(&PROPERTY),
    &[
        get("units", |o| FloatProperty::of(o).units().give()),
        get_set("value", |o| FloatProperty::of(o).value().give(), |o, a| FloatProperty::of(o).set_value(a.at(0)?)),
    ],
);

impl FloatProperty {
    /// An error for a physical value that our library does not know.
    pub fn value(&self) -> Result<f64> {
        let (owner, setting) = self.setting()?;
        self.app()?.palette(|palette| {
            if let Setting::Physical(property) = setting {
                let (_, _, factor) = mechanical(property).ok_or_else(|| self.strange())?;
                let known = palette.entry::<Material>(&owner.id)?.get(property).value;
                return known.map(|value| value * factor).ok_or_else(|| {
                    Error::limit(format!("the library does not know the {} of '{}'", property.name(), owner.name))
                });
            }
            let look = palette.entry::<Look>(&owner.id)?;
            match setting {
                Setting::Anisotropy => Ok(look.anisotropy),
                Setting::Roughness => Ok(look.roughness),
                Setting::Distance => Ok(inner(look).distance_mm / 10.0),
                Setting::Bending => Ok(look.ior),
                _ => Err(self.strange()),
            }
        })
    }

    /// Refused when the value makes no sense, such as a roughness above 1.
    pub fn set_value(&self, value: f64) -> Result<()> {
        let (owner, setting) = self.setting()?;
        self.app()?.change_palette(|palette| {
            if let Setting::Physical(property) = setting {
                let (_, _, factor) = mechanical(property).ok_or_else(|| self.strange())?;
                let source = Some("set by the design".to_string());
                let value = Some(value / factor);
                let quantity = Sourced { value, status: Status::Provisional, source, note: None };
                return palette.change_material(owner, |material| material.set(property, quantity));
            }
            palette.change_look(owner, |look, _| match setting {
                Setting::Anisotropy => look.anisotropy = value,
                Setting::Roughness => look.set_roughness(value),
                Setting::Distance => {
                    look.absorption = Stated::This(Absorption { distance_mm: value * 10.0, ..inner(look) })
                }
                _ => look.ior = value,
            })
        })
    }

    /// Fusion's word for the unit of a physical value.
    pub fn units(&self) -> Result<String> {
        match self.setting()?.1 {
            Setting::Physical(property) => {
                let (_, unit, _) = mechanical(property).ok_or_else(|| self.strange())?;
                Ok(unit.to_string())
            }
            _ => Err(self.missing("the unit of a property of a look", "fusion")),
        }
    }
}

class!(IntegerProperty: Property, INTEGER_PROPERTY);

pub static INTEGER_PROPERTY: Class =
    table!(core, "IntegerProperty", Some(&PROPERTY), &[get("value", |o| IntegerProperty::of(o).value().give())]);

impl IntegerProperty {
    /// Its whole number. Missing here: it ends the build.
    pub fn value(&self) -> Result<i64> {
        Err(self.missing("IntegerProperty.value", "fusion"))
    }
}

class!(StringProperty: Property, STRING_PROPERTY);

pub static STRING_PROPERTY: Class = table!(
    core,
    "StringProperty",
    Some(&PROPERTY),
    &[get_set(
        "value",
        |o| StringProperty::of(o).value().give(),
        |o, a| StringProperty::of(o).set_value(&a.at::<String>(0)?)
    )],
);

impl StringProperty {
    /// The comment of a material: the note of its entry.
    pub fn value(&self) -> Result<String> {
        let (owner, _) = self.setting()?;
        self.app()?.palette(|palette| Ok(palette.entry::<Material>(&owner.id)?.head.note.clone().unwrap_or_default()))
    }

    /// Sets its text.
    pub fn set_value(&self, value: &str) -> Result<()> {
        let (owner, _) = self.setting()?;
        let note = (!value.is_empty()).then(|| value.to_string());
        self.app()?.change_palette(|palette| palette.change_material(owner, |material| material.head.note = note))
    }
}

/// How a clear look colours the light inside. Without an absorption it leaves the light as it is.
fn inner(look: &Look) -> Absorption {
    look.absorption.get().cloned().unwrap_or(Absorption { colour: WHITE, distance_mm: CLEAR_MM })
}
