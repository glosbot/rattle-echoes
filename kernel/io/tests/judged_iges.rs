// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! IGES files beside OpenCascade and OpenSCAD: those of OpenCascade are read, and OpenCascade reads ours.

#[path = "iges/judged.rs"]
mod files;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use io::iges::{self, Form, Iges, Unit};
use num::Error;

fn wrong(error: io::Error) -> Error {
    Error::refused(error.to_string())
}

/// Reads a file completely.
fn read(bytes: &[u8]) -> num::Result<Iges> {
    let file = iges::read(bytes).map_err(wrong)?;
    assert!(file.left_out.is_empty() && file.repairs.is_empty(), "{:?} {:?}", file.left_out, file.repairs);
    Ok(file)
}

fn form(name: &str) -> Form {
    if name.contains("faces") { Form::Faces } else { Form::Solids }
}

fn unit(name: &str) -> Unit {
    if name.contains("inch") { Unit::Inch } else { Unit::Millimetre }
}

/// The file with this name as we write it now. The shape comes from OpenCascade's own BREP file, which loses nothing.
fn written(name: &str) -> num::Result<Vec<u8>> {
    let shape = name.rsplit('/').next().unwrap().split('_').next().unwrap();
    let source = files::bytes(&format!("tests/brep/data/occt/{shape}.brep"));
    let model = io::brep::read(&source).map_err(wrong)?.model;
    iges::write(&Iges { model, form: form(name), unit: unit(name), ..Iges::default() }).map_err(wrong)
}

#[test]
fn iges_read() {
    judged::compare("iges_read", |case| {
        let name = case.word("file");
        let file = read(&files::bytes(name))?;
        assert_eq!(file.unit, unit(name));
        files::measured(case, &file.model)
    });
}

#[test]
fn iges_write() {
    judged::compare("iges_write", |case| {
        let name = case.word("file");
        let bytes = written(name)?;
        files::is_still(name, &bytes);
        let back = read(&bytes)?;
        assert_eq!((back.form, back.unit), (form(name), unit(name)));
        files::measured(case, &back.model)
    });
}

/// Files made by hand after the standard, for what other programs hardly write.
#[test]
fn iges_entities() {
    judged::compare("iges_entities", |case| {
        let file = read(&files::bytes(case.word("file")))?;
        if file.model.placed(1000).is_none_or(|bodies| bodies.is_empty()) {
            return Ok(files::curves(&file.loose.wires));
        }
        assert!(file.loose.wires.is_empty(), "{:?}", file.loose.wires);
        files::measured(case, &file.model)
    });
}

/// With `JUDGED_RENEW=1` in the environment our files are written again, before the judges look at them.
#[test]
fn our_files_are_as_the_judges_had_them() {
    for case in judged::cases("iges_read") {
        let name = case.word("file").replace("occt", "ours");
        files::is_still(&name, &written(&name).unwrap());
    }
}
