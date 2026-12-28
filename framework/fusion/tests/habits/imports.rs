// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Files that a model brings in.

use super::*;
use std::io::{Error as Fault, ErrorKind, Result as Read};

/// A block of 40 x 20 x 12 mm around a hollow ball of 4 mm, and two feet of 3 x 10 mm, one of them tilted. The kernel's
/// own tests use it too; OpenCascade wrote it.
const LAMP: &str = include_str!("../../../../kernel/io/tests/data/parts.step");

/// One drawer with two files.
struct Drawer;

impl Files for Drawer {
    fn read(&self, path: &str) -> Read<Vec<u8>> {
        match path {
            r"C:\drawer\Desk lamp.2.step" => Ok(LAMP.as_bytes().to_vec()),
            r"C:\drawer\torn.step" => Ok(LAMP.as_bytes()[..LAMP.len() / 2].to_vec()),
            _ => Err(Fault::from(ErrorKind::NotFound)),
        }
    }

    fn write(&self, _: &str, _: &[u8]) -> Read<()> {
        Err(Fault::from(ErrorKind::PermissionDenied))
    }
}

fn manager(app: &App) -> Result<ImportManager> {
    Application::get(app)?.import_manager()
}

#[test]
fn an_imported_file_is_a_component_with_its_bodies() -> Result<()> {
    let (app, root) = empty()?;
    app.open_files(Rc::new(Drawer));
    let stage = root.occurrences()?.add_new_component(&Matrix3D::create()?)?;
    let manager = manager(&app)?;
    let options = manager.create_step_import_options(r"C:\drawer\Desk lamp.2.step")?;
    assert!(manager.import_to_target(&options, &stage.component()?)?);

    let made = stage.component()?.occurrences()?.item(0)?;
    assert_eq!((made.name()?.as_str(), made.component()?.name()?.as_str()), ("Desk lamp.2:1", "Desk lamp.2"));
    // By hand: 9.6 less a ball of 4/3 pi 0.4^3, and pi 0.3^2 1
    let list = made.component()?.b_rep_bodies()?;
    assert_eq!(bodies(&list)?, named(&[("Body1", 9.331917), ("Body2", 0.282743), ("Body3", 0.282743)]));
    // Where the places in the file put the upright foot
    let [x, y, z] = xyz(&list.item(1)?.physical_properties()?.center_of_mass()?)?;
    assert!(x.abs() < 1e-6 && (y - 2.0).abs() < 1e-6 && (z - 0.5).abs() < 1e-6, "{x} {y} {z}");

    let more = manager.import_to_target2(&options, &root)?;
    assert_eq!(more.count()?, 1);
    assert_eq!(Occurrence::cast(&more.item(0)?).expect("an occurrence").name()?, root.occurrences()?.item(1)?.name()?);
    Ok(())
}

#[test]
fn a_file_that_cannot_be_read_changes_nothing() -> Result<()> {
    let (app, root) = empty()?;
    let manager = manager(&app)?;
    let import = |path: &str| {
        let options = manager.create_step_import_options(path)?;
        manager.import_to_target(&options, &root)
    };
    let fault = |path: &str| import(path).expect_err(path).text;
    assert_eq!(fault(r"C:\drawer\Desk lamp.2.step"), "models cannot reach files here (a limit of this program)");
    app.open_files(Rc::new(Drawer));
    assert!(fault(r"C:\drawer\gone.step").starts_with(r"C:\drawer\gone.step could not be read"));
    assert!(fault(r"C:\drawer\torn.step").starts_with(r"C:\drawer\torn.step: "));
    assert_eq!(root.occurrences()?.count()?, 0);
    Ok(())
}
