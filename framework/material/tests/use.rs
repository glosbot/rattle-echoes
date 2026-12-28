// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the page and the designs do with a library: find, sort, copy and exchange.

mod common;

use common::{SMALL, read, small};
use material::{Colour, Entry, Property, Quantity, Stated, Textures};

fn ids<E: Entry>(entries: Vec<&E>) -> Vec<&str> {
    entries.into_iter().map(|entry| entry.head().id.as_str()).collect()
}

#[test]
fn finds_by_id_and_by_name() {
    let library = small();
    assert!(library.materials.find("metal-a").is_ok());
    assert_eq!(library.materials.find("metal").unwrap_err().to_string(), "there is no material \"metal\"");
    assert_eq!(library.looks.by_name("PLAIN grey").unwrap().head.id, "none");
    assert!(library.looks.by_name("Plain").is_none());
}

#[test]
fn finds_by_the_name_in_fusion() {
    let looks = small().looks;
    let id = |name: &str| looks.by_fusion_name(name).map(|look| look.head.id.clone());
    assert_eq!(id("Metal - Shiny").as_deref(), Some("shiny"));
    assert_eq!(id("metal - shiny"), None);
    assert_eq!(id("Part_anything").as_deref(), Some("shiny"));
    assert_eq!(id("Q"), None);
}

/// A full name wins over one with a `*`, and the longest beginning wins, whatever the order of the entries is.
#[test]
fn the_closest_name_wins() {
    let text = SMALL.replace("[\"Part_*\", \"Part_a_*\", \"Part_a_face\"]", "[\"Part_*\"]").replace(
        "\"searchWords\": [\"see-through\"]",
        "\"searchWords\": [\"see-through\"], \"designNames\": [\"Part_a_*\", \"Part_x\"]",
    );
    let looks = read(&text, None, None).unwrap().looks;
    for (name, id) in [("Part_y", "shiny"), ("Part_a_y", "clear"), ("Part_x", "clear"), ("Part_x2", "shiny")] {
        assert_eq!(looks.by_fusion_name(name).unwrap().head.id, id, "{name}");
    }
}

/// As designs search in Fusion's libraries: the first word that is found wins, not the first look.
#[test]
fn finds_a_look_by_words() {
    let looks = small().looks;
    let id = |words: &[&str]| looks.containing(words).map(|look| look.head.id.clone());
    assert_eq!(id(&["glossy", "shiny"]).as_deref(), Some("clear"));
    assert_eq!(id(&["frosted", "SHINY"]).as_deref(), Some("shiny"));
    assert_eq!(id(&["See-Through"]).as_deref(), Some("clear"));
    assert_eq!(id(&["frosted"]), None);
    assert_eq!(id(&[]), None);
}

#[test]
fn searches_in_names_categories_and_fusions_names() {
    let library = small();
    assert_eq!(ids(library.materials.search("metal")), ["metal-a"]);
    assert_eq!(ids(library.materials.search("LIGHT a")), ["metal-a"]);
    assert_eq!(ids(library.materials.search("fusion")), ["metal-a"]);
    assert_eq!(library.materials.search("metal b").len(), 0);
    assert_eq!(library.looks.search("").len(), 3);
    // Those that have the word in their own name come first.
    assert_eq!(ids(library.looks.search("shiny")), ["shiny"]);
    assert_eq!(ids(library.looks.search("e")), ["clear", "none", "shiny"]);
}

#[test]
fn sorts_into_categories() {
    let library = small();
    let expected = [("metal", 1), ("metal/light", 1), ("plastic", 1)].map(|(name, count)| (name.to_string(), count));
    assert_eq!(library.materials.categories(), expected);
    assert_eq!(ids(library.looks.in_category("plastic")), ["clear"]);
    assert_eq!(ids(library.looks.in_category("plastic/clear")), ["clear"]);
    assert_eq!(library.looks.in_category("plas").len(), 0);
}

#[test]
fn what_is_built_in_does_not_change() {
    let mut library = small();
    assert!(library.materials.is_built_in("metal-a").unwrap());
    let fault = "is built in and cannot be changed; duplicate it first";
    assert!(library.materials.rename("metal-a", "Mine").unwrap_err().to_string().contains(fault));
    let metal = library.materials.find("metal-a").unwrap().clone();
    assert!(library.change_material(metal).unwrap_err().to_string().contains(fault));
    let look = library.looks.find("shiny").unwrap().clone();
    assert!(library.change_look(look).unwrap_err().to_string().contains(fault));
}

#[test]
fn duplicates() {
    let mut library = small();
    let id = library.materials.duplicate("metal-a", "My (Metal) – 2").unwrap();
    assert_eq!(id, "my-metal-2");
    let copy = library.materials.find(&id).unwrap();
    assert_eq!((copy.head.name.as_str(), copy.look.as_deref()), ("My (Metal) – 2", Some("shiny")));
    assert_eq!(copy.get(Property::Density).value, Some(4.0));
    assert!(!library.materials.is_built_in(&id).unwrap());
    // Fusion's name still leads to the original.
    assert_eq!(library.materials.by_fusion_name("Fusion Metal").unwrap().head.id, "metal-a");
    assert_eq!(library.materials.own().count(), 1);

    assert!(
        library.materials.duplicate("metal-a", "METAL A").unwrap_err().to_string().contains("already has the name")
    );
    assert!(library.materials.duplicate("metal-a", "").is_err());
    assert!(library.materials.duplicate("gone", "New").is_err());
    // Another name with the same letters gets another id.
    assert_eq!(library.materials.duplicate("metal-a", "My Metal 2").unwrap(), "my-metal-2-2");
    assert_eq!(library.materials.duplicate("metal-a", "銅").unwrap(), "material");
    assert_eq!(library.materials.own().count(), 3);
}

#[test]
fn renames_and_changes_own_entries() {
    let mut library = small();
    let id = library.looks.duplicate("shiny", "Mine").unwrap();
    library.looks.rename(&id, "Yours").unwrap();
    assert_eq!(library.looks.find("mine").unwrap().head.name, "Yours");
    library.looks.rename(&id, "YOURS").unwrap();
    assert!(library.looks.rename(&id, "Clear").is_err());
    assert!(library.looks.rename(&id, " ").is_err());
    assert!(library.looks.rename("gone", "New").is_err());

    let mut look = library.looks.find(&id).unwrap().clone();
    look.roughness = 0.7;
    library.change_look(look.clone()).unwrap();
    assert_eq!(library.looks.find(&id).unwrap().roughness, 0.7);
    look.roughness = 7.0;
    assert!(library.change_look(look).is_err());
    assert_eq!(library.looks.find(&id).unwrap().roughness, 0.7);

    let id = library.materials.duplicate("metal-a", "Mine").unwrap();
    let mut material = library.materials.find(&id).unwrap().clone();
    material.set(Property::Density, Quantity::unknown());
    library.change_material(material.clone()).unwrap();
    assert_eq!(library.materials.find(&id).unwrap().get(Property::Density).value, None);
    material.look = Some("gone".to_string());
    assert!(library.change_material(material).is_err());
}

/// Fusion's `opaque_albedo` on a copy of a look with a picture: the plain colour takes the place of the picture.
#[test]
fn a_plain_colour_replaces_the_picture() {
    let red = Colour([200, 0, 0]);
    let mut look = small().looks.find("clear").unwrap().clone();
    assert!(look.textures.colour.is_some());
    look.set_colour(red);
    // The width and the rotation belonged to the picture.
    assert_eq!((look.colour, &look.textures), (red, &Textures::NONE));
    assert_eq!((look.roughness, look.transmission), (0.12, 0.9));

    // Another picture stays, with its width.
    let mut look = small().looks.find("clear").unwrap().clone();
    look.textures.normal = Some("wood/bumps.png".to_string());
    look.set_colour(red);
    assert_eq!((look.textures.colour.as_deref(), look.textures.normal.as_deref()), (None, Some("wood/bumps.png")));
    assert_eq!((look.textures.width_mm, look.textures.rotation_deg), (Some(200.0), 90.0));
    assert_eq!(look.check(), [""; 0]);
}

#[test]
fn roughness_and_opacity_as_designs_set_them() {
    let mut look = small().looks.find("shiny").unwrap().clone();
    look.textures = Textures { roughness: Some("rough.png".to_string()), width_mm: Some(10.0), ..Textures::NONE };
    look.set_roughness(0.4);
    assert_eq!((look.roughness, &look.textures), (0.4, &Textures::NONE));
    for (alpha, transmission) in [(255, 0.0), (0, 1.0), (51, 0.8)] {
        look.set_alpha(alpha);
        assert!((look.transmission - transmission).abs() < 1e-12, "{alpha}");
    }
}

/// The colour of a design says nothing about the way through the part.
#[test]
fn an_opaque_look_that_becomes_clear_is_unfinished() {
    let mut look = small().looks.find("shiny").unwrap().clone();
    look.set_alpha(255);
    assert_eq!((look.absorption.clone(), look.unfinished()), (Stated::Nothing, vec![]));
    look.set_alpha(100);
    assert_eq!(look.unfinished(), ["absorption"]);
    assert_eq!(look.check(), [""; 0]);
    // What a clear look states stays: that it has an absorption, or that it has none.
    let mut look = small().looks.find("clear").unwrap().clone();
    let stated = look.absorption.clone();
    look.set_alpha(100);
    assert!(look.absorption == stated && !look.absorption.is_open());
    look.absorption = Stated::Nothing;
    look.set_alpha(50);
    assert_eq!((look.absorption.clone(), look.unfinished()), (Stated::Nothing, vec![]));
}

/// A material goes out together with its own look, and comes in to another library as it was.
#[test]
fn exports_and_imports() {
    let mut from = small();
    let look = from.looks.duplicate("clear", "Smoke").unwrap();
    let id = from.materials.duplicate("metal-a", "Alloy").unwrap();
    let mut material = from.materials.find(&id).unwrap().clone();
    material.look = Some(look.clone());
    from.change_material(material).unwrap();
    let text = from.export(&[&id], &[]).unwrap();
    assert!(from.export(&["gone"], &[]).is_err());

    let mut to = small();
    let imported = to.import(&text).unwrap();
    let came: Vec<_> = imported.iter().map(|one| (one.kind, one.wanted.as_str(), one.id.as_str())).collect();
    assert_eq!(came, [("material", "alloy", "alloy"), ("look", "smoke", "smoke")]);
    assert_eq!(to.materials.find(&id).unwrap(), from.materials.find(&id).unwrap());
    assert!(!to.looks.is_built_in(&look).unwrap());
    // The same file again changes nothing.
    to.import(&text).unwrap();
    assert_eq!((to.materials.own().count(), to.looks.own().count()), (1, 1));
}

#[test]
fn an_import_never_overwrites() {
    let mut library = small();
    // Another "shiny" and another "metal-a" that uses it.
    let text = SMALL.replace("\"roughness\": 0.2", "\"roughness\": 0.3").replace("\"value\": 4,", "\"value\": 5,");
    let imported = library.import(&text).unwrap();
    let came: Vec<_> = imported.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(came, ["metal-a-2", "plastic-b", "shiny-2", "clear", "none"]);
    assert_eq!(imported[0].lost_names, ["Fusion Metal", "Part_*"]);
    assert_eq!(library.materials.find("metal-a").unwrap().get(Property::Density).value, Some(4.0));
    let new = library.materials.find("metal-a-2").unwrap();
    assert_eq!((new.head.name.as_str(), new.look.as_deref()), ("Metal A 2", Some("shiny-2")));
    assert_eq!(new.get(Property::Density).value, Some(5.0));
    assert_eq!(library.looks.find("shiny-2").unwrap().roughness, 0.3);
    assert_eq!((library.materials.own().count(), library.looks.own().count()), (1, 1));
}

#[test]
fn a_bad_import_changes_nothing() {
    let mut library = small();
    for text in [
        SMALL.replace("\"unit\": \"g/cm3\"", "\"unit\": \"kg\""),
        SMALL.replace("\"value\": 4,", "\"value\": 5,").replace("\"id\": \"plastic-b\"", "\"id\": \"metal-a\""),
        SMALL.replace("\"value\": 4,", "\"value\": 5,").replace("\"look\": \"clear\"", "\"look\": \"gone\""),
        String::new(),
    ] {
        assert!(library.import(&text).is_err());
        assert_eq!((library.materials.own().count(), library.looks.own().count()), (0, 0));
    }
}

#[test]
fn lists_what_a_document_uses() {
    let materials = small().materials;
    assert_eq!(ids(materials.in_document(&["plastic-b", "metal-a", "plastic-b"]).unwrap()), ["metal-a", "plastic-b"]);
    assert!(materials.in_document(&["gone"]).is_err());
}
