// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Each rule of a library file: what breaks it is refused, with a sentence that says what is wrong.

mod common;

use common::{SMALL, json, read, small, without};
use material::{Colour, Direction, Entry, Library, Pattern, PatternKind, Property, Stated, Status};

/// `old` in the small file becomes `new`, and the file is refused with `fault`.
fn refuses(old: &str, new: &str, fault: &str) {
    assert!(SMALL.contains(old), "{old:?} is not in the small file");
    match read(&SMALL.replacen(old, new, 1), None, None) {
        Ok(_) => panic!("{new:?} was accepted"),
        Err(error) => assert!(error.to_string().contains(fault), "{new:?} gave: {error}"),
    }
}

#[test]
fn reads_all_that_is_in_a_file() {
    let library = small();
    let metal = library.materials.find("metal-a").unwrap();
    assert_eq!((metal.head.name.as_str(), metal.look.as_deref()), ("Metal A", Some("shiny")));
    assert_eq!(metal.processes.value.as_deref(), Some(["slm", "cnc"].map(String::from).as_slice()));
    assert_eq!((metal.processes.status, metal.processes.source.as_deref()), (Status::Documented, Some("page 3")));
    let density = metal.get(Property::Density);
    assert_eq!((density.value, density.status), (Some(4.0), Status::Documented));
    assert_eq!((density.source.as_deref(), density.note.as_deref()), (Some("page 1"), Some("bar")));
    assert_eq!(metal.get(Property::PoissonsRatio).value, Some(0.3));
    // Named as unknown, and not named at all: the same.
    assert_eq!(metal.get(Property::YoungsModulus), metal.get(Property::Haze));
    assert_eq!(metal.get(Property::Haze).status, Status::Unknown);

    let clear = library.looks.find("clear").unwrap();
    assert_eq!(clear.colour.write(), "#e8f0f4");
    assert_eq!(library.looks.find("shiny").unwrap().colour.0, [0xa0, 0xb0, 0xc0]);
    assert_eq!((clear.roughness, clear.metalness, clear.ior, clear.transmission), (0.12, 0.0, 1.57, 0.9));
    assert_eq!(clear.absorption.get().unwrap().distance_mm, 20.0);
    assert_eq!(clear.emission.as_ref().unwrap().strength, 2.0);
    assert_eq!((clear.textures.colour.as_deref(), clear.textures.width_mm), (Some("wood/oak.png"), Some(200.0)));
    assert_eq!(clear.textures.rotation_deg, 90.0);
    let layers = clear.layers.get().unwrap();
    assert_eq!((layers.height_mm, layers.strength, layers.direction), (0.2, 0.4, Direction::Z));
    assert_eq!(clear.pattern, Stated::Nothing);
    let strokes = Pattern {
        kind: PatternKind::Brushed,
        scale_mm: 0.3,
        direction: Direction::Longest,
        strength: None,
        dark_colour: None,
    };
    assert_eq!(library.looks.find("shiny").unwrap().pattern, Stated::This(strokes));
}

/// The two examples of design section 7, with what contract 1.2 adds: the form of the processes, the direction of the
/// layers and the pattern.
#[test]
fn reads_the_examples_of_the_design() {
    let text = r##"{ "format": "materials-1", "materials": [
{ "id": "ti-grade-23", "name": "Titanium Grade 23", "category": "metal/titanium",
  "look": "pctg-clear", "processes": { "value": ["slm"], "status": "provisional", "source": "..." },
  "properties": {
    "density":        { "value": 4.43, "unit": "g/cm3", "status": "provisional", "source": "..." },
    "youngsModulus":  { "value": null, "unit": "GPa",   "status": "unknown",     "source": null } } }
], "looks": [
{ "id": "pctg-clear", "name": "PCTG clear", "category": "plastic/clear", "colour": "#e8f0f4",
  "roughness": 0.12, "metalness": 0, "ior": 1.57, "transmission": 0.9,
  "absorption": { "colour": "#dfeaf0", "distanceMm": 20 },
  "coat": 0, "sheen": 0, "anisotropy": 0, "emission": null,
  "textures": { "colour": null, "normal": null, "roughness": null, "widthMm": null, "rotationDeg": 0 },
  "layers": { "heightMm": 0.2, "strength": 0.4, "direction": "z" }, "pattern": null, "status": "provisional" }
] }"##;
    let text = text.replace("pctg-clear", "none");
    assert!(read(&text, None, None).is_ok());
}

#[test]
fn every_value_needs_a_status_and_a_source() {
    refuses("\"source\": \"page 1\"", "\"source\": null", "the density has no source");
    refuses("\"source\": \"page 1\"", "\"source\": \"  \"", "the source of the density is blank");
    refuses("\"status\": \"documented\", ", "", "\"status\" is missing");
    refuses("\"status\": \"documented\"", "\"status\": \"sure\"", "there is no status \"sure\"");
    refuses("\"value\": 4,", "\"value\": null,", "the density has no value, so its status is unknown");
    refuses("\"value\": null, \"unit\": \"GPa\"", "\"value\": 3, \"unit\": \"GPa\"", "is unknown, so it has no value");
    refuses("\"source\": \"page 3\"", "\"source\": null", "the list of processes has no source");
    refuses("\"value\": [\"slm\", \"cnc\"]", "\"value\": null", "the list of processes has no value");
    // Where one has looked for an unknown value may be said.
    let text = SMALL.replacen("\"unknown\", \"source\": null", "\"unknown\", \"source\": \"not on page 1\"", 1);
    assert!(read(&text, None, None).is_ok());
}

#[test]
fn a_value_has_its_own_unit_and_is_possible() {
    refuses("\"g/cm3\"", "\"kg/m3\"", "the unit has to be \"g/cm3\"");
    refuses("\"unit\": \"g/cm3\", ", "", "the unit is missing; it is \"g/cm3\"");
    assert!(read(&SMALL.replace("\"unit\": \"1\", ", ""), None, None).is_ok());
    refuses("\"value\": 4,", "\"value\": 0,", "the density cannot be 0 g/cm3");
    refuses("\"value\": 4,", "\"value\": -4,", "the density cannot be -4 g/cm3");
    refuses("\"value\": 4,", "\"value\": \"4\",", "the value is not a number");
    refuses("\"value\": 0.3,", "\"value\": 0.6,", "the Poisson's ratio cannot be 0.6");
    refuses("\"density\"", "\"weight\"", "there is no field \"weight\"");
    let mut metal = small().materials.find("metal-a").unwrap().clone();
    for (property, wrong) in [
        (Property::Elongation, -1.0),
        (Property::Haze, 101.0),
        (Property::SofteningTemperature, -300.0),
        (Property::RefractiveIndex, 0.9),
        (Property::Resistivity, 0.0),
        (Property::LinearExpansion, f64::NAN),
        (Property::YoungsModulus, f64::INFINITY),
    ] {
        let mut quantity = metal.get(Property::Density).clone();
        quantity.value = Some(wrong);
        metal.set(property, quantity.clone());
        assert_eq!(metal.check().len(), 1, "{}", property.name());
        quantity.value = Some(1.0);
        metal.set(property, quantity);
        assert_eq!(metal.check().len(), 0, "{}", property.name());
    }
}

#[test]
fn an_entry_has_an_id_a_name_and_a_category() {
    refuses("\"id\": \"metal-a\"", "\"id\": \"metal a\"", "an id has only letters, digits, - and _");
    refuses("\"id\": \"metal-a\"", "\"id\": \"\"", "an id has only letters, digits, - and _");
    refuses("\"id\": \"metal-a\", ", "", "\"id\" is missing");
    refuses("\"name\": \"Metal A\"", "\"name\": \" \"", "the name is empty");
    refuses("\"category\": \"plastic\"", "\"category\": \"plastic/\"", "is not like \"metal/titanium\"");
    refuses("\"category\": \"plastic\"", "\"category\": 3", "\"category\" is not a text");
}

#[test]
fn nothing_comes_twice() {
    refuses("\"id\": \"plastic-b\"", "\"id\": \"metal-a\"", "material \"metal-a\": its id comes twice");
    refuses("\"id\": \"clear\"", "\"id\": \"shiny\"", "look \"shiny\": its id comes twice");
    refuses("\"name\": \"Plastic B\"", "\"name\": \"metal a\"", "\"metal-a\" already has the name \"metal a\"");
    refuses("\"Plastic - Glossy (Clear)\"", "\"Metal - Shiny\"", "\"shiny\" already stands for \"Metal - Shiny\"");
    refuses("[\"slm\", \"cnc\"]", "[\"cnc\", \"cnc\"]", "the process \"cnc\" comes twice");
    // The same faults between two files.
    let files = ["a.json", "b.json"].map(|name| (name.to_string(), SMALL.to_string()));
    let error = Library::read(&files, None, None).unwrap_err();
    assert!(error.to_string().contains("b.json: material \"metal-a\": its id comes twice"), "{error}");
    // A material and a look may have the same id.
    assert!(read(&SMALL.replace("\"shiny\"", "\"metal-a\""), None, None).is_ok());
}

#[test]
fn a_material_names_a_look_and_processes_that_exist() {
    refuses("\"look\": \"shiny\"", "\"look\": \"gone\"", "material \"metal-a\": there is no look \"gone\"");
    refuses("\"slm\"", "\"magic\"", "there is no process \"magic\"");
    refuses("[\"slm\", \"cnc\"]", "\"cnc\"", "the value is not a list");
    refuses("\"properties\": {}", "\"note\": \"new\"", "\"properties\" is missing");
}

#[test]
fn a_look_has_possible_values() {
    refuses("\"#e8f0f4\"", "\"#e8f0f\"", "\"#e8f0f\" is not a colour");
    refuses("\"#e8f0f4\"", "\"e8f0f4\"", "is not a colour");
    refuses("\"#dfeaf0\"", "\"#dfeag0\"", "is not a colour");
    refuses("\"roughness\": 0.12", "\"roughness\": 1.2", "the roughness is 1.2 and not between 0 and 1");
    refuses("\"metalness\": 1", "\"metalness\": -1", "the metalness is -1");
    refuses("\"transmission\": 0.9", "\"transmission\": 90", "the transmission is 90");
    refuses("\"ior\": 1.57", "\"ior\": 0.5", "the ior is 0.5 and not between 1 and 4");
    refuses("\"distanceMm\": 20", "\"distanceMm\": 0", "the distance of the absorption is not above 0");
    refuses("\"strength\": 2", "\"strength\": -2", "the strength of the emission is below 0");
    refuses("\"heightMm\": 0.2", "\"heightMm\": 0", "the height of the layers is not above 0");
    refuses("\"strength\": 0.4", "\"strength\": 4", "the strength of the layers is 4");
    refuses("\"widthMm\": 200", "\"widthMm\": null", "the textures have no width");
    refuses("\"widthMm\": 200", "\"widthMm\": -1", "the width of the textures is not above 0");
    refuses("wood/oak.png", "../oak.png", "is not a file below the library");
    refuses("wood/oak.png", "C:/oak.png", "is not a file below the library");
    refuses("wood/oak.png", "~/oak.png", "is not a file below the library");
    refuses("\"coat\": 0, ", "", "\"coat\" is missing");
    refuses("\"status\": \"provisional\"", "\"status\": \"unknown\"", "its status is not unknown");
    refuses(", \"source\": \"photo 7\"", "", "the status is measured, but there is no source");
}

#[test]
fn a_direction_and_a_kind_are_among_the_known_ones() {
    refuses("\"longest\"", "\"w\"", "\"direction\" is \"w\" and not one of x, y, z, longest, shortest");
    refuses("\"longest\"", "null", "look \"shiny\", \"pattern\": \"direction\" is not a text");
    refuses(", \"direction\": \"longest\"", "", "look \"shiny\", \"pattern\": \"direction\" is missing");
    refuses(", \"direction\": \"z\"", "", "look \"clear\", \"layers\": \"direction\" is missing");
    refuses("\"brushed\"", "\"marble\"", "\"kind\" is \"marble\" and not one of grain, weave, brushed, board, plies");
    refuses("\"kind\": \"brushed\", ", "", "\"kind\" is missing");
    refuses("\"scaleMm\": 0.3", "\"scaleMm\": 0", "the scale of the pattern is not above 0");
    refuses("\"scaleMm\": 0.3", "\"scaleMm\": 0.3, \"picture\": 1", "there is no field \"picture\"");
    for direction in Direction::ALL {
        for kind in PatternKind::ALL {
            let text = SMALL.replace("\"longest\"", &format!("{:?}", direction.key()));
            let text = text.replace("\"anisotropy\": 0.7", "\"anisotropy\": 0");
            let library = read(&text.replace("\"brushed\"", &format!("{:?}", kind.key())), None, None).unwrap();
            let pattern = library.looks.find("shiny").unwrap().pattern.get().unwrap().clone();
            assert_eq!((pattern.kind, pattern.direction), (kind, direction));
        }
    }
}

/// Both are left out when nobody has stated them, and come out as they went in.
#[test]
fn a_pattern_may_have_a_strength_and_dark_plies() {
    let scale = "\"scaleMm\": 0.3";
    let more = |fields: &str| format!("{scale}, {fields}");
    refuses(scale, &more("\"strength\": 1.01"), "the strength of the pattern is 1.01 and not between 0 and 1");
    refuses(scale, &more("\"strength\": -0.1"), "the strength of the pattern is -0.1");
    refuses(scale, &more("\"strength\": null"), "look \"shiny\", \"pattern\": \"strength\" is not a number");
    refuses(scale, &more("\"darkColour\": null"), "look \"shiny\", \"pattern\": \"darkColour\" is not a text");
    refuses(scale, &more("\"darkColour\": \"#a0806\""), "\"#a0806\" is not a colour");
    refuses(scale, &more("\"darkColour\": \"#a08060\""), "only a pattern \"plies\" has a dark colour");

    let plies = SMALL.replace("\"anisotropy\": 0.7", "\"anisotropy\": 0").replace("\"brushed\"", "\"plies\"");
    for (fields, strength, dark_colour) in [
        ("", None, None),
        (", \"strength\": 0", Some(0.0), None),
        (", \"darkColour\": \"#A08060\"", None, Some(Colour([0xa0, 0x80, 0x60]))),
        (", \"strength\": 1, \"darkColour\": \"#000000\"", Some(1.0), Some(Colour([0; 3]))),
    ] {
        let library = read(&plies.replace(scale, &format!("{scale}{fields}")), None, None).unwrap();
        let pattern = &library.looks.find("shiny").unwrap().pattern;
        let direction = Direction::Longest;
        let wanted = Pattern { kind: PatternKind::Plies, scale_mm: 0.3, direction, strength, dark_colour };
        assert_eq!(pattern, &Stated::This(wanted));
        let written = library.export(&[], &["shiny"]).unwrap();
        assert_eq!(written.contains("\"strength\""), strength.is_some(), "{written}");
        assert_eq!(written.contains("\"darkColour\""), dark_colour.is_some(), "{written}");
        // An own look goes before one of the library with the same id.
        let looks = without(json(&written), "materials").write().unwrap();
        let own = read(SMALL, None, Some(&looks)).unwrap();
        assert_eq!(&own.looks.find("shiny").unwrap().pattern, pattern);
    }
}

#[test]
fn an_anisotropy_needs_lines() {
    let pattern = "\"pattern\": { \"kind\": \"brushed\", \"scaleMm\": 0.3, \"direction\": \"longest\" }";
    let fault = "look \"shiny\": the anisotropy needs layers, or a pattern \"brushed\" or \"grain\"";
    refuses(pattern, "\"pattern\": null", fault);
    refuses("\"brushed\"", "\"weave\"", fault);
    refuses("\"brushed\"", "\"board\"", fault);
    refuses("\"brushed\"", "\"plies\"", fault);
    assert!(read(&SMALL.replace("\"brushed\"", "\"grain\""), None, None).is_ok());
    let layers = "\"layers\": { \"heightMm\": 0.2, \"strength\": 0.4, \"direction\": \"y\" }";
    let text = SMALL.replacen("\"layers\": null", layers, 1);
    assert!(read(&text.replace(pattern, "\"pattern\": null"), None, None).is_ok());
    assert!(read(&text.replace("\"brushed\"", "\"weave\""), None, None).is_ok());
}

/// `null` says that a look has none, on purpose. In the library a field that says nothing is a fault. The user's own look
/// may be unfinished, and stays so in the file.
#[test]
fn every_look_of_the_library_states_what_it_has() {
    let states =
        |id: &str, field: &str| format!("the look {id:?} does not state {field:?}; null means that it has none");
    refuses(", \"pattern\": null, \"status\": \"measured\"", ", \"status\": \"measured\"", &states("clear", "pattern"));
    refuses("\"layers\": null,", "", &states("shiny", "layers"));
    let absorption = "\"absorption\": { \"colour\": \"#dfeaf0\", \"distanceMm\": 20 }, ";
    refuses(absorption, "", &states("clear", "absorption"));
    // Clear and without a colour, on purpose. An opaque look has nothing to say.
    assert!(read(&SMALL.replace(absorption, "\"absorption\": null, "), None, None).is_ok());
    assert!(read(&SMALL.replacen("\"absorption\": null, ", "", 1), None, None).is_ok());

    let own = r##"{ "format": "materials-1", "looks": [ { "id": "smoke", "name": "Smoke", "category": "other",
        "colour": "#808080", "roughness": 0.6, "metalness": 0, "ior": 1.5, "transmission": 0.5, "coat": 0, "sheen": 0,
        "anisotropy": 0, "emission": null, "status": "provisional",
        "textures": { "colour": null, "normal": null, "roughness": null, "widthMm": null, "rotationDeg": 0 } } ] }"##;
    let library = read(SMALL, None, Some(own)).unwrap();
    assert_eq!(library.looks.find("smoke").unwrap().unfinished(), ["absorption", "layers", "pattern"]);
    let file = library.export(&[], &["smoke", "clear"]).unwrap();
    let (smoke, clear) = file.split_once("\"clear\"").unwrap();
    for field in ["\"absorption\"", "\"layers\"", "\"pattern\""] {
        assert!(!smoke.contains(field) && clear.contains(field), "{field} in {file}");
    }
}

#[test]
fn a_file_is_one_of_ours_and_has_nothing_else_in_it() {
    refuses("materials-1", "materials-2", "the format is \"materials-2\"");
    refuses("\"format\": \"materials-1\",", "", "\"format\" is missing");
    refuses("\"properties\": {}", "\"properties\": {}, \"wieght\": 3", "there is no field \"wieght\"");
    refuses("\"looks\": [", "\"loks\": [], \"looks\": [", "there is no field \"loks\"");
    refuses("\"materials\": [", "\"materials\": [ 7,", "material is not an object");
    refuses("\"materials\": [", "\"materials\": [,", "small.json: line 3, column 15: this is no value");
    for (built_in, fault) in [("", "ends too early"), ("[]", "is not an object")] {
        assert!(read(built_in, None, None).unwrap_err().to_string().contains(fault));
    }
}

#[test]
fn stock_is_private_and_never_in_a_library() {
    for field in ["\"brand\": \"a\"", "\"place\": \"b\"", "\"amount\": \"c\"", "\"price\": 1", "\"revision\": 3"] {
        refuses("\"properties\": {}", &format!("\"properties\": {{}}, {field}"), "belongs to stock, which is private");
    }
}

#[test]
fn the_look_none_has_to_be_there() {
    refuses("\"id\": \"none\"", "\"id\": \"grey\"", "the look \"none\" is missing");
}

#[test]
fn all_faults_come_at_once() {
    let text = SMALL
        .replace("\"g/cm3\"", "\"kg\"")
        .replace("\"#e8f0f4\"", "\"red\"")
        .replace("\"look\": \"shiny\"", "\"look\": \"x\"");
    let faults = read(&text, Some("{"), Some("{")).unwrap_err().faults;
    // The last two are those of the user's own files.
    assert_eq!(faults.len(), 5, "{faults:?}");
}

#[test]
fn a_folder_that_is_not_there_is_an_error() {
    let folder = common::library();
    assert!(Library::open(&folder, None, None).is_ok());
    assert!(Library::open(&folder.join("nothing"), None, None).is_err());
}
