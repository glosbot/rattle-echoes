// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A hand cart whose wheels are linked from another design, before and after that design got a new version.

use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Matrix, Result, Vec3,
    history::{Design, Document, EdgeRef, Entry, FaceRef, InMemory, Library, NewStep, Workshop, linked::Look as State},
    measure, moved,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "linked_wheels",
    name: "Hand cart with linked wheels",
    about: "Three designs that lie in three files. The hub is one; the wheel takes the hub out of its file; the cart takes \
            tyre, rim and hub, and the radius of the wheel as a value. Then the wheel gets a new version. The cart is told \
            of it and stays as it was, until the link is updated: then its axles, its tray and its handle go up with the \
            larger wheels.",
    look_at: "Behind the cart with the first version of the wheel, in front the same cart after the update. Make the new \
              wheel larger, or switch the update off: the front cart keeps the old wheels although the file has new ones.",
    variants: &["parts of another design, linked"],
    settings: &[
        Setting::length("wheel", "Diameter of the new wheel", 200.0, 150.0, 240.0),
        Setting::count("holes", "Holes in the new rim", 6, 3, 8),
        Setting::switch("update", "Take the new version", true),
    ],
    build,
};

/// Diameter and holes of the first wheel, and the width of a tyre.
const FIRST: (f64, u32) = (130.0, 4);
const TYRE: f64 = 34.0;
/// How far the wheels stand apart along the cart and across it, from middle to middle.
const BASE: f64 = 300.0;
const TRACK: f64 = 330.0;
/// Length, width and height of the tray, and its wall.
const TRAY: Vec3 = Vec3::new(560.0, 270.0, 110.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let workshop = |files: &InMemory| Workshop::new(Library::standard()).with_files(files.clone());
    let store = |files: &mut InMemory, name: &str, document: &mut Document| -> Result<()> {
        files.0.insert(name.into(), document.store()?);
        Ok(())
    };
    let mut files = InMemory::default();
    stage.step("Hub", "The first design: a turned hub of brass with a collar.");
    let mut turned = Document::new(hub()?, workshop(&files));
    store(&mut files, "hub.design", &mut turned)?;

    stage.step("Wheel", "The second design links the hub and puts a rim with holes and a tyre around it.");
    let mut wheel = Document::new(Design::new("Wheel"), workshop(&files));
    wheel.link(NewStep::new("linked", "From the hub").with("file", "hub.design").with("bodies", "Hub"))?;
    wheel.edit("Rim and tyre", rim)?;
    store(&mut files, "wheel.design", &mut wheel)?;

    stage.step("Cart", "The third design links the wheel. The height of its axles is the radius that came with it.");
    let mut cart = Document::new(Design::new("Cart"), workshop(&files));
    let link = NewStep::new("linked", "Wheel").with("file", "wheel.design").with("values", "radius");
    let link = cart.link(link.with("bodies", ["Tyre", "Rim", "Hub"]))?;
    cart.edit("Tray and axles", tray)?;
    show(stage, &cart, "First cart", Vec3::Y * 560.0)?;

    stage.step("New wheel", "The wheel gets another diameter and other holes, and is stored again as version 2.");
    wheel.edit("Larger", |design| {
        design.set_parameter("diameter", &format!("{} mm", values.number("wheel")?))?;
        design.set_parameter("holes", &values.count("holes")?.to_string())
    })?;
    store(&mut files, "wheel.design", &mut wheel)?;
    cart.workshop().files = Box::new(files);
    cart.build();
    let Some((_, State::Newer(version))) = cart.links().pop() else {
        return Err(Error::broken("the new version of the wheel was not seen"));
    };
    stage.note("Version of the wheel in its file", f64::from(version), "");

    stage.step("Update", "Only now the cart takes the new wheel, and all that stands on it is built again.");
    if values.is_on("update")? {
        cart.update(link)?;
    }
    show(stage, &cart, "Second cart", Vec3::ZERO)?;
    let diameter = if values.is_on("update")? { values.number("wheel")? } else { FIRST.0 };
    let axles = cart.built().body("Axles")?;
    stage.proof("Height of the axles", measure(&axles.shapes, &axles.body)?.centre.z, "mm", diameter / 2.0);
    let tyres = cart.built().body("Tyre")?;
    let round = |diameter: f64| PI * diameter * diameter / 4.0;
    let one = (round(diameter) - round(diameter - 30.0)) * TYRE - 2.0 * bevel(diameter);
    stage.proof("Volume of the four tyres", measure(&tyres.shapes, &tyres.body)?.volume, "mm³", 4.0 * one);
    Ok(())
}

/// What a bevel of 6 mm takes from one edge of a tyre: a triangle turned around the axle.
fn bevel(diameter: f64) -> f64 {
    2.0 * PI * (diameter / 2.0 - 2.0) * 18.0
}

/// A round bar along y, whose middle lies at y = 0.
fn bar(name: &str, diameter: &str, length: f64) -> NewStep {
    let step = NewStep::new("cylinder", name).with("name", name).with("axis", "y").with("diameter", diameter);
    step.with("height", length).with("y", -length / 2.0)
}

fn pair(kind: &str, name: &str, body: &str, tool: &str) -> NewStep {
    NewStep::new(kind, name).with("body", body).with("tools", tool)
}

fn hub() -> Result<Design> {
    let mut design = Design::new("Hub");
    design.add(bar("Hub", "36 mm", 44.0))?;
    design.add(bar("Collar", "46 mm", 38.0))?;
    design.add(pair("join", "Join", "Hub", "Collar"))?;
    design.add(bar("Bore", "16 mm", 60.0))?;
    design.add(pair("cut", "Bored", "Hub", "Bore"))?;
    Ok(design)
}

fn rim(design: &mut Design) -> Result<()> {
    design.parameter("diameter", &format!("{} mm", FIRST.0), "Diameter of the wheel")?;
    design.parameter("radius", "diameter / 2", "Radius of the wheel")?;
    design.parameter("holes", &FIRST.1.to_string(), "Holes in the rim")?;
    // Half of the tyre as one sees it cut, turned around the axle
    let tread = "radius - 6 mm";
    let corners = [
        ["radius - 15 mm", "-17"],
        [tread, "-17"],
        ["radius", "-11"],
        ["radius", "11"],
        [tread, "17"],
        ["radius - 15 mm", "17"],
    ];
    let outline = NewStep::new("outline", "Tyre, cut").with("name", "Tyre, cut");
    design.add(outline.with("corners", Entry::table(corners.map(|corner| corner.to_vec()))))?;
    design.add(NewStep::new("revolve", "Tyre").with("sketch", "Tyre, cut").with("name", "Tyre"))?;
    design.add(bar("Rim", "diameter - 30 mm", 20.0))?;
    design.add(bar("Seat", "46 mm", 50.0))?;
    design.add(pair("cut", "Seated", "Rim", "Seat"))?;
    // The holes lie in the middle between hub and tyre, and take half of the room there
    design.add(bar("Hole", "(diameter - 76 mm) / 4", 50.0).with("x", "(diameter + 16 mm) / 4"))?;
    let around = NewStep::new("circle of copies", "Around").with("body", "Hole").with("axis", "y");
    design.add(around.with("count", "holes"))?;
    design.add(pair("cut", "Holes", "Rim", "Hole"))?;
    Ok(())
}

fn tray(design: &mut Design) -> Result<()> {
    for name in ["Tyre", "Rim", "Hub"] {
        let place = NewStep::new("move", &format!("{name} in place")).with("bodies", name).with("z", "Wheel.radius");
        design.add(place.with("x", -BASE / 2.0).with("y", -TRACK / 2.0))?;
        let row = NewStep::new("row", &format!("Four: {name}")).with("body", name).with("count", 2_u32).with("x", BASE);
        design.add(row.with("rows", 2_u32).with("row y", TRACK))?;
    }
    let height = "Wheel.radius";
    design.add(bar("Axles", "16 mm", TRACK + 50.0).with("x", -BASE / 2.0).with("z", height))?;
    let row = NewStep::new("row", "Two axles").with("body", "Axles").with("count", 2_u32).with("x", BASE);
    design.add(row)?;
    let block = |name: &str, size: Vec3, z: &str| {
        let step = NewStep::new("block", name).with("name", name).with("centred", true).with("z", z);
        step.with("width", size.x).with("depth", size.y).with("height", size.z)
    };
    // The tray stands on two beams that hold the axles
    design.add(block("Beams", Vec3::new(44.0, 250.0, 44.0), "Wheel.radius - 20 mm").with("x", -BASE / 2.0))?;
    design.add(NewStep::new("row", "Two beams").with("body", "Beams").with("count", 2_u32).with("x", BASE))?;
    design.add(bar("Bearing", "16 mm", 300.0).with("x", -BASE / 2.0).with("z", height))?;
    design.add(NewStep::new("row", "Two bearings").with("body", "Bearing").with("count", 2_u32).with("x", BASE))?;
    design.add(pair("cut", "Bored beams", "Beams", "Bearing"))?;
    let tray = design.add(block("Tray", TRAY, "Wheel.radius + 24 mm"))?;
    let side = |name: &str| format!("#{tray}.{name}");
    let upright = |x: &str, y: &str| EdgeRef::named("Tray", &side(x), &side(y));
    let corners =
        vec![upright("left", "front"), upright("left", "back"), upright("right", "front"), upright("right", "back")];
    design.add(NewStep::new("fillet", "Corners").with("body", "Tray").with("edges", corners).with("radius", 40.0))?;
    let shell = NewStep::new("shell", "Hollow").with("body", "Tray").with("inside", 5.0);
    design.add(shell.with("faces", vec![FaceRef::named("Tray", &side("top"))]))?;
    // The handle: two posts at the end of the tray, which end inside of the bar across them
    let post = NewStep::new("cylinder", "Handle").with("name", "Handle").with("diameter", 18.0).with("height", 510.0);
    design.add(post.with("x", TRAY.x / 2.0 + 9.0).with("y", -90.0).with("z", "Wheel.radius + 40 mm"))?;
    let row = NewStep::new("row", "Two posts").with("body", "Handle").with("count", 2_u32);
    design.add(row.with("y", 180.0))?;
    design.add(bar("Grip", "24 mm", 230.0).with("x", TRAY.x / 2.0 + 9.0).with("z", "Wheel.radius + 550 mm"))?;
    Ok(())
}

fn show(stage: &mut Stage, cart: &Document, name: &str, place: Vec3) -> Result<()> {
    cart.built().check()?;
    let parts = [
        ("Tray", Look::Green),
        ("Beams", Look::Wood),
        ("Handle", Look::Steel),
        ("Grip", Look::Red),
        ("Axles", Look::Steel),
        ("Tyre", Look::Black),
        ("Rim", Look::Yellow),
        ("Hub", Look::Brass),
    ];
    for (part, look) in parts {
        let body = cart.built().body(part)?.put_on(&mut stage.shapes)?.body;
        let body = moved(&mut stage.shapes, &body, &Matrix { origin: place, ..Matrix::IDENTITY })?;
        stage.show(format!("{name}: {}", part.to_lowercase()), look, body)?;
    }
    Ok(())
}
