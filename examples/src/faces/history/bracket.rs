// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A casting before and after the machine shop: each face in the colour of what became of it.

use super::pick::{area, only};
use crate::draw::{at, block, circle, level, polygon, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Topology, Vec3, common, cut,
    edge::{Radius, Rounding, fillet},
    join, measure, moved,
    origin::{Origins, origins},
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "bracket",
    name: "Bearing bracket, cast and machined",
    about: "A cast bracket for a shaft goes to the machine shop: its foot, its two ends and the oil nipple are milled flat, \
            the cored hole is bored to size, and the bolts get their holes. The faces of the finished part are compared \
            with those of the casting, and every face is painted by what became of it.",
    look_at: "Left the casting, right the finished part. Green faces came through whole. Yellow ones lost a piece. Red ones \
              are gone afterwards, and blue ones are new. Make the bore wider or mill deeper: the colours follow.",
    variants: &["faces known again by their surface"],
    settings: &[
        Setting::length("bore", "Diameter of the bore", 38.0, 30.0, 44.0),
        Setting::length("milled", "Milled off at both ends", 2.0, 0.5, 5.0),
        Setting::length("bolt", "Diameter of the bolt holes", 11.0, 7.0, 14.0),
        Setting::switch("seats", "Flat seats for the bolt heads", true),
    ],
    build,
};

/// The height of the shaft, the radius of the cast ring around it, and half its width.
const SHAFT: f64 = 52.0;
const RING: f64 = 30.0;
const HALF: f64 = 24.0;
/// The top of the foot. The casting begins 2 mm below its finished bottom, which is at 0.
const FOOT: f64 = 14.0;
/// How far the bolts are from the middle.
const BOLTS: f64 = 50.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step(
        "Casting",
        "A foot of 130 x 48 mm, a web, two ribs and a ring with a cored hole of 24 mm, joined and rounded at the foot.",
    );
    let casting = casting(stage)?;
    stage.before("Casting, unpainted", casting.clone())?;

    stage.step("Machining", "One cut with all tools: the foot, both ends, the bore, the bolt holes and the oil hole.");
    let tools = tools(stage, values)?;
    let all: Vec<&Body> = tools.iter().collect();
    let part = cut(&stage.shapes, &casting, &all)?;

    stage.step(
        "Compare",
        "The finished part is held against the casting and the tools: whose faces does it still have?",
    );
    let mut bodies = vec![&casting];
    bodies.extend(&all);
    let story = origins(&stage.shapes, &bodies, &part)?;
    let [old, new] = [&casting, &part].map(|body| topology(&stage.shapes, body));
    let (old, new) = (old?, new?);

    stage.step("Paint the casting", "Green stays whole, yellow loses a piece, red is milled or bored away completely.");
    let whole = |face: u32| story.unchanged[0][face as usize];
    let gone = |face: u32| story.left[0][face as usize].is_empty();
    let kept = faces(&old, whole);
    let lost = faces(&old, gone);
    let smaller = faces(&old, |face| !whole(face) && !gone(face));
    paint(
        stage,
        "Casting",
        &casting,
        &old,
        -80.0,
        [(&kept, "whole"), (&smaller, "will be cut"), (&lost, "will be gone")],
    )?;

    stage.step("Paint the finished part", "The same colours, and blue for the faces that the tools have left.");
    let still = faces(&new, |face| comes_whole(&story, face));
    let made = faces(&new, |face| story.sources[face as usize].iter().all(|source| source.body > 0));
    let trimmed = faces(&new, |face| !still.contains(&face) && !made.contains(&face));
    paint(stage, "Bracket", &part, &new, 80.0, [(&still, "whole"), (&trimmed, "cut"), (&made, "new")])?;

    let together = join(&stage.shapes, &all)?;
    let chips = common(&stage.shapes, &[&casting, &together])?;
    let sizes = [&casting, &chips, &part].map(|body| measure(&stage.shapes, body).map(|sizes| sizes.volume));
    let [before, chips, after] = sizes;
    stage.proof("Volume of the finished part", after?, "mm³", before? - chips?);
    stage.proof("Area of the green faces, before and after", area(&new, &still), "mm²", area(&old, &kept));
    stage.note("Faces that stayed whole", still.len() as f64, "");
    stage.note("Faces that are gone", lost.len() as f64, "");
    stage.note("New faces", made.len() as f64, "");

    stage.step("Shaft and bolts", "What the machined faces are for. They wait beside their places.");
    let shaft = rod(&mut stage.shapes, along(HALF + 16.0), along(HALF + 90.0), values.number("bore")? / 2.0 - 0.1)?;
    let shaft = aside(stage, &shaft, 80.0)?;
    stage.show("Shaft", Look::Steel, shaft)?;
    let bolt = values.number("bolt")? / 2.0 - 0.5;
    for (name, x) in [("Left bolt", -BOLTS), ("Right bolt", BOLTS)] {
        let place = |z: f64| Vec3::new(x, 0.0, z);
        let shank = rod(&mut stage.shapes, place(30.0), place(58.0), bolt)?;
        let head = rod(&mut stage.shapes, place(58.0), place(58.0 + bolt * 1.4), bolt * 1.7)?;
        let whole = join(&stage.shapes, &[&shank, &head])?;
        let whole = aside(stage, &whole, 80.0)?;
        stage.show(name, Look::Steel, whole)?;
    }
    Ok(())
}

fn casting(stage: &mut Stage) -> Result<Body> {
    let shapes = &mut stage.shapes;
    let outline = rounded_rectangle(Vec3::new(-65.0, -24.0, 0.0), Vec3::new(65.0, 24.0, 0.0), 12.0)?;
    let foot = raise(shapes, &level(-2.0), &[outline], FOOT + 2.0)?;
    let web = block(shapes, Vec3::new(-22.0, -14.0, 0.0), Vec3::new(22.0, 14.0, SHAFT))?;
    let ring = rod(shapes, along(-HALF), along(HALF), RING)?;
    let nipple = raise(shapes, &level(SHAFT), &[circle(Vec3::ZERO, 8.0)], RING + 9.0)?;
    let back = Frame { origin: Vec3::Y * 4.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let rib =
        polygon(&[at(-37.0, 10.0), at(37.0, 10.0), at(37.0, 20.0), at(26.0, 46.0), at(-26.0, 46.0), at(-37.0, 20.0)])?;
    let rib = raise(shapes, &back, &[rib], 8.0)?;
    let solid = join(shapes, &[&foot, &web, &rib, &ring, &nipple])?;
    let core = rod(shapes, along(-HALF - 1.0), along(HALF + 1.0), 12.0)?;
    let rough = cut(shapes, &solid, &[&core])?;
    // Molten metal does not like sharp inner corners.
    let own = topology(shapes, &rough)?;
    let at_foot = |edge: &echoes_kernel::Edge| {
        let (a, b) = (edge.curve.start_point(), edge.curve.end_point());
        (a.z - FOOT).abs() + (b.z - FOOT).abs() < 1e-6 && a.x.abs().max(b.x.abs()) < 38.0
    };
    let edges = (0..).zip(&own.edges).filter(|(_, edge)| at_foot(edge)).map(|(number, _)| number).collect();
    fillet(shapes, &rough, &own, &[Rounding { edges, radius: Radius::Constant(3.0), smooth: false }], true)
}

fn tools(stage: &mut Stage, values: &Values) -> Result<Vec<Body>> {
    let (milled, bolt) = (values.number("milled")?, values.number("bolt")?);
    let shapes = &mut stage.shapes;
    let end = HALF - milled;
    let mut tools = vec![
        block(shapes, Vec3::new(-80.0, -40.0, -10.0), Vec3::new(80.0, 40.0, 0.0))?,
        block(shapes, Vec3::new(-40.0, -40.0, 18.0), Vec3::new(40.0, -end, 95.0))?,
        block(shapes, Vec3::new(-40.0, end, 18.0), Vec3::new(40.0, 40.0, 95.0))?,
        rod(shapes, along(-50.0), along(50.0), values.number("bore")? / 2.0)?,
        block(shapes, Vec3::new(-15.0, -15.0, SHAFT + RING + 6.0), Vec3::new(15.0, 15.0, 100.0))?,
        rod(shapes, Vec3::Z * SHAFT, Vec3::Z * 110.0, 3.0)?,
    ];
    for x in [-BOLTS, BOLTS] {
        let drill = rod(shapes, Vec3::new(x, 0.0, -20.0), Vec3::new(x, 0.0, 30.0), bolt / 2.0)?;
        let seat = rod(shapes, Vec3::new(x, 0.0, FOOT - 2.0), Vec3::new(x, 0.0, 30.0), bolt / 2.0 + 4.0)?;
        tools.push(if values.is_on("seats")? { join(shapes, &[&drill, &seat])? } else { drill });
    }
    for (number, tool) in tools.iter().enumerate() {
        let shown = aside(stage, tool, 80.0)?;
        stage.tool(format!("Tool {}", number + 1), shown)?;
    }
    Ok(tools)
}

/// A point on the axis of the shaft.
fn along(y: f64) -> Vec3 {
    Vec3::new(0.0, y, SHAFT)
}

/// Whether a face of the finished part is a face of the casting that nothing has touched.
fn comes_whole(story: &Origins, face: u32) -> bool {
    story.sources[face as usize].iter().any(|from| from.body == 0 && story.unchanged[0][from.face as usize])
}

fn faces(topology: &Topology, fits: impl Fn(u32) -> bool) -> Vec<u32> {
    (0..topology.faces.len() as u32).filter(|face| fits(*face)).collect()
}

/// Shows three sets of faces, each as one part with its own colour.
fn paint(stage: &mut Stage, name: &str, body: &Body, own: &Topology, by: f64, sets: [(&[u32], &str); 3]) -> Result<()> {
    for (faces, what) in sets.into_iter().filter(|(faces, _)| !faces.is_empty()) {
        let look = match what {
            "whole" => Look::Green,
            "new" => Look::Blue,
            "will be gone" => Look::Red,
            _ => Look::Yellow,
        };
        let sheet = aside(stage, &only(body, own, faces)?, by)?;
        stage.show(format!("{name}: {what}"), look, sheet)?;
    }
    Ok(())
}

fn aside(stage: &mut Stage, body: &Body, by: f64) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: Vec3::X * by, ..Matrix::IDENTITY })
}
