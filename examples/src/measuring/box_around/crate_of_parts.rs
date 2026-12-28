// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Pipe fittings packed into a crate: the box of every part says where the next one may stand.

use super::exact::{around, cage};
use crate::draw::{arc, at, block, circle, level, polygon, raise, rod, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3, cut, join,
    measures::Bounds,
    moved,
    solid::{End, PathCorners, Pipe, PipeSection, cone, pipe},
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "crate_of_parts",
    name: "Pipe fittings packed in a crate",
    about: "Seven pipe parts are to go into one crate. The operation measures the box around each of them, and the \
            boxes are set in two rows with a gap between them, so no part touches another. The spare pipe is cut to \
            fill the second row, and the crate is made to the size that the rows need.",
    look_at: "Each orange frame is the exact box of one part. Turn the hex nut and see its box grow, and the spare \
              pipe get shorter. Make the hand wheel large and the whole crate gets longer.",
    variants: &["along the axes, exact"],
    settings: &[
        Setting::length("gap", "Gap between the boxes", 10.0, 7.0, 20.0),
        Setting::angle("nut", "Turn of the hex nut", 15.0, 0.0, 60.0),
        Setting::length("wheel", "Radius of the hand wheel", 34.0, 24.0, 46.0),
    ],
    build,
};

/// From the middle of the hex nut to a corner.
const CORNER: f64 = 26.0;
/// The thickness of the bars of a frame.
const BAR: f64 = 2.4;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let gap = values.number("gap")?;
    let (turn, wheel) = (values.angle("nut")?, values.number("wheel")?);

    stage.step("Parts", "A flange, a tee, a hand wheel, a reducer, a bend and a hex nut.");
    let mut parts = parts(&mut stage.shapes, wheel, turn)?;
    // The sizes of their boxes, worked out by hand.
    let across = |a: f64| (0..6).map(|k| (a + TAU * f64::from(k) / 6.0).cos().abs()).fold(0.0, f64::max);
    let nut = (2.0 * CORNER * across(turn), 2.0 * CORNER * across(turn - FRAC_PI_2));
    let wide = 2.0 * (wheel + 5.0);
    let mut by_hand = vec![(80.0, 80.0), (90.0, 54.0), (wide, wide), (48.0, 48.0), (61.0, 61.0), nut];

    stage.step("Measure", "The exact box of every part. The first three make the front row.");
    let mut boxes = Vec::new();
    for (_, _, body) in &parts {
        boxes.push(around(&stage.shapes, &[body], &Frame::WORLD)?);
    }
    // What the second row leaves of the length of the first is filled by the spare pipe.
    let row = |boxes: &[Bounds]| boxes.iter().map(|one| one.size().x + gap).sum::<f64>() - gap;
    let length = row(&boxes[..3]) - row(&boxes[3..]) - gap;
    let spare = tube(&mut stage.shapes, length)?;
    boxes.push(around(&stage.shapes, &[&spare], &Frame::WORLD)?);
    parts.push(("Spare pipe", Look::Copper, spare));
    by_hand.push((wide + 80.0 + 90.0 + 2.0 * gap - 48.0 - 61.0 - nut.0 - 3.0 * gap, 40.0));

    stage.step("Place", "Each box at the next free place of its row, a gap after the one before.");
    let (mut x, mut y, mut deep, mut widest) = (0.0, 0.0, 0.0f64, 0.0f64);
    let mut placed = Vec::new();
    for (number, ((name, look, body), found)) in parts.into_iter().zip(boxes).enumerate() {
        let (size, (width, depth)) = (found.size(), by_hand[number]);
        stage.proof(format!("{name}: width of its box"), size.x, "mm", width);
        stage.proof(format!("{name}: depth of its box"), size.y, "mm", depth);
        if number == 3 {
            (x, y, deep) = (0.0, y + deep + gap, 0.0);
        }
        let by = Matrix { origin: Vec3::new(x, y, 0.0) - found.min, ..Matrix::IDENTITY };
        let body = moved(&mut stage.shapes, &body, &by)?;
        let there = Bounds { min: found.min + by.origin, max: found.max + by.origin };
        x += size.x + gap;
        widest = widest.max(x - gap);
        deep = deep.max(size.y);
        stage.show(name, look, body.clone())?;
        let frame = cage(&mut stage.shapes, there, &Frame::WORLD, BAR)?;
        stage.mark(format!("{name}: box"), frame)?;
        placed.push(body);
    }

    stage.step("Crate", "A floor and four low walls, a gap away from the outermost boxes.");
    let all = around(&stage.shapes, &placed.iter().collect::<Vec<_>>(), &Frame::WORLD)?;
    stage.proof("Width of all parts together", all.size().x, "mm", widest);
    stage.proof("Depth of all parts together", all.size().y, "mm", y + deep);
    let margin = Vec3::new(gap, gap, 0.0);
    let (low, high) = (Vec3::new(0.0, 0.0, 0.0) - margin, Vec3::new(widest, y + deep, 0.0) + margin);
    let out = Vec3::new(6.0, 6.0, 0.0);
    let floor = block(&mut stage.shapes, low - out - Vec3::Z * 8.0, high + out - Vec3::Z * BAR)?;
    let outer = block(&mut stage.shapes, low - out - Vec3::Z * BAR, high + out + Vec3::Z * 10.0)?;
    let inner = block(&mut stage.shapes, low - Vec3::Z * 5.0, high + Vec3::Z * 25.0)?;
    let walls = cut(&stage.shapes, &outer, &[&inner])?;
    stage.show("Floor of the crate", Look::White, floor)?;
    stage.show("Walls of the crate", Look::Wood, walls)?;
    stage.note("Inside width of the crate", widest + 2.0 * gap, "mm");
    stage.note("Inside depth of the crate", y + deep + 2.0 * gap, "mm");
    Ok(())
}

/// A piece of pipe that lies along x.
fn tube(shapes: &mut Shapes, length: f64) -> Result<Body> {
    let across = Frame::new(Vec3::ZERO, Vec3::X, Vec3::Y).ok_or_else(|| Error::broken("no plane"))?;
    raise(shapes, &across, &[circle(Vec3::ZERO, 20.0), round_hole(Vec3::ZERO, 16.0)], length)
}

/// The six fittings, each somewhere near the origin.
fn parts(shapes: &mut Shapes, wheel: f64, turn: f64) -> Result<Vec<(&'static str, Look, Body)>> {
    let flange = {
        let holes: Vec<_> = (0..6)
            .map(|k| {
                let a = TAU * f64::from(k) / 6.0;
                round_hole(at(a.cos(), a.sin()) * 31.0, 4.5)
            })
            .collect();
        let mut borders = vec![circle(Vec3::ZERO, 40.0), round_hole(Vec3::ZERO, 14.0)];
        borders.extend(holes);
        let disc = raise(shapes, &level(0.0), &borders, 10.0)?;
        let neck = raise(shapes, &level(10.0), &[circle(Vec3::ZERO, 22.0), round_hole(Vec3::ZERO, 14.0)], 20.0)?;
        join(shapes, &[&disc, &neck])?
    };
    let bend = {
        let path = [arc(Vec3::ZERO, 45.0, 0.0, FRAC_PI_2)];
        let step = Pipe {
            path: &path,
            section: PipeSection::Round,
            size: 32.0,
            wall: Some(3.0),
            corners: PathCorners::Cut,
            part: 1.0,
        };
        pipe(shapes, &step)?
    };
    let tee = {
        let main = rod(shapes, Vec3::X * -45.0, Vec3::X * 45.0, 14.0)?;
        let branch = rod(shapes, Vec3::ZERO, Vec3::Y * 40.0, 12.0)?;
        let solid = join(shapes, &[&main, &branch])?;
        let bore = rod(shapes, Vec3::X * -48.0, Vec3::X * 48.0, 10.0)?;
        let side = rod(shapes, Vec3::ZERO, Vec3::Y * 43.0, 8.0)?;
        cut(shapes, &solid, &[&bore, &side])?
    };
    let reducer = {
        let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
        let solid = cone(shapes, end(0.0, 24.0), end(50.0, 14.0))?;
        let bore = cone(shapes, end(-5.0, 22.0), end(55.0, 9.0))?;
        cut(shapes, &solid, &[&bore])?
    };
    let handwheel = {
        let ring = [circle(Vec3::ZERO, wheel + 5.0), round_hole(Vec3::ZERO, wheel - 5.0)];
        let rim = raise(shapes, &level(-5.0), &ring, 10.0)?;
        let hub = raise(shapes, &level(-10.0), &[circle(Vec3::ZERO, 9.0), round_hole(Vec3::ZERO, 5.0)], 20.0)?;
        let spokes = (0..4).map(|k| {
            let way = at((TAU * f64::from(k) / 4.0).cos(), (TAU * f64::from(k) / 4.0).sin());
            rod(shapes, way * 7.0, way * wheel, 3.0)
        });
        let spokes = spokes.collect::<Result<Vec<_>>>()?;
        let mut all = vec![&rim, &hub];
        all.extend(&spokes);
        join(shapes, &all)?
    };
    let nut = {
        let corners: Vec<Vec3> = (0..6)
            .map(|k| {
                let a = turn + TAU * f64::from(k) / 6.0;
                at(a.cos(), a.sin()) * CORNER
            })
            .collect();
        let borders = [polygon(&corners)?, round_hole(Vec3::ZERO, 13.0)];
        raise(shapes, &level(0.0), &borders, 18.0)?
    };
    Ok(vec![
        ("Flange", Look::Steel, flange),
        ("Tee", Look::Brass, tee),
        ("Hand wheel", Look::Green, handwheel),
        ("Reducer", Look::Blue, reducer),
        ("Bend", Look::Copper, bend),
        ("Hex nut", Look::Aluminium, nut),
    ])
}
