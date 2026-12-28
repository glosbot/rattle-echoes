// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A print plate with the parts of toy cars: each part is in the file once and stands in as many places as it is needed.

use super::car_parts::{AXLE, AXLES, axle, cab, chassis, check, wheel};
use super::{looks, number, read::Model, read::read, seen, seen_object};
use crate::draw::{block, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Matrix, Result, Vec3, file, moved, topology, turn};
use std::f64::consts::FRAC_PI_2;

pub(super) const EXAMPLE: Example = Example {
    key: "car_kit",
    name: "Print plate of toy cars",
    about: "All parts for one to three toy cars, laid out on a print bed. The file holds a chassis, a cab, a wheel and \
            an axle once each, with their names and colours, and a list of places where they stand. The print plate on \
            the screen is built from the places read back out of the file.",
    look_at: "Compare the plate with the finished car beside it. Ask for more cars: the file gets more places, not more \
              bodies. The outer side of every wheel is one painted face.",
    variants: &["write with names and colours"],
    settings: &[
        Setting::count("cars", "Cars on the plate", 2, 1, 3),
        Setting::length("wheel", "Radius of a wheel", 11.0, 9.0, 13.0),
        Setting::choice("colour", "Colour of the cab", &["Red", "Green", "Yellow"]),
    ],
    build,
};

/// From car to car on the bed.
const COLUMN: f64 = 100.0;
const NAMES: [&str; 4] = ["Chassis", "Cab", "Wheel", "Axle"];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (cars, radius) = (values.count("cars")?, values.number("wheel")?);
    let cab_look = match values.choice("colour")? {
        "Green" => Look::Green,
        "Yellow" => Look::Yellow,
        _ => Look::Red,
    };

    stage.step("The four parts", "Chassis, cab, wheel and axle. Round things have flat sides, as printers like them.");
    let parts = [
        chassis(&mut stage.shapes)?,
        cab(&mut stage.shapes)?,
        wheel(&mut stage.shapes, radius)?,
        axle(&mut stage.shapes)?,
    ];

    stage.step("Lay them out", format!("For {cars} cars: 8 places each, every part flat or standing on the bed."));
    let places = layout(cars, radius)?;

    stage.step("Write the 3MF file", "Every part once, with its name and colour, then one item for each place.");
    let faces = topology(&stage.shapes, &parts[2])?;
    // The end face of the wheel that looks up is painted, its hub side.
    let up = |face: &echoes_kernel::Face| {
        let corners = face.triangles.iter().flat_map(|t| parts[2].mesh.triangles[*t as usize]);
        corners.into_iter().all(|c| (parts[2].mesh.points[c as usize].z - 7.0).abs() < 1e-9)
    };
    let hub: Vec<_> =
        (0..).zip(&faces.faces).filter(|(_, face)| up(face)).map(|(k, _)| (k, number(Look::Yellow))).collect();
    let colours = [Look::Blue, cab_look, Look::Black, Look::White];
    let list = NAMES.iter().zip(&parts).zip(colours).enumerate().map(|(k, ((name, body), look))| {
        let faces = if k == 2 { hub.clone() } else { Vec::new() };
        file::Part { name, body, look: Some(number(look)), faces }
    });
    let items = places.iter().map(|(part, place)| file::Item { name: NAMES[*part], part: *part, place: Some(*place) });
    let scene = file::Scene {
        name: "Toy car kit",
        program: "rattle",
        shapes: &stage.shapes,
        looks: looks(),
        parts: list.collect(),
        items: items.collect(),
    };
    let file = file::threemf::write(&scene, &[])?;

    stage.step("Read the file back", "Names, colours and places come out of the file again.");
    let model = read(&file)?;
    stage.note("Size of the file", file.len() as f64, "bytes");
    stage.note("Triangles in the file", model.triangles() as f64, "");
    stage.proof("Objects in the file", model.objects.len() as f64, "", 4.0);
    stage.proof("Places in the file", model.items.len() as f64, "", 8.0 * f64::from(cars));
    check(stage, &model, &parts, cars)?;

    stage.step("The print plate", "Each part moved to the places that the file names, on a bed.");
    let wide = f64::from(cars - 1) * COLUMN;
    let bed = block(&mut stage.shapes, Vec3::new(-52.0, -84.0, -3.0), Vec3::new(wide + 52.0, 58.0, -0.05))?;
    stage.show("Print bed", Look::Grey, bed)?;
    for (k, part) in parts.iter().enumerate() {
        let object = model.named(NAMES[k])?;
        let mut all = Vec::new();
        for (_, place) in model.items.iter().filter(|item| model.objects[item.0].name == object.name) {
            all.push(moved(&mut stage.shapes, part, place)?);
        }
        stage.show(format!("On the bed: {}", object.name), seen_object(&model, object), together(&all)?)?;
    }
    let wheel = model.named("Wheel")?;
    let hubs = model.items.iter().filter(|item| model.objects[item.0].name == wheel.name);
    let mut paint = Vec::new();
    for (_, place) in hubs {
        paint.push(wheel.paint(&mut stage.shapes, place, 0.15)?);
    }
    let painted = wheel.triangles.iter().find_map(|triangle| triangle.1);
    stage.show("On the bed: painted hubs", seen(&model, painted), together(&paint)?)?;

    stage.step("A finished car", "The same parts put together, beside the bed.");
    assemble(stage, &model, &parts, wide + 130.0, radius)
}

/// Where each part stands on the bed: the number of the part and its place.
fn layout(cars: u32, radius: f64) -> Result<Vec<(usize, Matrix)>> {
    let shift = |x: f64, y: f64, z: f64| Matrix { origin: Vec3::new(x, y, z), ..Matrix::IDENTITY };
    // The cab is printed on its side.
    let flat = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, FRAC_PI_2)?;
    let mut places = Vec::new();
    for car in 0..cars {
        let x = f64::from(car) * COLUMN;
        places.push((0, shift(x, 0.0, 0.0)));
        places.push((1, flat.then(&shift(x, 50.0, 15.0))));
        let apart = radius + 1.5;
        for (side, row) in [(-1.0, -34.0), (1.0, -34.0), (-1.0, -62.0), (1.0, -62.0)] {
            places.push((2, shift(x + side * apart, row, 0.0)));
        }
        for side in [-1.0, 1.0] {
            places.push((3, shift(x + side * 36.0, -48.0, 0.0)));
        }
    }
    Ok(places)
}

fn assemble(stage: &mut Stage, model: &Model, parts: &[Body; 4], x: f64, radius: f64) -> Result<()> {
    let quarter = |by: f64| turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, by);
    let height = radius - AXLE;
    let shift = |a: f64, b: f64, c: f64| Matrix { origin: Vec3::new(x + a, b, height + c), ..Matrix::IDENTITY };
    let mut places: Vec<(usize, Matrix)> = vec![(0, shift(0.0, 0.0, 0.0)), (1, shift(0.0, 0.0, 6.0))];
    for along in [-AXLES, AXLES] {
        // The painted side of a wheel looks outwards.
        places.push((2, quarter(-FRAC_PI_2)?.then(&shift(along, 19.0, AXLE))));
        places.push((2, quarter(FRAC_PI_2)?.then(&shift(along, -19.0, AXLE))));
        places.push((3, quarter(-FRAC_PI_2)?.then(&shift(along, -26.0, AXLE))));
    }
    for (k, part) in parts.iter().enumerate() {
        let mut all = Vec::new();
        for (_, place) in places.iter().filter(|place| place.0 == k) {
            all.push(moved(&mut stage.shapes, part, place)?);
        }
        let object = model.named(NAMES[k])?;
        stage.show(format!("Car: {}", object.name), seen_object(model, object), together(&all)?)?;
    }
    let wheel = model.named("Wheel")?;
    let flat = wheel.paint(&mut stage.shapes, &Matrix::IDENTITY, 0.15)?;
    let mut paint = Vec::new();
    for (_, place) in places.iter().filter(|place| place.0 == 2) {
        paint.push(moved(&mut stage.shapes, &flat, place)?);
    }
    let painted = wheel.triangles.iter().find_map(|triangle| triangle.1);
    stage.show("Car: painted hubs", seen(model, painted), together(&paint)?)
}
