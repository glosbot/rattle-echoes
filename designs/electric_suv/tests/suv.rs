// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The sizes of the plan, the car against its own check, and the film against the plan and against the parts.
//!
//! The quick test builds the trades that take a second or so. The one of the whole car takes minutes, so it runs only
//! when it is asked for: `cargo test --release -- --ignored`.

use echoes_kernel::Vec3;
use echoes_kernel::file::json::Json;
use electric_suv::drawing::at;
use electric_suv::held::loose;
use electric_suv::kit::{Car, Part};
use electric_suv::looks::Look;
use electric_suv::make::build;
use electric_suv::plan::{
    BEHIND, BELT, CELL, CELLS, CHARGE_DOOR, DISC, DOORS, EYE, FLARE, FRONT, GAP, MODULE_ROWS, NOSE, NUTS, PACK,
    PACK_HALF, PACK_HEIGHT, REAR, SEATS, SIDE, SIZE, SKID, TAIL, TEETH, TRACK, TYRE, WHEEL,
};
use electric_suv::skin::roof;
use electric_suv::trades::{TRADES, Trade};
use electric_suv::{check, file};
use std::collections::BTreeSet;
use std::sync::OnceLock;

type Done = Result<(), Box<dyn std::error::Error>>;

/// The car with some of its work.
fn some(wanted: impl Fn(&Trade) -> bool) -> echoes_kernel::Result<Car> {
    let mut car = Car::default();
    TRADES.iter().filter(|trade| wanted(trade)).try_for_each(|trade| (trade.build)(&mut car))?;
    Ok(car)
}

/// How many parts have a name.
fn count(car: &Car, name: &str) -> usize {
    car.parts.iter().filter(|part| part.tag.name == name).count()
}

#[test]
fn the_plan_fits_together() {
    assert_eq!((TAIL - NOSE, REAR - FRONT), (SIZE.0, 3_060.0));
    // The middle of the glass roof is the highest place
    let highest = (1_150..3_400).step_by(5).map(|x| roof(f64::from(x), 0.0)).fold(0.0, f64::max);
    assert!((highest - SIZE.2).abs() < 0.1, "{highest:.2}");
    // The tyres stand on the ground, inside of the wings and clear of the battery.
    assert_eq!(WHEEL, TYRE.0);
    assert!(TRACK + TYRE.1 / 2.0 < FLARE && SIDE < FLARE && 2.0 * FLARE < SIZE.1);
    assert!(PACK.0 - FRONT > TYRE.0 && REAR - PACK.1 > TYRE.0);
    // The skid plates are the lowest place, below the battery.
    assert!(SKID < PACK_HEIGHT.0 && PACK_HEIGHT.1 < BELT && BELT < SIZE.2);
    // The driving wheel of each step has fewer teeth than the driven one.
    assert!(TEETH[0] < TEETH[1] && TEETH[2] < TEETH[3]);
    // The charge port is in the left wing, behind the wheel and below the belt.
    let ((from, low), (to, high)) = CHARGE_DOOR;
    assert!(from > FRONT + TYRE.0 - 1.0 && to < DOORS.0 && low > WHEEL && high < BELT);
}

/// What has to be true of the car and of the most of it.
fn fine(car: &Car) -> Done {
    assert_eq!(count(car, "battery cell"), 2 * MODULE_ROWS * CELLS.0 * CELLS.1);
    assert_eq!(count(car, "wheel nut"), 4 * NUTS.0);
    assert_eq!((count(car, "tyre"), count(car, "brake disc"), count(car, "rotor")), (4, 4, 2));
    let found = check::check(car)?;
    assert!(found.shared.is_empty(), "{}", found.text);
    assert!(found.scattered.is_empty(), "{}", found.text);
    Ok(())
}

#[test]
fn the_parts_are_closed_and_share_no_space() -> Done {
    fine(&some(|trade| !trade.slow)?)
}

/// All of the car, built once for the two tests that need it.
fn whole() -> Result<&'static Car, String> {
    static WHOLE: OnceLock<Result<Car, String>> = OnceLock::new();
    WHOLE.get_or_init(|| build(&TRADES, &mut |_| ()).map_err(|error| error.to_string())).as_ref().map_err(String::clone)
}

#[test]
#[ignore = "takes minutes: all trades"]
fn the_whole_car_is_closed_and_shares_no_space() -> Done {
    fine(whole()?)
}

#[test]
#[ignore = "takes minutes: all trades"]
fn the_whole_car_has_the_size_of_its_plan_and_the_parts_of_its_film() -> Done {
    let car = whole()?;
    let (low, high) = car.size();
    let (length, width, height) = SIZE;
    let sizes = [(high.x - low.x, length), (high.y - low.y, width), (high.z, height)];
    assert!(sizes.iter().all(|(made, said)| (made - said).abs() < 2.0), "{sizes:?}");
    let top = |part: &&Part| car.bodies[part.body].mesh.points.iter().map(|p| p.z + part.at.z).fold(f64::MIN, f64::max);
    let highest = car.parts.iter().max_by(|a, b| top(a).total_cmp(&top(b))).map(|part| part.tag.name);
    assert_eq!(highest, Some("roof glass"));
    // The README names the number of parts, with the piece of ground and without
    let said = |parts: usize| format!("{},{:03}", parts / 1_000, parts % 1_000);
    let counts = format!("counts {} parts and the car has {}", said(car.parts.len()), said(car.parts.len() - 1));
    assert!(include_str!("../README.md").contains(&counts), "the README does not say: {counts}");
    let missing = missing(include_str!("../film/story.js"), car);
    assert!(missing.is_empty(), "the film names {missing:?}");
    Ok(())
}

/// The first part between two places, apart from glass.
fn between(car: &Car, from: Vec3, to: Vec3, spared: &str) -> Option<&'static str> {
    let way = to - from;
    car.parts.iter().filter(|part| part.tag.look != Look::Glass && part.tag.name != spared).find_map(|part| {
        let mesh = &car.bodies[part.body].mesh;
        let hit = mesh.triangles.iter().any(|triangle| {
            let [a, b, c] = triangle.map(|i| mesh.points[i as usize] + part.at - from);
            let normal = (b - a).cross(c - a);
            let share = a.dot(normal) / way.dot(normal);
            let place = way * share;
            let inside = |one: Vec3, two: Vec3| (two - one).cross(place - one).dot(normal) >= 0.0;
            (0.0..=1.0).contains(&share) && inside(a, b) && inside(b, c) && inside(c, a)
        });
        hit.then_some(part.tag.name)
    })
}

/// The middle of the glass of the outer mirror on one side, and the way that it faces.
fn mirror(car: &Car, side: f64) -> Option<(Vec3, Vec3)> {
    // A part keeps its body around its own middle
    let there = |part: &&Part| (car.bodies[part.body].mesh.points[0].y + part.at.y) * side > SIZE.1 / 3.0;
    let part = car.parts.iter().filter(|part| part.tag.name == "mirror glass").find(there)?;
    let mesh = &car.bodies[part.body].mesh;
    let corners = |triangle: &[u32; 3]| triangle.map(|i| mesh.points[i as usize] + part.at);
    // Its two large faces are the same, and the rear one is the glass
    let faces: Vec<_> =
        mesh.triangles.iter().map(corners).map(|[a, b, c]| ((b - a).cross(c - a), (a + b + c) / 3.0)).collect();
    let rear: Vec<_> = faces.iter().filter(|(normal, _)| normal.x > 0.7 * normal.length()).collect();
    let sum = rear.iter().fold(Vec3::ZERO, |sum, (normal, _)| sum + *normal);
    let middle = rear.iter().fold(Vec3::ZERO, |sum, (normal, place)| sum + *place * normal.length());
    Some((middle / rear.iter().map(|(normal, _)| normal.length()).sum::<f64>(), sum.unit()?))
}

#[test]
#[ignore = "takes minutes: all trades"]
fn the_whole_car_hangs_together_and_its_driver_sees_both_mirrors() -> Done {
    let car = whole()?;
    let found: Vec<String> = loose(car)?.iter().map(ToString::to_string).collect();
    assert!(found.is_empty(), "{}", found.join("\n"));
    let eye = at(EYE.0, EYE.1, EYE.2);
    for side in [-1.0, 1.0] {
        let (glass, facing) = mirror(car, side).ok_or("no mirror")?;
        assert_eq!(between(car, eye, glass, "mirror glass"), None, "from the eye to the mirror at {glass:?}");
        // The way of the light that comes from the eye, as the glass sends it back: to the road beside and behind the car
        let light = (glass - eye).unit().ok_or("the eye is in the mirror")?;
        let back = light - facing * (2.0 * light.dot(facing));
        let wanted = (at(BEHIND.0, side * BEHIND.1, BEHIND.2) - glass).unit().ok_or("the mirror is behind the car")?;
        let astray = back.dot(wanted).clamp(-1.0, 1.0).acos().to_degrees();
        assert!(astray < 1.5, "{side}: the glass looks {astray:.1} degrees beside the road, to {back:?}");
        let rear = glass + back * ((TAIL + 100.0 - glass.x) / back.x);
        assert_eq!(between(car, glass, rear, "mirror glass"), None, "from the mirror at {glass:?} to the rear");
        // The middle of the glass looks past the car: the wheel arches reach further out, but far below it
        let others = car.parts.iter().filter(|part| !part.tag.name.starts_with("mirror"));
        let points = others.flat_map(|part| car.bodies[part.body].mesh.points.iter().map(|p| *p + part.at));
        let widest = points.filter(|p| p.z > glass.z - 150.0).fold(0.0, |widest: f64, p| widest.max(p.y.abs()));
        assert!(glass.y.abs() > widest + 50.0, "the car itself fills the mirror: {glass:?} beside {widest:.0} mm");
    }
    Ok(())
}

/// The boxes around all parts with a name.
fn boxes(car: &Car, name: &str) -> Vec<(Vec3, Vec3)> {
    let parts = car.parts.iter().filter(|part| part.tag.name == name);
    let far = f64::MAX;
    let grow = |(low, high): (Vec3, Vec3), p: Vec3| {
        (at(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z)), at(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z)))
    };
    let around = |part: &Part| {
        let points = car.bodies[part.body].mesh.points.iter().map(|p| *p + part.at);
        points.fold((at(far, far, far), at(-far, -far, -far)), grow)
    };
    parts.map(around).collect()
}

#[test]
#[ignore = "takes minutes: all trades"]
fn doors_belts_and_skid_plates_are_fastened() -> Done {
    let car = whole()?;
    // Each striker reaches into the latch of its door
    let (strikers, latches) = (boxes(car, "striker"), boxes(car, "door latch"));
    assert_eq!((strikers.len(), latches.len()), (4, 4));
    for (low, high) in strikers {
        let inside = latches.iter().any(|(from, to)| {
            let deep = if low.y > 0.0 { high.y - from.y } else { to.y - low.y };
            deep > 12.0 && low.x > from.x && low.x < to.x && low.z > from.z && high.z < to.z + 1.0
        });
        assert!(inside, "a striker at {low:?} meets no latch");
    }
    // One buckle for each place, and on the bench one eye for each place where its belt ends
    let bench = |name: &str| boxes(car, name).iter().filter(|(low, _)| low.x > DOORS.1).count();
    let front = boxes(car, "belt buckle").len() - bench("belt buckle");
    assert_eq!((front, bench("belt buckle"), bench("belt anchor")), (2, SEATS as usize - 2, SEATS as usize - 2));
    // Behind every screw of the skid plates there is a beam or a bracket
    let held: Vec<_> = ["front bumper beam", "rear bumper beam", "skid plate bracket"]
        .iter()
        .flat_map(|name| boxes(car, name))
        .collect();
    for (low, high) in boxes(car, "sunk screw M10") {
        let ((y, z), end) =
            (((low.y + high.y) / 2.0, (low.z + high.z) / 2.0), if low.x < 0.0 { high.x } else { low.x });
        let fits = held.iter().any(|(from, to)| {
            from.x < end && end < to.x + 0.5 && from.y < y && y < to.y && from.z < z - 4.0 && z + 4.0 < to.z
        });
        assert!(fits, "nothing behind the screw at {low:?}");
    }
    Ok(())
}

/// The names in the story of the film that no part of their stage has. The story names parts in three ways: a tag says
/// `stage: 16, name: 'roof'`; a row of a stage asks for a pattern such as `/lid|bolt/` or for `p.name === 'bonnet'`; and
/// the drawing has patterns for all stages.
fn missing(story: &str, car: &Car) -> Vec<String> {
    let has = |stage: Option<usize>, fits: &dyn Fn(&str) -> bool| {
        let mut parts = car.parts.iter().filter(|part| stage.is_none_or(|stage| part.tag.stage as usize == stage));
        parts.any(|part| fits(part.tag.name))
    };
    let mut missing = Vec::new();
    let mut look = |stage: Option<usize>, name: &str, whole: bool| {
        let word = name.trim_matches(['^', '$', '(', ')']).to_lowercase();
        let fits = |part: &str| if whole { part == word } else { part.to_lowercase().contains(&word) };
        if !has(stage, &fits) {
            missing.push(format!("{name:?} at {stage:?}"));
        }
    };
    for tag in story.split("{ stage: ").skip(1) {
        let Some((stage, rest)) = tag.split_once(", name: '") else { continue };
        look(stage.parse().ok(), rest.split('\'').next().unwrap_or(rest), true);
    }
    let rows = story.lines().filter(|line| line.starts_with("  { title: '") && line.contains("from: "));
    let rows = rows.enumerate().map(|(stage, row)| (Some(stage), row));
    let drawing = story.lines().filter(|line| line.starts_with("const HIDDEN")).map(|line| (None, line));
    for (stage, row) in rows.chain(drawing) {
        // A pattern stands between two slashes, right after a bracket or a space
        for start in ["(/", " /"] {
            for pattern in row.split(start).skip(1).filter_map(|rest| rest.split_once('/')) {
                if pattern.1.starts_with(".test") || pattern.1.starts_with("i.test") || stage.is_none() {
                    pattern.0.split('|').for_each(|name| look(stage, name, false));
                }
            }
        }
        for rest in row.split("p.name === '").skip(1) {
            look(stage, rest.split('\'').next().unwrap_or(rest), true);
        }
    }
    missing
}

#[test]
fn the_scene_says_what_a_film_needs() -> Done {
    let car = some(|trade| ["brakes", "wheels", "ground"].contains(&trade.name))?;
    let bytes = file::scene(&car, &file::COARSE)?;
    // A GLB file begins with 12 bytes, then the length of its text, four letters, and the text.
    let length = u32::from_le_bytes(bytes[12..16].try_into()?) as usize;
    let whole = Json::read(&bytes[20..20 + length])?;
    let nodes = whole.get("nodes").and_then(Json::as_list).ok_or("no nodes")?;
    assert_eq!(nodes.len(), car.parts.len());
    for (node, part) in nodes.iter().zip(&car.parts) {
        let notes = node.get("extras").ok_or("a part without notes")?;
        assert_eq!(node.get("name").and_then(Json::as_text), Some(part.tag.name));
        assert_eq!(notes.get("stage").and_then(Json::as_number), Some(f64::from(part.tag.stage as u32)));
        assert_eq!(notes.get("group").and_then(Json::as_number), Some(f64::from(part.tag.group)));
    }
    Ok(())
}

#[test]
fn the_step_file_holds_the_parts_without_a_fault() -> Done {
    let car = some(|trade| ["brakes", "wheels", "ground"].contains(&trade.name))?;
    let (bytes, notes) = file::step(&car)?;
    let faults: Vec<String> = notes.iter().filter(|note| note.wrong).map(ToString::to_string).collect();
    assert!(faults.is_empty(), "{faults:?}");
    // Equal parts share one body
    let bodies: BTreeSet<_> = car.parts.iter().map(|part| (part.body, part.tag.look as usize)).collect();
    let text = String::from_utf8(bytes)?;
    assert_eq!(text.matches("MANIFOLD_SOLID_BREP(").count(), bodies.len());
    Ok(())
}

#[test]
fn the_film_names_the_sizes_of_the_program() {
    let story = include_str!("../film/story.js");
    let ((long, wide, top), apart) = (SIZE, REAR - FRONT);
    let side = wide / 2.0;
    let paper = -3_900.0;
    let cells = CELLS.0 * CELLS.1;
    let said = [
        format!("tray {} × {}", PACK.1 - PACK.0, 2.0 * PACK_HALF),
        format!("cell {} × {}  {cells} in a module, {} modules", CELL.0, CELL.1, 2 * MODULE_ROWS),
        format!("gears {} : {}, {} : {}", TEETH[0], TEETH[1], TEETH[2], TEETH[3]),
        format!("disc {}", 2.0 * DISC),
        format!("tyre {} × {}, {} nuts", 2.0 * TYRE.0, TYRE.1, NUTS.0),
        format!("fillet  {SEATS} seats"),
        format!("cut  gaps {GAP}"),
        format!("overall {long} × {wide} × {top}  wheelbase {apart}"),
        format!("'{SEATS} SEATS  4 X 4'"),
        format!("x: [['1', {}], ['2', {}]]", FRONT / 1000.0, REAR / 1000.0),
        // The rows of measures: along the car, across it, and up from the ground of the side view
        format!("stops: [{NOSE}, {}, {}, {TAIL}]", PACK.0, PACK.1),
        format!("stops: [{NOSE}, {FRONT}, {REAR}, {TAIL}]"),
        format!("stops: [{}, {side}]", -side),
        format!("stops: [{paper}, {}, {}, {}]", paper + SKID, paper + BELT, paper + top),
        format!("stops: [{paper}, {}]", paper + top),
        format!("stops: [{}, {}]", -2_950.0 - TRACK, -2_950.0 + TRACK),
        format!("stops: [{}, {}]", 6_200.0 - TRACK, 6_200.0 + TRACK),
    ];
    for words in said {
        assert!(story.contains(&words), "{words}");
    }
}
