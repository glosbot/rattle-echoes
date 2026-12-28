// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A heating coil is one long tube bent to and fro: the pipe operation along a path with many bends.

use super::{VARIANT, bent, length, plain, section_area};
use crate::draw::{block, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Result, Shapes, Vec3,
    curve::Segment,
    cut, join, measure,
    solid::{Pipe, PipeSection, pipe},
};

pub(super) const EXAMPLE: Example = Example {
    key: "tank",
    name: "Water tank with a heating coil",
    about: "A heating tank on a stand, its front cut away. A heating bar dives to the floor of the tank, runs to and fro and \
            comes up again; hollow tubes through the wall feed it. The stand is welded from square tubes with mitred \
            corners.",
    look_at: "Follow the copper coil from one end to the other; the bore of the connections shows outside. Change the \
              number of runs and the bends, or lay only a part of the coil to see how it grows along its path.",
    variants: &[VARIANT],
    settings: &[
        Setting::count("runs", "Runs of the coil to and fro", 4, 3, 5),
        Setting::length("diameter", "Diameter of the tube", 24.0, 18.0, 26.0),
        Setting::factor("bend", "Bends, as a share of half the spacing", 0.9, 0.5, 1.0),
        Setting::factor("part", "Share of the coil that is laid", 1.0, 0.25, 1.0),
    ],
    build,
};

/// Inside of the tank, its wall, and the height of its floor above the ground.
const LONG: f64 = 700.0;
const WIDE: f64 = 420.0;
const HIGH: f64 = 300.0;
const WALL: f64 = 8.0;
const FLOOR: f64 = 220.0;
/// Heights above the floor of the tank of the coil and of the place where the tube leaves.
const LOW: f64 = 45.0;
const OUT: f64 = 210.0;

/// The way of the tube: in at the back on the left, down, to and fro towards the front, up and out again.
fn way(runs: u32, bend: f64) -> Result<Vec<Segment>> {
    let (near, far) = (90.0, LONG - 90.0);
    let step = 300.0 / f64::from(runs - 1);
    let row = |i: u32| 360.0 - step * f64::from(i);
    let at = |x: f64, i: u32, z: f64| Vec3::new(x, row(i), FLOOR + z);
    let mut points = vec![at(-130.0, 0, OUT), at(near, 0, OUT), at(near, 0, LOW)];
    let mut x = near;
    for i in 0..runs {
        x = if i % 2 == 0 { far } else { near };
        points.push(at(x, i, LOW));
        if i + 1 < runs {
            points.push(at(x, i + 1, LOW));
        }
    }
    let beyond = if x == far { LONG + 130.0 } else { -130.0 };
    points.push(at(x, runs - 1, OUT));
    points.push(at(beyond, runs - 1, OUT));
    bent(&points, bend * step / 2.0)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (runs, diameter) = (values.count("runs")?, values.number("diameter")?);
    let path = way(runs, values.number("bend")?)?;
    let part = values.number("part")?;

    let [first, coil @ .., last] = path.as_slice() else {
        return Err(Error::broken("a coil of too few pieces"));
    };
    stage.step(
        "Heating coil",
        format!("A round bar of {diameter} mm along one path of {} pieces, straight runs and bends.", coil.len()),
    );
    let tube = pipe(&mut stage.shapes, &Pipe { part, ..plain(coil, PipeSection::Round, diameter) })?;
    stage.note("Length of the coil laid", length(coil) * part, "mm");
    let wires = crate::draw::wires(&mut stage.shapes, &path, 3.0)?;
    stage.tool("Path of the tube", wires)?;
    stage.show("Heating coil", Look::Copper, tube)?;

    stage.step("Connections", "The two ends are hollow tube with a wall of 3 mm, so that one sees into them.");
    let area = section_area(PipeSection::Round, diameter, Some(3.0));
    for (name, end) in [("Inlet", first), ("Outlet", last)] {
        let piece = std::slice::from_ref(end);
        let stub = pipe(&mut stage.shapes, &Pipe { wall: Some(3.0), ..plain(piece, PipeSection::Round, diameter) })?;
        let volume = measure(&stage.shapes, &stub)?.volume;
        stage.proof(format!("Volume of the {}", name.to_lowercase()), volume, "mm³", area * end.length());
        stage.show(name, Look::Brass, stub)?;
    }

    tank(stage, &path, diameter)?;
    stand(stage)
}

/// Floor, back and two sides. Holes for the tube where its path crosses a side.
fn tank(stage: &mut Stage, path: &[Segment], diameter: f64) -> Result<()> {
    stage.step("Tank", "Floor, back and sides of 8 mm. The front is a low lip, so that one looks into the tank.");
    let shapes = &mut stage.shapes;
    let z = FLOOR;
    let floor = block(shapes, Vec3::new(-WALL, -WALL, z - WALL), Vec3::new(LONG + WALL, WIDE + WALL, z))?;
    let back = block(shapes, Vec3::new(-WALL, WIDE, z), Vec3::new(LONG + WALL, WIDE + WALL, z + HIGH))?;
    let lip = block(shapes, Vec3::new(-WALL, -WALL, z), Vec3::new(LONG + WALL, 0.0, z + 22.0))?;
    let left = block(shapes, Vec3::new(-WALL, 0.0, z), Vec3::new(0.0, WIDE, z + HIGH))?;
    let right = block(shapes, Vec3::new(LONG, 0.0, z), Vec3::new(LONG + WALL, WIDE, z + HIGH))?;
    let shell = join(shapes, &[&floor, &back, &lip])?;
    stage.show("Tank", Look::Steel, shell)?;

    // A hole in a side where the first or the last straight piece goes through it
    let ends = [path[0].start_point(), path[path.len() - 1].end_point()];
    let mut holes = Vec::new();
    for end in ends {
        let from = Vec3::new(if end.x < 0.0 { -WALL - 5.0 } else { LONG - 5.0 }, end.y, end.z);
        holes.push(rod(&mut stage.shapes, from, from + Vec3::X * (WALL + 10.0), diameter / 2.0 + 1.0)?);
    }
    for (name, side, x, look) in [("Left side", left, 0.0, Look::Steel), ("Right side", right, LONG, Look::Clear)] {
        let here: Vec<&Body> =
            holes.iter().zip(ends).filter(|(_, end)| (end.x - x).abs() < 200.0).map(|(hole, _)| hole).collect();
        let side = if here.is_empty() { side } else { cut(&stage.shapes, &side, &here)? };
        stage.show(name, look, side)?;
    }
    Ok(())
}

/// A frame of square tube around the floor and four legs.
fn stand(stage: &mut Stage) -> Result<()> {
    stage.step(
        "Stand",
        "A frame of square tube 30 mm, its four corners cut to the mitre, and four legs of the same tube.",
    );
    let z = FLOOR - WALL - 15.0;
    let (low, high) = (Vec3::new(15.0, 15.0, z), Vec3::new(LONG - 15.0, WIDE - 15.0, z));
    let ring = [
        Vec3::new((low.x + high.x) / 2.0, low.y, z),
        Vec3::new(high.x, low.y, z),
        Vec3::new(high.x, high.y, z),
        Vec3::new(low.x, high.y, z),
        Vec3::new(low.x, low.y, z),
        Vec3::new((low.x + high.x) / 2.0, low.y, z),
    ];
    let ring = bent(&ring, 0.0)?;
    let frame = Pipe { wall: Some(2.5), ..plain(&ring, PipeSection::Square, 30.0) };
    let frame = pipe(&mut stage.shapes, &frame)?;
    let volume = measure(&stage.shapes, &frame)?.volume;
    let area = section_area(PipeSection::Square, 30.0, Some(2.5));
    stage.proof("Volume of the frame of the stand", volume, "mm³", area * length(&ring));
    stage.show("Frame of the stand", Look::Black, frame)?;
    let mut legs = Vec::new();
    for x in [low.x, high.x] {
        for y in [low.y, high.y] {
            let path = bent(&[Vec3::new(x, y, z - 15.0), Vec3::new(x, y, 0.0)], 0.0)?;
            legs.push(leg(&mut stage.shapes, &path)?);
        }
    }
    let legs = together(&legs)?;
    stage.show("Legs", Look::Black, legs)
}

fn leg(shapes: &mut Shapes, path: &[Segment]) -> Result<Body> {
    pipe(shapes, &Pipe { wall: Some(2.5), ..plain(path, PipeSection::Square, 30.0) })
}
