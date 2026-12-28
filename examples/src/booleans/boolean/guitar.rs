// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A small guitar: a body with a curved outline and an arched front and back, a neck, frets and pegs.

use crate::draw::{at, block, border, circle, level, line, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec3,
    curve::{Curve, Segment, Spline},
    cut, cut_each, intersect, join, measure,
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "guitar",
    name: "Small guitar",
    about: "The body of a guitar is the common part of two things: a block with the waisted outline and a lying \
            cylinder that gives it an arched front. The sound holes are cut out of it, the neck and the head are joined \
            to it, and frets and pegs are added all at once.",
    look_at: "Switch on the body with the flat front and the cylinder: what both have in common is the arched body. A \
              smaller radius of the arch bends the front more, so look at it from the side. Change the sound holes too.",
    variants: &[
        "intersect, spline faces",
        "cut, spline faces",
        "join, spline faces",
        "intersect, two or many bodies",
        "cut, flat faces",
        "cut, several bodies at once",
    ],
    settings: &[
        Setting::length("arch", "Radius of the arched front", 180.0, 130.0, 300.0),
        Setting::length("waist", "Half width at the waist", 34.0, 28.0, 40.0),
        Setting::choice("holes", "Sound holes", &["two curved slits", "one round hole"]),
        Setting::count("frets", "Frets", 12, 6, 14),
    ],
    build,
};

/// The height of the body at its middle line and the start of the neck along x.
const DEEP: f64 = 30.0;
const NECK: f64 = 88.0;
/// Where the neck ends and the head begins.
const HEAD: f64 = 222.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (arch, waist) = (values.number("arch")?, values.number("waist")?);

    stage.step("Outline", format!("A curve through 14 points, waisted to {waist} mm half width, {DEEP} mm high."));
    // Half of the outline from the tail to the neck, then the same mirrored back.
    let half = [(-92.0, 0.0), (-88.0, 30.0), (-68.0, 56.0), (-38.0, 60.0), (-8.0, waist + 2.0), (14.0, waist)];
    let more = [(40.0, 46.0), (70.0, 47.0), (90.0, 33.0), (97.0, 0.0)];
    let mut points: Vec<Vec3> = half.iter().chain(&more).map(|(x, y)| at(*x, -*y)).collect();
    let back: Vec<Vec3> = points.iter().skip(1).rev().skip(1).map(|p| at(p.x, -p.y)).collect();
    points.extend(back);
    let outline = spline(&points)?;
    let arched_volume = under_arch(&outline, arch);
    let slab = raise(&mut stage.shapes, &level(0.0), &[border([outline])], DEEP + 4.0)?;
    stage.tool("Body with a flat front", slab.clone())?;

    stage.step("Arched front", format!("Only what also lies in a cylinder of {arch} mm radius stays."));
    let axis = Vec3::Z * (DEEP - arch);
    let roll = rod(&mut stage.shapes, axis - Vec3::X * 120.0, axis + Vec3::X * 120.0, arch)?;
    let arched = intersect(&stage.shapes, &slab, &roll)?;
    stage.tool("Cylinder of the arch", roll)?;
    stage.proof("Volume of the arched body", measure(&stage.shapes, &arched)?.volume, "mm³", arched_volume);

    stage.step("Sound holes", "Cut down into the front of the body, with a floor of 8 mm left.");
    let holes = match values.choice("holes")? {
        "one round hole" => vec![raise(&mut stage.shapes, &level(8.0), &[circle(at(30.0, 0.0), 17.0)], DEEP)?],
        _ => {
            let mut all = Vec::new();
            for side in [-1.0, 1.0] {
                let slit = [
                    (-26.0, 27.0),
                    (-10.0, 20.0),
                    (8.0, 22.0),
                    (30.0, 19.0),
                    (40.0, 24.0),
                    (28.0, 27.0),
                    (8.0, 29.0),
                    (-12.0, 28.0),
                ];
                let mut points: Vec<Vec3> = slit.iter().map(|(x, y)| at(*x, side * y)).collect();
                if side < 0.0 {
                    points.reverse();
                }
                all.push(raise(&mut stage.shapes, &level(8.0), &[border([spline(&points)?])], DEEP)?);
            }
            all
        }
    };
    let holed = cut(&stage.shapes, &arched, &holes.iter().collect::<Vec<_>>())?;
    // The cut takes away what the tools have in common with the body.
    let mut lost = 0.0;
    for hole in &holes {
        let inside = intersect(&stage.shapes, &arched, hole)?;
        lost += measure(&stage.shapes, &inside)?.volume;
    }
    let whole = measure(&stage.shapes, &arched)?.volume;
    stage.proof("Volume after the holes", measure(&stage.shapes, &holed)?.volume, "mm³", whole - lost);

    stage.step("Neck and head", "The neck and the head are joined to the body.");
    let neck = block(&mut stage.shapes, Vec3::new(NECK - 8.0, -11.0, DEEP - 16.0), Vec3::new(HEAD, 11.0, DEEP + 1.0))?;
    let head = [
        at(HEAD, -11.0),
        at(HEAD + 18.0, -19.0),
        at(HEAD + 52.0, -17.0),
        at(HEAD + 52.0, 17.0),
        at(HEAD + 18.0, 19.0),
        at(HEAD, 11.0),
    ];
    let head = raise(&mut stage.shapes, &level(DEEP - 9.0), &[crate::draw::polygon(&head)?], 10.0)?;
    let body = join(&stage.shapes, &[&holed, &neck, &head])?;
    stage.show("Body and neck", Look::Wood, body.clone())?;

    stage.step("Frets, bridge and pegs", "Many small bodies are added in one step: frets, the bridge and six pegs.");
    let board = block(&mut stage.shapes, Vec3::new(62.0, -10.0, DEEP + 1.0), Vec3::new(HEAD, 10.0, DEEP + 4.0))?;
    let frets = values.count("frets")?;
    // The nut at the head carries the strings.
    let nut =
        block(&mut stage.shapes, Vec3::new(HEAD - 1.0, -10.0, DEEP + 1.0), Vec3::new(HEAD + 4.0, 10.0, DEEP + 5.6))?;
    let mut dark = vec![board, nut];
    for number in 1..=frets {
        // Frets come closer together towards the body, each gap the twelfth root of two smaller.
        let x = HEAD - 260.0 * (1.0 - 2f64.powf(-f64::from(number) / 12.0)) - 1.0;
        let from = Vec3::new(x, -10.0, DEEP + 4.0);
        dark.push(rod(&mut stage.shapes, from, from + Vec3::Y * 20.0, 0.9)?);
    }
    let dark = join(&stage.shapes, &dark.iter().collect::<Vec<_>>())?;
    stage.show("Fingerboard with frets", Look::Black, dark)?;
    let bridge = block(&mut stage.shapes, Vec3::new(-42.0, -22.0, DEEP - 4.0), Vec3::new(-32.0, 22.0, DEEP + 6.5))?;
    // Cut with the body itself, so that the bridge sits on the arch.
    let bridge = cut(&stage.shapes, &bridge, &[&body])?;
    stage.show("Bridge", Look::Black, bridge)?;
    let mut pegs = Vec::new();
    for x in [HEAD + 14.0, HEAD + 28.0, HEAD + 42.0] {
        for side in [-1.0, 1.0] {
            let foot = Vec3::new(x, side * 11.0, DEEP - 4.0);
            let post = rod(&mut stage.shapes, foot, foot + Vec3::Z * 11.0, 2.5)?;
            let arm = rod(&mut stage.shapes, foot, foot + Vec3::Y * (side * 16.0), 2.0)?;
            let knob = block(
                &mut stage.shapes,
                Vec3::new(x - 5.0, side * 26.0 - 3.0, DEEP - 7.0),
                Vec3::new(x + 5.0, side * 26.0 + 3.0, DEEP - 1.0),
            )?;
            pegs.push(join(&stage.shapes, &[&post, &arm, &knob])?);
        }
    }
    // One body is cut out of all six pegs, so that none of them reaches into the head.
    let pegs = cut_each(&stage.shapes, &pegs.iter().collect::<Vec<_>>(), &[&body])?;
    stage.show("Pegs", Look::Steel, together(&pegs)?)?;
    let mut strings = Vec::new();
    for string in 0..6 {
        let y = -7.0 + 2.8 * f64::from(string);
        let from = Vec3::new(-37.0, y * 2.0, DEEP + 7.0);
        strings.push(line(from, Vec3::new(HEAD + 3.0, y, DEEP + 6.0))?);
    }
    let strings = wires(&mut stage.shapes, &strings, 0.9)?;
    stage.show("Strings", Look::Aluminium, strings)
}

/// The volume between z = 0 and the arch over what the outline encloses, without the kernel's help: by Green's theorem
/// it is an integral along the outline of the antiderivative of the height across the guitar.
fn under_arch(outline: &Segment, arch: f64) -> f64 {
    let across =
        |y: f64| (DEEP - arch) * y + (y * (arch * arch - y * y).sqrt() + arch * arch * (y / arch).asin()) / 2.0;
    // Three points of Gauss on many short pieces.
    let steps = 4000;
    let width = (outline.end - outline.start) / f64::from(steps);
    let mut sum = 0.0;
    for step in 0..steps {
        let middle = outline.start + (f64::from(step) + 0.5) * width;
        for (place, share) in [(-(0.6f64.sqrt()), 5.0), (0.0, 8.0), (0.6f64.sqrt(), 5.0)] {
            let [point, along, _] = outline.curve.derivatives(middle + place * width / 2.0);
            sum -= across(point.y) * along.x * share / 18.0 * width;
        }
    }
    sum
}

/// A closed smooth curve through the points, in their order.
fn spline(points: &[Vec3]) -> Result<Segment> {
    let curve = Spline::fitted(points, true, [None, None]).map_err(Error::broken)?;
    let (start, end) = curve.domain();
    Ok(Segment { curve: Curve::Spline(Arc::new(curve)), start, end })
}
