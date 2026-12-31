// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Building, changing, moving, switching, taking back and storing designs. Expected sizes are worked out by hand.

use body::measure;
use history::{Design, Document, EdgeRef, Entry, FaceRef, Library, NewStep, State, Varied, Workshop, read, write};
use num::{Fault, Result};
use std::f64::consts::PI;

fn workshop() -> Workshop {
    Workshop::new(Library::standard())
}

fn volume(document: &Document, name: &str) -> f64 {
    let body = document.built().body(name).unwrap();
    measure(&body.shapes, &body.body).unwrap().volume
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-6 * b.abs().max(1.0), "{a} is not {b}");
}

/// A plate with four holes in a row, a slot, and a rounding of the third step at its upper right edge.
fn plate() -> Result<Design> {
    let mut design = Design::new("Plate");
    design.parameter("long", "80 mm", "Length")?;
    design.parameter("wall", "10 mm", "Thickness")?;
    design.parameter("holes", "4", "Number of holes")?;
    design.add(
        NewStep::new("outline", "Outline")
            .with("name", "Outline")
            .with("corners", Entry::table([vec!["0", "0"], vec!["long", "0"], vec!["long", "40"], vec!["0", "40"]])),
    )?;
    design.add(
        NewStep::new("extrude", "Plate").with("sketch", "Outline").with("name", "Plate").with("distance", "wall"),
    )?;
    let edge = EdgeRef::named("Plate", &design.face("Plate", "end")?, &design.face("Plate", "side 2")?);
    design.add(
        NewStep::new("fillet", "Rounding").with("body", "Plate").with("edges", vec![edge]).with("radius", "wall / 5"),
    )?;
    design.add(
        NewStep::new("cylinder", "Drill")
            .with("name", "Drill")
            .with("diameter", 6.0)
            .with("height", "wall + 2 mm")
            .with("x", 10.0)
            .with("y", 20.0)
            .with("z", -1.0),
    )?;
    design.add(
        NewStep::new("row", "Drills")
            .with("body", "Drill")
            .with("count", "holes")
            .with("x", "if(holes > 1, (long - 20 mm) / (holes - 1), 1 mm)"),
    )?;
    design.add(NewStep::new("cut", "Holes").with("body", "Plate").with("tools", "Drill"))?;
    Ok(design)
}

fn plate_volume(long: f64, wall: f64, holes: f64) -> f64 {
    let r = wall / 5.0;
    long * 40.0 * wall - (1.0 - PI / 4.0) * r * r * 40.0 - holes * PI * 9.0 * wall
}

#[test]
fn a_change_builds_only_what_depends_on_it() {
    let mut document = Document::new(plate().unwrap(), workshop());
    document.built().check().unwrap();
    near(volume(&document, "Plate"), plate_volume(80.0, 10.0, 4.0));
    assert_eq!(document.worked(), 6);
    document.edit("More holes", |design| design.set_parameter("holes", "3")).unwrap();
    // The row and the cut
    assert_eq!(document.worked(), 8);
    near(volume(&document, "Plate"), plate_volume(80.0, 10.0, 3.0));
    document.edit("Longer", |design| design.set_parameter("long", "12 cm")).unwrap();
    // All but the single drill
    assert_eq!(document.worked(), 13);
    near(volume(&document, "Plate"), plate_volume(120.0, 10.0, 3.0));
    let hash = document.built().hash();
    assert_eq!(workshop().build(document.design()).hash(), hash);
    // Taking back needs no work
    assert_eq!(document.undo().as_deref(), Some("Longer"));
    assert_eq!(document.undo().as_deref(), Some("More holes"));
    assert_eq!(document.undo(), None);
    near(volume(&document, "Plate"), plate_volume(80.0, 10.0, 4.0));
    assert_eq!(document.redo().as_deref(), Some("More holes"));
    assert_eq!(document.redo().as_deref(), Some("Longer"));
    assert_eq!((document.redo(), document.worked()), (None, 13));
    assert_eq!(document.built().hash(), hash);
}

#[test]
fn a_rounding_knows_its_edge_after_every_change() {
    let mut document = Document::new(plate().unwrap(), workshop());
    let rounding = document.design().find("Rounding").unwrap();
    let outline = document.design().find("Outline").unwrap();
    // A corner is put in before the side that the rounding stands on: numbers of faces and edges move
    document
        .edit("Corner", |design| {
            design
                .change(outline, "corners", |corners| corners.insert_row(Some(1), vec!["long / 2", "-15"]).map(|_| ()))
        })
        .unwrap();
    document.built().check().unwrap();
    // The rounding runs on to the slanted side: its waste has its centre `deep` from the edge, there the side is lower
    let waste = (1.0 - PI / 4.0) * 4.0;
    let deep = 2.0 * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
    let longer = waste * deep * 15.0 / 40.0;
    near(volume(&document, "Plate"), plate_volume(80.0, 10.0, 4.0) + 80.0 * 15.0 / 2.0 * 10.0 - longer);
    let made = document.built().changes(rounding).unwrap();
    assert_eq!((made.grown.len(), made.faces.new.len(), made.faces.lost.len()), (1, 1, 0));
    let body = document.built().body_after(rounding, "Plate").unwrap();
    let round = made.grown[0].0.number as usize;
    assert_eq!(body.names[round], ["#3.on(#2.end|#2.side 2)"]);
    assert_eq!(document.built().readable(&body.names[round][0]), "'Rounding'.on('Plate'.end|'Plate'.side 2)");

    // Without the corner 2 its side is gone, and with it the edge: the step says so and nothing gets another rounding
    document.edit("No corner", |design| design.change(outline, "corners", |corners| corners.remove_row(2))).unwrap();
    let built = document.built();
    assert_eq!(built.outcome(rounding).unwrap().state, State::Failed);
    let error = built.check().unwrap_err();
    assert!(error.text.contains("'Plate'.side 2") && error.text.contains("is gone"), "{error}");
    // What stands on it waits, and the plate without its rounding is never given out as the plate
    assert_eq!(built.outcome(document.design().find("Holes").unwrap()).unwrap().state, State::Waits);
    assert!(built.body("Plate").unwrap_err().text.contains("'Rounding'"));
    assert!(built.together().is_err());
    document.undo();
    document.built().check().unwrap();
}

#[test]
fn a_face_that_a_step_took_away_is_named() {
    let mut design = plate().unwrap();
    let edge = EdgeRef::named("Plate", "#2.end", "#2.side 2");
    design
        .add(NewStep::new("chamfer", "Late").with("body", "Plate").with("edges", vec![edge]).with("distance", 1.0))
        .unwrap();
    let error = workshop().build(&design).check().unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
    assert!(error.text.contains("it was there before the step 'Rounding'"), "{error}");
}

#[test]
fn steps_are_moved_switched_and_put_between() {
    let mut document = Document::new(plate().unwrap(), workshop());
    let id = |document: &Document, name: &str| document.design().find(name).unwrap();
    let [plate, rounding, drill, holes] = ["Plate", "Rounding", "Drill", "Holes"].map(|name| id(&document, name));
    let whole = volume(&document, "Plate");
    // The rounding after the holes gives the same
    document.move_step(rounding, 5).unwrap();
    near(volume(&document, "Plate"), whole);
    // But not before its plate, and the plate not behind the holes
    let error = document.move_step(rounding, 0).unwrap_err();
    assert!(error.text.contains("'Rounding'"), "{error}");
    assert!(document.move_step(plate, 4).is_err());
    assert_eq!(document.design().place(rounding).unwrap(), 5);

    document.edit("Off", |design| design.switch(rounding, false)).unwrap();
    near(volume(&document, "Plate"), 80.0 * 400.0 - 4.0 * PI * 90.0);
    document.built().check().unwrap();
    document.edit("Drill off", |design| design.switch(drill, false)).unwrap();
    let built = document.built();
    assert_eq!(built.outcome(holes).unwrap().state, State::Waits);
    assert!(built.body("Plate").unwrap_err().text.contains("'Drill'"), "{:?}", built.body("Plate"));
    // A file with all bodies would lack the plate
    assert!(built.together().is_err());
    document.undo();

    // A step between: the plate gets a foot before it is drilled
    let place = document.design().place(holes).unwrap();
    document
        .edit("Foot", |design| {
            design.insert(
                place,
                NewStep::new("block", "Foot")
                    .with("name", "Foot")
                    .with("width", 80.0)
                    .with("depth", 40.0)
                    .with("height", 5.0)
                    .with("z", -5.0),
            )?;
            design.insert(place + 1, NewStep::new("join", "Join").with("body", "Plate").with("tools", "Foot"))
        })
        .unwrap();
    document.built().check().unwrap();
    // The drill ends 1 mm below the plate
    near(volume(&document, "Plate"), 80.0 * 40.0 * 15.0 - 4.0 * PI * 9.0 * 11.0);

    // The design ends earlier for now
    document.edit("Back", |design| design.roll_to(Some(2))).unwrap();
    near(volume(&document, "Plate"), 32_000.0);
    assert_eq!(document.built().outcome(holes).unwrap().state, State::Behind);
    document.edit("On", |design| design.roll_to(None)).unwrap();
}

#[test]
fn steps_are_taken_out_with_those_that_need_them() {
    let mut document = Document::new(plate().unwrap(), workshop());
    let drill = document.design().find("Drill").unwrap();
    let error = document.remove(drill).unwrap_err();
    assert!(error.text.contains("'Drills'") && error.text.contains("'Holes'"), "{error}");
    assert_eq!(document.design().steps().len(), 6);
    assert_eq!(document.remove_with_all(drill).unwrap(), ["Drill", "Drills", "Holes"]);
    near(volume(&document, "Plate"), plate_volume(80.0, 10.0, 0.0));
    document.undo();
    near(volume(&document, "Plate"), plate_volume(80.0, 10.0, 4.0));
}

#[test]
fn groups_hold_together() {
    let mut document = Document::new(plate().unwrap(), workshop());
    let steps = ["Drill", "Drills", "Holes"].map(|name| document.design().find(name).unwrap());
    let rounding = document.design().find("Rounding").unwrap();
    assert!(document.edit("", |design| design.group("Holes", &[steps[0], steps[2]])).is_err());
    let group = document.edit("Group", |design| design.group("Holes", &steps)).unwrap();
    assert!(document.edit("", |design| design.group("Again", &steps[..1])).is_err());
    document.move_group(group, 2).unwrap();
    assert_eq!(document.design().place(rounding).unwrap(), 5);
    near(volume(&document, "Plate"), plate_volume(80.0, 10.0, 4.0));
    assert!(document.move_group(group, 0).is_err());
    document.edit("Off", |design| design.switch_group(group, false)).unwrap();
    near(volume(&document, "Plate"), plate_volume(80.0, 10.0, 0.0));
    document.edit("Apart", |design| design.ungroup(group)).unwrap();
    assert!(document.design().groups().is_empty() && document.design().steps().len() == 6);
}

#[test]
fn variants_and_conditions() {
    let mut design = plate().unwrap();
    let rounding = design.find("Rounding").unwrap();
    design.variants.add_column(Varied::Parameter("long".into())).unwrap();
    design.variants.add_column(Varied::Parameter("holes".into())).unwrap();
    design.variants.add_column(Varied::IsOn(rounding)).unwrap();
    design.variants.add_line("small", &["60 mm", "2", ""]).unwrap();
    design.variants.add_line("large", &["200 mm", "6", "no"]).unwrap();
    assert!(design.variants.add_line("small", &[]).is_err());
    let mut document = Document::new(design, workshop());
    let all = document.variants().unwrap();
    let sizes: Vec<f64> = all
        .iter()
        .map(|(_, built)| {
            built.check().unwrap();
            let body = built.body("Plate").unwrap();
            measure(&body.shapes, &body.body).unwrap().volume
        })
        .collect();
    near(sizes[0], plate_volume(60.0, 10.0, 2.0));
    near(sizes[1], 200.0 * 400.0 - 6.0 * PI * 90.0);
    near(volume(&document, "Plate"), plate_volume(80.0, 10.0, 4.0));
    document.edit("Large", |design| design.variants.choose(Some("large"))).unwrap();
    near(volume(&document, "Plate"), sizes[1]);
    document.edit("Rule", |design| design.only_if(rounding, "long < 100 mm")).unwrap();
    document.edit("As written", |design| design.variants.choose(None)).unwrap();
    near(volume(&document, "Plate"), plate_volume(80.0, 10.0, 4.0));
    document.edit("Long", |design| design.set_parameter("long", "100 mm")).unwrap();
    near(volume(&document, "Plate"), 100.0 * 400.0 - 4.0 * PI * 90.0);
}

#[test]
fn a_file_gives_the_same_design() {
    let mut design = plate().unwrap();
    let steps = ["Drill", "Drills"].map(|name| design.find(name).unwrap());
    design.group("Tools", &steps).unwrap();
    design.variants.add_column(Varied::Setting(design.find("Rounding").unwrap(), "radius".into())).unwrap();
    design.variants.add_line("round", &["3 mm"]).unwrap();
    design.variants.choose(Some("round")).unwrap();
    design.roll_to(Some(5)).unwrap();
    let file = write(&design).unwrap();
    let again = read(&file).unwrap();
    assert_eq!(write(&again).unwrap(), file);
    assert_eq!(
        (again.steps(), again.groups(), &again.parameters),
        (design.steps(), design.groups(), &design.parameters)
    );
    assert_eq!((&again.variants, again.end()), (&design.variants, 5));
    assert_eq!(workshop().build(&again).hash(), workshop().build(&design).hash());
    // Every single byte counts
    for place in (0..file.len()).step_by(37) {
        let mut damaged = file.clone();
        damaged[place] ^= 4;
        if let Ok(other) = read(&damaged) {
            // Only a date or another word of the archive that means nothing for the content
            assert_eq!(write(&other).unwrap(), file, "byte {place}");
        }
    }
    assert!(read(&file[..file.len() - 9]).is_err() && read(b"").is_err());
}

#[test]
fn other_names_everywhere() {
    let library = Library::standard();
    let mut document = Document::new(plate().unwrap(), workshop());
    let whole = volume(&document, "Plate");
    let plate = document.design().find("Plate").unwrap();
    document.edit("", |design| design.parameter("twice", "2 * Plate.distance", "")).unwrap();
    document.edit("", |design| design.rename_parameter(&library, "long", "size")).unwrap();
    document.edit("", |design| design.rename_step(&library, plate, "Base plate")).unwrap();
    document.edit("", |design| design.rename_body(&library, "Plate", "Base")).unwrap();
    document.built().check().unwrap();
    near(volume(&document, "Base"), whole);
    assert_eq!(document.design().parameters[3].formula, "2 * 'Base plate'.distance");
    let twice = document.built().parameters[3].1.clone().unwrap();
    assert_eq!((twice.value, twice.length), (20.0, 1));
    assert!(document.edit("", |design| design.rename_body(&library, "Base", "Drill")).is_err());
    let error = document.edit("", |design| design.remove_parameter(&library, "size")).unwrap_err();
    assert!(error.text.contains("Outline.corners"), "{error}");
}

#[test]
fn wrong_input_is_told_with_its_place() {
    let build = |change: &dyn Fn(&mut Design) -> Result<()>| {
        let mut design = plate().unwrap();
        change(&mut design).unwrap();
        workshop().build(&design).check().map(|()| String::new()).unwrap_err().text
    };
    for (what, change) in [
        ("needs itself", (|design| design.set_parameter("long", "2 * long")) as fn(&mut Design) -> Result<()>),
        ("no parameter", |design| design.set_parameter("long", "lenght * 2")),
        ("no length", |design| design.set_parameter("wall", "3 deg")),
        ("whole number", |design| design.set_parameter("holes", "2.5")),
        ("not between", |design| design.set_parameter("holes", "0")),
        ("no setting", |design| design.set(2, "distanz", 3.0)),
        ("no volume", |design| design.set(2, "distance", 0.0)),
        ("has to be given", |design| design.add(NewStep::new("ball", "Ball").with("name", "B")).map(|_| ())),
        ("no step what", |design| design.add(NewStep::new("what", "What")).map(|_| ())),
        ("already", |design| {
            design.add(NewStep::new("ball", "Ball").with("name", "Plate").with("diameter", 3.0)).map(|_| ())
        }),
        ("comes later", |design| design.move_step(6, 2)),
        ("is no sketch", |design| {
            design.add(NewStep::new("extrude", "E").with("sketch", "Plate").with("distance", 1.0)).map(|_| ())
        }),
        ("one of new", |design| design.set(2, "how", "melt")),
        ("twice", |design| design.set(6, "tools", ["Plate", "Drill"])),
        ("nothing is left", |design| {
            design.add(
                NewStep::new("block", "All")
                    .with("name", "All")
                    .with("x", -9.0)
                    .with("y", -9.0)
                    .with("z", -9.0)
                    .with("width", 200.0)
                    .with("depth", 200.0)
                    .with("height", 200.0),
            )?;
            design.add(NewStep::new("cut", "Gone").with("body", "Plate").with("tools", "All")).map(|_| ())
        }),
    ] {
        let text = build(&change);
        assert!(text.contains(what), "{what}: {text}");
    }
    let mut design = plate().unwrap();
    assert!(design.parameter("mm 2", "1", "").is_err() && design.parameter("long", "1", "").is_err());
    assert!(design.add(NewStep::new("ball", "Plate")).is_err() && design.step(99).is_err());
    assert!(
        design.move_step(1, 6).is_err()
            && design.roll_to(Some(7)).is_err()
            && design.insert(9, NewStep::new("a", "b")).is_err()
    );
}

#[test]
fn values_of_steps_in_formulas() {
    let mut design = plate().unwrap();
    design.add(NewStep::new("measure", "Weigh").with("body", "Plate")).unwrap();
    design
        .add(
            NewStep::new("block", "Weight")
                .with("name", "Weight")
                .with("x", 200.0)
                .with("width", 10.0)
                .with("depth", 10.0)
                .with("height", "Weigh.volume / 100 mm²"),
        )
        .unwrap();
    let mut document = Document::new(design, workshop());
    document.built().check().unwrap();
    near(volume(&document, "Weight"), volume(&document, "Plate"));
    document.edit("Longer", |design| design.set_parameter("long", "95 mm")).unwrap();
    near(volume(&document, "Weight"), plate_volume(95.0, 10.0, 4.0));
}

#[test]
fn pieces_of_a_face_are_told_apart() {
    // A bar whose top is cut in three by two slots: the middle piece is pushed
    let mut design = Design::new("Bar");
    let block = |name: &str, x: f64, width: f64, height: f64, z: f64| {
        NewStep::new("block", name)
            .with("name", name)
            .with("x", x)
            .with("width", width)
            .with("depth", 20.0)
            .with("height", height)
            .with("z", z)
    };
    design.parameter("first", "20", "").unwrap();
    design.add(block("Bar", 0.0, 90.0, 10.0, 0.0)).unwrap();
    design.add(block("One", 0.0, 5.0, 10.0, 6.0).with("x", "first")).unwrap();
    design.add(block("Two", 60.0, 5.0, 10.0, 6.0)).unwrap();
    let cut = design.add(NewStep::new("cut", "Slots").with("body", "Bar").with("tools", ["One", "Two"])).unwrap();
    let push = design.add(NewStep::new("offset face", "Push").with("body", "Bar").with("distance", 2.0)).unwrap();
    let mut document = Document::new(design, workshop());
    let bar = document.built().body_after(cut, "Bar").unwrap().clone();
    let tops: Vec<u32> = (0..bar.names.len() as u32).filter(|face| bar.names[*face as usize] == ["#1.top"]).collect();
    assert_eq!(tops.len(), 3);
    let middle = tops.iter().find(|face| (bar.topology.faces[**face as usize].centre.x - 42.5).abs() < 1e-9).unwrap();
    let chosen = document.face(push, "Bar", *middle).unwrap();
    document.edit("Choose", |design| design.set(push, "faces", vec![chosen])).unwrap();
    document.built().check().unwrap();
    let rest = 90.0 * 200.0 - 2.0 * 5.0 * 20.0 * 4.0;
    near(volume(&document, "Bar"), rest + 35.0 * 20.0 * 2.0);
    // The first slot goes on the other side of the second one: the piece between them is still meant
    document.edit("Move", |design| design.set_parameter("first", "50")).unwrap();
    near(volume(&document, "Bar"), rest + 5.0 * 20.0 * 2.0);
    document.edit("All", |design| design.set(push, "faces", vec![FaceRef::named("Bar", "#1.top")])).unwrap();
    near(volume(&document, "Bar"), rest + 80.0 * 20.0 * 2.0);
}

#[test]
fn two_roundings_that_meet_leave_a_ridge() {
    // OpenCascade refuses two roundings of 25 mm on a side of 40 mm. Both arcs are there, and meet in the middle
    let mut design = Design::new("Nose");
    let block = NewStep::new("block", "Plate").with("name", "Plate").with("width", 80.0).with("depth", 40.0);
    design.add(block.with("height", 10.0)).unwrap();
    let edges = ["front", "back"].map(|side| EdgeRef::named("Plate", "#1.right", &format!("#1.{side}")));
    let round = NewStep::new("fillet", "Rounding").with("body", "Plate").with("radius", 25.0);
    let round = design.add(round.with("edges", edges.to_vec())).unwrap();
    let built = workshop().build(&design);
    built.check().unwrap();
    let body = built.body("Plate").unwrap();
    // Below the arc around (55, 25) from x = 55 on, up to the middle line, twice
    let (r, deep) = (25.0_f64, 5.0_f64);
    let below = |y: f64| 0.5 * (y * (r * r - y * y).sqrt() + r * r * (y / r).asin());
    let area = 55.0 * 40.0 + 2.0 * (below(r) - below(deep));
    near(measure(&body.shapes, &body.body).unwrap().volume, area * 10.0);
    // The side between them is gone, and is named as lost
    assert_eq!(built.changes(round).unwrap().faces.lost.len(), 1);
}

#[test]
fn a_corner_inside_a_side_makes_two_sides() {
    // The far end of the old side belongs to a new one: its edge is gone, and is named
    let mut design = plate().unwrap();
    let edge = EdgeRef::named("Plate", "#2.side 1", "#2.side 2");
    design
        .add(NewStep::new("chamfer", "Upright").with("body", "Plate").with("edges", vec![edge]).with("distance", 1.0))
        .unwrap();
    let mut document = Document::new(design, workshop());
    document.built().check().unwrap();
    document
        .edit("Corner", |design| {
            design.change(1, "corners", |corners| corners.insert_row(Some(1), vec!["40", "-15"]).map(|_| ()))
        })
        .unwrap();
    let error = document.built().check().unwrap_err();
    assert!(error.text.contains("'Upright'") && error.text.contains("'Plate'.side 1"), "{error}");
}

#[test]
fn a_place_that_is_not_there_is_an_error() {
    let mut design = plate().unwrap();
    let mut face = FaceRef::named("Plate", "#4:1(#4.side)");
    let id = design.add(NewStep::new("offset face", "Push").with("body", "Plate").with("distance", 0.5)).unwrap();
    let mut document = Document::new(design, workshop());
    let before = document.built().body_before(id, "Plate").unwrap();
    let wall =
        (0..before.names.len()).find(|face| before.names[*face].iter().any(|name| name.contains(".side)"))).unwrap();
    face.names = before.names[wall].clone();
    face.among.with = document.face(id, "Plate", wall as u32).unwrap().among.with;
    face.among.place = Some((7, 1));
    document.edit("Face", |design| design.set(id, "faces", vec![face])).unwrap();
    assert_eq!(document.built().outcome(id).unwrap().state, State::Failed);
    assert!(document.face(id, "Plate", 999).is_err() && document.edge(id, "Plate", 999).is_err());
}
