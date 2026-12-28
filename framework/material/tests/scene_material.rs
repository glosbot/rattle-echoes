// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A material that a design has made: its own values on a part, whatever the library has under its name.

mod common;

use common::{SMALL, json, small};
use io::json::Json;
use material::{
    Assigned, Assignment, Body, By, Library, Occurrence, On, Origin, Parts, Property, SceneMaterial, Sourced, Spot,
    Status, Why, mass,
};

/// One bar, and the materials that its design has made.
struct Bar {
    bodies: Vec<Body>,
    materials: Vec<SceneMaterial>,
}

impl Parts for Bar {
    fn occurrences(&self) -> &[Occurrence] {
        &[]
    }

    fn bodies(&self) -> &[Body] {
        &self.bodies
    }

    fn face(&self, _: &str, _: &Spot) -> Option<usize> {
        None
    }

    fn materials(&self) -> &[SceneMaterial] {
        &self.materials
    }
}

fn bar(materials: Vec<SceneMaterial>) -> Bar {
    Bar { bodies: vec![Body { id: "bar".to_string(), path: String::new() }], materials }
}

/// A copy of the metal with a density of 5, as a design makes it in its own library while it is built.
fn alloy(library: &Library) -> SceneMaterial {
    let mut library = library.clone();
    let id = library.materials.duplicate("metal-a", "Bar alloy").unwrap();
    let mut copy = library.materials.find(&id).unwrap().clone();
    let source = Some("set by the design".to_string());
    copy.set(Property::Density, Sourced { value: Some(5.0), status: Status::Provisional, source, note: None });
    SceneMaterial::new(copy, "Bar alloy", "metal-a")
}

fn made_of(material: &str) -> [Assignment; 1] {
    let material = Some(material.to_string());
    [Assignment { on: On::Body, id: "bar".to_string(), face: None, material, look: None, lost: false }]
}

#[test]
fn a_part_is_made_of_what_its_design_has_made() {
    let library = small();
    let parts = bar(vec![alloy(&library)]);
    let model = made_of("bar-alloy_model");
    let all = Assigned::new(&[], &model, &parts);
    let chosen = all.material(&library, "bar").unwrap().unwrap();
    assert_eq!((chosen.material.head.name.as_str(), chosen.origin, chosen.by), ("Bar alloy", Origin::Body, By::Model));
    // 2000 cubic millimetres are 2 cubic centimetres.
    assert_eq!(mass(Some(2000.0), Some(chosen.material)).unwrap().value, Some(10.0));
    // The design gives it no look, so it has that of the metal.
    let shown = all.look(&library, "bar", None).unwrap();
    assert_eq!((shown.look.head.id.as_str(), shown.origin, shown.by), ("shiny", Origin::Material, Some(By::Model)));
}

/// The user may write down a material of the same name later.
#[test]
fn an_entry_of_the_library_with_its_name_is_another_material() {
    let mut library = small();
    let parts = bar(vec![alloy(&library)]);
    assert_eq!(library.materials.duplicate("plastic-b", "Bar alloy").unwrap(), "bar-alloy");
    for (id, density, look) in [("bar-alloy_model", Some(5.0), "shiny"), ("bar-alloy", None, "clear")] {
        let model = made_of(id);
        let all = Assigned::new(&[], &model, &parts);
        let chosen = all.material(&library, "bar").unwrap().unwrap();
        assert_eq!(chosen.material.get(Property::Density).value, density, "{id}");
        assert_eq!(all.look(&library, "bar", None).unwrap().look.head.id, look, "{id}");
    }
    let file = SMALL.replace("\"id\": \"plastic-b\"", "\"id\": \"plastic-b_model\"");
    let error = common::read(&file, None, None).unwrap_err().to_string();
    assert!(error.contains("_model"), "{error}");
}

#[test]
fn a_material_that_nobody_has_is_an_error() {
    let library = small();
    let parts = bar(vec![alloy(&library)]);
    for id in ["gone", "gone_model", "bar-alloy"] {
        let model = made_of(id);
        let all = Assigned::new(&[], &model, &parts);
        assert_eq!(all.material(&library, "bar").unwrap_err().why, Why::Missing, "{id}");
        assert!(all.look(&library, "bar", None).is_err(), "{id}");
    }
    // The user chooses from the library. What a design has made is not there to choose.
    let all = Assigned::new(&[], &[], &parts);
    let [new] = made_of("bar-alloy_model");
    assert_eq!(all.assign(&library, new).unwrap_err().why, Why::Assign("material"));
}

#[test]
fn the_user_can_put_another_material_in_its_place() {
    let library = small();
    let parts = bar(vec![alloy(&library)]);
    let model = made_of("bar-alloy_model");
    let all = Assigned::new(&[], &model, &parts);
    assert_eq!(all.replace_material(&library, "bar-alloy_model", "plastic-b").unwrap(), made_of("plastic-b"));
}

#[test]
fn a_row_is_read_as_it_was_written() {
    let library = small();
    let alloy = alloy(&library);
    assert_eq!((alloy.material().head.id.as_str(), alloy.based_on()), ("bar-alloy_model", "metal-a"));
    let text = alloy.write().unwrap();
    assert_eq!(SceneMaterial::read(&text).unwrap(), alloy);
    let row = json(&text);
    assert_eq!(row.get("basedOn"), Some(&Json::text("metal-a")));
    assert_eq!(row.get("builtIn"), Some(&Json::Bool(false)));
    for (old, new, fault) in [
        ("\"basedOn\": \"metal-a\"", "\"basedOn\": null", "basedOn"),
        ("\"basedOn\": \"metal-a\"", "\"basedOn\": \"steel_model\"", "_model"),
        ("\"id\": \"bar-alloy_model\"", "\"id\": \"bar-alloy\"", "_model"),
        ("\"value\": 0.3,", "\"value\": 3,", "Poisson"),
        ("\"look\"", "\"lok\"", "lok"),
        ("{", "", "line 2"),
    ] {
        assert!(text.contains(old), "{old}");
        let error = SceneMaterial::read(&text.replacen(old, new, 1)).unwrap_err().to_string();
        assert!(error.contains(fault), "{new}: {error}");
    }
}
