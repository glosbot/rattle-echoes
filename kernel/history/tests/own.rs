// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Steps of one's own, bodies from outside, and parts of other designs.

use body::measure;
use feature::End;
use geom::Frame;
use history::custom::kept;
use history::linked::Look;
use history::{
    Changes, Design, Document, EdgeRef, Entry, FaceRef, InMemory, Kind, Library, Mark, NewStep, Operation, Setting,
    State, Work, Workshop, checksum, read, write,
};
use num::{Error, Fault, Result, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::{Arc, Mutex};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-6 * b.abs().max(1.0), "{a} is not {b}");
}

fn volume(document: &Document, name: &str) -> f64 {
    let body = document.built().body(name).unwrap();
    measure(&body.shapes, &body.body).unwrap().volume
}

/// The frame in the middle of a block whose corner lies in the origin.
fn middle(x: f64, y: f64, z: f64) -> Frame {
    Frame { origin: Vec3::new(x, y, z) / 2.0, ..Frame::WORLD }
}

/// A plate of 40 mm times the length with holes in a row: two settings, all else follows from them.
fn plate(work: &mut Work) -> Result<()> {
    let (long, holes) = (work.number("long")?, work.count("holes")?);
    let block = feature::cuboid(&mut work.shapes, &middle(long, 40.0, 8.0), Vec3::new(long, 40.0, 8.0))?;
    let top = Vec3::new(1.0, 1.0, 8.0);
    let block = work.fresh(block, &[Mark::role("top", vec![top])])?;
    let mut bars = Vec::new();
    for hole in 0..holes {
        let x = long * (f64::from(hole) + 0.5) / f64::from(holes);
        let end = |z| End { centre: Vec3::new(x, 20.0, z), radius: 5.0 };
        let bar = feature::cone(&mut work.shapes, end(-1.0), end(9.0))?;
        bars.push(work.fresh(bar, &[Mark::role(&format!("hole {}", hole + 1), vec![Vec3::new(x + 5.0, 20.0, 4.0)])])?);
    }
    let cut = body::cut(&work.shapes, &block.body, &bars.iter().map(|bar| &bar.body).collect::<Vec<_>>())?;
    let from: Vec<_> = std::iter::once(&block).chain(&bars).collect();
    let made = work.after(cut, &from, &[])?;
    let name = work.text("name")?.to_string();
    work.value("rest", history::Quantity::length(long - 10.0 * f64::from(holes)))?;
    work.put(&name, made)
}

fn with_plate() -> Library {
    let mut library = Library::standard();
    let operation = Operation::new("plate with holes", "A plate with holes in a row.", plate)
        .with(Setting::new("name", "Name", Kind::New).or("Plate"))
        .with(Setting::length("long", "Length", 100.0).between(20.0, 500.0))
        .with(Setting::count("holes", "Number of holes", 3).between(1.0, 12.0));
    library.add(kept(operation)).unwrap();
    library
}

/// The same plate from the steps that are there.
fn by_steps(long: f64, holes: u32) -> Design {
    let mut design = Design::new("By steps");
    design.parameter("long", &format!("{long} mm"), "").unwrap();
    design.parameter("holes", &format!("{holes}"), "").unwrap();
    let block = NewStep::new("block", "Block").with("name", "Plate").with("width", "long").with("depth", 40.0);
    design.add(block.with("height", 8.0)).unwrap();
    for hole in 0..holes {
        let name = format!("Bar {hole}");
        let bar =
            NewStep::new("cylinder", &name).with("name", name.as_str()).with("diameter", 10.0).with("height", 10.0);
        let x = format!("long * ({hole} + 0.5) / holes");
        design.add(bar.with("x", x).with("y", 20.0).with("z", -1.0)).unwrap();
    }
    let bars: Vec<String> = (0..holes).map(|hole| format!("Bar {hole}")).collect();
    design.add(NewStep::new("cut", "Holes").with("body", "Plate").with("tools", bars)).unwrap();
    design
}

fn by_own(long: f64, holes: u32) -> Design {
    let mut design = Design::new("Own");
    let step = NewStep::new("plate with holes", "Own plate").with("long", long).with("holes", holes);
    design.add(step).unwrap();
    design
}

#[test]
fn an_own_step_gives_the_same_bytes_as_the_steps_that_are_there() {
    for (long, holes) in [(100.0, 3), (60.0, 1), (123.456, 5), (500.0, 12)] {
        let own = Workshop::new(with_plate()).build(&by_own(long, holes));
        let steps = Workshop::new(Library::standard()).build(&by_steps(long, holes));
        own.check().unwrap();
        steps.check().unwrap();
        let (own, steps) = (own.body("Plate").unwrap(), steps.body("Plate").unwrap());
        assert!(own.file("Plate").unwrap() == steps.file("Plate").unwrap(), "{long}, {holes}: other bytes");
        let volume = measure(&own.shapes, &own.body).unwrap().volume;
        near(volume, long * 320.0 - f64::from(holes) * PI * 25.0 * 8.0);
    }
}

#[test]
fn an_own_step_is_a_step_like_any_other() {
    let mut design = Design::new("Own");
    design.parameter("long", "100 mm", "").unwrap();
    let own = design.add(NewStep::new("plate with holes", "Own").with("long", "long")).unwrap();
    let push = design.add(
        NewStep::new("offset face", "Push")
            .with("body", "Plate")
            .with("faces", vec![FaceRef::named("Plate", "#1.top")])
            .with("distance", 2.0),
    );
    let push = push.unwrap();
    design
        .add(NewStep::new("ball", "Ball").with("name", "Ball").with("z", 50.0).with("diameter", "Own.rest / 10"))
        .unwrap();
    let mut document = Document::new(design, Workshop::new(with_plate()));
    document.built().check().unwrap();
    near(volume(&document, "Plate"), 40_000.0 - 3.0 * PI * 250.0);
    near(volume(&document, "Ball"), PI / 6.0 * 343.0);
    let worked = document.worked();
    document.edit("", |design| design.set(push, "distance", 3.0)).unwrap();
    assert_eq!(document.worked(), worked + 1);
    document.edit("", |design| design.set_parameter("long", "150 mm")).unwrap();
    near(volume(&document, "Plate"), 66_000.0 - 3.0 * PI * 275.0);
    assert!(document.move_step(own, 1).unwrap_err().text.contains("'Push'"));
    document.edit("", |design| design.set(own, "holes", 0u32)).unwrap();
    let outcome = document.built().outcome(own).unwrap();
    // Its last body is there and is marked
    assert_eq!(outcome.state, State::Old);
    assert!(outcome.error.as_ref().unwrap().text.contains("not between 1 and 12"), "{outcome:?}");
    assert_eq!(document.built().old("Plate"), [own].into());
    assert!(document.built().old("Ball").is_empty());
    assert!(document.built().check().is_err());
    document.undo();
    document.edit("", |design| design.switch(own, false)).unwrap();
    assert!(document.built().body("Plate").is_err());
}

#[test]
fn an_own_step_without_its_function_keeps_its_settings_and_its_body() {
    let mut document = Document::new(by_own(80.0, 2), Workshop::new(with_plate()));
    let file = document.store().unwrap();
    let hash = document.built().body("Plate").unwrap().hash.clone();
    let mut there = Document::new(read(&file).unwrap(), Workshop::new(Library::standard()));
    let outcome = there.built().outcome(1).unwrap();
    assert_eq!(outcome.state, State::Old);
    assert!(outcome.error.as_ref().unwrap().text.contains("plate with holes"), "{outcome:?}");
    assert_eq!(there.built().body("Plate").unwrap().hash, hash);
    assert_eq!(there.built().old("Plate"), [1].into());
    assert_eq!(there.design().step(1).unwrap().settings["long"], Entry::Written("80".into()));
    // What is stored there is still whole, and with the function it is built again
    there.edit("", |design| design.set(1, "long", 90.0)).unwrap();
    assert_eq!(there.built().body("Plate").unwrap().hash, hash);
    let back = Document::new(read(&there.store().unwrap()).unwrap(), Workshop::new(with_plate()));
    back.built().check().unwrap();
    near(volume(&back, "Plate"), 90.0 * 320.0 - 2.0 * PI * 200.0);
    // A step that nobody kept: its body is not there, and neither is one that it names
    let mut other = by_steps(50.0, 1);
    other.add(NewStep::new("unknown", "Mystery").with("target", "Plate")).unwrap();
    let built = Workshop::new(Library::standard()).build(&other);
    assert!(built.check().unwrap_err().text.contains("unknown"));
    assert!(built.body("Plate").unwrap_err().text.contains("'Mystery'") && built.together().is_err());
}

#[test]
fn own_steps_that_are_wrong() {
    let mut library = with_plate();
    assert!(library.add(Operation::new("block", "", |_| Ok(()))).is_err(), "a name that is taken");
    let twice =
        Operation::new("a", "", |_| Ok(())).with(Setting::length("x", "", 1.0)).with(Setting::length("x", "", 1.0));
    assert!(library.add(twice).is_err());
    let outside = Operation::new("b", "", |_| Ok(())).with(Setting::length("x", "", 1.0).between(2.0, 3.0));
    assert!(library.add(outside).is_err());
    library.add(Operation::new("fails", "", |_| Err(Error::missing("no such thing", "yet")))).unwrap();
    library
        .add(
            Operation::new("two names", "", |work| {
                let one = feature::cuboid(&mut work.shapes, &middle(1.0, 1.0, 1.0), Vec3::new(1.0, 1.0, 1.0))?;
                let one = work.fresh(one, &[])?;
                work.put("X", one.clone())?;
                work.put("X", one)
            })
            .with(Setting::new("name", "", Kind::New).or("X")),
        )
        .unwrap();
    library.add(Operation::new("asks", "", |work| work.number("what").map(|_| ()))).unwrap();
    let mut design = Design::new("Wrong");
    for name in ["fails", "two names", "asks"] {
        design.add(NewStep::new(name, name)).unwrap();
    }
    let built = Workshop::new(library).build(&design);
    assert_eq!(built.outcome(1).unwrap().error.as_ref().unwrap().fault, Fault::Missing);
    assert!(built.outcomes.iter().all(|outcome| outcome.state == State::Failed), "{:?}", built.outcomes);
}

#[test]
fn bodies_from_outside() {
    let source = Workshop::new(Library::standard()).build(&by_steps(100.0, 3));
    let body = source.body("Plate").unwrap();
    let mut document = Document::new(Design::new("Given"), Workshop::new(Library::standard()));
    let id = document.give("From outside", "Part", &body.shapes, &body.body, None).unwrap();
    near(volume(&document, "Part"), 32_000.0 - 600.0 * PI);
    assert_eq!(document.built().body("Part").unwrap().names[0], [format!("#{id}.face 1 of 9")]);
    // It is a body like any other, also from the file and under another name
    let top = body.topology.faces.iter().position(|face| (face.centre.z - 8.0).abs() < 1e-9).unwrap();
    let step = NewStep::new("offset face", "Push").with("body", "Part").with("distance", 1.0);
    let push = document.edit("Push", |design| design.add(step)).unwrap();
    let face = document.face(push, "Part", top as u32).unwrap();
    document.edit("Face", |design| design.set(push, "faces", vec![face])).unwrap();
    let library = Library::standard();
    document.edit("Name", |design| design.rename_body(&library, "Part", "Base")).unwrap();
    document.built().check().unwrap();
    near(volume(&document, "Base"), 36_000.0 - 675.0 * PI);
    let file = document.store().unwrap();
    assert_eq!(document.store().unwrap(), file, "nothing has changed");
    assert_eq!(read(&file).unwrap().version, 1);
    let again = Document::new(read(&file).unwrap(), Workshop::new(Library::standard()));
    assert_eq!(again.built().hash(), document.built().hash());
    // An open sheet that says it is solid
    let mut open = body.body.clone();
    open.mesh.triangles.pop();
    open.mesh.surfaces.pop();
    let before = write(document.design()).unwrap();
    assert!(document.give("Open", "Open", &body.shapes, &open, None).is_err());
    assert_eq!(write(document.design()).unwrap(), before);
    document.undo();
    document.undo();
    document.undo();
    document.undo();
    assert!(document.design().steps().is_empty() && document.built().bodies().is_empty());
}

/// Files that a test can change while a workshop uses them.
#[derive(Clone, Default)]
struct Shared(Arc<Mutex<InMemory>>);

impl Shared {
    fn put(&self, path: &str, bytes: Vec<u8>) {
        self.0.lock().unwrap().0.insert(path.into(), bytes);
    }

    fn remove(&self, path: &str) -> Vec<u8> {
        self.0.lock().unwrap().0.remove(path).unwrap()
    }

    fn document(&self, name: &str) -> Document {
        Document::new(Design::new(name), Workshop::new(Library::standard()).with_files(self.clone()))
    }

    fn open(&self, path: &str) -> Document {
        Document::open(path, Workshop::new(Library::standard()).with_files(self.clone())).unwrap()
    }
}

impl history::Files for Shared {
    fn read(&self, path: &str) -> std::io::Result<Vec<u8>> {
        self.0.lock().unwrap().read(path)
    }
}

fn bar(document: &mut Document, name: &str, long: f64) {
    document
        .edit("Bar", |design| {
            design.parameter("long", &format!("{long} mm"), "")?;
            let step = NewStep::new("block", name).with("name", name).with("width", "long").with("depth", 10.0);
            design.add(step.with("height", 10.0))
        })
        .unwrap();
}

fn link(file: &str, body: &str) -> NewStep {
    NewStep::new("linked", &format!("From {file}")).with("file", file).with("bodies", body)
}

#[test]
fn a_link_takes_a_new_length_only_when_it_is_told_to() {
    let files = Shared::default();
    let mut part = files.document("Part");
    bar(&mut part, "Bar", 50.0);
    files.put("parts/bar.design", part.store().unwrap());

    let mut whole = files.document("Whole");
    whole.lies_at("whole.design").unwrap();
    let step = link("parts/bar.design", "Bar").with("values", "long").with("prefix", "My ");
    let id = whole.link(step).unwrap();
    let round = whole
        .edit("Rounding", |design| {
            design.add(NewStep::new("offset face", "Push").with("body", "My Bar").with("distance", 1.0))
        })
        .unwrap();
    let body = whole.built().body_before(round, "My Bar").unwrap();
    let right = body.topology.faces.iter().position(|face| (face.centre.x - 50.0).abs() < 1e-9).unwrap();
    let chosen = whole.face(round, "My Bar", right as u32).unwrap();
    whole.edit("Face", |design| design.set(round, "faces", vec![chosen])).unwrap();
    whole.built().check().unwrap();
    near(volume(&whole, "My Bar"), 5100.0);
    assert_eq!(whole.built().value(&format!("From {}", "parts/bar.design"), "My long").unwrap().value, 50.0);
    assert_eq!(whole.links(), [(id, Look::Same)]);

    part.edit("Longer", |design| design.set_parameter("long", "70 mm")).unwrap();
    files.put("parts/bar.design", part.store().unwrap());
    whole.build();
    assert_eq!(whole.links(), [(id, Look::Newer(2))]);
    let outcome = whole.built().outcome(id).unwrap();
    assert_eq!(outcome.state, State::Built);
    assert!(outcome.notes[0].contains("version 2"), "{:?}", outcome.notes);
    near(volume(&whole, "My Bar"), 5100.0);
    // Also after it was stored and opened
    files.put("whole.design", whole.store().unwrap());
    near(volume(&files.open("whole.design"), "My Bar"), 5100.0);

    whole.update(id).unwrap();
    whole.built().check().unwrap();
    // The face at the far end was found again
    near(volume(&whole, "My Bar"), 7100.0);
    assert_eq!(whole.links(), [(id, Look::Same)]);
    whole.undo();
    whole.built().check().unwrap();
    near(volume(&whole, "My Bar"), 5100.0);
    whole.redo();
    let library = Library::standard();
    assert!(whole.edit("", |design| design.rename_body(&library, "My Bar", "B")).unwrap_err().text.contains("prefix"));

    whole.unlink(id).unwrap();
    files.remove("parts/bar.design");
    whole.build();
    whole.built().check().unwrap();
    near(volume(&whole, "My Bar"), 7100.0);
    assert!(whole.links().is_empty() && whole.update(id).is_err());
}

#[test]
fn a_chain_of_three_designs() {
    let files = Shared::default();
    let mut first = files.document("First");
    bar(&mut first, "Bar", 30.0);
    files.put("first.design", first.store().unwrap());
    let mut second = files.document("Second");
    second.lies_at("deep/second.design").unwrap();
    let inner = second.link(link("../first.design", "Bar")).unwrap();
    bar(&mut second, "Other", 20.0);
    second.edit("Up", |design| design.add(NewStep::new("move", "Up").with("bodies", "Other").with("z", 10.0))).unwrap();
    let join = NewStep::new("join", "Join").with("body", "Bar").with("tools", "Other");
    second.edit("Join", |design| design.add(join)).unwrap();
    second.built().check().unwrap();
    files.put("deep/second.design", second.store().unwrap());
    let mut third = files.document("Third");
    third.lies_at("third.design").unwrap();
    let outer = third.link(link("deep/second.design", "Bar")).unwrap();
    near(volume(&third, "Bar"), 5000.0);
    assert!(third.built().body("Bar").unwrap().names.iter().flatten().any(|name| name.starts_with("#1>§1>§1.")));

    // The first one changes: the third has it only when the second one took it
    first.edit("Longer", |design| design.set_parameter("long", "40 mm")).unwrap();
    files.put("first.design", first.store().unwrap());
    assert_eq!((second.links()[0].1.clone(), third.links()[0].1.clone()), (Look::Newer(2), Look::Same));
    third.update(outer).unwrap();
    near(volume(&third, "Bar"), 5000.0);
    second.update(inner).unwrap();
    files.put("deep/second.design", second.store().unwrap());
    assert_eq!(third.links()[0].1, Look::Newer(2));
    third.update(outer).unwrap();
    near(volume(&third, "Bar"), 6000.0);
}

#[test]
fn a_circle_of_designs_is_refused_with_its_chain() {
    let files = Shared::default();
    let mut names = Vec::new();
    for (own, other) in [("c", None), ("b", Some("c")), ("a", Some("b"))] {
        let mut document = files.document(own);
        document.lies_at(own).unwrap();
        bar(&mut document, own, 10.0);
        if let Some(other) = other {
            document.link(link(other, other)).unwrap();
        }
        files.put(own, document.store().unwrap());
        names.push(document);
    }
    let error = names[0].link(link("a", "a")).unwrap_err();
    assert!(error.text.contains("c > a > b > c"), "{error}");
    assert_eq!(names[0].design().steps().len(), 1);
    assert!(names[0].link(link("c", "c")).unwrap_err().text.contains("c > c"));
    // A design that has no place yet learns of the circle when it gets one
    let mut free = files.document("Free");
    free.link(link("a", "a")).unwrap();
    assert!(free.lies_at("c").unwrap_err().text.contains("c > a > b > c"));
    assert!(free.lies_at("d").is_ok());
}

#[test]
fn a_file_that_is_missing_or_another_one() {
    let files = Shared::default();
    let mut part = files.document("Part");
    bar(&mut part, "Bar", 50.0);
    files.put("bar", part.store().unwrap());
    let mut whole = files.document("Whole");
    let id = whole.link(link("bar", "Bar")).unwrap();
    let push = NewStep::new("move", "Push").with("bodies", "Bar").with("x", 5.0);
    let push = whole.edit("Push", |design| design.add(push)).unwrap();
    let hash = whole.built().hash();

    let first = files.remove("bar");
    whole.build();
    let is_old = |whole: &Document, what: &str| {
        let outcome = whole.built().outcome(id).unwrap();
        let text = &outcome.error.as_ref().unwrap().text;
        assert_eq!(outcome.state, State::Old);
        assert!(text.contains(what) && text.contains("bar"), "{what}: {text}");
        assert_eq!(whole.built().old("Bar"), [id].into());
        assert_eq!(whole.built().outcome(push).unwrap().state, State::Built);
        assert_eq!(whole.built().hash(), hash);
        assert!(!whole.built().is_whole());
    };
    is_old(&whole, "no such file");
    assert!(whole.update(id).is_err());
    is_old(&whole, "no such file");

    // The same version with another content
    let mut other = Document::new(Design::new("Part"), Workshop::new(Library::standard()));
    bar(&mut other, "Bar", 51.0);
    files.put("bar", other.store().unwrap());
    whole.build();
    is_old(&whole, "checksum");
    assert!(matches!(&whole.links()[0].1, Look::Wrong(error) if error.text.contains("checksum")));

    // Bytes that are no design
    let mut damaged = first.clone();
    let middle = damaged.len() / 2;
    damaged[middle] ^= 1;
    files.put("bar", damaged);
    whole.build();
    is_old(&whole, "bar");
    assert!(whole.update(id).is_err());

    // Also a program that opens the design later has the old body
    let stored = whole.store().unwrap();
    files.put("whole", stored);
    is_old(&files.open("whole"), "bar");
    files.put("bar", first.clone());
    whole.build();
    whole.built().check().unwrap();
    assert_eq!(whole.built().hash(), hash);
    assert_eq!(checksum(&first).len(), 64);
    // What is not in there, and paths that lead out
    whole.edit("Name", |design| design.rename_step(&Library::standard(), id, "First")).unwrap();
    for (step, what) in [
        (link("bar", "Rod"), "no body Rod"),
        (link("bar", "Bar"), "already"),
        (link("../bar", "Bar"), "out of the folder"),
        (link("bar", "Bar").with("prefix", "A ").with("variant", "large"), "large"),
        (link("bar", "Bar").with("prefix", "A ").with("values", "wide"), "wide"),
        (NewStep::new("linked", "Empty").with("file", "bar"), "nothing"),
    ] {
        let error = whole.link(step).unwrap_err();
        assert!(error.text.contains(what), "{what}: {error}");
    }
}

#[test]
fn two_hundred_changes_give_the_same_bytes_as_building_anew() {
    let files = Shared::default();
    let mut part = files.document("Part");
    bar(&mut part, "Foot", 50.0);
    files.put("foot", part.store().unwrap());
    let library = with_plate();
    let mut design = Design::new("Changes");
    design.parameter("long", "120 mm", "").unwrap();
    design.parameter("holes", "3", "").unwrap();
    design.parameter("radius", "1.5 mm", "").unwrap();
    design.add(NewStep::new("plate with holes", "Plate").with("long", "long").with("holes", "holes")).unwrap();
    let mut document = Document::new(design, Workshop::new(library).with_files(files.clone()));
    document.link(link("foot", "Foot")).unwrap();
    let steps = document
        .edit("Steps", |design| {
            Ok([
                design
                    .add(NewStep::new("move", "Down").with("bodies", "Foot").with("z", -9.0).with("x", "long / 4"))?,
                design.add(NewStep::new("join", "Join").with("body", "Plate").with("tools", "Foot"))?,
                design.add(
                    NewStep::new("block", "Post")
                        .with("name", "Post")
                        .with("width", 12.0)
                        .with("depth", 12.0)
                        .with("height", 30.0)
                        .with("x", "long / 2 - 6 mm")
                        .with("y", 28.0),
                )?,
                design.add(
                    NewStep::new("chamfer", "Bevel")
                        .with("body", "Post")
                        .with("edges", vec![EdgeRef::named("Post", "#5.top", "#5.right")])
                        .with("distance", "radius"),
                )?,
                design.add(
                    NewStep::new("mirror", "Mirror").with("body", "Post").with("plane", "xz").with("height", -20.0),
                )?,
                design.add(
                    NewStep::new("ball", "Ball").with("name", "Ball").with("diameter", "radius * 10").with("z", 60.0),
                )?,
            ])
        })
        .unwrap();
    document.built().check().unwrap();
    // A fixed list: a multiplicative generator with a fixed start
    let mut state: u64 = 20_261_224;
    let mut next = |below: u64| {
        state = state * 48_271 % 2_147_483_647;
        state % below
    };
    let (mut whole, mut refused, mut undone) = (0, 0, 0);
    let mut kinds = BTreeMap::new();
    for turn in 0..200 {
        let step = steps[next(6) as usize];
        let kind = next(10);
        let done = match kind {
            0 | 1 => document.edit("Length", |design| design.set_parameter("long", &format!("{} mm", 80 + next(80)))),
            2 => document.edit("Holes", |design| design.set_parameter("holes", &format!("{}", 1 + next(7)))),
            3 => document.edit("Radius", |design| design.set_parameter("radius", &format!("{} mm / 10", 5 + next(30)))),
            4 => document.edit("Switch", |design| {
                let is_on = design.step(step)?.is_on;
                design.switch(step, !is_on)
            }),
            5 => document.move_step(step, next(8) as usize),
            6 => document.edit("End", |design| design.roll_to([Some(6), Some(7), None, None][next(4) as usize])),
            7 | 8 => {
                undone += usize::from(document.undo().is_some());
                Ok(())
            }
            _ => {
                document.redo();
                Ok(())
            }
        };
        *kinds.entry(kind).or_insert(0) += 1;
        refused += usize::from(done.is_err());
        let anew = Workshop::new(with_plate()).with_files(files.clone()).build(document.design());
        assert_eq!(anew.hash(), document.built().hash(), "change {turn}");
        for (one, other) in anew.outcomes.iter().zip(&document.built().outcomes) {
            assert_eq!((one.state, &one.error), (other.state, &other.error), "change {turn}");
            assert_eq!(one.made.as_ref().map(|made| &made.changes), other.made.as_ref().map(|made| &made.changes));
        }
        whole += usize::from(anew.is_whole());
        if turn % 20 == 0 {
            let again = read(&write(document.design()).unwrap()).unwrap();
            assert_eq!(Workshop::new(with_plate()).with_files(files.clone()).build(&again).hash(), anew.hash());
        }
    }
    println!(
        "200 changes: {whole} whole, {refused} refused, {undone} taken back, kinds {kinds:?}, built {}",
        document.worked()
    );
    assert!(whole > 60 && refused > 3 && undone > 20 && kinds.len() == 10);
}

/// Every face and edge before is in exactly one list, and so is each after.
fn is_complete(changes: &Changes, counts: [(usize, usize); 2]) {
    for (fates, (before, after)) in [&changes.faces, &changes.edges].into_iter().zip(counts) {
        let mut old: Vec<_> =
            fates.same.iter().map(|(old, _)| *old).chain(fates.changed.iter().map(|(old, _)| *old)).collect();
        old.extend(&fates.lost);
        old.sort_unstable();
        let count = old.len();
        old.dedup();
        assert_eq!((old.len(), count), (before, before));
        let mut new: Vec<_> = fates.same.iter().map(|(_, new)| *new).collect();
        new.extend(fates.changed.iter().flat_map(|(_, new)| new));
        new.extend(&fates.new);
        new.sort_unstable();
        new.dedup();
        assert_eq!(new.len(), after);
    }
}

#[test]
fn the_list_of_changes_is_complete() {
    let mut design = by_steps(100.0, 2);
    design.add(NewStep::new("move", "Up").with("bodies", "Plate").with("z", 5.0)).unwrap();
    let built = Workshop::new(Library::standard()).build(&design);
    built.check().unwrap();
    let cut = built.changes(4).unwrap();
    assert_eq!((cut.before.len(), cut.after.len()), (3, 1));
    // Block 6 and 12, cylinders 3 and 2 each; the plate after: 8 faces, 12 + 4 edges
    is_complete(cut, [(12, 8), (16, 16)]);
    assert_eq!(
        (cut.faces.same.len(), cut.faces.changed.len(), cut.faces.lost.len(), cut.faces.new.len()),
        (4, 4, 4, 0)
    );
    assert_eq!((cut.edges.same.len(), cut.edges.lost.len(), cut.edges.new.len()), (12, 4, 4));
    let up = built.changes(5).unwrap();
    is_complete(up, [(8, 8), (16, 16)]);
    assert!(up.faces.new.is_empty() && up.faces.lost.is_empty() && up.edges.new.is_empty(), "{up:?}");
}
