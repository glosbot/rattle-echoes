// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies and counts against the two judges. A design is always built with other values first, and only then changed to
//! those of the case.

// The reader finds the cases by CARGO_MANIFEST_DIR. `kernel/build.py` gives that only to tests that name it.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use feature::End;
use geom::Frame;
use history::custom::kept;
use history::{
    Design, Document, EdgeRef, Entry, FaceRef, Fates, Files, InMemory, Kind, Library, Mark, NewStep, Operation,
    Setting, State, Varied, Work, Workshop,
};
use judged::{Case, Ours};
use num::{Error, Result, Vec3};
use std::sync::{Arc, Mutex};

/// A body at the end of a design in which every step was built.
fn body(document: &Document, name: &str) -> Result<Ours> {
    document.built().check()?;
    let shown = document.built().body(name)?;
    ours::body(&shown.shapes, &shown.body)
}

fn start(design: Design) -> Document {
    Document::new(design, Workshop::new(Library::standard()))
}

fn block(name: &str, size: [&str; 3]) -> NewStep {
    NewStep::new("block", name).with("name", name).with("width", size[0]).with("depth", size[1]).with("height", size[2])
}

fn rod(name: &str, radius: f64, height: f64) -> NewStep {
    NewStep::new("cylinder", name).with("name", name).with("diameter", 2.0 * radius).with("height", height)
}

fn at(step: NewStep, place: [f64; 3]) -> NewStep {
    step.with("x", place[0]).with("y", place[1]).with("z", place[2])
}

#[test]
fn changes() {
    judged::compare("history_changes", |case| {
        let mut design = Design::new("Changes");
        let rows = case.rows("bodies");
        let mut names = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            let name = format!("Body {i}");
            let step = if row[0] == 0.0 {
                let size = [row[4], row[5], row[6]].map(|size| size.to_string());
                block(&name, [&size[0], &size[1], &size[2]])
            } else {
                rod(&name, row[4], row[5])
            };
            design.add(at(step, [row[1], row[2], row[3]]))?;
            names.push(name);
        }
        let work = case.word("work").to_string();
        let is_edge = work == "fillet" || work == "chamfer";
        let step = NewStep::new(&work, "Step").with("body", names[0].as_str());
        let step = if is_edge {
            step.with(if work == "fillet" { "radius" } else { "distance" }, case.number("size"))
        } else {
            step.with("tools", names[1..].to_vec())
        };
        let id = design.add(step)?;
        let mut document = start(design);
        if is_edge {
            let mut chosen = Vec::new();
            for place in case.rows("places") {
                let place = Vec3::new(place[0], place[1], place[2]);
                let own = document.built().body_before(id, &names[0])?;
                let on = |edge: &body::Edge| {
                    let curve = &edge.curve;
                    [0.5, 0.0].iter().any(|share| {
                        (curve.curve.point(curve.start + (curve.end - curve.start) * share) - place).length() < 1e-6
                    }) || matches!(curve.curve, geom::Curve::Circle { .. })
                        && place.z > 0.0
                        && curve.start_point().z == place.z
                };
                let edge = own.topology.edges.iter().position(on).ok_or_else(|| Error::name("no edge there"))?;
                chosen.push(document.edge(id, &names[0], edge as u32)?);
            }
            document.edit("Edges", |design| design.set(id, "edges", chosen))?;
        }
        document.built().check()?;
        let changes = document.built().changes(id)?;
        let count = |fates: &Fates| {
            let parts: usize = fates.changed.iter().map(|(_, parts)| parts.len()).sum();
            [fates.same.len(), fates.changed.len(), parts, fates.lost.len(), fates.new.len()].map(|count| count as f64)
        };
        let words = ["whole", "changed", "parts", "lost", "new"];
        let mut numbers: Vec<(String, f64)> =
            words.iter().zip(count(&changes.faces)).map(|(word, count)| (word.to_string(), count)).collect();
        if is_edge {
            numbers.push(("grown".into(), changes.grown.len() as f64));
        } else {
            numbers
                .extend(words.iter().zip(count(&changes.edges)).map(|(word, count)| (format!("edge_{word}"), count)));
        }
        Ok::<_, Error>(Ours::numbers(&numbers.iter().map(|(word, count)| (word.as_str(), *count)).collect::<Vec<_>>()))
    });
}

fn corners(rows: &[Vec<f64>]) -> Entry {
    Entry::table(rows.iter().map(|row| vec![row[0].to_string(), row[1].to_string()]))
}

/// The plate with an outline, a rounding of two upright edges and holes in a row.
fn bracket() -> Result<Design> {
    let mut design = Design::new("Bracket");
    for (name, formula) in [("long", "80 mm"), ("wall", "10 mm"), ("r", "6 mm"), ("holes", "2"), ("hole", "8 mm")] {
        design.parameter(name, formula, "")?;
    }
    let outline = Entry::table([vec!["0", "0"], vec!["long", "0"], vec!["long", "40"], vec!["0", "40"]]);
    design.add(NewStep::new("outline", "Outline").with("name", "Outline").with("corners", outline))?;
    let plate = NewStep::new("extrude", "Plate").with("sketch", "Outline").with("name", "Plate");
    design.add(plate.with("distance", "wall"))?;
    let edges = ["side 1", "side 3"].map(|side| EdgeRef::named("Plate", "#2.side 2", &format!("#2.{side}")));
    design.add(
        NewStep::new("fillet", "Rounding").with("body", "Plate").with("edges", edges.to_vec()).with("radius", "r"),
    )?;
    let drill = NewStep::new("cylinder", "Drill").with("name", "Drill").with("diameter", "hole");
    design.add(drill.with("height", "wall + 2 mm").with("x", 10.0).with("y", 20.0).with("z", -1.0))?;
    let row = NewStep::new("row", "Drills").with("body", "Drill").with("count", "holes");
    design.add(row.with("x", "(long - 25 mm) / (holes - 1)"))?;
    design.add(NewStep::new("cut", "Holes").with("body", "Plate").with("tools", "Drill"))?;
    design.variants.add_column(Varied::Parameter("long".into()))?;
    design.variants.add_column(Varied::Parameter("wall".into()))?;
    design.variants.add_column(Varied::Parameter("r".into()))?;
    design.variants.add_column(Varied::Parameter("holes".into()))?;
    design.variants.add_column(Varied::Parameter("hole".into()))?;
    design.variants.add_line("large", &["160 mm", "16 mm", "12 mm", "5", "11 mm"])?;
    Ok(design)
}

fn changed_bracket(case: &Case) -> Result<Ours> {
    let mut document = start(bracket()?);
    document.built().check()?;
    let step = |document: &Document, name: &str| document.design().find(name);
    let count = case.list("holes").len();
    match case.name.as_str() {
        "outline_changed" => {
            let outline = step(&document, "Outline")?;
            document.edit("Corners", |design| {
                design.change(outline, "corners", |corners| {
                    for (after, corner) in [(4, ["0", "30"]), (5, ["-12", "20"]), (6, ["0", "10"])] {
                        let key = match corners {
                            Entry::Rows(rows) => rows[after - 1].key,
                            _ => return Err(Error::broken("no rows")),
                        };
                        corners.insert_row(Some(key), corner.to_vec())?;
                    }
                    Ok(())
                })
            })?;
            document.edit("Holes", |design| design.set_parameter("holes", "4"))?;
        }
        "variant" => document.edit("Variant", |design| design.variants.choose(Some("large")))?,
        "rolled_back" => document.edit("End", |design| design.roll_to(Some(3)))?,
        _ => {
            if case.name == "moved_step" {
                let rounding = step(&document, "Rounding")?;
                document.move_step(rounding, 5)?;
            }
            document.edit("Values", |design| {
                for name in ["long", "wall", "r", "hole"].into_iter().filter(|name| case.number(name) > 0.0) {
                    design.set_parameter(name, &format!("{} mm", case.number(name)))?;
                }
                if case.number("wall") == 0.0 {
                    design.set_parameter("wall", "long - 80 mm")?;
                } else if case.number("r") == 0.0 {
                    let rounding = design.find("Rounding")?;
                    design.switch(rounding, false)?;
                }
                if count > 0 { design.set_parameter("holes", &count.to_string()) } else { Ok(()) }
            })?;
        }
    }
    body(&document, "Plate")
}

/// Builds the design with the first value of the parameter `x`, changes it, and gives this body.
fn after(mut design: Design, first: &str, last: f64, name: &str) -> Result<Ours> {
    // The steps ask for `x`, so it comes first
    design.set_parameter("x", first)?;
    let mut document = start(design);
    document.built().check()?;
    document.edit("Change", |design| design.set_parameter("x", &last.to_string()))?;
    body(&document, name)
}

fn with_x() -> Result<Design> {
    let mut design = Design::new("Steps");
    design.parameter("x", "1", "")?;
    Ok(design)
}

#[test]
fn steps() {
    judged::compare("history_steps", |case| {
        let mut design = with_x()?;
        let number = |name: &str| case.number(name);
        match case.name.as_str() {
            "shell_after_height" | "bevel_after_height" => {
                design.add(block("Box", ["50", "30", "x * 1 mm"]))?;
                if case.name.starts_with("shell") {
                    let shell = NewStep::new("shell", "Shell").with("body", "Box").with("inside", number("wall"));
                    design.add(shell.with("faces", vec![FaceRef::named("Box", "#1.top")]))?;
                } else {
                    let bevel = NewStep::new("chamfer", "Bevel").with("body", "Box").with("distance", number("size"));
                    design.add(bevel.with("edges", vec![EdgeRef::named("Box", "#1.top", "#1.front")]))?;
                }
                after(design, "20", number("height"), "Box")
            }
            "ring_of_holes" => {
                design.add(rod("Flange", number("outer") / 2.0, number("wall")))?;
                let place = [number("around"), 0.0, -1.0];
                design.add(at(rod("Drill", number("hole") / 2.0, number("wall") + 2.0), place))?;
                design.add(NewStep::new("circle of copies", "Drills").with("body", "Drill").with("count", "x"))?;
                design.add(NewStep::new("cut", "Holes").with("body", "Flange").with("tools", "Drill"))?;
                after(design, "4", number("count"), "Flange")
            }
            "turned_outline" => {
                let rows = case.rows("outline");
                let simple = corners(&[rows[0].clone(), rows[1].clone(), rows[6].clone(), rows[7].clone()]);
                let outline = NewStep::new("outline", "Outline").with("name", "Outline").with("plane", "xz");
                let outline = design.add(outline.with("corners", simple))?;
                design.add(NewStep::new("revolve", "Ring").with("sketch", "Outline").with("name", "Ring"))?;
                let mut document = start(design);
                document.built().check()?;
                document.edit("Groove", |design| design.set(outline, "corners", corners(&rows)))?;
                body(&document, "Ring")
            }
            "mirror_after_length" => {
                design.add(block("Foot", ["30", "20", "6"]))?;
                design.add(block("Wall", ["6", "20", "25"]))?;
                design.add(NewStep::new("join", "Join").with("body", "Foot").with("tools", "Wall"))?;
                design.add(at(rod("Drill", 3.0, 8.0), [20.0, 10.0, -1.0]))?;
                design.add(NewStep::new("cut", "Hole").with("body", "Foot").with("tools", "Drill"))?;
                let mirror = NewStep::new("mirror", "Mirror").with("body", "Foot").with("plane", "yz");
                design.add(mirror.with("height", "x * 1 mm"))?;
                after(design, "29", number("at"), "Foot")
            }
            "holes_on_a_moved_face" => {
                design.add(block("Block", ["40", "30", "x * 1 mm"]))?;
                let [left, right] = case.two("at").map(|x| x.to_string());
                let hole = NewStep::new("hole", "Holes")
                    .with("body", "Block")
                    .with("diameter", 6.0)
                    .with("mouth", "counterbore");
                let hole = hole.with("wide", 11.0).with("deep", 6.0);
                let places = Entry::table([vec![left.as_str(), "15"], vec![right.as_str(), "15"]]);
                design.add(hole.with("face", vec![FaceRef::named("Block", "#1.top")]).with("places", places))?;
                after(design, "12", number("height"), "Block")
            }
            "leaning_sides" => {
                let sketch = NewStep::new("rectangle", "Sketch").with("name", "Sketch").with("width", number("width"));
                design.add(sketch.with("depth", number("depth")))?;
                let raise = NewStep::new("extrude", "Body").with("sketch", "Sketch").with("name", "Body");
                design.add(raise.with("distance", number("height")).with("taper", "x * 1 deg"))?;
                after(design, "-10", number("angle"), "Body")
            }
            "split_part" => {
                let size = case.three("size").map(|size| size.to_string());
                design.add(block("Block", [&size[0], &size[1], &size[2]]))?;
                let split = NewStep::new("split", "Split").with("body", "Block").with("name", "Upper");
                design.add(split.with("height", "x * 1 mm"))?;
                after(design, "20", number("at"), "Block")
            }
            "ball_joined" => {
                let bar = NewStep::new("cylinder", "Bar").with("name", "Bar").with("diameter", number("bar"));
                design.add(bar.with("height", "x * 1 mm"))?;
                let ball = NewStep::new("ball", "Ball").with("name", "Ball").with("diameter", number("ball"));
                design.add(ball.with("z", "Bar.height"))?;
                design.add(NewStep::new("join", "Join").with("body", "Bar").with("tools", "Ball"))?;
                after(design, "25", number("long"), "Bar")
            }
            "far_and_tiny" => {
                let size = case.three("size").map(|size| size.to_string());
                design.add(block("Block", [&size[0], &size[1], &size[2]]))?;
                let pocket = block("Pocket", ["x * 1 mm", "x * 1 mm", "2"]).with("x", 100.0).with("y", 100.0);
                design.add(pocket.with("z", "300 mm - x * 1 mm"))?;
                design.add(NewStep::new("cut", "Cut").with("body", "Block").with("tools", "Pocket"))?;
                design.add(at(NewStep::new("move", "Move").with("bodies", "Block"), case.three("by")))?;
                after(design, "3", number("pocket"), "Block")
            }
            _ => changed_bracket(case),
        }
    });
}

/// A plate of 40 mm times the length, with holes in a row.
fn plate(work: &mut Work) -> Result<()> {
    let [long, hole, thick] = ["long", "hole", "thick"].map(|key| work.number(key));
    let (long, hole, thick, holes) = (long?, hole?, thick?, work.count("holes")?);
    let size = Vec3::new(long, 40.0, thick);
    let block = feature::cuboid(&mut work.shapes, &Frame { origin: size / 2.0, ..Frame::WORLD }, size)?;
    let block = work.fresh(block, &[])?;
    let mut bars = Vec::new();
    for i in 0..holes {
        let x = long * (f64::from(i) + 0.5) / f64::from(holes);
        let end = |z| End { centre: Vec3::new(x, 20.0, z), radius: hole / 2.0 };
        let bar = feature::cone(&mut work.shapes, end(-1.0), end(thick + 1.0))?;
        let mark = Mark::role(&format!("hole {}", i + 1), vec![Vec3::new(x + hole / 2.0, 20.0, thick / 2.0)]);
        bars.push(work.fresh(bar, &[mark])?);
    }
    let cut = body::cut(&work.shapes, &block.body, &bars.iter().map(|bar| &bar.body).collect::<Vec<_>>())?;
    let from: Vec<_> = std::iter::once(&block).chain(&bars).collect();
    let made = work.after(cut, &from, &[])?;
    let name = work.text("name")?.to_string();
    work.put(&name, made)
}

#[test]
fn own() {
    judged::compare("history_own", |case| {
        let mut library = Library::standard();
        let operation = Operation::new("plate with holes", "A plate with holes in a row.", plate)
            .with(Setting::new("name", "Name", Kind::New).or("Plate"))
            .with(Setting::length("long", "Length", 100.0).between(20.0, 500.0))
            .with(Setting::count("holes", "Number of holes", 3).between(1.0, 12.0))
            .with(Setting::length("hole", "Diameter", 10.0).between(1.0, 35.0))
            .with(Setting::length("thick", "Thickness", 8.0).between(0.05, 100.0));
        library.add(kept(operation))?;
        let mut design = Design::new("Own");
        design.parameter("long", "33 mm", "")?;
        let id = design.add(NewStep::new("plate with holes", "Plate"))?;
        let mut document = Document::new(design, Workshop::new(library));
        document.built().check()?;
        let number = |name: &str| case.number(name);
        if case.name == "as_it_is" {
            return body(&document, "Plate");
        }
        document.edit("Settings", |design| {
            for key in ["long", "holes", "hole", "thick"] {
                match case.name.as_str() {
                    "inches" if key != "holes" => design.set(id, key, format!("{} in", number(key) / 25.4))?,
                    "long_changed" if key == "long" => design.set(id, key, "long")?,
                    "holes_changed" if key == "holes" => design.set(id, key, "round(Plate.long / 18 mm)")?,
                    _ => design.set(id, key, number(key))?,
                }
            }
            Ok(())
        })?;
        document.edit("Length", |design| design.set_parameter("long", &format!("{} mm", number("long"))))?;
        if case.name == "switched_on_again" {
            document.edit("Off", |design| design.switch(id, false))?;
            document.edit("Ball", |design| {
                design.add(NewStep::new("ball", "Ball").with("name", "Ball").with("diameter", 5.0))
            })?;
            document.move_step(id, 1)?;
            document.edit("On", |design| design.switch(id, true))?;
        }
        body(&document, "Plate")
    });
}

#[derive(Clone, Default)]
struct Shared(Arc<Mutex<InMemory>>);

impl Files for Shared {
    fn read(&self, path: &str) -> std::io::Result<Vec<u8>> {
        self.0.lock().expect("the files").read(path)
    }
}

impl Shared {
    fn document(&self, name: &str) -> Document {
        Document::new(Design::new(name), Workshop::new(Library::standard()).with_files(self.clone()))
    }

    /// Stores a design under its name.
    fn put(&self, document: &mut Document) -> Result<()> {
        let bytes = document.store()?;
        self.0.lock().expect("the files").0.insert(document.design().name.clone(), bytes);
        Ok(())
    }
}

#[test]
fn linked() {
    judged::compare("history_linked", |case| {
        let long = case.number("long");
        let files = Shared::default();
        let mut bar = files.document("bar");
        bar.edit("Bar", |design| {
            design.parameter("long", "50 mm", "")?;
            design.add(block("Bar", ["long", "20", "10"]))?;
            design.add(at(rod("Drill", 4.0, 12.0), [0.0, 10.0, -1.0]).with("x", "long - 10 mm"))?;
            design.add(NewStep::new("cut", "Hole").with("body", "Bar").with("tools", "Drill"))?;
            design.variants.add_column(Varied::Parameter("long".into()))?;
            design.variants.add_line("other", &["120 mm"])
        })?;
        let set = |bar: &mut Document, long: f64| -> Result<()> {
            bar.edit("Length", |design| design.set_parameter("long", &format!("{long} mm")))?;
            files.put(bar)
        };
        let name = case.name.as_str();
        let taken = |file: &str| NewStep::new("linked", "Link").with("file", file).with("bodies", "Bar");
        set(&mut bar, if matches!(name, "as_taken" | "file_gone") { long } else { 50.0 })?;

        if name.starts_with("chain") {
            let mut middle = files.document("middle");
            let inner = middle.link(taken("bar"))?;
            let foot = case.number("foot").to_string();
            middle.edit("Foot", |design| {
                design.add(block("Foot", ["20", "20", &foot]).with("z", -case.number("foot")))?;
                design.add(NewStep::new("join", "Join").with("body", "Bar").with("tools", "Foot"))
            })?;
            if name == "chain_of_three" {
                set(&mut bar, long)?;
                middle.update(inner)?;
            }
            files.put(&mut middle)?;
            let mut last = files.document("last");
            let outer = last.link(taken("middle"))?;
            if name == "chain_changed" {
                set(&mut bar, long)?;
                middle.update(inner)?;
                files.put(&mut middle)?;
                last.update(outer)?;
            }
            return body(&last, "Bar");
        }

        let mut whole = files.document("whole");
        let step = taken("bar").with("variant", if name == "variant" { "other" } else { "" });
        let id = whole.link(step)?;
        match name {
            "not_updated" => {
                set(&mut bar, 77.0)?;
                whole.build();
            }
            "file_gone" => {
                files.0.lock().expect("the files").0.clear();
                whole.build();
                assert_eq!(whole.built().outcome(id)?.state, State::Old);
                let shown = whole.built().body("Bar")?;
                return ours::body(&shown.shapes, &shown.body);
            }
            "unlinked" => {
                set(&mut bar, long)?;
                whole.update(id)?;
                whole.unlink(id)?;
                set(&mut bar, 30.0)?;
                whole.build();
            }
            "rounded_here" => {
                let far = |side: &str| EdgeRef::named("Bar", "#1>§1.right", &format!("#1>§1.{side}"));
                let round = NewStep::new("fillet", "Rounding").with("body", "Bar").with("radius", case.number("r"));
                whole.edit("Round", |design| design.add(round.with("edges", vec![far("front"), far("back")])))?;
                whole.built().check()?;
                set(&mut bar, long)?;
                whole.update(id)?;
            }
            "moved_here" => {
                let step = at(NewStep::new("move", "Move").with("bodies", "Bar"), case.three("by"));
                whole.edit("Move", |design| design.add(step))?;
            }
            "as_taken" | "variant" => {}
            _ => {
                set(&mut bar, long)?;
                whole.update(id)?;
            }
        }
        body(&whole, "Bar")
    });
}
