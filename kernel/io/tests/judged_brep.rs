// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! BREP files beside OpenCascade and OpenSCAD: those of OpenCascade are read, and OpenCascade reads ours.

#[path = "iges/judged.rs"]
mod files;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use io::brep::{self, Brep};
use num::Error;

fn read(bytes: &[u8]) -> num::Result<Brep> {
    let file = brep::read(bytes).map_err(|error| Error::refused(error.to_string()))?;
    assert!(file.left_out.is_empty() && file.repairs.is_empty(), "{:?} {:?}", file.left_out, file.repairs);
    Ok(file)
}

#[test]
fn iges_brep_read() {
    judged::compare("iges_brep_read", |case| files::measured(case, &read(&files::bytes(case.word("file")))?.model));
}

/// Every kind of curve and surface, all versions, and triangles beside the exact faces.
#[test]
fn iges_brep_kinds() {
    judged::compare("iges_brep_kinds", |case| {
        let file = read(&files::bytes(case.word("file")))?;
        if file.model.placed(1000).is_none_or(|bodies| bodies.is_empty()) {
            return Ok(files::curves(&file.loose.wires));
        }
        files::measured(case, &file.model)
    });
}

/// The file with this name as we write it now, from that of OpenCascade.
fn written(name: &str) -> num::Result<Vec<u8>> {
    let model = read(&files::bytes(&name.replace("ours", "occt")))?.model;
    brep::write(&Brep { model, ..Brep::default() }).map_err(|error| Error::refused(error.to_string()))
}

#[test]
fn iges_brep_write() {
    judged::compare("iges_brep_write", |case| {
        let name = case.word("file");
        let bytes = written(name)?;
        files::is_still(name, &bytes);
        files::measured(case, &read(&bytes)?.model)
    });
}

/// With `JUDGED_RENEW=1` in the environment our files are written again, before the judges look at them.
#[test]
fn our_files_are_as_the_judges_had_them() {
    for case in judged::cases("iges_brep_read") {
        let name = case.word("file").replace("occt", "ours");
        files::is_still(&name, &written(&name).unwrap());
    }
}
