// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bearing flange with its shaft and gauge pins: sizes with fits, positions, flatness, run-out and datums go into the
//! STEP file, are read again, and what was read is drawn on the part.

use super::signs::circles;
use super::{Named, count, file_of, read_back, signs};
use crate::draw::rod;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Shapes, Vec3, cut,
    drawing::notes,
    file::{
        self, exact,
        step::pmi::*,
        step::{Spot, Thing},
    },
    join,
    surface::Surface,
};

pub(super) const EXAMPLE: Example = Example {
    key: "bearing_flange",
    name: "Bearing flange with its tolerances",
    about: "A flange that carries a shaft, with two gauge pins for its dowel holes. Sizes with fits, positions, \
            flatness, run-out and three datums are written into a STEP file of AP242, and the file is read again. \
            The colours and the drawing signs are made from what was read, not from what was put in.",
    look_at: "Red faces are the datums, the blue dowel holes and pins carry a fit, the yellow holes a position and \
              the green face a run-out. The signs name the values as they came out of the file. Change the bore, the number of holes or the \
              position tolerance.",
    variants: &["dimensions and tolerances (AP242)"],
    settings: &[
        Setting::length("bore", "Diameter of the bore and the shaft", 30.0, 20.0, 36.0),
        Setting::count("holes", "Mounting holes", 4, 3, 6),
        Setting::length("position", "Position tolerance of the mounting holes", 0.2, 0.05, 0.5),
        Setting::length("letters", "Height of the letters", 5.0, 4.0, 6.0),
    ],
    build,
};

fn drilled(shapes: &mut Shapes, body: &Body, places: &[Vec3], radius: f64) -> Result<Body> {
    let tools: Result<Vec<Body>> =
        places.iter().map(|&p| rod(shapes, p - Vec3::Z, p + Vec3::Z * 60.0, radius)).collect();
    cut(shapes, body, &tools?.iter().collect::<Vec<_>>())
}

/// The flange, the shaft and a gauge pin, each standing on z = 0.
fn parts(shapes: &mut Shapes, bore: f64, holes: u32) -> Result<[Named; 3]> {
    let disc = rod(shapes, Vec3::ZERO, Vec3::Z * 14.0, 55.0)?;
    let boss = rod(shapes, Vec3::Z * 13.0, Vec3::Z * 34.0, 30.0)?;
    let flange = join(shapes, &[&disc, &boss])?;
    let flange = drilled(shapes, &flange, &[Vec3::ZERO], bore / 2.0)?;
    let flange = drilled(shapes, &flange, &[Vec3::X * 37.0, -Vec3::X * 37.0], 4.0)?;
    let round: Vec<Vec3> = (0..holes)
        .map(|k| (f64::from(k) * 360.0 / f64::from(holes) - 45.0).to_radians())
        .map(|a| Vec3::new(a.cos(), a.sin(), 0.0) * 46.0)
        .collect();
    let flange = drilled(shapes, &flange, &round, 4.5)?;
    let journal = rod(shapes, Vec3::ZERO, Vec3::Z * 40.0, bore / 2.0)?;
    let collar = rod(shapes, Vec3::Z * 39.0, Vec3::Z * 48.0, 22.0)?;
    let knob = rod(shapes, Vec3::Z * 47.0, Vec3::Z * 62.0, 9.0)?;
    let shaft = join(shapes, &[&journal, &collar, &knob])?;
    let pin = rod(shapes, Vec3::ZERO, Vec3::Z * 24.0, 4.0)?;
    Ok([("Flange", Look::Aluminium, flange), ("Shaft", Look::Steel, shaft), ("Gauge pin", Look::Brass, pin)]
        .map(|(name, look, body)| Named { name, look, body }))
}

/// The faces of a part that are cylinders of this radius, or flat ones at this height.
fn faces(model: &exact::Model, part: &str, radius: Option<f64>, height: f64) -> Vec<Spot> {
    let mut found = Vec::new();
    for (product, one) in model.products.iter().enumerate() {
        for (number, body) in one.bodies.iter().enumerate().filter(|(_, body)| body.name == part) {
            for (face, this) in body.faces.iter().enumerate() {
                let fits = match (&this.surface, radius) {
                    (Surface::Cylinder { radius: r, .. }, Some(wanted)) => (r - wanted).abs() < 1e-6,
                    (Surface::Plane { .. }, None) => circles(body, this).iter().all(|c| (c.0.z - height).abs() < 1e-6),
                    _ => false,
                };
                if fits {
                    found.push(Spot { product, thing: Thing::Face(number, face as u32) });
                }
            }
        }
    }
    found
}

/// What is put into the file.
fn meant(model: &exact::Model, bore: f64, position: f64) -> Pmi {
    let datum = |letter: &str, on| Datum { letter: letter.into(), on, targets: Vec::new() };
    let top = faces(model, "Flange", None, 14.0);
    let inner = faces(model, "Flange", Some(bore / 2.0), 0.0);
    let size = |kind, from, to, value, limits| {
        let (name, modifiers) = (String::new(), Vec::new());
        Dimension { name, kind, from, to, value: Some(value), limits, modifiers, digits: None, angle: AngleSide::Equal }
    };
    let fit = |letters: &str, grade: &str, hole| Limits::Fit { letters: letters.into(), grade: grade.into(), hole };
    let dia = |from, value, limits| size(DimensionKind::Diameter, from, Vec::new(), value, limits);
    let around = |x: f64| Limits::Around { below: -x, above: x };
    let holes = faces(model, "Flange", Some(4.5), 0.0);
    let dowels = faces(model, "Flange", Some(4.0), 0.0);
    let limit = |kind, value, zone, on, datums: &[usize]| Tolerance {
        name: String::new(),
        kind,
        value,
        zone,
        on,
        modifiers: Vec::new(),
        datums: datums.iter().map(|&d| DatumReference { datums: vec![d], ..DatumReference::default() }).collect(),
        projected: None,
        most: None,
        unequal: None,
        per: None,
        all_around: false,
    };
    let mut mounting = limit(ToleranceKind::Position, position, Zone::Diameter, holes.clone(), &[0, 1]);
    mounting.modifiers.push(ToleranceModifier::MaximumMaterial);
    let journal = faces(model, "Shaft", Some(bore / 2.0), 0.0);
    Pmi {
        datums: vec![datum("A", top.clone()), datum("B", inner.clone()), datum("C", journal.clone())],
        dimensions: vec![
            dia(inner.clone(), bore, fit("H", "7", true)),
            dia(dowels.clone(), 8.0, fit("H", "7", true)),
            dia(holes, 9.0, around(0.1)),
            size(DimensionKind::Distance, faces(model, "Flange", None, 0.0), top.clone(), 14.0, around(0.1)),
            dia(journal, bore, fit("g", "6", false)),
            dia(faces(model, "Gauge pin", Some(4.0), 0.0), 8.0, fit("h", "6", false)),
        ],
        tolerances: vec![
            limit(ToleranceKind::Flatness, 0.02, Zone::Width, top, &[]),
            limit(ToleranceKind::Perpendicularity, 0.02, Zone::Diameter, inner, &[0]),
            limit(ToleranceKind::Position, 0.05, Zone::Diameter, dowels, &[0, 1]),
            mounting,
            limit(ToleranceKind::TotalRunout, 0.01, Zone::Width, faces(model, "Shaft", None, 48.0), &[2]),
        ],
        notes: Vec::new(),
    }
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (bore, holes, position) = (values.number("bore")?, values.count("holes")?, values.number("position")?);
    stage.step("Machine the parts", format!("A flange with a bore of {bore} mm, a shaft for it and two gauge pins."));
    let named = parts(&mut stage.shapes, bore, holes)?;
    let up = |x: f64, z: f64| Matrix { origin: Vec3::new(x, 0.0, z), ..Matrix::IDENTITY };
    let places = [("Flange", 0, up(0.0, 0.0)), ("Shaft", 1, up(0.0, 66.0)), ("Gauge pin left", 2, up(-37.0, 32.0))];
    let mut places: Vec<_> = places.map(|(name, part, place)| (name.to_string(), part, place)).into();
    places.push(("Gauge pin right".into(), 2, up(37.0, 32.0)));

    stage
        .step("Write the tolerances", "Sizes, fits, form, position, run-out and datums go onto the faces in the file.");
    let plain = file::step::read(&file_of(&stage.shapes, &named, &places)?)?;
    let pmi = meant(&plain.model, bore, position);
    let extra = file::step::Extra { pmi: pmi.clone(), ..Default::default() };
    let data = file::step::write_with(&plain.model, &plain.header, &extra)?;
    stage.note("Size of the file", data.len() as f64, "bytes");
    stage.note("Datum features in the file", count(&data, "DATUM_FEATURE("), "");

    stage.step("Read the file", "Bodies and tolerances come back; everything shown from here on was read.");
    let step = file::step::read(&data)?;
    let read = step.extra.pmi.clone();
    for one in read_back(&mut stage.shapes, &data)? {
        stage.show(one.name, one.look, one.body)?;
    }
    let all = |p: &Pmi| (p.datums.len() + 10 * p.dimensions.len() + 100 * p.tolerances.len()) as f64;
    stage.proof("Datums, sizes and tolerances read, as one number", all(&read), "", all(&pmi));
    stage.proof("Records that were left out", step.left_out.len() as f64, "", 0.0);
    stage.proof("Bore as read", read.dimensions[0].value.unwrap_or(0.0), "mm", bore);
    stage.proof("Position tolerance as read", read.tolerances[3].value, "mm", position);
    if let Limits::Fit { letters, grade, .. } = &read.dimensions[0].limits {
        let hole = notes::deviations(bore, &format!("{letters}{grade}"))?;
        stage.note("Largest bore by its fit", bore + hole.upper, "mm");
    }

    let letters = values.number("letters")?;
    signs::show(stage, &step, &read, letters)
}
