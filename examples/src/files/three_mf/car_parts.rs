// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The four parts of the toy car, all with flat faces, and what the file says about them on the bed.

use super::read::Model;
use crate::Stage;
use crate::draw::{at, level, polygon, raise};
use echoes_kernel::{Body, Frame, Result, Shapes, Vec3, cut, measure};
use std::f64::consts::TAU;

/// Where the axles are, along the car and above the underside of the chassis.
pub(super) const AXLES: f64 = 26.0;
pub(super) const AXLE: f64 = 3.0;

/// What the file says about the parts and their places, against the parts themselves.
pub(super) fn check(stage: &mut Stage, model: &Model, parts: &[Body; 4], cars: u32) -> Result<()> {
    let (mut lowest, mut highest_foot, mut volume) = (f64::INFINITY, f64::NEG_INFINITY, 0.0);
    for (object, place) in &model.items {
        let object = &model.objects[*object];
        let foot = object.points.iter().map(|p| place.point(*p).z).fold(f64::INFINITY, f64::min);
        (lowest, highest_foot) = (lowest.min(foot), highest_foot.max(foot));
        volume += object.volume();
    }
    // The boxes around the parts on the bed: no two of them may share ground.
    let boxes: Vec<[Vec3; 2]> =
        model
            .items
            .iter()
            .map(|(object, place)| {
                let none = [Vec3::new(1e9, 1e9, 0.0), Vec3::new(-1e9, -1e9, 0.0)];
                model.objects[*object].points.iter().map(|p| place.point(*p)).fold(none, |[low, high], p| {
                    [at(low.x.min(p.x), low.y.min(p.y)), at(high.x.max(p.x), high.y.max(p.y))]
                })
            })
            .collect();
    let share = |a: &[Vec3; 2], b: &[Vec3; 2]| a[0].x < b[1].x && b[0].x < a[1].x && a[0].y < b[1].y && b[0].y < a[1].y;
    let crowded =
        boxes.iter().enumerate().flat_map(|(i, a)| boxes[i + 1..].iter().filter(move |b| share(a, b))).count();
    stage.proof("Pairs of parts that stand in each other's way", crowded as f64, "", 0.0);
    stage.proof("Lowest point of the lowest part", lowest, "mm", 0.0);
    stage.proof("Lowest point of the highest part", highest_foot, "mm", 0.0);
    let mut measured = 0.0;
    for (part, count) in parts.iter().zip([1.0, 1.0, 4.0, 2.0]) {
        measured += measure(&stage.shapes, part)?.volume * count * f64::from(cars);
    }
    stage.proof("Plastic on the plate, from the triangles", volume, "mm³", measured);
    Ok(())
}

/// A regular outline with flat sides around a point.
fn round(middle: Vec3, radius: f64, sides: u32) -> Vec<Vec3> {
    (0..sides).map(|k| f64::from(k) * TAU / f64::from(sides)).map(|a| middle + at(a.cos(), a.sin()) * radius).collect()
}

/// A flat bar along x with two holes across for the axles.
pub(super) fn chassis(shapes: &mut Shapes) -> Result<Body> {
    let outline = [
        at(-36.0, -18.0),
        at(36.0, -18.0),
        at(40.0, -14.0),
        at(40.0, 14.0),
        at(36.0, 18.0),
        at(-36.0, 18.0),
        at(-40.0, 14.0),
        at(-40.0, -14.0),
    ];
    let body = raise(shapes, &level(0.0), &[polygon(&outline)?], 6.0)?;
    let mut drills = Vec::new();
    for along in [-AXLES, AXLES] {
        let side = Frame { origin: Vec3::new(along, 25.0, AXLE), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        drills.push(raise(shapes, &side, &[polygon(&round(Vec3::ZERO, 2.3, 8))?], 50.0)?);
    }
    cut(shapes, &body, &[&drills[0], &drills[1]])
}

/// The side view of a cab with two windows, 30 mm wide.
pub(super) fn cab(shapes: &mut Shapes) -> Result<Body> {
    let upright = Frame { origin: Vec3::new(0.0, 15.0, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let outline = [
        at(-30.0, 0.0),
        at(32.0, 0.0),
        at(32.0, 11.0),
        at(14.0, 14.0),
        at(5.0, 28.0),
        at(-24.0, 28.0),
        at(-30.0, 14.0),
    ];
    let windows = [
        [at(-22.0, 15.0), at(-22.0, 23.0), at(-10.0, 23.0), at(-10.0, 15.0)],
        [at(-5.0, 15.0), at(-5.0, 23.0), at(3.0, 23.0), at(8.0, 15.0)],
    ];
    let mut borders = vec![polygon(&outline)?];
    for (k, window) in (1..).zip(windows) {
        borders.push(polygon(&window)?.into_iter().map(|(number, piece)| (number + 10 * k, piece)).collect());
    }
    raise(shapes, &upright, &borders, 30.0)
}

/// A wheel of 24 flat sides with a hole for the axle, 7 mm thick.
pub(super) fn wheel(shapes: &mut Shapes, radius: f64) -> Result<Body> {
    let mut hole = round(Vec3::ZERO, 2.15, 12);
    hole.reverse();
    let hole = polygon(&hole)?.into_iter().map(|(number, piece)| (number + 30, piece)).collect();
    raise(shapes, &level(0.0), &[polygon(&round(Vec3::ZERO, radius, 24))?, hole], 7.0)
}

pub(super) fn axle(shapes: &mut Shapes) -> Result<Body> {
    raise(shapes, &level(0.0), &[polygon(&round(Vec3::ZERO, 2.0, 12))?], 52.0)
}
