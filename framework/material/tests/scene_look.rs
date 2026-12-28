// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The complete look of a part in one scene: of the library, or copied and changed by the design.

mod common;

use common::{Folder, SMALL, json, small, without};
use io::json::Json;
use material::{
    Assigned, Assignment, Body, By, Colour, Library, List, Occurrence, On, Origin, Parts, SceneLook, Spot, Status,
    Store, Why,
};

/// One plate, and the looks that its design has made.
struct Plate {
    bodies: Vec<Body>,
    looks: Vec<SceneLook>,
}

impl Plate {
    fn with(looks: Vec<SceneLook>) -> Plate {
        Plate { bodies: vec![Body { id: "plate".to_string(), path: String::new() }], looks }
    }
}

impl Parts for Plate {
    fn occurrences(&self) -> &[Occurrence] {
        &[]
    }

    fn bodies(&self) -> &[Body] {
        &self.bodies
    }

    fn face(&self, _: &str, _: &Spot) -> Option<usize> {
        Some(0)
    }

    fn looks(&self) -> &[SceneLook] {
        &self.looks
    }
}

fn of(library: &Library, id: &str) -> SceneLook {
    SceneLook::of(library, id).unwrap()
}

fn row(look: &SceneLook) -> Json {
    json(&look.write().unwrap())
}

#[test]
fn an_entry_of_the_library_is_given_as_it_is() {
    let library = small();
    let clear = of(&library, "clear");
    assert_eq!(clear.based_on(), Some("clear"));
    assert_eq!(clear.look(), library.looks.find("clear").unwrap());

    // The same words as in the list of all looks, and one more.
    let folder = Folder::new("scene-look");
    folder.write("library/small.json", SMALL);
    let store = Store::open(&folder.0.join("library"), &folder.0, &folder.0).unwrap();
    let list = json(&store.get(List::Looks).body);
    let Some(Json::List(entries)) = list.get("looks") else { panic!("no looks") };
    let entry = entries.iter().find(|entry| entry.get("id") == Some(&Json::text("clear"))).unwrap();
    let row = row(&clear);
    let appearance = row.get("appearance").unwrap();
    assert_eq!(appearance.get("basedOn"), Some(&Json::text("clear")));
    assert_eq!(without(appearance.clone(), "basedOn"), *entry);
    assert_eq!(row.get("name"), Some(&Json::text("clear")));
    assert_eq!(row.get("kind"), Some(&Json::text("plastic/clear")));
    assert_eq!(row.get("status"), Some(&Json::text("measured")));
    assert_eq!(row.get("source"), Some(&Json::text("photo 7")));
    assert_eq!(row.get("note"), Some(&Json::Null));
    assert_eq!(SceneLook::of(&library, "gone").unwrap_err().answer("looks").0, 404);
}

#[test]
fn a_copy_belongs_to_the_design_and_says_where_it_comes_from() {
    let library = small();
    let mut copy = of(&library, "clear").copy(&library, "Milky Cover V07", &[]).unwrap();
    copy.change().unwrap().set_colour(Colour([1, 2, 3]));
    copy.change().unwrap().set_roughness(0.4);
    assert_eq!((copy.look().head.id.as_str(), copy.based_on()), ("milky-cover-v07_model", Some("clear")));

    // What the design has not set is as in the entry. No name of the entry leads to the copy.
    let entry = library.looks.find("clear").unwrap();
    assert_eq!((copy.look().ior, &copy.look().layers), (entry.ior, &entry.layers));
    assert_eq!((copy.look().head.fusion_names.len(), copy.look().search_words.len()), (0, 0));
    assert_eq!(copy.look().source.as_deref(), Some("made by the design from the look \"clear\""));
    assert_eq!(entry.colour, Colour([0xe8, 0xf0, 0xf4]));

    let row = row(&copy);
    let appearance = row.get("appearance").unwrap();
    assert_eq!(appearance.get("colour"), Some(&Json::text("#010203")));
    assert_eq!(appearance.get("name"), Some(&Json::text("Milky Cover V07")));
    assert_eq!(appearance.get("basedOn"), Some(&Json::text("clear")));
    assert_eq!(appearance.get("builtIn"), Some(&Json::Bool(false)));

    // The copy of a copy comes from the same entry, with what the design has set.
    let again = copy.copy(&library, "Cover 2", std::slice::from_ref(&copy)).unwrap();
    assert_eq!((again.based_on(), again.look().colour), (Some("clear"), Colour([1, 2, 3])));
}

#[test]
fn a_copy_of_nothing_is_based_on_nothing() {
    let library = small();
    let copy = of(&library, "none").copy(&library, "Grey 1", &[]).unwrap();
    assert_eq!((copy.based_on(), copy.look().source.as_deref()), (None, Some("made by the design")));
    assert_eq!(row(&copy).get("appearance").unwrap().get("basedOn"), Some(&Json::Null));
}

/// The library has a look for this name in designs, so it knows more about it than the general look that was copied.
#[test]
fn a_copy_with_a_name_that_the_library_knows_starts_from_that_entry() {
    let library = small();
    let copy = of(&library, "clear").copy(&library, "Part_a_face", &[]).unwrap();
    let shiny = library.looks.find("shiny").unwrap();
    assert_eq!((copy.look().head.id.as_str(), copy.based_on()), ("part-a-face_model", Some("shiny")));
    assert_eq!((copy.look().colour, copy.look().status), (shiny.colour, Status::Provisional));
    assert_eq!((copy.look().head.name.as_str(), &copy.look().source), ("Part_a_face", &shiny.source));
}

/// What the design itself reads of a copy is what it has copied. Both are one look, so they have one id.
#[test]
fn a_plain_copy_has_the_values_of_the_copied_look_under_any_name() {
    let library = small();
    let clear = of(&library, "clear");
    let cover = clear.copy(&library, "RP te face", &[]).unwrap();
    for others in [&[][..], std::slice::from_ref(&cover)] {
        let shown = clear.copy(&library, "Part_a_face", others).unwrap();
        let plain = clear.plain_copy("Part_a_face", others).unwrap();
        assert_eq!((&plain.look().head.id, &plain.look().head.name), (&shown.look().head.id, &shown.look().head.name));
        assert_eq!((plain.based_on(), plain.look().colour), (Some("clear"), clear.look().colour));
        assert_ne!(plain.look().colour, shown.look().colour);
    }
    // Where the library does not know the name, there is no difference.
    assert_eq!(clear.plain_copy("Cover", &[]).unwrap(), clear.copy(&library, "Cover", &[]).unwrap());
    assert_eq!(clear.plain_copy("RP te face", &[cover]).unwrap_err().why, Why::Taken);
}

#[test]
fn copies_of_one_design_have_ids_of_their_own() {
    let library = small();
    let clear = of(&library, "clear");
    let mut made: Vec<SceneLook> = Vec::new();
    for name in ["Cover", "cover!", "Cover 2", "---"] {
        made.push(clear.copy(&library, name, &made).unwrap());
    }
    let ids: Vec<&str> = made.iter().map(|look| look.look().head.id.as_str()).collect();
    assert_eq!(ids, ["cover_model", "cover-2_model", "cover-2-2_model", "look_model"]);
    assert_eq!(clear.copy(&library, "Cover", &made).unwrap_err().why, Why::Taken);
}

#[test]
fn a_value_that_breaks_a_rule_is_not_written() {
    let library = small();
    let mut copy = of(&library, "clear").copy(&library, "Cover", &[]).unwrap();
    copy.check().unwrap();
    copy.change().unwrap().roughness = 1.5;
    let error = copy.write().unwrap_err();
    assert_eq!(error, copy.check().unwrap_err());
    assert_eq!(error.why, Why::Wrong);
    assert!(error.to_string().starts_with("look \"cover_model\": "), "{error}");

    // A copy cannot pass for an entry of the library.
    let mut copy = of(&library, "clear").copy(&library, "Cover", &[]).unwrap();
    copy.change().unwrap().head.id = "shiny".to_string();
    assert!(copy.write().unwrap_err().to_string().contains("_model"));
    // And an entry is not changed under its own id.
    assert_eq!(of(&library, "clear").change().unwrap_err().why, Why::BuiltIn);
}

#[test]
fn a_row_is_read_as_it_was_written() {
    let library = small();
    let clear = of(&library, "clear");
    let made = clear.copy(&library, "Cover", &[]).unwrap();
    let grey = of(&library, "none").copy(&library, "Grey", &[]).unwrap();
    for look in [clear, of(&library, "shiny"), made, grey] {
        assert_eq!(SceneLook::read(&look.write().unwrap()).unwrap(), look);
    }
    let text = of(&library, "clear").write().unwrap();
    for (old, new, fault) in [
        ("\"basedOn\": \"clear\"", "\"basedOn\": 7", "basedOn"),
        ("\"basedOn\": \"clear\"", "\"basedOn\": \"shiny\"", "_model"),
        ("\"ior\": 1.57", "\"ior\": 0", "ior"),
        ("{\n  \"name\": \"clear\"", "{\n  \"name\": \"other\"", "another name"),
        ("\"appearance\"", "\"look\"", "basedOn"),
        ("{", "", "line 2"),
    ] {
        assert!(text.contains(old), "{old}");
        let error = SceneLook::read(&text.replacen(old, new, 1)).unwrap_err().to_string();
        assert!(error.contains(fault), "{new}: {error}");
    }
}

#[test]
fn a_part_shows_the_look_that_its_design_has_made() {
    let library = small();
    let mut made = of(&library, "clear").copy(&library, "Cover", &[]).unwrap();
    made.change().unwrap().set_colour(Colour([1, 2, 3]));
    let plate = Plate::with(vec![made.clone()]);
    let assign = |id: &str| Assignment {
        on: On::Body,
        id: "plate".to_string(),
        face: None,
        material: None,
        look: Some(id.to_string()),
        lost: false,
    };
    let model = [assign("cover_model")];
    let all = Assigned::new(&[], &model, &plate);
    let shown = all.look(&library, "plate", None).unwrap();
    assert_eq!((shown.look.colour, shown.origin, shown.by), (Colour([1, 2, 3]), Origin::Body, Some(By::Model)));
    assert_eq!(all.scene_look(&library, &shown.look.head.id).unwrap(), made);
    assert_eq!(all.scene_look(&library, "shiny").unwrap(), of(&library, "shiny"));

    // The user's look goes before it. An id that neither has is an error.
    let user = [assign("shiny")];
    assert_eq!(Assigned::new(&user, &model, &plate).look(&library, "plate", None).unwrap().look.head.id, "shiny");
    let gone = [assign("gone_model")];
    assert!(Assigned::new(&[], &gone, &plate).look(&library, "plate", None).is_err());
    assert!(all.scene_look(&library, "gone_model").is_err());
}

/// So the two can never have the same id in one scene.
#[test]
fn no_entry_of_the_library_has_the_id_of_a_look_of_a_design() {
    let mut library = small();
    let file = SMALL.replace("\"id\": \"clear\"", "\"id\": \"clear_model\"");
    let error = common::read(&file, None, None).unwrap_err().to_string();
    assert!(error.contains("_model"), "{error}");
    assert_eq!(library.looks.duplicate("clear", "Cover_model").unwrap(), "cover-model");
}
