// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A gearbox housing casting: the machined faces that lie in one plane can be milled in one pass.

use super::{COLOURS, groups};
use crate::draw::{at, block, circle, level, polygon, raise, rod, round_hole, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Error, Frame, Result, Shapes, Vec3, cut, join, surface::Surface};

pub(super) const EXAMPLE: Example = Example {
    key: "milling",
    name: "Gearbox housing and its machined faces",
    about: "The lower half of a cast gearbox housing has ten faces to be machined: four feet, two pads inside and four \
            bolt bosses on the rim. Each comes with its own description of its plane, with its own starting point, some \
            facing down instead of up. Faces in one plane get one colour and one cutter. A face that is a little high or \
            tilted is a plane of its own.",
    look_at: "Faces of one colour are milled in one pass; the small cutter shows each pass. Set the extra height and the \
              tilt to 0 and the odd faces take the colour of their level. A difference above 0.000001 mm counts.",
    variants: &["two descriptions of one surface"],
    settings: &[
        Setting::length("high", "One bolt boss too high by", 3.0, 0.0, 4.0),
        Setting::angle("tilt", "One pad tilted by", 7.0, 0.0, 10.0),
    ],
    build,
};

/// The three levels of the machined faces: feet, pads inside, bolt bosses on the rim.
const LEVELS: [f64; 3] = [11.0, 27.0, 42.0];
/// Middle of each face, half its sides and its level. A half side of 0 along y is a round face with that radius.
const PADS: [(f64, f64, f64, f64, usize); 10] = [
    (-97.0, -44.0, 11.0, 0.0, 0),
    (-97.0, 44.0, 11.0, 0.0, 0),
    (-34.0, 0.0, 15.0, 11.0, 1),
    (-46.0, -41.0, 9.0, 0.0, 2),
    (-46.0, 41.0, 9.0, 0.0, 2),
    (97.0, -44.0, 11.0, 0.0, 0),
    (97.0, 44.0, 11.0, 0.0, 0),
    (46.0, -41.0, 9.0, 0.0, 2),
    (34.0, 0.0, 15.0, 11.0, 1),
    (46.0, 41.0, 9.0, 0.0, 2),
];
/// Which face is too high and which is tilted.
const HIGH: usize = 7;
const TILTED: usize = 8;
/// Thickness of the coloured layer that marks a machined face.
const CAP: f64 = 0.8;
/// Height of the rim, and the radius of the screw holes.
const RIM: f64 = 36.0;
const HOLE: f64 = 3.6;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (high, tilt) = (values.number("high")?, values.angle("tilt")?);

    stage.step("Planes of the faces", "Each face to be machined has a point on it and a direction square to it.");
    let mut surfaces = Vec::new();
    let mut tops = Vec::new();
    for (number, (x, y, a, b, which)) in PADS.into_iter().enumerate() {
        let height = LEVELS[which] + if number == HIGH { high } else { 0.0 };
        let slope = if number == TILTED { tilt } else { 0.0 };
        // The point lies somewhere on the plane, often far from the face; every second normal looks down.
        let away = Vec3::new(f64::from(number as u32) * 37.0 - 150.0, 80.0 - f64::from(number as u32) * 19.0, 0.0);
        let way = if number % 2 == 0 { 1.0 } else { -1.0 };
        let normal = Vec3::new(-slope.sin(), 0.0, slope.cos()) * way;
        let along = Vec3::new(slope.cos(), 0.0, slope.sin());
        // Over the low edge of the face the plane is at its height.
        let corner = Vec3::new(x - a, y, height);
        let origin = corner + along * (away.x * 0.3) + Vec3::Y * away.y;
        let frame = Frame::new(origin, normal, along).ok_or_else(|| Error::argument("no plane"))?;
        surfaces.push(Surface::Plane { frame });
        tops.push((x, y, a, b, height, slope));
    }

    stage.step("Same plane or not", "Faces whose planes are the same get the same number.");
    let numbers = groups(&surfaces);

    stage.step("Casting", "Floor, walls, feet, ribs, bolt bosses and bearing seats, joined into one piece of iron.");
    let casting = casting(&mut stage.shapes, &tops)?;
    stage.show("Housing", Look::Grey, casting)?;

    stage.step("Machined faces", "A thin layer on each face, in the colour of its plane.");
    for (number, (&(x, y, a, b, height, slope), group)) in tops.iter().zip(&numbers).enumerate() {
        let cap = if b == 0.0 {
            let centre = Vec3::new(x, y, 0.0);
            let ring = [circle(centre, a), round_hole(centre, HOLE)];
            raise(&mut stage.shapes, &level(height - CAP), &ring, CAP)?
        } else {
            block_with_slope(&mut stage.shapes, (x, y, a, b), [height - CAP, height], slope)?
        };
        stage.show(format!("Face {}", number + 1), COLOURS[*group], cap)?;
    }

    stage.step("One cutter for each plane", "An end mill stands over the first face of each colour.");
    let found = numbers.iter().max().map_or(0, |last| last + 1);
    for (group, look) in COLOURS.into_iter().enumerate().take(found) {
        let number = numbers.iter().position(|n| *n == group).ok_or_else(|| Error::broken("an empty group"))?;
        let (x, y, a, _, height, slope) = tops[number];
        let z = height + 2.0 * a * slope.tan() + 17.0;
        let cutter = rod(&mut stage.shapes, Vec3::new(x, y, z), Vec3::new(x, y, z + 8.0), 5.0)?;
        let shank = rod(&mut stage.shapes, Vec3::new(x, y, z + 8.1), Vec3::new(x, y, z + 20.0), 2.8)?;
        stage.show(format!("Cutter {}", group + 1), look, cutter)?;
        stage.show(format!("Shank {}", group + 1), Look::Aluminium, shank)?;
    }

    let different = 3 + usize::from(high > 0.0) + usize::from(tilt > 0.0);
    stage.proof("Different planes among the ten", found as f64, "", different as f64);
    // How far the corners of a face lie from the plane of its level.
    let off = |number: usize| {
        let (x, y, a, b, height, slope) = tops[number];
        let level = Surface::Plane { frame: Frame { origin: Vec3::Z * LEVELS[PADS[number].4], ..Frame::WORLD } };
        let corners = [(-a, -b, 0.0), (a, -b, 1.0), (a, b, 1.0), (-a, b, 0.0)];
        corners.map(|(dx, dy, up)| {
            let p = Vec3::new(x + dx, y + dy, height + up * 2.0 * a * slope.tan());
            level.nearest(p).distance.abs()
        })
    };
    stage.proof("Too high boss off the plane of its level", off(HIGH)[0], "mm", high);
    let lean = 2.0 * PADS[TILTED].2 * tilt.tan();
    stage.proof("Tilted pad's far corner off the plane of its level", off(TILTED)[1], "mm", lean);
    Ok(())
}

/// A rectangular slab from one height to another whose top and bottom may slope along x.
fn block_with_slope(
    shapes: &mut Shapes,
    (x, y, a, b): (f64, f64, f64, f64),
    [low, high]: [f64; 2],
    slope: f64,
) -> Result<Body> {
    let rise = 2.0 * a * slope.tan();
    // A pad that stands on the floor keeps its foot level.
    let foot = if low < 9.0 { [low, low] } else { [low, low + rise] };
    let side = polygon(&[at(x - a, foot[0]), at(x + a, foot[1]), at(x + a, high + rise), at(x - a, high)])?;
    let place = Frame { origin: Vec3::Y * (y + b), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    raise(shapes, &place, &[side], 2.0 * b)
}

/// The casting in one piece. The faces to be machined end `CAP` below their planes.
fn casting(shapes: &mut Shapes, tops: &[(f64, f64, f64, f64, f64, f64)]) -> Result<Body> {
    let outer = rounded_rectangle(at(-80.0, -45.0), at(80.0, 45.0), 14.0)?;
    // The sides of a hole run the other way round.
    let inner = rounded_rectangle(at(-72.0, -37.0), at(72.0, 37.0), 7.0)?;
    let inside: Vec<_> = inner.into_iter().rev().map(|(number, side)| (number, side.reversed())).collect();
    let floor = rounded_rectangle(at(-80.0, -45.0), at(80.0, 45.0), 14.0)?;
    let mut parts = vec![raise(shapes, &level(0.0), &[floor], 8.0)?];
    parts.push(raise(shapes, &level(4.0), &[outer, inside], RIM - 4.0)?);
    // Round feet, each a disc with a flat arm into the housing.
    for &(x, y, a, _, height, _) in tops.iter().filter(|top| top.4 <= LEVELS[0]) {
        let near = 72.0 * x.signum();
        let arm =
            polygon(&[at(near.min(x), y - a), at(near.max(x), y - a), at(near.max(x), y + a), at(near.min(x), y + a)])?;
        parts.push(raise(shapes, &level(0.5), &[arm], 6.0)?);
        parts.push(raise(shapes, &level(0.2), &[circle(Vec3::new(x, y, 0.0), a)], height - CAP - 0.2)?);
    }
    // Bearing collars at both ends, and ribs down the long walls.
    for side in [-1.0, 1.0] {
        parts.push(rod(shapes, Vec3::new(side * 74.0, 0.0, RIM), Vec3::new(side * 89.0, 0.0, RIM), 22.0)?);
        for x in [-20.0, 20.0] {
            // A triangle against the wall, its corners counter-clockwise on either side.
            let mut corners = [at(side * 43.0, 6.0), at(side * 56.0, 6.0), at(side * 43.0, RIM - 4.0)];
            if side < 0.0 {
                corners.reverse();
            }
            let place = Frame { origin: Vec3::X * (x - 2.5), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
            parts.push(raise(shapes, &place, &[polygon(&corners)?], 5.0)?);
        }
    }
    for (number, &(x, y, a, b, height, slope)) in tops.iter().enumerate() {
        if b > 0.0 {
            parts.push(block_with_slope(shapes, (x, y, a, b), [6.0, height - CAP], slope)?);
        } else if PADS[number].4 == 2 {
            parts.push(raise(shapes, &level(14.0), &[circle(Vec3::new(x, y, 0.0), a)], height - CAP - 14.0)?);
        }
    }
    let rest: Vec<&Body> = parts.iter().collect();
    let solid = join(shapes, &rest)?;
    // Bearing seats, the open top above the collars, and the screw holes.
    let mut tools = Vec::new();
    for side in [-1.0, 1.0] {
        let (from, to) = (Vec3::new(side * 68.0, 0.0, RIM), Vec3::new(side * 100.0, 0.0, RIM));
        tools.push(rod(shapes, from, to, 14.0)?);
        let low = Vec3::new(side * 85.0 - 14.0, -30.0, RIM);
        tools.push(block(shapes, low, low + Vec3::new(28.0, 60.0, 30.0))?);
    }
    for &(x, y, _, b, height, _) in tops {
        if b == 0.0 {
            let low = if height < LEVELS[1] { -1.0 } else { height - 16.0 };
            tools.push(rod(shapes, Vec3::new(x, y, low), Vec3::new(x, y, height + 2.0), HOLE)?);
        }
    }
    let tools: Vec<&Body> = tools.iter().collect();
    cut(shapes, &solid, &tools)
}
