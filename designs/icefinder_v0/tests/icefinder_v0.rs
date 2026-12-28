// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The pendant against its intent in README.md.

use cad::outside::Kept;
use cad::*;
use fusion::{App, Files};
use icefinder_v0::{FILES, ICEFINDER_V0};
use io::json::Json;
use std::rc::Rc;

/// The parts of the base, for the import. Nothing is written.
struct Parts(&'static [(&'static str, &'static str)]);

impl Files for Parts {
    fn read(&self, path: &str) -> std::io::Result<Vec<u8>> {
        let found = self.0.iter().find(|(name, _)| *name == path);
        found.map(|(_, content)| content.as_bytes().to_vec()).ok_or_else(|| std::io::ErrorKind::NotFound.into())
    }

    fn write(&self, _: &str, _: &[u8]) -> std::io::Result<()> {
        Err(std::io::ErrorKind::PermissionDenied.into())
    }
}

/// Builds the pendant in a new document with these settings and the defaults for all others.
fn built(values: &[(&str, Json)]) -> Result<Component> {
    built_from(FILES, values)
}

fn built_from(files: &'static [(&'static str, &'static str)], values: &[(&str, Json)]) -> Result<Component> {
    let app = App::new(Rc::new(design::Rattle));
    app.open_files(Rc::new(Parts(files)));
    let root = Component::root_of(&app)?;
    let values = values.iter().map(|(key, value)| (key.to_string(), value.clone())).collect();
    ICEFINDER_V0.run(&root, &Settings::new(values), &Kept(files))?;
    Ok(root)
}

/// The bodies of the pendant with their names.
fn bodies(root: &Component) -> Result<Vec<(String, BRepBody)>> {
    let mut found = Vec::new();
    for occurrence in root.all_occurrences()?.items()? {
        for body in occurrence.b_rep_bodies()?.items()? {
            found.push((body.name()?, body));
        }
    }
    Ok(found)
}

fn body<'a>(bodies: &'a [(String, BRepBody)], wanted: &str) -> &'a BRepBody {
    let found = bodies.iter().find(|(name, _)| name == wanted);
    &found.unwrap_or_else(|| panic!("no body is called {wanted}")).1
}

/// The corners of the box around a body in millimetres: the lowest x, y and z, then the highest.
fn around(body: &BRepBody) -> Result<[f64; 6]> {
    let around = body.bounding_box()?;
    let (low, high) = (around.min_point()?, around.max_point()?);
    Ok([low.x()?, low.y()?, low.z()?, high.x()?, high.y()?, high.z()?].map(|length| length * 10.0))
}

/// The volume of a body in cubic millimetres.
fn volume(body: &BRepBody) -> Result<f64> {
    Ok(body.volume()? * 1000.0)
}

/// Whether a point, in millimetres, lies in a body.
fn holds(body: &BRepBody, [x, y, z]: [f64; 3]) -> Result<bool> {
    Ok(body.point_containment(&point(mm(x), mm(y), mm(z)))? == PointContainment::PointInsidePointContainment)
}

/// The point that is so far from the axis at this angle.
fn at(degrees: f64, r: f64, z: f64) -> [f64; 3] {
    let angle = degrees.to_radians();
    [r * angle.cos(), r * angle.sin(), z]
}

fn near(found: f64, wanted: f64, by: f64) -> bool {
    (found - wanted).abs() <= by
}

/// The usual pendant, built once: its parts, where each lies, and what stands for the bought ones.
#[test]
fn is_what_the_readme_says() -> Result<()> {
    let root = built(&[])?;
    let bodies = bodies(&root)?;
    for (name, body) in &bodies {
        println!("{name}: {:?}, {:.3} mm3", around(body)?, volume(body)?);
        assert!(body.is_solid()? && body.lumps()?.count()? == 1, "{name} is not one solid piece");
    }
    let printed: Vec<&str> =
        bodies.iter().map(|(name, _)| name.as_str()).filter(|name| !name.starts_with("MOCK_")).collect();
    let parts = [
        ("IF0 01 Holder Shell", -4.1, 17.0845),
        ("IF0 02 Face", 13.4, 17.4),
        ("IF0 03 Back Lid", -5.7, 7.53),
        ("IF0 09 Drawer Body", -3.9, 5.9),
        ("IF0 13 Drawer Bolt A", -6.1, -1.3),
        ("IF0 15 Mask Plate", 12.2, 13.2),
        ("IF0 16 Diffuser", 11.6, 13.2),
    ];
    assert_eq!(printed.len(), parts.len(), "{printed:?}");
    for (name, rear, front) in parts {
        let around = around(body(&bodies, name))?;
        assert!(near(around[2], rear, 0.02) && near(around[5], front, 0.02), "{name}: {} to {}", around[2], around[5]);
    }
    assert_eq!(bodies.len(), 33);

    let volume_of = |name: &str| volume(body(&bodies, name));
    let pi = std::f64::consts::PI;
    for (name, wanted) in [
        ("MOCK_PACK_LIPO_1000", 41.5 * 24.8 * 10.1),
        ("MOCK_FOAM_TAPE_0p5", 41.5 * 24.8 * 0.5),
        ("MOCK_NFC_COIL_146236", 25.0 * 15.0 * 0.27),
        // The head 3.8 across and 1.4 high, the shank 2 across and 4 long.
        ("MOCK_FRONT_SCREW_M2x4_85", pi * (1.9 * 1.9 * 1.4 + 4.0)),
        // 3.2 across and 3 long, with a hole of 1.6.
        ("MOCK_FRONT_INSERT_M2_85", pi * (1.6 * 1.6 - 0.8 * 0.8) * 3.0),
    ] {
        let found = volume_of(name)?;
        assert!(near(found, wanted, 1e-4 * wanted), "{name}: {found} and not {wanted}");
    }
    has_its_openings(&bodies)?;
    has_nothing_printed_in_each_other(&root, &bodies)
}

/// The windows for the two switches and the opening for the plug, and the plastic that holds what is behind them.
fn has_its_openings(bodies: &[(String, BRepBody)]) -> Result<()> {
    let (shell, lid) = (body(bodies, "IF0 01 Holder Shell"), body(bodies, "IF0 03 Back Lid"));
    for (what, place, in_shell, in_lid) in [
        ("the window of the button", at(194.5, 36.5, 7.2), false, false),
        ("the block under the button", at(194.5, 36.5, 4.0), false, true),
        ("the post behind the button", at(194.5, 34.2, 7.0), false, true),
        ("the wall above the button", at(194.5, 36.5, 9.6), true, false),
        ("the window of the slide switch", at(265.6, 36.5, 7.2), false, false),
        ("the block under the slide switch", at(265.6, 36.5, 5.0), false, true),
        ("the post behind the slide switch", at(265.6, 33.0, 7.0), false, true),
        ("the opening for the plug", at(150.0, 37.9, 5.6), false, false),
        ("the skin above the plug", at(150.0, 37.9, 8.0), true, false),
        ("the shelf under the socket", at(150.0, 35.0, 1.0), false, true),
        ("a post for the boards, beside its hole", [-19.681 + 2.5, -4.688, 0.0], false, true),
        ("the hole in that post", [-19.681, -4.688, 0.0], false, false),
    ] {
        assert_eq!((holds(shell, place)?, holds(lid, place)?), (in_shell, in_lid), "{what}, {place:?}");
    }
    Ok(())
}

/// No two of the printed parts take up the same room. They touch, and what is less than `interference_tol_mm3` counts as that:
/// a bolt and the drawer have 0.000009 mm³ in common, already in the files of the base.
fn has_nothing_printed_in_each_other(root: &Component, bodies: &[(String, BRepBody)]) -> Result<()> {
    let entities = ObjectCollection::create(root)?;
    for (_, body) in bodies.iter().filter(|(name, _)| !name.starts_with("MOCK_")) {
        entities.add(body)?;
    }
    let design = root.parent_design()?;
    let results = design.analyze_interference(&design.create_interference_input(&entities)?)?;
    let name = |entity: Thing| BRepBody::cast(&entity)?.expect("a body").name();
    let mut found = Vec::new();
    for i in 0..results.count()? {
        let result = results.item(i)?;
        let room = volume(&result.interference_body()?)?;
        if room > 0.001 {
            found.push((name(result.entity_one()?)?, name(result.entity_two()?)?, room));
        }
    }
    assert!(found.is_empty(), "{found:?}");
    Ok(())
}

/// The letters on the Face are left out, unless they are wanted.
#[test]
fn has_letters_on_its_face_if_they_are_wanted() -> Result<()> {
    let few = [("include_mocks", false.json())];
    let with = [("include_mocks", false.json()), ("face_text", true.json())];
    let (without, with) = (bodies(&built(&few)?)?, bodies(&built(&with)?)?);
    let letters = volume(body(&with, "IF0 02 Face"))? - volume(body(&without, "IF0 02 Face"))?;
    assert!(near(letters, 88.0, 1.0), "{letters}");
    let faces = |bodies: &[(String, BRepBody)]| body(bodies, "IF0 02 Face").faces()?.count();
    let (few, many) = (faces(&without)?, faces(&with)?);
    println!("{letters} mm3, {few} and {many} faces");
    // The base has 1189, and each of the 56 letters at least a top and three sides.
    assert!(many == 1189 && many - few >= 56 * 4, "{few} and {many}");
    Ok(())
}

/// The two older arrangements: one board beside the drawer, and the base without the bed of its controller.
#[test]
fn builds_the_older_arrangements() -> Result<()> {
    let old = [("contract03", false.json())];
    let one_board = [("contract03", false.json()), ("s01_deltas", true.json())];
    let (old, one_board) = (bodies(&built(&old)?)?, bodies(&built(&one_board)?)?);
    // The parts of the base without the second bolt, and three mocks.
    assert_eq!(old.len(), 9 + 3);
    assert_eq!(one_board.len(), 9 + 25);
    for (name, body) in old.iter().chain(&one_board) {
        assert!(body.is_solid()?, "{name} encloses nothing");
    }
    // The posts for the board stand on the Lid, 5.8 across, with holes for the inserts.
    let post = |z| [-16.352, 22.778 + 2.2, z];
    for z in [0.0, 1.0, 2.0] {
        assert!(
            holds(body(&one_board, "IF0 03 Back Lid"), post(z))? && !holds(body(&old, "IF0 03 Back Lid"), post(z))?
        );
    }
    Ok(())
}

/// What cannot be built, with its reason.
#[test]
fn says_why_it_builds_nothing() {
    let refused = |values: &[(&str, Json)]| built(values).expect_err("it is refused").last_line();
    assert_eq!(refused(&[("s01_deltas", true.json())]), "ValueError: contract03 and s01_deltas are exclusive");
    assert_eq!(
        refused(&[("mode_proud", 2.0.json())]),
        "ValueError: mode_proud is read-only (derived from plan()); change its plan parameter instead"
    );
    // A wider bridge for the wires leaves no air between two parts.
    let plan = refused(&[("deck_d1", (-21.35).json())]);
    assert_eq!(
        plan,
        "AssertionError: IceFinder_v0 plan gates failed: ['clearance.min 3-D part/board/Lid-feature to plastic, metal, wires']"
    );
    // The mask would become too thin.
    assert_eq!(
        refused(&[("diffuser_t", 1.4.json()), ("include_mocks", false.json())]),
        "ValueError: diffuser optical thickness 1.400 outside the contract range [0.6, 1.2]"
    );
}

/// Another part of the base than the one with the known hash is not taken.
#[test]
fn takes_only_the_parts_that_it_knows() {
    const OTHER: &[(&str, &str)] =
        &[FILES[0], FILES[1], FILES[2], FILES[3], ("data/base_parts/bolt_a.step", "ISO-10303-21;")];
    let stop = built_from(OTHER, &[]).expect_err("it is refused").last_line();
    assert!(stop.starts_with("ImportError_: sha256 mismatch for data/base_parts/bolt_a.step: got "), "{stop}");
}

/// The tables in README.md have the settings of the code, in their order, with the default and the range of each.
#[test]
fn has_the_settings_of_its_intent() {
    let schema = ICEFINDER_V0.schema.expect("the pendant has settings")();
    assert_eq!(schema.name, "IceFinder_v0 (base import + deltas)");
    let number = |number: f64| ((number * 1e6).round() / 1e6).to_string();
    let shown = |found: Option<f64>| found.map(number).unwrap_or_default();
    let rows = schema.parameters().map(|parameter| {
        let (low, high) = parameter.range.unzip();
        let default = match &parameter.default {
            Json::Number(default) => number(*default),
            other => other.write().expect("a default can be written"),
        };
        [format!("`{}`", parameter.key), default, shown(low), shown(high), shown(parameter.step)]
    });
    let table =
        include_str!("../README.md").lines().filter(|line| line.starts_with("| `") && line.matches('|').count() == 7);
    let table =
        table.map(|line| line.split('|').map(|cell| cell.trim().to_string()).skip(1).take(5).collect::<Vec<_>>());
    assert_eq!(rows.map(Vec::from).collect::<Vec<_>>(), table.collect::<Vec<_>>());
}
