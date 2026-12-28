// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The plan against sizes that are worked out by hand, and most of the house against its own check.

use echoes_kernel::file::json::Json;
use house::ground::{FOOTING, GRAVEL, SLAB};
use house::kit::{House, size};
use house::plan::{BOARD, DEPTH, INNER, LENGTH, OUT, OUTER, OUTLINE, PITCH, ROOMS, STEP, STUD, WING, walls};
use house::skin::SHEATHING;
use house::trades::TRADES;
use house::trusses::APART;
use house::{check, file};

/// The work with soft edges. It takes minutes, and the program that writes the files looks at it.
const SLOW: [&str; 3] = ["kitchen", "baths and laundry", "furniture"];

/// The house without that work.
fn quick() -> echoes_kernel::Result<House> {
    let mut house = House::default();
    TRADES.iter().filter(|(name, _)| !SLOW.contains(name)).try_for_each(|(_, build)| build(&mut house))?;
    Ok(house)
}

#[test]
fn the_rooms_and_the_walls_fill_the_outline() {
    let whole = size(&OUTLINE);
    assert_eq!(whole, LENGTH * DEPTH + WING * OUT);
    assert_eq!(whole, 119_360_000.0);
    let mut rooms = 0.0;
    for room in &ROOMS {
        let parts: f64 = room.parts.iter().map(|[west, south, east, north]| (east - west) * (north - south)).sum();
        assert!((size(room.corners) - parts).abs() < 1.0, "{}: {} and {parts}", room.name, size(room.corners));
        rooms += parts;
    }
    // The walls take the rest: the outer ones all around, and the inner ones between the rooms.
    let around = 2.0 * (LENGTH + DEPTH + OUT) * OUTER - 4.0 * OUTER * OUTER;
    let inner = whole - around - rooms;
    let lines: f64 = walls().iter().filter(|wall| wall.depth == INNER).map(|wall| wall.length() * INNER).sum();
    assert!((inner - lines).abs() < 0.02 * lines, "{inner} and {lines}");
}

#[test]
fn every_opening_is_inside_of_its_wall_and_beside_the_others() {
    let mut count = 0;
    for wall in walls() {
        let mut last = 0.0;
        for opening in wall.openings {
            let (from, to) = wall.place(opening);
            assert!(from >= last && to > from && to <= wall.length(), "{}: {from} to {to} after {last}", wall.name);
            assert!(opening.sill < opening.head);
            last = to;
            count += 1;
        }
    }
    assert_eq!(count, 22);
}

#[test]
fn the_parts_are_closed_and_share_no_space() -> Result<(), Box<dyn std::error::Error>> {
    let house = quick()?;
    let found = check::check(&house)?;
    assert_eq!(found.faults, 0, "{}", found.text);
    assert!(found.text.starts_with(&format!("{} parts", house.parts.len())), "{}", found.text);
    Ok(())
}

#[test]
fn the_scene_says_what_a_film_needs() -> Result<(), Box<dyn std::error::Error>> {
    let mut house = House::default();
    TRADES.iter().take(3).try_for_each(|(_, build)| build(&mut house))?;
    let bytes = file::scene(&house)?;
    // A GLB file begins with 12 bytes, then the length of its text, four letters, and the text.
    let length = u32::from_le_bytes(bytes[12..16].try_into()?) as usize;
    let whole = Json::read(&bytes[20..20 + length])?;
    let nodes = whole.get("nodes").and_then(Json::as_list).ok_or("no nodes")?;
    assert_eq!(nodes.len(), house.parts.len());
    for (node, part) in nodes.iter().zip(&house.parts) {
        let notes = node.get("extras").ok_or("a part without notes")?;
        assert_eq!(node.get("name").and_then(Json::as_text), Some(part.tag.name));
        assert_eq!(notes.get("stage").and_then(Json::as_number), Some(f64::from(part.tag.stage as u32)));
        assert_eq!(notes.get("group").and_then(Json::as_number), Some(f64::from(part.tag.group)));
    }
    let text = std::str::from_utf8(&bytes[20..20 + length])?;
    let plan = text.split_once("\"plan\":").ok_or("no plan")?.1;
    for (word, count) in
        [("\"outline\":", 1), ("\"depth\":", walls().len()), ("\"kind\":", 22), ("\"label\":", ROOMS.len())]
    {
        assert_eq!(plan.matches(word).count(), count, "{word}");
    }
    Ok(())
}

#[test]
fn the_film_names_the_sizes_of_the_program() {
    let story = include_str!("../film/story.js");
    let said = [
        format!("footing {} × {}  stem wall", FOOTING.0, FOOTING.1),
        format!("gravel {GRAVEL}  >  slab {SLAB}"),
        format!("stud {STUD} × {OUTER}, {STUD} × {INNER}  every {STEP}"),
        format!("openings out of {BOARD} board"),
        format!("openings out of {SHEATHING} board"),
        format!("ceiling {BOARD}"),
        format!("pitch 2 : 3  every {APART}"),
        format!("HOUSE {} × {} M", LENGTH / 1000.0, (DEPTH + OUT) / 1000.0),
    ];
    assert_eq!(PITCH, 2.0 / 3.0);
    for words in said {
        assert!(story.contains(&words), "{words}");
    }
}
