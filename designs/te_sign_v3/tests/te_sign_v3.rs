// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The sign against its intent in README.md. No test needs a font: where labels are not the matter they are switched off.

use cad::outside::Kept;
use cad::*;
use fusion::App;
use io::json::Json;
use std::path::PathBuf;
use std::rc::Rc;
use te_sign_v3::{PLAN, TE_SIGN_V3};

/// The parts of the sign that are written in letters.
const LETTERS: [&str; 5] =
    ["enable_gt_annotations", "enable_build_book", "enable_hole_labels", "pb_hole_labels", "td_hole_labels"];

/// The layers with bodies.
const LAYERS: [&str; 7] = [
    "enable_back_panel",
    "enable_ribs",
    "enable_outer_wall",
    "enable_panels_base",
    "enable_front_panel",
    "enable_top_design",
    "enable_latch_guides",
];

/// Builds the sign in a new document with these settings and the defaults for all others. Gives how it ended, and what the
/// design said.
fn built(values: &[(&str, Json)]) -> (Result<Component>, Vec<String>) {
    let app = App::new(Rc::new(design::Rattle)).with_fonts(vec![PathBuf::from("a folder that is not there")]);
    let values = values.iter().map(|(key, value)| (key.to_string(), value.clone())).collect();
    let done = Component::root_of(&app)
        .and_then(|root| TE_SIGN_V3.run(&root, &Settings::new(values), &Kept(&[PLAN])).map(|()| root));
    (done, app.report().expect("a report").said)
}

/// These settings, and no letters.
fn without_letters<'a>(values: &[(&'a str, Json)]) -> Vec<(&'a str, Json)> {
    LETTERS.map(|key| (key, false.json())).into_iter().chain(values.iter().cloned()).collect()
}

/// Only these layers, with these settings and no letters.
fn only<'a>(layers: &[&str], values: &[(&'a str, Json)]) -> Vec<(&'a str, Json)> {
    let layers = LAYERS.map(|layer| (layer, layers.contains(&layer).json()));
    let others: Vec<(&str, Json)> = layers.into_iter().chain(values.iter().cloned()).collect();
    without_letters(&others)
}

/// The bodies of the sign with the names of their components.
fn bodies(root: &Component) -> Result<Vec<(String, String, BRepBody)>> {
    let mut found = Vec::new();
    for occurrence in root.all_occurrences()?.items()? {
        for body in occurrence.b_rep_bodies()?.items()? {
            found.push((occurrence.component()?.name()?, body.name()?, body));
        }
    }
    Ok(found)
}

/// The corners of the box around a body in millimetres: the lowest x, y and z, then the highest.
fn around(body: &BRepBody) -> Result<[f64; 6]> {
    let around = body.bounding_box()?;
    let (low, high) = (around.min_point()?, around.max_point()?);
    Ok([low.x()?, low.y()?, low.z()?, high.x()?, high.y()?, high.z()?].map(|length| length * 10.0))
}

/// The box around all bodies whose names begin like this, and how many there are.
fn together(bodies: &[(String, String, BRepBody)], start: &str) -> Result<(usize, [f64; 6])> {
    let mut box_of_all = [f64::INFINITY, f64::INFINITY, f64::INFINITY, -f64::INFINITY, -f64::INFINITY, -f64::INFINITY];
    let mut count = 0;
    for (_, name, body) in bodies {
        if !name.starts_with(start) {
            continue;
        }
        count += 1;
        for (side, length) in around(body)?.into_iter().enumerate() {
            box_of_all[side] = if side < 3 { box_of_all[side].min(length) } else { box_of_all[side].max(length) };
        }
    }
    Ok((count, box_of_all))
}

fn near(found: f64, wanted: f64, by: f64) -> bool {
    (found - wanted).abs() <= by
}

/// The whole sign, built once: its bodies, where each layer lies, its size, its lights, and what runs into what.
#[test]
fn is_what_the_readme_says() -> Result<()> {
    let (done, said) = built(&without_letters(&[]));
    println!("{}", said.join("\n"));
    let root = done?;
    let bodies = bodies(&root)?;
    assert_eq!(bodies.len(), 45);
    for (_, name, body) in &bodies {
        assert!(body.is_solid()?, "{name} encloses nothing");
    }
    // The names begin like this, so many are there, and they lie between these heights.
    for (start, count, back, front) in [
        ("BP_", 2, 0.0, 19.05),
        ("back_brace_", 4, -19.05, 0.0),
        ("wall_", 10, 19.05, 114.3),
        ("wall_L1_", 2, 19.05, 38.1),
        ("wall_L5_", 2, 95.25, 114.3),
        ("panels_base_", 2, 95.25, 114.3),
        ("pb_splice_", 6, 76.2, 95.25),
        ("panel_P", 11, 107.95, 114.3),
        ("top_design_", 2, 114.3, 133.35),
        ("latch_guide_", 8, 54.3, 133.35),
    ] {
        let (found, around) = together(&bodies, start)?;
        assert_eq!(found, count, "{start}");
        assert!(near(around[2], back, 1e-6) && near(around[5], front, 1e-6), "{start}: {} to {}", around[2], around[5]);
    }
    // 77.6625 and 98.8 inches: 6' 5.6625" by 8' 2.8".
    let (_, panel) = together(&bodies, "BP_")?;
    let (width, height) = (panel[3] - panel[0], panel[4] - panel[1]);
    assert!(near(width, 77.6625 * 25.4, 0.01) && near(height, 98.8 * 25.4, 0.01), "{width} by {height}");
    has_a_dip_for_each_light(&root)?;
    has_the_corners_of_the_panels(&bodies)?;
    has_only_marks_and_splices_in_each_other(&root, &bodies)
}

/// 74 lights: 40 on half A and 34 on half B.
fn has_a_dip_for_each_light(root: &Component) -> Result<()> {
    let mut dips = Vec::new();
    for occurrence in root.all_occurrences()?.items()? {
        for name in ["00_BP_A_led_dips", "00_BP_B_led_dips"] {
            if let Some(sketch) = occurrence.component()?.sketches()?.item_by_name(name)? {
                dips.push((name, sketch.sketch_curves()?.sketch_circles()?.count()?));
            }
        }
    }
    assert_eq!(dips, [("00_BP_A_led_dips", 40), ("00_BP_B_led_dips", 34)]);
    Ok(())
}

/// 59 pairs of bodies take up the same room, and none of them would be in the way: the marks for the latches stand in the
/// wall and beside the top design, the plates behind the seam of the base go into the wall, and panel P5 runs into P6. The
/// halves of the wall share a film along the seam of the lower four layers, 0.00004 mm at its thickest: the design rounds
/// a corner of half A to three decimals, and half B is cut beside it.
fn has_only_marks_and_splices_in_each_other(root: &Component, bodies: &[(String, String, BRepBody)]) -> Result<()> {
    let entities = ObjectCollection::create(root)?;
    for (_, _, body) in bodies {
        entities.add(body)?;
    }
    let design = root.parent_design()?;
    let results = design.analyze_interference(&design.create_interference_input(&entities)?)?;
    let name = |entity: Thing| BRepBody::cast(&entity)?.expect("a body").name();
    let mut found = Vec::new();
    for i in 0..results.count()? {
        let result = results.item(i)?;
        let room = result.interference_body()?.volume()? * 1000.0;
        found.push((name(result.entity_one()?)?, name(result.entity_two()?)?, room));
    }
    for (one, other, count) in [
        ("latch_guide_", "wall_", 32),
        ("latch_guide_", "top_design_", 8),
        ("pb_splice_", "wall_", 12),
        ("pb_splice_", "pb_splice_", 2),
        ("panel_P", "panel_P", 1),
        ("wall_", "wall_", 4),
    ] {
        let are = |a: &str, b: &str| a.starts_with(one) && b.starts_with(other);
        assert_eq!(found.iter().filter(|(a, b, _)| are(a, b) || are(b, a)).count(), count, "{one} and {other}");
    }
    assert_eq!(found.len(), 59, "{found:?}");
    let films = found.iter().filter(|(one, other, _)| one.starts_with("wall_") && other.starts_with("wall_"));
    assert!(films.map(|(.., room)| *room).all(|room| room < 0.1), "{found:?}");
    let (one, other, room) = found.iter().find(|(one, ..)| one.starts_with("panel_P")).expect("two panels");
    assert!(near(*room, 65.2, 0.05), "{one} and {other}: {room} mm³");
    Ok(())
}

/// The underside of each panel has the corners that were read from the original's model, which are kept with four decimals,
/// and no others.
fn has_the_corners_of_the_panels(bodies: &[(String, String, BRepBody)]) -> Result<()> {
    let kept = include_str!("te_sign_v3_panels_asbuilt.json");
    let Json::Object(wanted) = Json::read(kept.as_bytes()).expect("JSON") else { panic!("not an object") };
    assert_eq!(wanted.len(), 11);
    for (panel, corners) in &wanted {
        let corners: Vec<[f64; 2]> = corners.as_list().expect("corners").iter().map(point_of).collect();
        let (_, _, body) = bodies.iter().find(|(_, name, _)| name == panel).expect("a body for each panel");
        // The body itself, without its place in the sign. All layers stand where their components do.
        let ours = underside(&body.native_object()?.expect("a body in a component"))?;
        let off = apart(&corners, &ours).max(apart(&ours, &corners));
        assert!(off <= 1e-4, "{panel}: a corner is {off} mm away");
    }
    Ok(())
}

fn point_of(entry: &Json) -> [f64; 2] {
    let numbers = entry.as_list().expect("two numbers");
    [0, 1].map(|axis: usize| numbers[axis].as_number().expect("a number"))
}

/// The corners around the lowest face of a panel in millimetres, without those of the holes for the screws.
fn underside(body: &BRepBody) -> Result<Vec<[f64; 2]>> {
    let mut lowest: Option<(f64, BRepFace)> = None;
    for face in body.faces()?.items()? {
        let top = face.bounding_box()?.max_point()?.z()?;
        if lowest.as_ref().is_none_or(|(height, _)| top < *height) {
            lowest = Some((top, face));
        }
    }
    let mut outer: Option<(f64, BRepLoop)> = None;
    let loops = lowest.expect("a face").1.loops()?;
    for i in 0..loops.count()? {
        let around = loops.item(i)?;
        let (low, high) = (around.bounding_box()?.min_point()?, around.bounding_box()?.max_point()?);
        let width = high.x()? - low.x()?;
        if outer.as_ref().is_none_or(|(widest, _)| width > *widest) {
            outer = Some((width, around));
        }
    }
    let mut corners = Vec::new();
    for edge in outer.expect("an outline").1.edges()?.items()? {
        for end in [edge.start_vertex()?, edge.end_vertex()?] {
            let end = end.geometry()?;
            corners.push([end.x()? * 10.0, end.y()? * 10.0]);
        }
    }
    Ok(corners)
}

/// How far the most distant of these points is from the nearest of the others.
fn apart(points: &[[f64; 2]], others: &[[f64; 2]]) -> f64 {
    let nearest = |at: &[f64; 2]| {
        others.iter().map(|other| (at[0] - other[0]).hypot(at[1] - other[1])).fold(f64::INFINITY, f64::min)
    };
    points.iter().map(nearest).fold(0.0, f64::max)
}

/// With three boards the wall ends 38.1 mm lower, at 76.2. A mark for a latch is 50 mm wide and 17 deep and begins 60 mm
/// below that. It ends at the front of the top design. Without a panels base that is the one on a wall of five boards, as
/// README.md says: 133.35.
#[test]
fn a_wall_of_three_boards_is_lower() -> Result<()> {
    let settings = [("wall_layer_count", 3_i64.json()), ("latch_count", 5_i64.json())];
    let root = built(&only(&["enable_outer_wall", "enable_latch_guides"], &settings)).0?;
    let bodies = bodies(&root)?;
    let (count, wall) = together(&bodies, "wall_")?;
    assert_eq!((count, bodies.len()), (6, 11));
    assert!(near(wall[2], 19.05, 1e-6) && near(wall[5], 76.2, 1e-6), "{wall:?}");
    for (_, name, body) in bodies.iter().filter(|(_, name, _)| name.starts_with("latch_guide_")) {
        let volume = body.volume()? * 1000.0;
        assert!(near(volume, 50.0 * 17.0 * (133.35 - 16.2), 1e-3), "{name}: {volume} mm³");
    }
    Ok(())
}

/// The errors of a build go into what it says, as with the original, and it ends with one that only says that it failed.
#[test]
fn says_why_it_builds_nothing() {
    let back_panel = |key: &'static str, value: Json| only(&["enable_back_panel"], &[(key, value)]);
    for (settings, reason) in [
        (without_letters(&[("pb_border_width_mm", 34.0.json()), ("pb_fit_clearance_mm", 3.0.json())]), "lip 1.10 mm"),
        (without_letters(&[("pb_poly_thickness_mm", 19.05.json())]), "polycarb thickness 19.05 mm"),
        // A seam that is no `custom` one leaves no border behind some screws: the README says so.
        (
            back_panel("seam_mode", "jagged".to_string().json()),
            "[row13_points] base fastener (1405.3,2006.0) in half B",
        ),
    ] {
        let (done, said) = built(&settings);
        assert_eq!(done.expect_err(reason).last_line(), "build_artifact returned False");
        let told = said.iter().find(|line| line.starts_with("Model Build Failed: "));
        assert!(told.is_some_and(|line| line.contains(reason)), "{reason}: {said:?}");
    }
    // A font that is not there is a limit of ours, not a refusal of Fusion's. The design does not catch it.
    let (done, _) = built(&[]);
    let stop = done.expect_err("the first text of the sign needs a font");
    let line = "NotImplementedError: the font 'Arial' is not installed on this computer (a limit of this program)";
    assert_eq!(stop.last_line(), line);
    let (done, _) = built(&[("build_book", true.json())]);
    let stop = done.expect_err("there is no build book");
    assert_eq!(stop.last_line(), "NotImplementedError: te_sign_v3: the build book is not written in Rattle");
}

/// The tables of the settings in README.md have the same keys, defaults, ranges and steps.
#[test]
fn has_the_settings_of_its_intent() {
    let schema = TE_SIGN_V3.schema.expect("the sign has settings")();
    let number = |number: f64| ((number * 1e6).round() / 1e6).to_string();
    let shown = |found: Option<f64>| found.map(number).unwrap_or_default();
    let rows = schema.parameters().map(|parameter| {
        let (low, high) = parameter.range.unzip();
        let default = match &parameter.default {
            Json::Number(default) => number(*default),
            Json::Text(default) => default.clone(),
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
