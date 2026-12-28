// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Fusion's libraries, the design's own copies, and what can be set on them.

use crate::{app, library_look, own_looks, property, refusal, rgba};
use fusion::*;
use material::{Colour, Status};

/// The names are those that designs ask for.
#[test]
fn the_libraries_are_there_under_the_names_that_designs_ask_for() -> Result<()> {
    let app = app();
    let libraries = Application::get(&app)?.material_libraries()?;
    assert_eq!(libraries.count()?, 3);
    for name in ["Fusion Appearance Library", "Fusion 360 Appearance Library", "Fusion Material Library"] {
        let library = libraries.item_by_name(name)?.expect("a library");
        assert_eq!(library.name()?, name);
        let looks = library.appearances()?;
        for look in ["Wood, light", "Plastic, matte white", "Metal, satin", "Plastic, glossy grey"] {
            assert_eq!(looks.item_by_name(look)?.expect("a look").name()?, look);
        }
        assert!(library.materials()?.item_by_name("Titanium grade 5 (Ti-6Al-4V)")?.is_some());
    }
    assert!(libraries.item_by_name("My Library")?.is_none());
    Ok(())
}

/// Never a grey default.
#[test]
fn a_look_that_the_library_lacks_is_an_error() {
    let app = app();
    let text = refusal(library_look(&app, "Paint, imaginary"));
    assert_eq!(text, "our library of materials and looks has no look that stands for Fusion's 'Paint, imaginary'");
    assert_eq!(app.report().unwrap().refused, [text]);
}

#[test]
fn a_copy_belongs_to_the_design_and_leaves_the_original_alone() -> Result<()> {
    let app = app();
    let (steel, own) = (library_look(&app, "Metal, satin")?, own_looks(&app)?);
    assert_eq!(own.count()?, 0);
    assert!(own.item_by_name("Case Blue")?.is_none());

    let copy = own.add_by_copy(&steel, "Case Blue")?;
    property::<ColorProperty>(&copy.appearance_properties()?, "metal_f0")?
        .set_value(&Color::create(10, 20, 200, 255)?)?;
    property::<FloatProperty>(&copy.appearance_properties()?, "surface_roughness")?.set_value(0.35)?;
    assert_eq!((own.count()?, own.item(0)?.name()?), (1, "Case Blue".to_string()));
    assert_eq!(own.item_by_name("Case Blue")?, Some(copy));

    let [made] = &app.scene_looks()?[..] else { panic!("one look of the design's own") };
    let look = made.look();
    assert_eq!((look.head.name.as_str(), look.colour, look.roughness), ("Case Blue", Colour([10, 20, 200]), 0.35));
    assert_eq!((made.based_on(), look.status), (Some("metal-satin"), Status::Provisional));
    app.library(|library| {
        assert_eq!(library.looks.own().count(), 0);
        assert_ne!(library.looks.find("metal-satin").unwrap().colour, look.colour);
        Ok(())
    })?;
    let text = refusal(own.add_by_copy(&steel, "Case Blue"));
    assert_eq!(text, "an appearance named 'Case Blue' already exists");
    Ok(())
}

/// The design may use a name that an entry of the library has, and names of any length.
#[test]
fn the_design_finds_a_copy_by_the_name_that_it_gave() -> Result<()> {
    let app = app();
    let (oak, own) = (library_look(&app, "Wood, light")?, own_looks(&app)?);
    let taken = app.library(|library| Ok(library.looks.find("wood-light").unwrap().head.name.clone()))?;
    let long = format!("{} end", "very long ".repeat(12));
    let names = [taken, long.clone(), format!("{long} 2"), " spaces around ".to_string()];
    for name in &names {
        own.add_by_copy(&oak, name)?;
    }
    for (i, name) in names.iter().enumerate() {
        assert_eq!(own.item(i)?.name()?, *name);
        assert_eq!(own.item_by_name(name)?, Some(own.item(i)?));
    }
    let made = app.scene_looks()?;
    assert_eq!(made.iter().map(|look| look.look().head.name.as_str()).collect::<Vec<_>>(), names);
    assert!(made.iter().all(|look| look.write().is_ok()));
    Ok(())
}

#[test]
fn a_library_cannot_be_changed() -> Result<()> {
    let app = app();
    let oak = library_look(&app, "Wood, light")?;
    let roughness = property::<FloatProperty>(&oak.appearance_properties()?, "surface_roughness")?;
    assert!(Property::of(roughness.base()).is_read_only()?);
    assert_eq!(refusal(roughness.set_value(0.5)), "'Wood, light' belongs to a library and cannot be changed");
    let looks = Application::get(&app)?.material_libraries()?.item(0)?.appearances()?;
    assert_eq!(refusal(looks.add_by_copy(&oak, "Mine")), "a library cannot be changed, only the design's own list");
    Ok(())
}

/// The names are those that Fusion showed for looks of these kinds.
#[test]
fn a_look_has_the_properties_of_its_kind() -> Result<()> {
    let app = app();
    let ids = [
        ("Metal, polished", "metal_f0"),
        ("Plastic, glossy white", "opaque_albedo"),
        ("Plastic, translucent matte", "opaque_albedo"),
        ("Glass, clear", "surface_albedo"),
        ("Wood, light", "opaque_albedo"),
    ];
    let every = ["metal_f0", "opaque_albedo", "surface_albedo", "layered_bottom_f0"];
    for (name, colour) in ids {
        let properties = library_look(&app, name)?.appearance_properties()?;
        for id in every {
            assert_eq!(properties.item_by_id(id)?.is_some(), id == colour, "{id} of {name}");
        }
        assert_eq!(properties.item(0)?.name()?, "Color", "{name}");
    }
    Ok(())
}

/// 200 of 255 is what a design sets for milky polycarbonate.
#[test]
fn the_opacity_of_a_colour_lets_light_through() -> Result<()> {
    let app = app();
    let through = |name: &str| {
        let made = app.scene_looks()?;
        Ok::<_, Error>(made.iter().find(|made| made.look().head.name == name).unwrap().look().transmission)
    };
    let set = |base: &str, name: &str, id: &str, opacity: i64| {
        let copy = own_looks(&app)?.add_by_copy(&library_look(&app, base)?, name)?;
        let colour = property::<ColorProperty>(&copy.appearance_properties()?, id)?;
        colour.set_value(&Color::create(240, 240, 245, opacity)?)?;
        Ok::<_, Error>(colour)
    };
    let milky = set("Plastic, matte white", "Milky", "opaque_albedo", 200)?;
    assert!((through("Milky")? - 55.0 / 255.0).abs() < 1e-12);
    assert_eq!(rgba(&milky.value()?.unwrap())?, [240, 240, 245, 200]);
    milky.set_value(&Color::create(240, 240, 245, 255)?)?;
    assert_eq!(through("Milky")?, 0.0);
    // A full opacity says nothing about a look that is clear by itself.
    set("Glass, clear", "Window", "surface_albedo", 255)?;
    let glass = app.library(|library| Ok(library.looks.by_fusion_name("Glass, clear").unwrap().transmission))?;
    assert_eq!(through("Window")?, glass);
    assert!(glass > 0.0);
    Ok(())
}

#[test]
fn a_value_without_sense_is_refused_and_changes_nothing() -> Result<()> {
    let app = app();
    let copy = own_looks(&app)?.add_by_copy(&library_look(&app, "Wood, light")?, "Mine")?;
    let roughness = property::<FloatProperty>(&copy.appearance_properties()?, "surface_roughness")?;
    let before = roughness.value()?;
    for wrong in [1.5, -0.1, f64::NAN] {
        refusal(roughness.set_value(wrong));
        assert_eq!(roughness.value()?, before);
    }
    let colour = property::<ColorProperty>(&copy.appearance_properties()?, "opaque_albedo")?;
    let before = colour.value()?.map(|color| rgba(&color)).transpose()?;
    let wrong = Color::create(256, 0, 0, 255).and_then(|color| colour.set_value(&color));
    assert_eq!(wrong.unwrap_err().fault, Fault::Argument);
    assert_eq!(colour.value()?.map(|color| rgba(&color)).transpose()?, before);
    Ok(())
}

const DENSITY: material::Property = material::Property::Density;

/// The values are those of titanium, in Fusion's units.
#[test]
fn a_material_takes_physical_values_in_fusions_units() -> Result<()> {
    let app = app();
    let library = Application::get(&app)?.material_libraries()?.item(2)?;
    let titanium = library.materials()?.item_by_name("Titanium grade 5 (Ti-6Al-4V)")?.expect("titanium");
    let own = app.root()?.parent_design()?.materials()?;
    let name = "Titanium, not measured";
    let copy = own.add_by_copy(&titanium, name)?;
    assert_eq!((copy.name()?.as_str(), own.count()?), (name, 1));
    let properties = copy.material_properties()?;
    for (id, unit, value) in [
        ("structural_Density", "KilogramPerCubicMeter", 4400.0),
        ("structural_Young_modulus", "Kilopascal", 115_000_000.0),
        ("structural_Poisson_ratio", "Unitless", 0.34),
        ("structural_Shear_modulus", "Kilopascal", 42_910_447.76),
        ("structural_Minimum_yield_stress", "Kilopascal", 800_000.0),
    ] {
        let property = property::<FloatProperty>(&properties, id)?;
        assert!(!Property::of(property.base()).is_read_only()?);
        property.set_value(value)?;
        assert_eq!(property.units()?, unit);
        assert!((property.value()? - value).abs() <= 1e-9 * value, "{id}");
    }
    let comments = property::<StringProperty>(&properties, "physmat_Comments")?;
    comments.set_value("not measured")?;
    assert_eq!(comments.value()?, "not measured");
    app.library(|library| {
        let made = library.materials.own().next().expect("one own material");
        assert_eq!((made.head.name.as_str(), made.head.note.as_deref()), (name, Some("not measured")));
        assert_eq!(made.get(DENSITY).value, Some(4.4));
        assert_eq!(made.get(material::Property::YieldStrength).status, Status::Provisional);
        Ok(())
    })?;
    // In a scene it is the design's own, beside the entry that it was copied from. So is a copy of it.
    let second = own.add_by_copy(&copy, "Second alloy")?;
    let density = property::<FloatProperty>(&second.material_properties()?, "structural_Density")?;
    density.set_value(4500.0)?;
    let original =
        app.library(|library| Ok(library.materials.by_fusion_name("Titanium grade 5 (Ti-6Al-4V)").unwrap().clone()))?;
    let made = app.scene_materials()?;
    let shown: Vec<_> = made
        .iter()
        .map(|(id, made)| {
            let material = made.material();
            assert_eq!((made.based_on(), &material.look), (original.head.id.as_str(), &original.look));
            (&**id, material.head.id.as_str(), material.head.name.as_str(), material.get(DENSITY).value)
        })
        .collect();
    let expected = [
        ("titanium-not-measured", "titanium-not-measured_model", name, Some(4.4)),
        ("second-alloy", "second-alloy_model", "Second alloy", Some(4.5)),
    ];
    assert_eq!(shown, expected);
    assert_eq!(refusal(own.add_by_copy(&titanium, name)), format!("a material named '{name}' already exists"));
    Ok(())
}

#[test]
fn without_a_library_a_look_is_an_error_that_says_so() -> Result<()> {
    let app = App::new(std::rc::Rc::new(crate::boxes::Boxes));
    let libraries = Application::get(&app)?.material_libraries()?;
    let error = libraries.item(0)?.appearances()?.count().unwrap_err();
    assert_eq!(error.text, "this design was opened without a library of looks and materials");
    Ok(())
}
