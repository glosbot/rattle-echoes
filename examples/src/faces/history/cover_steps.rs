// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bearing cover as a list of steps: after each step its faces are painted by what the step did to them.

use super::pick::only;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Matrix, Result, Vec3,
    history::{At, Built, Design, EdgeRef, Library, Named, NewStep, Workshop},
    measure, moved,
};
use std::collections::BTreeSet;
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "cover_steps",
    name: "Bearing cover, step by step",
    about: "The cover of a bearing is a list of six steps: a disc, a hub on it, a bore, a circle of bolt holes, a rounding at \
            the foot of the hub, and at last its top is milled off. After every step the list says by number which faces \
            and edges came through whole, which changed, which are new and which are lost.",
    look_at: "Six times the same cover, one step further each time: along the back row, then along the front one. Blue faces \
              came in with this step, yellow ones were changed by it, green ones are as before. The red ring floats above \
              the sixth cover: this face is lost, the milling cutter took it. In metal beside it the finished part.",
    variants: &["for every step a list: new, changed and lost faces and edges, by number"],
    settings: &[
        Setting::count("bolts", "Bolt holes", 6, 3, 8),
        Setting::length("bore", "Diameter of the bore", 26.0, 16.0, 34.0),
        Setting::length("foot", "Rounding at the foot of the hub", 4.0, 1.5, 6.0),
        Setting::length("milled", "Milled off the hub", 4.0, 1.0, 8.0),
    ],
    build,
};

/// Diameter and thickness of the disc, then diameter and height of the hub.
const DISC: (f64, f64) = (90.0, 10.0);
const HUB: (f64, f64) = (44.0, 36.0);
/// The bolts sit on a circle with this radius, in holes with this diameter.
const BOLTS: (f64, f64) = (35.0, 7.0);
/// How far the covers stand apart.
const APART: (f64, f64) = (108.0, 112.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let design = cover(values)?;
    let built = Workshop::new(Library::standard()).build(&design);
    built.check()?;
    let shown = [
        ("Disc", "A round plate of 90 x 10 mm. All its faces are new."),
        ("Hub", "A round block is joined to it. The upper face of the disc loses its middle, its rim stays as it was."),
        ("Bore", "The hole for the shaft. Both ends of the hub become rings, and the wall of the bore is new."),
        ("Bolt holes", "One hole, copied around the axis, and all of them cut at once. Only two faces change."),
        ("Rounding", "One new face grows out of the edge between disc and hub. The list names this edge."),
        ("Milling", "The top of the hub goes. The old ring is lost, and the cutter leaves a new one."),
    ];
    for (i, (name, about)) in shown.into_iter().enumerate() {
        stage.step(name, about);
        let place = Vec3::new(APART.0 * (i % 3) as f64, -APART.1 * (i / 3) as f64, 0.0);
        paint(stage, &built, design.find(name)?, name, place)?;
    }

    stage.step("Finished", "The cover at the end of the list, as one solid.");
    let last = built.body("Cover")?;
    let whole = last.put_on(&mut stage.shapes)?.body;
    let place = Matrix { origin: Vec3::new(3.0 * APART.0, -APART.1, 0.0), ..Matrix::IDENTITY };
    let whole = moved(&mut stage.shapes, &whole, &place)?;
    stage.show("Finished cover", Look::Aluminium, whole)?;
    // Against the formula; the rounding is a small corner turned around the axis
    let round = |diameter: f64, height: f64| PI * diameter * diameter / 4.0 * height;
    let (foot, milled) = (values.number("foot")?, values.number("milled")?);
    let corner = (1.0 - PI / 4.0) * foot * foot;
    let centre = HUB.0 / 2.0 + foot * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
    let height = HUB.1 - milled;
    let expected = round(DISC.0, DISC.1) + round(HUB.0, height - DISC.1) + 2.0 * PI * centre * corner
        - round(values.number("bore")?, height)
        - f64::from(values.count("bolts")?) * round(BOLTS.1, DISC.1);
    stage.proof("Volume of the cover", measure(&last.shapes, &last.body)?.volume, "mm³", expected);
    Ok(())
}

fn cover(values: &Values) -> Result<Design> {
    let mut design = Design::new("Bearing cover");
    design.parameter("bolts", &values.count("bolts")?.to_string(), "Bolt holes")?;
    design.parameter("bore", &format!("{} mm", values.number("bore")?), "Diameter of the bore")?;
    let rod = |step: &str, name: &str| NewStep::new("cylinder", step).with("name", name);
    let on_cover =
        |kind: &str, name: &str, tool: &str| NewStep::new(kind, name).with("body", "Cover").with("tools", tool);
    design.add(rod("Disc", "Cover").with("diameter", DISC.0).with("height", DISC.1))?;
    design.add(rod("Round block", "Block").with("diameter", HUB.0).with("height", HUB.1))?;
    design.add(on_cover("join", "Hub", "Block"))?;
    design.add(rod("Drill", "Drill").with("diameter", "bore").with("height", 60.0).with("z", -5.0))?;
    design.add(on_cover("cut", "Bore", "Drill"))?;
    let small = rod("Small drill", "Small drill").with("diameter", BOLTS.1).with("height", 20.0);
    design.add(small.with("x", BOLTS.0).with("z", -5.0))?;
    design.add(NewStep::new("circle of copies", "Around").with("body", "Small drill").with("count", "bolts"))?;
    design.add(on_cover("cut", "Bolt holes", "Small drill"))?;
    let foot = EdgeRef::named("Cover", &design.face("Disc", "top")?, &design.face("Round block", "side")?);
    let rounding = NewStep::new("fillet", "Rounding").with("body", "Cover").with("edges", vec![foot]);
    design.add(rounding.with("radius", values.number("foot")?))?;
    let cutter = NewStep::new("block", "Cutter").with("name", "Cutter").with("centred", true);
    let cutter = cutter.with("width", 60.0).with("depth", 60.0).with("height", 20.0);
    design.add(cutter.with("z", HUB.1 - values.number("milled")?))?;
    design.add(on_cover("cut", "Milling", "Cutter"))?;
    Ok(design)
}

/// Shows the cover after a step, its faces painted by the list of the step.
fn paint(stage: &mut Stage, built: &Built, step: u32, name: &str, place: Vec3) -> Result<()> {
    let list = built.changes(step)?;
    let cover = |names: &[String]| names.iter().position(|name| name == "Cover").map(|number| number as u32);
    // Faces of the cover before; those of the tools come into it with this step
    let old = cover(&list.before);
    let now = cover(&list.after);
    let kept: BTreeSet<At> =
        list.faces.same.iter().filter(|(from, _)| Some(from.body) == old).map(|(_, to)| *to).collect();
    let from_old = list.faces.changed.iter().filter(|(from, _)| Some(from.body) == old);
    let changed: BTreeSet<At> = from_old.flat_map(|(_, to)| to.iter().copied()).collect();
    let after = built.body_after(step, "Cover")?.put_on(&mut stage.shapes)?;
    let count = after.topology.faces.len() as u32;
    let of = |wanted: &dyn Fn(&At) -> bool| -> Vec<u32> {
        (0..count).filter(|number| now.is_some_and(|body| wanted(&At { body, number: *number }))).collect()
    };
    let same = of(&|face| kept.contains(face) && !changed.contains(face));
    let other = of(&|face| changed.contains(face));
    let new = of(&|face| !kept.contains(face) && !changed.contains(face));
    let lost: Vec<u32> = list.faces.lost.iter().filter(|face| Some(face.body) == old).map(|face| face.number).collect();

    stage.note(format!("{name}: new faces"), new.len() as f64, "");
    stage.note(format!("{name}: changed faces"), other.len() as f64, "");
    stage.note(format!("{name}: lost faces"), lost.len() as f64, "");
    stage.proof(format!("{name}: all faces"), (same.len() + other.len() + new.len()) as f64, "", f64::from(count));
    let edges = &list.edges;
    let parts: usize = edges.changed.iter().map(|(_, parts)| parts.len()).sum();
    let all = (edges.same.len() + parts + edges.new.len()) as f64;
    stage.proof(format!("{name}: all edges"), all, "", after.topology.edges.len() as f64);

    let colours = [("as before", Look::Green, same), ("changed", Look::Yellow, other), ("new", Look::Blue, new)];
    for (what, look, faces) in colours {
        sheet(stage, format!("{name}: {what}"), look, (&after, &faces), place)?;
    }
    if !lost.is_empty() {
        let before = built.body_before(step, "Cover")?.put_on(&mut stage.shapes)?;
        sheet(stage, format!("{name}: lost"), Look::Red, (&before, &lost), place + Vec3::Z * 16.0)?;
    }
    Ok(())
}

fn sheet(stage: &mut Stage, name: String, look: Look, (of, faces): (&Named, &[u32]), place: Vec3) -> Result<()> {
    if faces.is_empty() {
        return Ok(());
    }
    let faces = only(&of.body, &of.topology, faces)?;
    let faces = moved(&mut stage.shapes, &faces, &Matrix { origin: place, ..Matrix::IDENTITY })?;
    stage.show(name, look, faces)
}
