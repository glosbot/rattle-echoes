// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A camera that is painted early and worked on afterwards: the paint stays on its faces.

use super::pick::{area, chosen, only};
use crate::draw::{at, block, level, polygon, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Topology, Vec3, cut,
    edge::{Radius, Rounding, fillet},
    join, moved,
    solid::{End, cone},
    topology,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "camera",
    name: "Camera, painted before it was finished",
    about: "The rough body of a camera gets its colours first: leather around the middle, bright metal above and below. \
            Only then come the lens mount, the grooves of the grip, the button, the dial and the rounded rim. Every face \
            of the finished body is known again by the surface on which it lies, and so it keeps its colour.",
    look_at: "Left the painted rough body, right the finished one. The grooves divide the leather into strips, and all strips \
              keep the colour. Faces that are new have no paint yet and look like brass. Turn it round to see the screen.",
    variants: &["faces known again by their surface"],
    settings: &[
        Setting::choice("leather", "Leather", &["Black", "Red", "Green", "Wood"]),
        Setting::count("grooves", "Grooves in the grip", 4, 0, 6),
        Setting::length("mount", "Diameter of the lens mount", 42.0, 34.0, 45.0),
        Setting::length("apart", "Distance of lens, dial and button", 26.0, 8.0, 50.0),
    ],
    build,
};

/// Half the length and half the depth of the body, and how deep the leather lies in it.
const HALF: Vec3 = Vec3::new(62.0, 17.0, 0.0);
const SUNK: f64 = 0.8;
/// Where the leather begins and ends, the top of the body, and the height of the lens.
const LEATHER: (f64, f64) = (9.0, 57.0);
const TOP: f64 = 70.0;
const LENS: f64 = 33.0;
/// A groove of the grip is this wide and this deep, and the screen this wide and high.
const GROOVE: (f64, f64) = (2.4, 1.2);
const SCREEN: (f64, f64) = (64.0, 40.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let leather = match values.choice("leather")? {
        "Red" => Look::Red,
        "Green" => Look::Green,
        "Wood" => Look::Wood,
        _ => Look::Black,
    };
    stage.step(
        "Rough body",
        "A body of 124 x 34 x 70 mm with a hump for the viewfinder. The middle lies 0.8 mm deeper.",
    );
    let rough = rough(&mut stage.shapes)?;

    stage.step(
        "Paint",
        "Leather for the walls around the middle, metal for all others. The paint is noted for each surface.",
    );
    let first = topology(&stage.shapes, &rough)?;
    let middle = (LEATHER.0 + LEATHER.1) / 2.0;
    let around = chosen(&stage.shapes, &first, |face| (face.centre.z - middle).abs() < 1.0 && face.out.z.abs() < 0.1)?;
    let on_leather: Vec<u32> = around.iter().map(|face| first.faces[*face as usize].surface).collect();
    let painted: Vec<u32> = first.faces.iter().map(|face| face.surface).collect();
    show(stage, "Rough body", &rough, &first, -78.0, leather, (&on_leather, &painted))?;

    stage.step("Finish", "Lens mount, grip, screen, button and dial are cut, and the upper rim is rounded with 3 mm.");
    let (mount, grooves) = (values.number("mount")?, values.count("grooves")?);
    let body = finish(&mut stage.shapes, &rough, mount, grooves)?;

    stage
        .step("Find the faces again", "A face that lies on a surface from before keeps its paint. All others are new.");
    let last = topology(&stage.shapes, &body)?;
    show(stage, "Camera", &body, &last, 78.0, leather, (&on_leather, &painted))?;
    let strips = on(&last, &on_leather);
    let gone = PI * mount * mount / 4.0 + f64::from(grooves) * GROOVE.0 * (LEATHER.1 - LEATHER.0) + SCREEN.0 * SCREEN.1;
    stage.proof("Leather that is left", area(&last, &strips), "mm²", area(&first, &around) - gone);
    stage.note("Leather faces before", around.len() as f64, "");
    stage.note("Leather faces after", strips.len() as f64, "");

    stage.step(
        "Lens, dial and button",
        "Simple parts in front of their places. They show where the new faces are needed.",
    );
    fittings(stage, mount / 2.0, values.number("apart")?)
}

fn rough(shapes: &mut Shapes) -> Result<Body> {
    let mut slab = |low: f64, high: f64, inset: f64| {
        let corner = HALF - at(inset, inset);
        let outline = rounded_rectangle(-corner, corner, 13.0 - inset)?;
        raise(shapes, &level(low), &[outline], high - low)
    };
    let slabs = [slab(0.0, LEATHER.0, 0.0)?, slab(LEATHER.0, LEATHER.1, SUNK)?, slab(LEATHER.1, TOP, 0.0)?];
    let hump =
        polygon(&[at(-24.0, 60.0), at(24.0, 60.0), at(24.0, 71.0), at(14.0, 84.0), at(-14.0, 84.0), at(-24.0, 71.0)])?;
    let front = Frame { origin: Vec3::Y * 13.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let hump = raise(shapes, &front, &[hump], 26.0)?;
    join(shapes, &[&slabs[0], &slabs[1], &slabs[2], &hump])
}

fn finish(shapes: &mut Shapes, rough: &Body, mount: f64, grooves: u32) -> Result<Body> {
    let front = -HALF.y + SUNK;
    let mut tools = vec![
        rod(shapes, Vec3::new(0.0, -30.0, LENS), Vec3::new(0.0, -5.0, LENS), mount / 2.0)?,
        // The screen on the back.
        block(
            shapes,
            Vec3::new(-SCREEN.0 / 2.0, HALF.y - 3.0, LENS - SCREEN.1 / 2.0),
            Vec3::new(SCREEN.0 / 2.0, 30.0, LENS + SCREEN.1 / 2.0),
        )?,
        // The window of the viewfinder, the shoe for a flash light, the holes for the button and the dial.
        block(shapes, Vec3::new(-9.0, -20.0, 72.0), Vec3::new(9.0, -9.0, 80.0))?,
        block(shapes, Vec3::new(-8.0, -9.0, 82.0), Vec3::new(8.0, 20.0, 90.0))?,
        rod(shapes, Vec3::new(-44.0, 0.0, 64.0), Vec3::new(-44.0, 0.0, 80.0), 6.0)?,
        rod(shapes, Vec3::new(43.0, 0.0, 66.0), Vec3::new(43.0, 0.0, 80.0), 10.0)?,
    ];
    for groove in 0..grooves {
        let x = -46.0 + 4.0 * f64::from(groove);
        let (low, high) = (Vec3::new(x, -30.0, LEATHER.0), Vec3::new(x + GROOVE.0, front + GROOVE.1, LEATHER.1));
        tools.push(block(shapes, low, high)?);
    }
    let body = cut(shapes, rough, &tools.iter().collect::<Vec<_>>())?;
    let own = topology(shapes, &body)?;
    let rim = |edge: &echoes_kernel::Edge| {
        [edge.curve.start_point(), edge.curve.end_point()]
            .iter()
            .all(|p| (p.z - TOP).abs() < 1e-6 && (p.x.abs() > HALF.x - 0.1 || p.y.abs() > HALF.y - 0.1))
    };
    let edges = (0..).zip(&own.edges).filter(|(_, edge)| rim(edge)).map(|(number, _)| number).collect();
    fillet(shapes, &body, &own, &[Rounding { edges, radius: Radius::Constant(3.0), smooth: false }], true)
}

/// The faces of a body that lie on one of these surfaces.
fn on(own: &Topology, surfaces: &[u32]) -> Vec<u32> {
    (0..).zip(&own.faces).filter(|(_, face)| surfaces.contains(&face.surface)).map(|(number, _)| number).collect()
}

/// Shows a body in its paint: the leather, the other surfaces that were there at first, and the new ones.
fn show(
    stage: &mut Stage,
    name: &str,
    body: &Body,
    own: &Topology,
    by: f64,
    leather: Look,
    (on_leather, painted): (&[u32], &[u32]),
) -> Result<()> {
    let strips = on(own, on_leather);
    let known = on(own, painted);
    let metal: Vec<u32> = known.iter().copied().filter(|face| !strips.contains(face)).collect();
    let new: Vec<u32> = (0..own.faces.len() as u32).filter(|face| !known.contains(face)).collect();
    for (what, look, faces) in
        [("leather", leather, strips), ("metal", Look::Aluminium, metal), ("new", Look::Brass, new)]
    {
        if !faces.is_empty() {
            let sheet = aside(&mut stage.shapes, &only(body, own, &faces)?, Vec3::X * by)?;
            stage.show(format!("{name}: {what}"), look, sheet)?;
        }
    }
    Ok(())
}

fn fittings(stage: &mut Stage, mount: f64, apart: f64) -> Result<()> {
    let shapes = &mut stage.shapes;
    let axis = |y: f64| Vec3::new(0.0, y, LENS);
    let sleeve = rod(shapes, axis(-9.0), axis(-22.0), mount - 0.5)?;
    let barrel = rod(shapes, axis(-22.0), axis(-40.0), mount + 2.0)?;
    let nose = cone(
        shapes,
        End { centre: axis(-40.0), radius: mount - 1.0 },
        End { centre: axis(-48.0), radius: mount - 3.0 },
    )?;
    let lens = join(shapes, &[&sleeve, &barrel, &nose])?;
    let funnel = cone(
        shapes,
        End { centre: axis(-49.0), radius: mount - 4.0 },
        End { centre: axis(-36.0), radius: mount - 10.0 },
    )?;
    let lens = cut(shapes, &lens, &[&funnel])?;
    let glass = rod(shapes, axis(-36.5), axis(-38.0), mount - 10.2)?;
    let button = rod(shapes, Vec3::new(-44.0, 0.0, 66.0), Vec3::new(-44.0, 0.0, 74.0), 5.6)?;
    let dial = rod(shapes, Vec3::new(43.0, 0.0, 66.2), Vec3::new(43.0, 0.0, 77.0), 9.6)?;
    let up = Vec3::Z * apart * 0.7;
    let parts = [
        ("Lens", Look::Black, lens, -Vec3::Y * apart),
        ("Glass", Look::Blue, glass, -Vec3::Y * apart),
        ("Button", Look::Red, button, up),
        ("Dial", Look::Steel, dial, up),
    ];
    for (name, look, part, way) in parts {
        let part = aside(&mut stage.shapes, &part, way + Vec3::X * 78.0)?;
        stage.show(name, look, part)?;
    }
    Ok(())
}

fn aside(shapes: &mut Shapes, body: &Body, by: Vec3) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })
}
