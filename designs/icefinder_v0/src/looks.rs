// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The colours of the bodies. They only help the eye: a body that cannot get its colour stays as it is, and the build
//! goes on.

use cad::*;
use fusion::Object;

/// A colour and the name under which the document keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    name: String,
    rgb: [i64; 3],
}

impl Look {
    /// The black PETG of all printed parts but the Face.
    pub fn black_petg() -> Look {
        Look { name: "IF0_PETG_BLACK".into(), rgb: [24, 24, 26] }
    }

    /// The deep blue resin of the Face.
    pub fn blue_resin() -> Look {
        Look { name: "IF0_RESIN_DEEPBLUE".into(), rgb: [18, 42, 128] }
    }

    /// The brass of the screws and inserts at the front.
    pub fn front_brass() -> Look {
        Look { name: "IF0_FRONT_BRASS".into(), rgb: [205, 160, 60] }
    }

    /// A colour that is named after itself.
    pub fn plain(rgb: [i64; 3]) -> Look {
        let [red, green, blue] = rgb;
        Look { name: format!("IF0_{red:02X}{green:02X}{blue:02X}"), rgb }
    }
}

/// Gives a body its colour. Says whether that went well.
pub fn paint(body: &BRepBody, look: &Look) -> Result<bool> {
    let painted = attempt(color(body, look))?;
    Ok(painted == Some(true))
}

fn color(body: &BRepBody, look: &Look) -> Result<bool> {
    let design = body.parent_component()?.parent_design()?;
    let appearance = match named(&design, &look.name)? {
        Some(appearance) => appearance,
        None => {
            let libraries = Application::get(body.thing())?.material_libraries()?;
            let Some(pattern) = opaque_pattern(&libraries)? else { return Ok(false) };
            let appearance = design.appearances()?.add_by_copy(&pattern, &look.name)?;
            tint(&appearance, look.rgb)?;
            appearance
        }
    };
    body.set_appearance(&appearance)?;
    Ok(true)
}

fn named(design: &Design, name: &str) -> Result<Option<Appearance>> {
    for i in 0..design.appearances()?.count()? {
        if design.appearances()?.item(i)?.name()? == name {
            return Ok(Some(design.appearances()?.item(i)?));
        }
    }
    Ok(None)
}

fn opaque_pattern(libraries: &MaterialLibraries) -> Result<Option<Appearance>> {
    for i in 0..libraries.count()? {
        let library = libraries.item(i)?;
        for j in 0..library.appearances()?.count()? {
            let candidate = library.appearances()?.item(j)?;
            let name = candidate.name()?.to_lowercase();
            if name.contains("generic") || name.contains("opaque") {
                return Ok(Some(candidate));
            }
        }
    }
    Ok(None)
}

/// Gives the first property that is a colour another one.
fn tint(appearance: &Appearance, [red, green, blue]: [i64; 3]) -> Result<()> {
    for i in 0..appearance.appearance_properties()?.count()? {
        let property = appearance.appearance_properties()?.item(i)?;
        if property.thing().base().is_a(fusion::ColorProperty::class()) {
            let color = ColorProperty::wrap(property.thing().clone());
            return color.set_value(&Color::create(red, green, blue, 255)?);
        }
    }
    Ok(())
}

/// What the name of a look holds that light goes through, the better choice first.
const CLEAR: [&str; 4] = ["plastic - translucent matte", "plastic - translucent", "translucent", "clear"];

/// Lets light through a body. Without such a look in the libraries it gets a light colour and is seen through.
pub fn paint_clear(body: &BRepBody) -> Result<()> {
    attempt(clear(body))?;
    Ok(())
}

fn clear(body: &BRepBody) -> Result<()> {
    const NAME: &str = "IF0_PETG_CLEAR";
    let design = body.parent_component()?.parent_design()?;
    let appearance = match named(&design, NAME)? {
        Some(appearance) => appearance,
        None => {
            let libraries = Application::get(body.thing())?.material_libraries()?;
            let Some(pattern) = clear_pattern(&libraries)? else {
                paint(body, &Look { name: format!("{NAME}_OPAQUE"), rgb: [214, 232, 242] })?;
                return body.set_opacity(0.55);
            };
            let appearance = design.appearances()?.add_by_copy(&pattern, NAME)?;
            // The original keeps the name of the pattern in its record of the build.
            pattern.name()?;
            appearance
        }
    };
    body.set_appearance(&appearance)
}

fn clear_pattern(libraries: &MaterialLibraries) -> Result<Option<Appearance>> {
    for wanted in CLEAR {
        for i in 0..libraries.count()? {
            let library = libraries.item(i)?;
            for j in 0..library.appearances()?.count()? {
                let candidate = library.appearances()?.item(j)?;
                if candidate.name()?.to_lowercase().contains(wanted) {
                    return Ok(Some(candidate));
                }
            }
        }
    }
    Ok(None)
}
