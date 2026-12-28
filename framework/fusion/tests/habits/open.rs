// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Open profiles: surface bodies from curves that do not close.

use super::*;

/// Lines from corner to corner, in centimetres.
fn lines(sketch: &Sketch, corners: &[[f64; 2]]) -> Result<Vec<SketchLine>> {
    let lines = sketch.sketch_curves()?.sketch_lines()?;
    let corner = |[x, y]: [f64; 2]| Point3D::create(x, y, 0.0);
    corners.windows(2).map(|ends| lines.add_by_two_points(&corner(ends[0])?, &corner(ends[1])?)).collect()
}

/// A sheet of this height over the profile.
fn sheet(root: &Component, profile: &Profile, height: f64) -> Result<BRepBody> {
    let extrudes = root.features()?.extrude_features()?;
    let input = extrudes.create_input(profile, NewBodyFeatureOperation)?;
    input.set_is_solid(false)?;
    input.set_distance_extent(false, &ValueInput::create_by_real(height)?)?;
    extrudes.add(&input)?.bodies()?.item(0)
}

/// Whether the body is solid, its number of faces and their size in square centimetres.
fn skin(body: &BRepBody) -> Result<(bool, usize, f64)> {
    Ok((body.is_solid()?, body.faces()?.count()?, (body.area()? * 1e6).round() / 1e6))
}

#[test]
fn lines_that_hang_together_make_a_sheet() -> Result<()> {
    let (app, root) = empty()?;
    let sketch = sketch(&root, &[])?;
    // 3, 4 and 2 cm long. The middle one is given last.
    let [a, b, c] = &lines(&sketch, &[[0.0, 0.0], [3.0, 0.0], [3.0, 4.0], [5.0, 4.0]])?[..] else { panic!() };
    let given = all_of(&[a.clone(), c.clone(), b.clone()])?;
    let profile = root.create_open_profile(&given, false)?;
    assert_eq!(profile.parent_sketch()?, sketch);
    assert_eq!(skin(&sheet(&root, &profile, 2.0)?)?, (false, 3, 18.0));

    // One line brings the others along, or stays alone.
    assert_eq!(skin(&sheet(&root, &root.create_open_profile(b, true)?, 2.0)?)?, (false, 3, 18.0));
    assert_eq!(skin(&sheet(&root, &root.create_open_profile(b, false)?, 2.0)?)?, (false, 1, 8.0));
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

#[test]
fn what_is_no_open_profile() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = sketch(&root, &[])?;
    let run = lines(&sketch, &[[0.0, 0.0], [3.0, 0.0], [3.0, 4.0], [5.0, 4.0]])?;
    let fault = |curves: &ObjectCollection, chain| root.create_open_profile(curves, chain).unwrap_err().fault;
    assert_eq!(fault(&all_of(&[run[0].clone(), run[2].clone()])?, false), Fault::Refused);
    assert_eq!(fault(&ObjectCollection::create()?, false), Fault::Refused);
    // What Fusion does with a list and the chain together was not looked up.
    assert_eq!(fault(&all_of(&run)?, true), Fault::Missing);

    let profile = root.create_open_profile(&all_of(&run)?, false)?;
    assert_eq!(profile.profile_loops()?.count().unwrap_err().fault, Fault::Refused);
    assert_eq!(
        extrude(&root, &profile, 2.0, NewBodyFeatureOperation, None).err().map(|e| e.fault),
        Some(Fault::Refused)
    );
    assert!(profile.is_valid()?);
    lines(&sketch, &[[9.0, 0.0], [9.0, 1.0]])?;
    assert!(!profile.is_valid()?);
    assert_eq!(sheet(&root, &profile, 2.0).unwrap_err().fault, Fault::Refused);
    assert_eq!(root.b_rep_bodies()?.count()?, 0);
    Ok(())
}
