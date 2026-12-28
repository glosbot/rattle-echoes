// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The small library that comes with the crate.

mod common;

use material::{Direction, Library, NONE, PatternKind, Property, Status, mass};

fn library() -> Library {
    Library::plain().unwrap()
}

#[test]
fn it_lies_in_the_folder_that_the_crate_names() {
    let (folder, plain) = (Library::open(&common::library(), None, None).unwrap(), library());
    assert!(folder.looks.all().eq(plain.looks.all()) && folder.materials.all().eq(plain.materials.all()));
}

/// Every look is found under its own name, and has a word of where it comes from.
#[test]
fn a_look_is_found_by_its_name_and_was_chosen_by_eye() {
    let library = library();
    for look in library.looks.all() {
        let name = &look.head.name;
        let found = library.looks.by_fusion_name(name).map(|found| &found.head.id);
        let is_found = !["none", "plain-opaque"].contains(&look.head.id.as_str());
        assert_eq!(found, is_found.then_some(&look.head.id), "{name}");
        assert_eq!((look.status, look.source.as_deref()), (Status::Provisional, Some("chosen for display")), "{name}");
    }
    assert!(library.looks.find(NONE).is_ok());
    let found = |words: &[&str]| library.looks.containing(words).map(|look| look.head.id.as_str());
    assert_eq!(found(&["Generic"]), Some("plain-opaque"));
    assert_eq!(found(&["translucent"]), Some("plastic-translucent-matte"));
    assert_eq!(library.looks.by_fusion_name("Plywood_18").map(|look| look.head.id.as_str()), Some("plywood"));
}

/// What a viewer needs to draw a look: which way its lines run.
#[test]
fn the_patterns_fit_what_they_show() {
    let library = library();
    let mut seen = Vec::new();
    for look in library.looks.all() {
        let Some(pattern) = look.pattern.get() else { continue };
        let along = if pattern.kind == PatternKind::Plies { Direction::Shortest } else { Direction::Longest };
        assert_eq!(pattern.direction, along, "{}", look.head.id);
        assert_eq!(pattern.dark_colour.is_some(), pattern.kind == PatternKind::Plies, "{}", look.head.id);
        seen.push(look.head.id.as_str());
    }
    assert_eq!(seen, ["metal-brushed", "wood-light", "wood-dark", "plywood", "cloth-grey"]);
    let layers = library.looks.all().filter_map(|look| look.layers.get());
    assert!(layers.map(|layers| layers.direction).eq([Direction::Z]));
}

/// Every value was read on a page that can be opened again, or it is unknown.
#[test]
fn every_value_has_its_page() {
    let library = library();
    let mut known = 0;
    for material in library.materials.all() {
        assert!(material.look.as_ref().is_some_and(|look| library.looks.find(look).is_ok()), "{}", material.head.id);
        let values = Property::ALL.into_iter().filter_map(|property| material.get(property).source.as_ref());
        for source in values.chain(&material.processes.source) {
            assert!(source.starts_with("https://"), "{}: {source}", material.head.id);
            known += 1;
        }
    }
    assert!(known > 60, "only {known} values are known");
}

#[test]
fn a_mass_comes_only_from_a_known_density() {
    let library = library();
    let mut without = 0;
    for material in library.materials.all() {
        let density = material.get(Property::Density);
        let mass = mass(Some(2000.0), Some(material));
        match density.value {
            Some(value) => {
                let mass = mass.unwrap();
                assert_eq!(mass.value, Some(2.0 * value));
                // It is no surer than the density.
                assert_eq!(mass.status == Status::Provisional, density.status == Status::Provisional);
                assert!(mass.source.unwrap().ends_with(density.source.as_ref().unwrap().as_str()));
            }
            None => {
                without += 1;
                assert_eq!(mass.unwrap_err(), format!("the density of {} is unknown", material.head.name));
            }
        }
    }
    assert!(without > 0);
}
