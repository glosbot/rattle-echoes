// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A universal joint sent to another program as IGES solids, in inches, with its centre lines.

use super::cardan_parts::{cap_volume, parts};
use super::exchange::{Named, Placing, came_back, compare, entries, model, towards, volume};
use crate::draw::{line, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Vec3,
    file::{iges, iges::Form, iges::Iges, iges::Unit},
    moved, turn,
};

pub(super) const EXAMPLE: Example = Example {
    key: "cardan_joint",
    name: "Universal joint sent in inches",
    about: "Two forks, a cross and four bearing caps carry a turning shaft around a bend. The assembly is written as an \
            IGES file of solids in inches, with names, colours and the centre lines of the shafts and journals, and \
            read again. All that you see came out of the file.",
    look_at: "The fork is one part in two places and the cap one part in four. Pull the bearing caps out of the fork \
              eyes to see the journals of the cross, and bend the joint.",
    variants: &["IGES in and out"],
    settings: &[
        Setting::angle("bend", "Bend of the joint", 25.0, 0.0, 30.0),
        Setting::length("journal", "Diameter of the journals", 12.0, 10.0, 14.0),
        Setting::length("bore", "Bore of the shaft ends", 16.0, 12.0, 18.0),
        Setting::length("caps", "Bearing caps pulled out", 0.0, 0.0, 30.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (bend, out_by) = (values.angle("bend")?, values.number("caps")?);
    let (journal, bore) = (values.number("journal")?, values.number("bore")?);
    stage.step("Parts", format!("A fork for a {bore} mm shaft, a cross with {journal} mm journals and a bearing cap."));
    let parts: Vec<Named> = parts(&mut stage.shapes, journal, bore)?;
    let turned = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, bend)?;
    // The second fork is the first turned half round, so that its ears stand along z, and then bent.
    let second = towards(Vec3::ZERO, -Vec3::X, Vec3::Z).then(&turned);
    let out = second.vector(-Vec3::X);
    let mut places: Vec<Placing> = vec![
        ("Input fork".into(), 0, Matrix::IDENTITY),
        ("Output fork".into(), 0, second),
        ("Cross".into(), 1, Matrix::IDENTITY),
    ];
    let ways = [Vec3::Y, -Vec3::Y, turned.vector(Vec3::Z), turned.vector(-Vec3::Z)];
    for (number, way) in (1..).zip(ways) {
        let across = if way.z.abs() > 0.5 { Vec3::X } else { Vec3::Z };
        places.push((format!("Cap {number}"), 2, towards(Vec3::ZERO, way, across)));
    }
    let cap = volume(&stage.shapes, [&parts[2].body])?;
    stage.proof("Volume of a bearing cap", cap, "mm³", cap_volume(journal));
    let mut sent = Vec::new();
    for (name, part, place) in &places {
        let body = moved(&mut stage.shapes, &parts[*part].body, place)?;
        stage.before(format!("{name} as sent"), body.clone())?;
        sent.push(body);
    }

    stage.step(
        "Write IGES",
        "Solids with shared edges, a definition for each part, numbers in inches and centre lines.",
    );
    let mut file = Iges { unit: Unit::Inch, form: Form::Solids, ..Iges::default() };
    file.model = model(&stage.shapes, &parts, &places)?;
    let axes = [
        ("Input axis", Vec3::X * -92.0, Vec3::ZERO),
        ("Output axis", Vec3::ZERO, out * 92.0),
        ("Journal axis y", Vec3::Y * -44.0, Vec3::Y * 44.0),
        ("Journal axis z", Vec3::Z * -44.0, Vec3::Z * 44.0),
    ];
    for (name, from, to) in axes {
        let wire = iges::Wire { name: name.into(), curves: vec![line(from, to)?], ..Default::default() };
        file.loose.wires.push(wire);
    }
    let data = iges::write(&file)?;
    stage.note("Size of the file", data.len() as f64, "bytes");
    stage.note("Entries for solids (type 186)", entries(&data, 186), "");
    stage.proof("Places of parts in the file (type 408)", entries(&data, 408), "", places.len() as f64);

    stage.step("Read it back", "The reader gives millimetres again, with the parts, their names, colours and lines.");
    let read = iges::read(&data)?;
    stage.proof("Unit of the file, in mm", read.unit.millimetres(), "mm", 25.4);
    stage.proof("Lines that came back", read.loose.wires.len() as f64, "", axes.len() as f64);
    let back = came_back(&mut stage.shapes, &read.model)?;
    compare(stage, &sent, &back)?;
    let same = back.iter().zip(&places).filter(|(one, place)| one.name == place.0).count();
    stage.proof("Names that came back", same as f64, "", places.len() as f64);
    for (number, one) in back.into_iter().enumerate() {
        // Only the caps come out, along their journals. A fork cannot slide off along its shaft: the journals that
        // stay would cut through its eyes.
        let way = if number < 3 { Vec3::ZERO } else { ways[number - 3] };
        let shift = Matrix { origin: way * out_by, ..Matrix::IDENTITY };
        let body = moved(&mut stage.shapes, &one.body, &shift)?;
        stage.show(one.name, one.look.unwrap_or(Look::Grey), body)?;
    }
    for wire in &read.loose.wires {
        let shown: Body = wires(&mut stage.shapes, &wire.curves, 0.8)?;
        stage.mark(wire.name.clone(), shown)?;
    }
    Ok(())
}
