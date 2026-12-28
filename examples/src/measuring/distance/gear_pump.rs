// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A gear pump without its lid: how near do the teeth come to the wall, and to each other?

use super::{Known, asked};
use crate::draw::{at, circle, polygon, raise, rod, round_hole, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Result, Shapes, Vec3, cut, join, measures::Quantity, solid::torus, surface::Surface,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "gear_pump",
    name: "Gear pump and the gaps in it",
    about: "Two gears turn in a housing and carry oil from below to above. The gaps have to be small, but nothing may \
            touch. The operation finds the smallest distance from each gear to the round wall, and from gear to gear. \
            Each orange ring stands around the place where the two are nearest, with a short bar across the gap.",
    look_at: "Turn the gears and see how the nearest places jump from tooth to tooth. Let the blue gear hang lower, \
              as with a worn bearing: its gap at the bottom closes.",
    variants: &["between bodies, faces, edges, points"],
    settings: &[
        Setting::length("clear", "Room between teeth and wall", 4.0, 2.5, 7.0),
        Setting::angle("turned", "Gears turned by", 10.0, 0.0, 36.0),
        Setting::length("worn", "Blue gear hangs lower by", 1.5, 0.0, 2.0),
    ],
    build,
};

/// The size of a tooth, the number of teeth, and by how much each tooth is thinner than half of the way to the next one.
const MODULE: f64 = 8.0;
const TEETH: u32 = 10;
const PLAY: f64 = 3.0;
/// Half the distance of the two axes.
const HALF: f64 = MODULE * TEETH as f64 / 2.0;
const HEAD: f64 = HALF + MODULE;
/// How far the gears reach to the front.
const FRONT: f64 = 32.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (clear, worn) = (values.number("clear")?, values.number("worn")?);
    stage.step("Pump", "Two gears with ten teeth each in a housing with two round rooms. The lid is taken off.");
    let wall = HEAD + clear;
    let housing = housing(&mut stage.shapes, wall)?;
    let turned = values.angle("turned")?;
    let middles = [at(-HALF, -worn), at(HALF, 0.0)];
    // The teeth of one gear stand in the gaps of the other one
    let outlines = [outline(middles[0], turned), outline(middles[1], PI + PI / f64::from(TEETH) - turned)];
    let mut gears = Vec::new();
    for (corners, middle) in outlines.iter().zip(middles) {
        let borders = [polygon(corners)?, round_hole(middle, 10.0)];
        gears.push(raise(&mut stage.shapes, &front(2.0)?, &borders, FRONT - 2.0)?);
    }

    stage.step("Ask for the distances", "Each gear is asked for its distance to the round walls, then the two gears.");
    let mut gaps = Vec::new();
    let known = Known::new(&stage.shapes, &housing)?;
    let both = [Known::new(&stage.shapes, &gears[0])?, Known::new(&stage.shapes, &gears[1])?];
    for (number, gear) in both.iter().enumerate() {
        let mut best = (f64::MAX, [Vec3::ZERO; 2]);
        for (face, own) in known.topology.faces.iter().enumerate() {
            let is_wall = matches!(stage.shapes.surfaces[own.surface as usize], Surface::Cylinder { radius, .. }
                if (radius - wall).abs() < 1e-9);
            if is_wall {
                let gear = gear.whole(&stage.shapes);
                let found = asked(&gear, &known.face(&stage.shapes, face), Quantity::Distance)?;
                best = if found.0 < best.0 { found } else { best };
            }
        }
        gaps.push(best);
        // By hand: the corner that lies farthest from the middle of the room comes nearest to its wall
        let room = at(middles[number].x, 0.0);
        let farthest = outlines[number].iter().map(|corner| (*corner - room).length()).fold(0.0, f64::max);
        let name = ["Blue gear to the wall", "Brass gear to the wall"][number];
        stage.proof(name, best.0, "mm", (wall - farthest).max(0.0));
    }
    let found = asked(&both[0].whole(&stage.shapes), &both[1].whole(&stage.shapes), Quantity::Distance)?;
    stage.proof("Gear to gear", found.0, "mm", nearest([&outlines[0], &outlines[1]]));
    gaps.push(found);

    stage.step("Show them", "A ring around each gap, in front of the gears, and a bar from one place to the other.");
    let mut marks = Vec::new();
    for (_, [one, two]) in &gaps {
        let ahead = |p: Vec3, y: f64| Vec3::new(p.x, y, p.z);
        let middle = ahead((*one + *two) / 2.0, -FRONT - 4.0);
        marks.push(torus(&mut stage.shapes, &Axis { origin: middle, direction: Vec3::Y }, 8.0, 1.2)?);
        if (*one - *two).length() > 0.1 {
            marks.push(rod(&mut stage.shapes, ahead(*one, -FRONT - 4.0), ahead(*two, -FRONT - 4.0), 0.9)?);
        }
    }
    stage.mark("Smallest distances", together(&marks)?)?;
    stage.show("Housing", Look::Aluminium, housing.clone())?;
    let [blue, brass] = [gears[0].clone(), gears[1].clone()];
    stage.show("Hanging gear", Look::Blue, blue)?;
    stage.show("Other gear", Look::Brass, brass)?;
    for (name, middle) in ["Shaft of the hanging gear", "Shaft of the other gear"].into_iter().zip(middles) {
        let place = Vec3::new(middle.x, 0.0, middle.y);
        let shaft = rod(&mut stage.shapes, place - Vec3::Y * 1.0, place - Vec3::Y * (FRONT + 8.0), 9.8)?;
        stage.show(name, Look::Black, shaft)?;
    }
    Ok(())
}

/// A plane that looks to the front, so far ahead of the back wall. Its y points up.
fn front(ahead: f64) -> Result<Frame> {
    Frame::new(-Vec3::Y * ahead, -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("no plane"))
}

fn housing(shapes: &mut Shapes, wall: f64) -> Result<Body> {
    let far = at(HALF + wall + 12.0, wall + 12.0);
    let block = raise(shapes, &front(-10.0)?, &[rounded_rectangle(-far, far, 34.0)?], FRONT + 12.0)?;
    let foot = rounded_rectangle(at(-far.x, -far.y - 10.0), at(far.x, 16.0 - far.y), 4.0)?;
    let foot = raise(shapes, &front(-10.0)?, &[foot], FRONT + 12.0)?;
    let middle = -Vec3::Y * 17.0;
    let up = |z: f64| middle + Vec3::Z * z;
    let above = rod(shapes, up(far.y - 4.0), up(far.y + 22.0), 15.0)?;
    let collar = rod(shapes, up(far.y + 16.0), up(far.y + 23.0), 21.0)?;
    let whole = join(shapes, &[&block, &foot, &above, &collar])?;
    let mut tools = vec![rod(shapes, up(-far.y - 20.0), up(far.y + 30.0), 9.0)?];
    for x in [-HALF, HALF] {
        tools.push(raise(shapes, &front(0.0)?, &[circle(at(x, 0.0), wall)], FRONT + 5.0)?);
    }
    // Holes for the screws of the lid
    for (x, y) in [(-1.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (1.0, -1.0)] {
        let place = at(x * (far.x - 13.0), y * (far.y - 13.0));
        tools.push(raise(shapes, &front(12.0)?, &[circle(place, 4.0)], FRONT)?);
    }
    cut(shapes, &whole, &tools.iter().collect::<Vec<_>>())
}

/// The corners of a gear with one tooth at this angle. The flanks are the usual involutes, drawn with short lines.
fn outline(middle: Vec3, angle: f64) -> Vec<Vec3> {
    let base = HALF * 0.94;
    let away = |radius: f64| {
        let slope = (base / radius).min(1.0).acos();
        slope.tan() - slope
    };
    let half = PI / 2.0 / f64::from(TEETH) - PLAY / 2.0 / HALF + away(HALF);
    let mut points = Vec::new();
    for tooth in 0..TEETH {
        let way = angle + TAU * f64::from(tooth) / f64::from(TEETH);
        let radii = (0..=5).map(|step| base + (HEAD - base) * f64::from(step) / 5.0);
        let flank = std::iter::once(HALF - 1.25 * MODULE).chain(radii).map(|radius| (radius, half - away(radius)));
        let rising = flank.clone().map(|(radius, side)| (radius, way - side));
        let falling = flank.map(|(radius, side)| (radius, way + side)).collect::<Vec<_>>().into_iter().rev();
        points.extend(rising.chain(falling).map(|(radius, way)| middle + at(way.cos(), way.sin()) * radius));
    }
    points
}

/// The smallest distance between two outlines by hand: from every corner of each to every side of the other.
fn nearest(outlines: [&Vec<Vec3>; 2]) -> f64 {
    let mut best = f64::MAX;
    for (one, two) in [(outlines[0], outlines[1]), (outlines[1], outlines[0])] {
        for (number, a) in two.iter().enumerate() {
            let way = two[(number + 1) % two.len()] - *a;
            for p in one {
                let part = ((*p - *a).dot(way) / way.dot(way)).clamp(0.0, 1.0);
                best = best.min((*a + way * part - *p).length());
            }
        }
    }
    best
}
