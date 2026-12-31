// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A little insect tent: its springy poles are the smoothest curves of a given length between their feet.

use super::whole;
use crate::draw::{block, border, line, polygon, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Vec3,
    curve::{CurveEnd, Fair, Segment, Spline, fairest},
    cut,
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "tent",
    name: "Insect tent for the table",
    about: "A little tent that keeps insects off the food on a table. Each pole is a thin rod of a fixed length, bent \
            between two feet: it takes the shape with the least bend, the elastica that Euler found. Two such hoops lean \
            together, a bow of even bend joins their tops, and the round frame of the opening stands in the front.",
    look_at: "Switch on the two straight rods beside the tent: the poles before they are bent. Make the poles longer or \
              move the feet apart: the hoops get higher or flatter, and each pole keeps its length.",
    variants: &["smoothest curve with given ends"],
    settings: &[
        Setting::length("pole", "Length of each pole", 520.0, 450.0, 570.0),
        Setting::length("feet", "Distance between the feet of a pole", 350.0, 325.0, 400.0),
        Setting::angle("lean", "How far the hoops lean together", 14.0, 6.0, 20.0),
    ],
    build,
};

/// Half the depth, the radius of the door and of the poles, the rise of the ridge at its ends and the cloth.
const DEPTH: f64 = 150.0;
const DOOR: f64 = 68.0;
const POLE: f64 = 2.5;
const RISE: f64 = PI / 10.0;
const CLOTH: f64 = 1.2;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (pole, feet) = (values.number("pole")?, values.number("feet")?);
    let lean = values.angle("lean")?;
    let towards = |way| CurveEnd { direction: Some(way), bend: None };
    // The elastica whose ends turn freely: its modulus follows from length and distance of the feet.
    let (modulus, big_k, big_e) = elastica(feet / pole)?;
    let steep = 2.0 * modulus.asin();

    stage.step("Pole", format!("The smoothest curve {pole:.0} mm long whose feet are {feet:.0} mm apart."));
    let (sin, cos) = steep.sin_cos();
    let ways = [Vec3::new(cos, sin, 0.0), Vec3::new(cos, -sin, 0.0)];
    let foot = Vec3::new(feet / 2.0, 0.0, 0.0);
    let (hoop, energy) = fairest([-foot, foot], ways.map(towards), Fair::LeastBend, Some(pole))?;

    stage.step("Two hoops", "The same curve stands twice, each in a plane that leans towards the other one.");
    let (up_sin, up_cos) = lean.sin_cos();
    let planes = [-1.0, 1.0].map(|side| {
        let up = Vec3::new(0.0, -side * up_sin, up_cos);
        Frame { origin: Vec3::new(0.0, side * DEPTH, 0.0), x: Vec3::X, y: up, z: Vec3::X.cross(up) }
    });
    // Far fewer knots, and nowhere farther than half a thousandth of a millimetre from the exact curve.
    let light = hoop.without_knots(0.0005)?;
    let poles = wires(&mut stage.shapes, &planes.map(|plane| stood(&light, &plane)), 2.0 * POLE)?;
    stage.show("Hoop poles", Look::Aluminium, poles)?;

    stage.step("Ridge", "A bow from top to top that changes its bend as little as it can: here that is a circle.");
    let top = hoop.point(hoop.domain().1 / 2.0).y;
    let tops = planes.map(|plane| plane.origin + plane.y * top + Vec3::Z * (2.0 * POLE - 1.0));
    let chord = (tops[1] - tops[0]).length();
    let (sin, cos) = RISE.sin_cos();
    let ways = [Vec3::new(0.0, cos, sin), Vec3::new(0.0, cos, -sin)];
    let (ridge, change) = fairest(tops, ways.map(towards), Fair::LeastChange, None)?;
    let ridge = whole(ridge);
    let bow = wires(&mut stage.shapes, [&ridge], 3.6)?;
    stage.show("Ridge pole", Look::Steel, bow)?;

    stage.step("Door frame", "Upright at both feet, again changing its bend as little as it can: half a circle.");
    let at = Vec3::new(DOOR, 0.0, 0.0);
    let (door, _) = fairest([-at, at], [Vec3::Y, -Vec3::Y].map(towards), Fair::LeastChange, None)?;
    let frame = stood(&door, &planes[0]);
    let framed = wires(&mut stage.shapes, [&frame], 2.0 * POLE)?;
    stage.show("Door frame", Look::Yellow, framed)?;

    stage.step(
        "Cloth",
        "A roof along the hoops, cut off in the planes in which they lean, and a flat wall at each end.",
    );
    let roof = roof(stage, &light, lean)?;
    stage.show("Roof", Look::Green, roof)?;
    let flat = whole(light).reversed();
    // The front wall runs along the ground to the door, around it, on to the other foot and back over the hoop.
    let front = border([line(-foot, -at)?, whole(door), line(at, foot)?, flat.clone()]);
    let back = border([line(-foot, foot)?, flat]);
    for (name, outline, plane) in [("Front wall", front, planes[0]), ("Back wall", back, planes[1])] {
        let wall = raise(&mut stage.shapes, &plane, &[outline], CLOTH)?;
        stage.show(name, Look::Blue, wall)?;
    }

    stage.step("Ground", "A ground sheet, and a peg at every foot.");
    let corner = Vec3::new(feet / 2.0, DEPTH, 0.0);
    let floor = block(&mut stage.shapes, -corner - Vec3::Z * 3.0, corner - Vec3::Z * 1.5)?;
    stage.show("Ground sheet", Look::Grey, floor)?;
    let (mut pegs, mut straight) = (Vec::new(), Vec::new());
    for x in [-1.0, 1.0] {
        for y in [-DEPTH, DEPTH] {
            let at = Vec3::new(x * (feet / 2.0 + 4.0), y, 0.0);
            pegs.push(rod(&mut stage.shapes, at - Vec3::Z * 8.0, at + Vec3::Z * 7.0, 2.5)?);
        }
        let beside = Vec3::new(x * (feet / 2.0 + 65.0), pole / 2.0, 0.0);
        straight.push(rod(&mut stage.shapes, beside - Vec3::Y * pole, beside, POLE)?);
    }
    stage.show("Pegs", Look::Red, together(&pegs)?)?;
    stage.before("Poles before they are bent", together(&straight)?)?;

    let formula = 16.0 * big_k * (big_e - (1.0 - modulus * modulus) * big_k) / pole;
    stage.proof("Length of a pole", whole(hoop.clone()).length(), "mm", pole);
    stage.proof("Bending energy, the bend squared added up along the pole, 1/mm", energy, "", formula);
    let [_, one, two] = hoop.derivatives(0.0);
    let bend = one.cross(two).length() / one.length().powi(3);
    stage.proof("Bend at a foot that turns freely, per metre", bend * 1000.0, "", 0.0);
    stage.note("Height of a hoop, in its plane", top, "mm");
    stage.note("Angle of a pole at its foot", steep.to_degrees(), "deg");
    stage.proof("Length of the ridge", ridge.length(), "mm", chord * RISE / RISE.sin());
    stage.proof("Change of bend of the ridge", change, "", 0.0);
    stage.proof("Length of the door frame", frame.length(), "mm", PI * DOOR);
    Ok(())
}

/// A curve of the plane of a sketch, stood into a plane in space.
fn stood(curve: &Spline, plane: &Frame) -> Segment {
    let mut curve = curve.clone();
    curve.points.iter_mut().for_each(|p| *p = plane.origin + plane.x * p.x + plane.y * p.y);
    whole(curve)
}

/// The cloth of the roof: the band between the hoop and a hoop a little larger, pushed along the tent, and cut off
/// where the planes of the two hoops are. Straight lines join the same place of both hoops.
fn roof(stage: &mut Stage, hoop: &Spline, lean: f64) -> Result<Body> {
    let (up_sin, up_cos) = lean.sin_cos();
    // The section stands upright, as high as the leaning hoops. The outer curve is so much wider and higher that the
    // cloth is about as thick everywhere.
    let section = |wider: f64, higher: f64| {
        let mut curve = hoop.clone();
        curve.points.iter_mut().for_each(|p| *p = Vec3::new(p.x * wider, p.y * higher * up_cos, 0.0));
        whole(curve)
    };
    let inner = section(1.0, 1.0);
    let top = hoop.point(hoop.domain().1 / 2.0).y;
    let outer = section(1.0 + CLOTH / (inner.end_point().x * 0.93), 1.0 + CLOTH / top);
    let outline = border([
        line(outer.start_point(), inner.start_point())?,
        inner.clone(),
        line(inner.end_point(), outer.end_point())?,
        outer.reversed(),
    ]);
    let across = Frame { origin: Vec3::Y * DEPTH, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let mut roof = raise(&mut stage.shapes, &across, &[outline], 2.0 * DEPTH)?;
    let along = Frame { origin: Vec3::X * -1500.0, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    for side in [-1.0, 1.0] {
        let at = |z: f64| Vec3::new(side * (DEPTH - z * up_sin / up_cos), z, 0.0);
        let beyond = |z: f64| Vec3::new(side * (DEPTH + 500.0), z, 0.0);
        let mut corners = [at(-50.0), beyond(-50.0), beyond(1200.0), at(1200.0)];
        if side < 0.0 {
            corners.reverse();
        }
        let knife = raise(&mut stage.shapes, &along, &[polygon(&corners)?], 3000.0)?;
        roof = cut(&stage.shapes, &roof, &[&knife])?;
    }
    Ok(roof)
}

/// The modulus k of the elastica with free ends whose feet are `share` of its length apart, and the complete elliptic
/// integrals K and E of it, from share = 2 E / K - 1.
fn elastica(share: f64) -> Result<(f64, f64, f64)> {
    // K and E by the arithmetic-geometric mean.
    let integrals = |k: f64| {
        let (mut a, mut b) = (1.0_f64, (1.0 - k * k).sqrt());
        let (mut sum, mut weight) = (k * k / 2.0, 0.5);
        for _ in 0..8 {
            let c = (a - b) / 2.0;
            (a, b) = ((a + b) / 2.0, (a * b).sqrt());
            weight *= 2.0;
            sum += weight * c * c;
        }
        (FRAC_PI_2 / a, FRAC_PI_2 / a * (1.0 - sum))
    };
    let (mut low, mut high) = (0.0_f64, 0.9);
    for _ in 0..60 {
        let k = (low + high) / 2.0;
        let (big_k, big_e) = integrals(k);
        if 2.0 * big_e / big_k - 1.0 > share {
            low = k;
        } else {
            high = k;
        }
    }
    if !(1e-3..0.89).contains(&low) {
        return Err(Error::refused("the feet are too near or too far for the length of the pole"));
    }
    let (big_k, big_e) = integrals(low);
    Ok((low, big_k, big_e))
}
