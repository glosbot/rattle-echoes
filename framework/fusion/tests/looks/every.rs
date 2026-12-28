// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What holds for every entry of a library, whichever it is.

use crate::{app, own_looks, rgba};
use fusion::*;

#[test]
fn every_name_leads_to_its_own_entry_and_comes_once() -> Result<()> {
    let app = app();
    let looks = Application::get(&app)?.material_libraries()?.item(0)?.appearances()?;
    let mut names = looks.all()?.iter().map(Appearance::name).collect::<Result<Vec<_>>>()?;
    for name in &names {
        assert_eq!(looks.item_by_name(name)?.expect("a listed look").name()?, *name);
    }
    let count = names.len();
    names.sort();
    names.dedup();
    assert_eq!((names.len(), looks.count()?), (count, count));
    Ok(())
}

/// Goes through all looks as a design does: it sets all colours and numbers of a copy and reads them back.
#[test]
fn every_property_of_every_look_can_be_set_and_read_back() -> Result<()> {
    let app = app();
    let looks = Application::get(&app)?.material_libraries()?.item(0)?.appearances()?;
    let (mut with_lines, mut without_lines) = (0, Vec::new());
    for look in looks.all()? {
        let copy = own_looks(&app)?.add_by_copy(&look, &format!("Copy of {}", look.name()?))?;
        let properties = copy.appearance_properties()?;
        assert!(properties.count()? >= 3, "{}", look.name()?);
        let mut id = 0;
        for property in properties.all()? {
            id += 1;
            if let Some(color) = ColorProperty::cast(property.base()) {
                color.set_value(&Color::create(10 * id, 20, 30, 255)?)?;
                assert_eq!(rgba(&color.value()?.expect("a plain colour"))?[..3], [10 * id, 20, 30]);
                assert!(!color.has_connected_texture()?);
            } else {
                let number = FloatProperty::cast(property.base()).expect("a colour or a number");
                // An index of refraction begins at 1, everything else that is a share ends there.
                let value = if property.name()? == "IOR" { 1.33 } else { 0.25 };
                if property.name()? == "Anisotropy" {
                    if let Err(error) = number.set_value(value) {
                        assert!(error.text.ends_with("that say where its lines run"), "{error:?}");
                        without_lines.push(error.text);
                        continue;
                    }
                    with_lines += 1;
                } else {
                    number.set_value(value)?;
                }
                assert!((number.value()? - value).abs() < 1e-12, "{} of {}", property.name()?, look.name()?);
            }
        }
    }
    assert_eq!(app.report()?.refused, without_lines);
    assert!(with_lines > 0 && !without_lines.is_empty(), "{with_lines} looks have lines");
    Ok(())
}

#[test]
fn a_value_that_nobody_knows_is_an_error() -> Result<()> {
    let app = app();
    let materials = Application::get(&app)?.material_libraries()?.item(2)?.materials()?;
    let mut unknown = 0;
    for material in materials.all()? {
        for property in material.material_properties()?.all()? {
            let Some(number) = FloatProperty::cast(property.base()) else { continue };
            match number.value() {
                Ok(value) => assert!(value > 0.0),
                Err(error) => {
                    assert!(error.text.starts_with("the library does not know the "), "{error:?}");
                    unknown += 1;
                }
            }
        }
    }
    println!("{unknown} values of {} materials are unknown", materials.count()?);
    Ok(())
}
