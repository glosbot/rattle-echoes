// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Each kind of feature once in a direct design, where a step is forgotten as soon as it has done its work.

use super::combines::combine;
use super::edges::{chamfer, fillet, upright};
use super::lofts::{loft, sweep, upright_circle};
use super::moves::{moved, shift};
use super::patterns::around;
use super::splits::split;
use super::turned::turn;
use super::*;
use design::Report;

/// Changes a design in which a plate stands from (2, 0) to (6, 1), 1 cm high.
type Kind = fn(&Component, &BRepBody) -> Result<()>;

const KINDS: [(&str, Kind); 21] = [
    ("extrude, new body", |root, _| on_the_plate(root, NewBodyFeatureOperation)),
    ("extrude, join", |root, _| on_the_plate(root, JoinFeatureOperation)),
    ("extrude, cut", |root, _| on_the_plate(root, CutFeatureOperation)),
    ("extrude, intersect", |root, _| on_the_plate(root, IntersectFeatureOperation)),
    ("extrude, a cut that misses the body it names", |root, plate| {
        block(root, [8.0, 0.0, 9.0, 1.0], 1.0, CutFeatureOperation, Some(&[plate.clone()])).map(drop)
    }),
    ("revolve", |root, _| {
        turn(root, &sketch(root, &[[1.0, 2.0, 2.0, 3.0]])?.profiles()?.item(0)?, "360 deg", false).map(drop)
    }),
    ("loft", |root, _| {
        let sections = [upright_circle(root, 0.0, 2.0)?.base().clone(), upright_circle(root, 3.0, 1.0)?.base().clone()];
        loft(root, &sections, |_| Ok(())).map(drop)
    }),
    ("sweep", |root, _| {
        let sketch = root.sketches()?.add(&root.x_z_construction_plane()?, None)?;
        let ends = [Point3D::create(0.0, 0.0, 0.0)?, Point3D::create(0.0, -2.0, 0.0)?];
        let line = sketch.sketch_curves()?.sketch_lines()?.add_by_two_points(&ends[0], &ends[1])?;
        let path = root.features()?.create_path(&line, false)?;
        sweep(root, &upright_circle(root, 0.0, 0.25)?, &path, |_| Ok(())).map(drop)
    }),
    ("fillet", |root, plate| fillet(root, &[upright(plate, 6.0, 1.0)?], 0.25, false).map(drop)),
    ("chamfer", |root, plate| chamfer(root, &[upright(plate, 6.0, 1.0)?], 0.25, 0.25).map(drop)),
    ("move", |root, plate| moved(root, &all_of(&[plate.clone()])?, &shift(1.0, 2.0, 3.0)?).map(drop)),
    ("scale", |root, plate| {
        let scales = root.features()?.scale_features()?;
        let (corner, twice) = (Point3D::create(2.0, 0.0, 0.0)?, ValueInput::create_by_real(2.0)?);
        scales.add(&scales.create_input(&all_of(&[plate.clone()])?, &corner, &twice)?).map(drop)
    }),
    ("remove", |root, plate| root.features()?.remove_features()?.add(plate).map(drop)),
    ("copy", |root, plate| root.features()?.copy_paste_bodies()?.add(plate).map(drop)),
    ("split", |root, plate| {
        let planes = root.construction_planes()?;
        let input = planes.create_input(None)?;
        input.set_by_offset(&root.y_z_construction_plane()?, &ValueInput::create_by_real(3.0)?)?;
        split(root, plate, &planes.add(&input)?, true).map(drop)
    }),
    ("pattern of a body", |root, plate| around(root, &all_of(&[plate.clone()])?, 4.0, "360 deg").map(drop)),
    ("combine, join", |root, plate| with_a_second_body(root, plate, 5.0, JoinFeatureOperation)),
    ("combine, a join without contact", |root, plate| with_a_second_body(root, plate, 8.0, JoinFeatureOperation)),
    ("combine, cut", |root, plate| with_a_second_body(root, plate, 5.0, CutFeatureOperation)),
    ("combine, a cut into two", |root, plate| with_a_second_body(root, plate, 3.0, CutFeatureOperation)),
    ("combine, intersect", |root, plate| with_a_second_body(root, plate, 5.0, IntersectFeatureOperation)),
];

fn on_the_plate(root: &Component, operation: FeatureOperations) -> Result<()> {
    block(root, [5.0, 0.0, 8.0, 1.0], 1.0, operation, None).map(drop)
}

/// One of 1 x 1 cm that begins at this x.
fn with_a_second_body(root: &Component, plate: &BRepBody, x: f64, operation: FeatureOperations) -> Result<()> {
    block(root, [x, 0.0, x + 1.0, 1.0], 1.0, NewBodyFeatureOperation, None)?;
    combine(root, plate, &[root.b_rep_bodies()?.item(1)?], operation, false).map(drop)
}

/// The bodies afterwards, and what the program says about the build.
fn after(kind: Kind, design_type: DesignTypes) -> Result<(Vec<(String, f64)>, Report)> {
    let (app, root) = empty()?;
    let plate = body(&root, [2.0, 0.0, 6.0, 1.0], 1.0)?;
    let design = root.parent_design()?;
    design.set_design_type(design_type)?;
    kind(&root, &plate)?;
    let steps = root.features()?.count()?;
    assert_eq!(steps > 0, design_type == DesignTypes::ParametricDesignType, "{steps} steps");
    Ok((bodies(&root.b_rep_bodies()?)?, app.report()?))
}

/// Nothing may ask a step for its bodies or its health after it is done.
#[test]
fn every_kind_of_feature_does_the_same_without_a_history() {
    let mut wrong = Vec::new();
    for (name, kind) in KINDS {
        let kept = after(kind, DesignTypes::ParametricDesignType);
        let direct = after(kind, DesignTypes::DirectDesignType);
        if kept.is_err() || kept != direct {
            wrong.push(format!("{name}: {direct:?} instead of {kept:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
