// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Files that a model writes. What it wrote is read back, and the numbers are those of the blocks, by hand.

use super::*;
use design::{BodyId, Session};
use fusion::assembly_of;
use io::store::{self, StoredItem, Worn};
use io::{Item as Body, Look, Part, Scene, step};
use num::{Matrix, Vec3};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{Error as Fault, ErrorKind, Result as Done};

/// Keeps what is written and what was not made; the folder `locked` takes nothing.
#[derive(Default)]
struct Drawer(RefCell<BTreeMap<String, Vec<u8>>>, RefCell<BTreeMap<String, String>>);

impl Files for Drawer {
    fn read(&self, path: &str) -> Done<Vec<u8>> {
        self.0.borrow().get(path).cloned().ok_or(Fault::from(ErrorKind::NotFound))
    }

    fn write(&self, path: &str, bytes: &[u8]) -> Done<()> {
        if path.contains("locked") {
            return Err(Fault::from(ErrorKind::PermissionDenied));
        }
        self.0.borrow_mut().insert(path.to_string(), bytes.to_vec());
        Ok(())
    }

    fn not_made(&self, path: &str, reason: &str) {
        self.1.borrow_mut().insert(path.to_string(), reason.to_string());
    }
}

/// A plate of 20 x 10 x 5 mm in a component `Case`, which stands 30 mm to the right and 40 mm up in the design. In it
/// stand two lids of 10 x 10 x 2 mm, one of them 7 mm up.
struct Desk {
    app: App,
    drawer: Rc<Drawer>,
    exports: ExportManager,
    case: Occurrence,
    plate: BRepBody,
}

fn moved(x: f64, y: f64, z: f64) -> Result<Matrix3D> {
    let place = Matrix3D::create()?;
    place.set_translation(&Vector3D::create(x, y, z)?)?;
    Ok(place)
}

fn desk() -> Result<Desk> {
    let library = material::Library::plain().expect("the library is in order");
    let app = App::new(Rc::new(design::Rattle)).with_library(library);
    let drawer = Rc::new(Drawer::default());
    app.open_files(drawer.clone());
    let root = app.root()?;
    let case = root.occurrences()?.add_new_component(&moved(3.0, 0.0, 4.0)?)?;
    let inside = case.component()?;
    inside.set_name("Case")?;
    let plate = body(&inside, [0.0, 0.0, 2.0, 1.0], 0.5)?;
    plate.set_name("Plate")?;
    let lid = inside.occurrences()?.add_new_component(&Matrix3D::create()?)?.component()?;
    lid.set_name("Lid")?;
    body(&lid, [0.0, 0.0, 1.0, 1.0], 0.2)?;
    let (Item::Component(around), Item::Component(again)) = (inside.base().item(), lid.base().item()) else {
        panic!("two components");
    };
    let up = Matrix { origin: Vec3::new(0.0, 0.0, 7.0), ..Matrix::IDENTITY };
    app.change(|session| session.add_occurrence(*around, *again, up))?;
    let exports = root.parent_design()?.export_manager()?;
    Ok(Desk { app, drawer, exports, case, plate })
}

impl Desk {
    fn file(&self, path: &str) -> Vec<u8> {
        self.drawer.read(path).unwrap_or_else(|_| panic!("{path} was not written"))
    }

    /// What is missing in the files, and what is assumed about them.
    fn doubts(&self) -> Result<Vec<String>> {
        let report = self.app.report()?;
        Ok([report.missing, report.assumed].concat())
    }
}

/// The number of triangles in a binary STL file, and the corners of the box around them.
fn stl(file: &[u8]) -> (usize, [f32; 3], [f32; 3]) {
    let number = |at: usize| f32::from_le_bytes(file[at..at + 4].try_into().unwrap());
    let count = u32::from_le_bytes(file[80..84].try_into().unwrap()) as usize;
    assert_eq!(file.len(), 84 + 50 * count);
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    for triangle in 0..count {
        for value in 0..9 {
            // The normal comes first
            let found = number(84 + 50 * triangle + 12 + 4 * value);
            low[value % 3] = low[value % 3].min(found);
            high[value % 3] = high[value % 3].max(found);
        }
    }
    (count, low, high)
}

/// Each body of a STEP file with its path, and the lowest corner of it.
fn placed(file: &[u8]) -> Vec<(String, [f64; 3])> {
    let step = step::read(file).expect("a STEP file");
    assert!(step.left_out.is_empty() && step.repairs.is_empty());
    let bodies = step.model.placed(100).expect("a few bodies").into_iter().map(|one| {
        let corners: Vec<_> = one.body.corners.iter().map(|corner| one.place.point(*corner)).collect();
        let least = |axis: fn(&Vec3) -> f64| corners.iter().map(axis).fold(f64::MAX, f64::min);
        (format!("{}/{}", one.path.join("/"), one.body.name), [least(|c| c.x), least(|c| c.y), least(|c| c.z)])
    });
    bodies.collect()
}

#[test]
fn an_stl_file_has_the_triangles_of_a_body_in_millimetres() -> Result<()> {
    let desk = desk()?;
    let options = desk.exports.create_stl_export_options(&desk.plate, r"C:\out\Plate")?;
    options.set_send_to_print_utility(false)?;
    options.set_mesh_refinement(MeshRefinementSettings::MeshRefinementHigh)?;
    assert!(desk.exports.execute(&options)?);
    assert_eq!(stl(&desk.file(r"C:\out\Plate.stl")), (12, [0.0; 3], [20.0, 10.0, 5.0]));
    assert!(desk.doubts()?.is_empty());

    // A name that has its ending keeps it as it is, and a component comes with all that stands in it
    let options = desk.exports.create_stl_export_options(&desk.case.component()?, r"C:\out\All.STL")?;
    assert!(desk.exports.execute(&options)?);
    assert_eq!(stl(&desk.file(r"C:\out\All.STL")), (36, [0.0; 3], [20.0, 10.0, 9.0]));
    assert!(desk.doubts()?.is_empty());

    let options = desk.exports.create_stl_export_options(&desk.case, r"C:\out\Placed.stl")?;
    assert!(desk.exports.execute(&options)?);
    assert_eq!(stl(&desk.file(r"C:\out\Placed.stl")), (36, [30.0, 0.0, 40.0], [50.0, 10.0, 49.0]));
    assert_eq!(desk.doubts()?.len(), 1, "that an occurrence is written where it stands is assumed");
    Ok(())
}

/// A document in inches writes millimetres unless the model names a unit. So do all STL files of Fusion whose document is
/// known: a box of 148 x 148 x 0.4 mm from a document in inches was 148 x 148 x 0.4 in the file.
#[test]
fn an_stl_file_is_in_millimetres_until_the_model_names_a_unit() -> Result<()> {
    let desk = desk()?;
    let units = desk.app.root()?.parent_design()?.units_manager()?;
    let units = FusionUnitsManager::of(units.base());
    let written = |unit: Option<DistanceUnits>| -> Result<_> {
        let options = desk.exports.create_stl_export_options(&desk.plate, r"C:\out\Plate.stl")?;
        let before = options.unit_type()?;
        unit.map_or(Ok(()), |unit| options.set_unit_type(unit))?;
        desk.exports.execute(&options)?;
        let file = desk.file(r"C:\out\Plate.stl");
        let header = String::from_utf8_lossy(&file[..80]).trim_end_matches('\0').to_string();
        Ok((before, stl(&file).2, header.rsplit(' ').next().unwrap_or("").to_string()))
    };
    units.set_distance_display_units(DistanceUnits::InchDistanceUnits)?;
    let inch = DistanceUnits::InchDistanceUnits;
    assert_eq!(written(None)?, (inch, [20.0, 10.0, 5.0], "units=mm".to_string()));
    let millimetres = written(Some(DistanceUnits::MillimeterDistanceUnits))?;
    assert_eq!(millimetres, (inch, [20.0, 10.0, 5.0], "units=mm".to_string()));
    assert!(desk.doubts()?.is_empty());

    // 20 mm are 0.7874 in, and 2 cm
    let (_, size, unit) = written(Some(inch))?;
    let wanted = [0.787_401_6, 0.393_700_8, 0.196_850_4];
    assert!(size.iter().zip(wanted).all(|(found, wanted): (&f32, f32)| (found - wanted).abs() < 1e-6), "{size:?}");
    assert_eq!(unit, "units=in");
    assert_eq!(written(Some(DistanceUnits::CentimeterDistanceUnits))?.1, [2.0, 1.0, 0.5]);
    assert_eq!(desk.doubts()?.len(), 2, "no file of Fusion in another unit has been seen");

    units.set_distance_display_units(DistanceUnits::CentimeterDistanceUnits)?;
    assert_eq!(written(None)?.1, [20.0, 10.0, 5.0]);
    assert_eq!(desk.doubts()?.len(), 3, "nor one from a document in centimetres");
    Ok(())
}

#[test]
fn a_step_file_has_a_product_for_each_component() -> Result<()> {
    let desk = desk()?;
    let path = r"C:\out\Case.step";
    let options = desk.exports.create_step_export_options(path, Some(desk.case.component()?.base()))?;
    assert!(desk.exports.execute(&options)?);
    let file = desk.file(path);
    let expected = [
        ("Case/Plate", [0.0, 0.0, 0.0]),
        ("Case/Lid:1/Lid/Body1", [0.0, 0.0, 0.0]),
        ("Case/Lid:2/Lid/Body1", [0.0, 0.0, 7.0]),
    ];
    assert_eq!(placed(&file), expected.map(|(name, corner)| (name.to_string(), corner)));
    let step = step::read(&file).expect("a STEP file");
    assert_eq!(step.model.products.len(), 2, "a component that stands in two places is one product");
    assert_eq!((step.header.name.as_str(), step.header.system.as_str()), ("Case.step", "Rattle CAD"));
    assert!(desk.doubts()?.is_empty());
    // The same design is the same file
    desk.exports.execute(&options)?;
    assert!(desk.file(path) == file);

    // Read back, the bodies have the volumes that they had
    let root = desk.app.root()?;
    let imports = Application::get(&desk.app)?.import_manager()?;
    let options = imports.create_step_import_options(path)?;
    assert!(imports.import_to_target(&options, &root)?);
    let list = root.occurrences()?.item(1)?.component()?.b_rep_bodies()?;
    assert_eq!(bodies(&list)?, named(&[("Body1", 1.0), ("Body2", 0.2), ("Body3", 0.2)]));
    Ok(())
}

#[test]
fn without_a_geometry_the_whole_design_is_written() -> Result<()> {
    let desk = desk()?;
    let options = desk.exports.create_step_export_options(r"C:\out\Desk", None)?;
    assert!(desk.exports.execute(&options)?);
    let root = desk.app.root()?.name()?;
    let expected = [
        (format!("{root}/Case:1/Case/Plate"), [30.0, 0.0, 40.0]),
        (format!("{root}/Case:1/Case/Lid:1/Lid/Body1"), [30.0, 0.0, 40.0]),
        (format!("{root}/Case:1/Case/Lid:2/Lid/Body1"), [30.0, 0.0, 47.0]),
    ];
    assert_eq!(placed(&desk.file(r"C:\out\Desk.step")), expected);
    assert!(desk.doubts()?.is_empty());
    Ok(())
}

#[test]
fn a_file_has_the_looks_and_a_component_with_two_looks_is_two_products() -> Result<()> {
    let desk = desk()?;
    let looks = Application::get(&desk.app)?.material_libraries()?.item(0)?.appearances()?;
    let look = looks.item_by_name("Plastic, glossy black")?.expect("a look of the library");
    desk.case.component()?.occurrences()?.item(1)?.set_appearance(Some(&look))?;
    desk.plate.faces()?.item(0)?.set_appearance(Some(&look))?;
    let geometry = desk.case.component()?;
    let options = desk.exports.create_step_export_options(r"C:\out\Case.step", Some(geometry.base()))?;
    assert!(desk.exports.execute(&options)?);
    let step = step::read(&desk.file(r"C:\out\Case.step")).expect("a STEP file");
    assert_eq!(step.model.products.len(), 3);
    let color = |body: &io::exact::Body| body.color.clone().expect("every body has a look").name;
    let found: Vec<_> = step.model.placed(9).unwrap().iter().map(|one| color(one.body)).collect();
    // Without a look, a body is of steel, as in Fusion
    assert_eq!(found, ["Metal, satin", "Metal, satin", "Plastic, glossy black"]);
    let plate = step.model.placed(9).unwrap()[0].body.clone();
    let painted: Vec<_> = plate.faces.iter().filter_map(|face| face.color.clone()).map(|color| color.name).collect();
    assert_eq!(painted, ["Plastic, glossy black"]);

    let options = desk.exports.create_c3_mf_export_options(&geometry, r"C:\out\Case")?;
    assert!(desk.exports.execute(&options)?);
    assert!(desk.file(r"C:\out\Case.3mf").starts_with(b"PK"));
    assert!(desk.doubts()?.is_empty());
    Ok(())
}

#[test]
fn hidden_bodies_are_written_and_that_is_said() -> Result<()> {
    let desk = desk()?;
    desk.case.component()?.occurrences()?.item(0)?.set_is_light_bulb_on(false)?;
    let options = desk.exports.create_stl_export_options(&desk.case.component()?, r"C:\out\All.stl")?;
    assert!(desk.exports.execute(&options)?);
    assert_eq!(stl(&desk.file(r"C:\out\All.stl")).0, 36);
    assert_eq!(desk.doubts()?, ["a file that is exported has the hidden bodies too"]);
    Ok(())
}

#[test]
fn what_cannot_be_written_is_an_error_and_leaves_no_file() -> Result<()> {
    let desk = desk()?;
    let exports = &desk.exports;
    // Whoever keeps the files hears of each one that was asked for in vain.
    let fault = |options: &ExportOptions| {
        let text = exports.execute(options).expect_err("no such file").text;
        let told = std::mem::take(&mut *desk.drawer.1.borrow_mut());
        assert!(told.values().eq([&text]) || options.filename().is_ok_and(|name| name.is_empty()), "{told:?}");
        text
    };
    let stl = |path: &str| exports.create_stl_export_options(&desk.plate, path);
    assert_eq!(fault(&*stl("")?), "an export needs the name of its file");
    assert!(fault(&*stl(r"C:\locked\Plate.stl")?).starts_with(r"C:\locked\Plate.stl could not be written"));

    let text = stl(r"C:\out\Plate.stl")?;
    assert!(text.is_binary_format()? && text.unit_type()? == DistanceUnits::MillimeterDistanceUnits);
    text.set_is_binary_format(false)?;
    assert!(fault(&text).starts_with("exporting an STL file as text is not written yet"));
    let miles = stl(r"C:\out\Plate.stl")?;
    miles.set_unit_type(DistanceUnits::MileDistanceUnits)?;
    assert!(fault(&miles).starts_with("exporting an STL file in this unit"));
    let long = stl(r"C:\out\Plate.stl")?;
    long.set_maximum_edge_length(0.06)?;
    assert!(fault(&long).starts_with("exporting triangles with a longest edge"));
    // 0.01 mm is coarser than what is written, 0.001 mm is not
    let fine = stl(r"C:\out\Plate.stl")?;
    fine.set_surface_deviation(0.0001)?;
    assert!(fault(&fine).starts_with("exporting triangles that lie closer"));

    let empty = desk.app.root()?.occurrences()?.add_new_component(&Matrix3D::create()?)?.component()?;
    let step = |geometry: &Base| exports.create_step_export_options(r"C:\out\x.step", Some(geometry));
    assert!(fault(&*step(empty.base())?).contains("there is no body to export"));
    let sketch = desk.case.component()?.sketches()?.item(0)?;
    assert!(fault(&*step(sketch.base())?).contains("Sketch cannot be exported"));
    assert!(desk.drawer.0.borrow().is_empty());

    let nowhere = exports.create_step_export_options(r"C:\out\Desk", Some(sketch.base()))?;
    let archive = exports.create_fusion_archive_export_options(r"C:\out\Desk", None).expect_err("a closed format").text;
    assert!(archive.starts_with(r"C:\out\Desk.f3d cannot be written: Fusion's archive is Autodesk's closed format"));
    assert!(desk.doubts()?.contains(&archive) && exports.execute(&nowhere).is_err());
    let told = std::mem::take(&mut *desk.drawer.1.borrow_mut());
    assert!(told.keys().eq([r"C:\out\Desk.f3d", r"C:\out\Desk.step"]), "with the endings: {told:?}");

    fine.set_surface_deviation(0.001)?;
    assert!(exports.execute(&fine)?);
    assert!(desk.drawer.1.borrow().is_empty());

    let (app, root) = super::empty()?;
    let block = body(&root, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    let exports = root.parent_design()?.export_manager()?;
    let options = exports.create_stl_export_options(&block, r"C:\out\x.stl")?;
    let error = exports.execute(&options).expect_err("there are no files");
    assert_eq!(error, Error::limit("models cannot reach files here"));
    drop(app);
    Ok(())
}

/// What a program hands to a person: all that is seen where it stands, in each of the four formats.
#[test]
fn a_whole_document_is_written_without_what_is_switched_off() -> Result<()> {
    let desk = desk()?;
    let written = desk.app.written("Desk")?;
    assert!(written.files.iter().map(|(kind, _)| *kind).eq(["step", "stl", "3mf", "glb"]));
    assert_eq!(stl(&written.files[1].1), (36, [30.0, 0.0, 40.0], [50.0, 10.0, 49.0]));
    assert_eq!(placed(&written.files[0].1).len(), 3);
    assert_eq!((written.hidden, written.notes), (Vec::new(), Vec::new()));

    desk.plate.set_is_light_bulb_on(false)?;
    let written = desk.app.written("Desk")?;
    assert_eq!(written.hidden, ["Plate"]);
    assert_eq!(stl(&written.files[1].1), (24, [30.0, 0.0, 40.0], [40.0, 10.0, 49.0]));
    let lids: Vec<_> = placed(&written.files[0].1).into_iter().map(|(_, low)| low).collect();
    assert_eq!(lids, [[30.0, 0.0, 40.0], [30.0, 0.0, 47.0]]);

    let empty = App::new(Rc::new(design::Rattle)).written("Nothing").expect_err("there is no body");
    assert!(empty.text.contains("there is no body to export"), "{}", empty.text);
    Ok(())
}

/// All that a build leaves for later, in the file of the store: every body once, all its places, and the components.
fn kept(session: &mut Session, name: &str) -> Result<Vec<u8>> {
    let tree = assembly_of(session, session.root())?;
    // The bodies in the order of the tree, each with its place
    let mut standing = Vec::new();
    for path in [Vec::new()].into_iter().chain(session.paths(session.root())?) {
        let component = match path.last() {
            Some(id) => session.occurrence(*id)?.component,
            None => session.root(),
        };
        let place = session.path_matrix(&path)?;
        standing.extend(session.component(component)?.bodies.iter().map(|id| (*id, place)));
    }
    let mut known: Vec<BodyId> = Vec::new();
    for (id, _) in &standing {
        if !known.contains(id) {
            known.push(*id);
        }
    }
    // A body whose faces are not found is kept without them
    let faces: Vec<_> = known.iter().map(|id| session.topology(*id).ok()).collect();
    let session = &*session;
    let part = |id: &BodyId| -> Result<Part> {
        let body = session.body(*id)?;
        Ok(Part { name: &body.name, body: &body.shape, look: None, faces: Vec::new() })
    };
    let parts = known.iter().map(part).collect::<Result<Vec<_>>>()?;
    let item = |(id, place): &(BodyId, Matrix)| {
        let part = known.iter().position(|known| known == id).expect("it was put there");
        Body { name: parts[part].name, part, place: (*place != Matrix::IDENTITY).then_some(*place) }
    };
    let items = standing.iter().map(item).collect();
    let scene = Scene { name, program: "Rattle CAD", shapes: &session.shapes, looks: Vec::new(), parts, items };
    let faces: Vec<_> = faces.iter().map(|faces| faces.as_deref()).collect();
    Ok(store::write(&scene, &faces, Some(&tree))?)
}

/// The STEP file of what is kept, in which each place wears these looks.
fn from_store(file: &[u8], looks: Vec<Look>, worn: impl Fn(usize, &StoredItem) -> Worn) -> Result<Vec<u8>> {
    let stored = store::read(file)?;
    let worn: Vec<_> = stored.items.iter().enumerate().map(|(number, item)| Some(worn(number, item))).collect();
    let dressed = stored.dressed(looks, &worn)?;
    let tree = dressed.assembly.as_ref().expect("the components are kept");
    let made = step::assembly(&dressed.scene, &dressed.topologies, tree)?;
    assert!(made.notes.is_empty());
    let header = step::Header { name: stored.name.clone(), system: stored.program.clone(), ..Default::default() };
    Ok(step::write(&made.model, &header)?)
}

#[test]
fn the_store_gives_the_same_file_as_the_document() -> Result<()> {
    let desk = desk()?;
    let root = desk.app.root()?;
    // The case a second time, turned, and a component without a body
    let turn = Matrix { x: Vec3::Y, y: -Vec3::X, z: Vec3::Z, origin: Vec3::new(0.1, -80.0, 0.7) };
    let case = desk.case.component()?;
    let (Item::Component(around), Item::Component(again)) = (root.base().item(), case.base().item()) else {
        panic!("two components");
    };
    desk.app.change(|session| session.add_occurrence(*around, *again, turn))?;
    root.occurrences()?.add_new_component(&moved(1.0, 2.0, 3.0)?)?.component()?.set_name("Empty")?;
    body(&root, [0.0, 0.0, 1.0, 1.0], 0.3)?;

    let write = || -> Result<Vec<u8>> {
        let options = desk.exports.create_step_export_options(r"C:\out\Desk.step", None)?;
        assert!(desk.exports.execute(&options)?);
        Ok(desk.file(r"C:\out\Desk.step"))
    };
    // What the bodies and faces of a file wear, as the page of the program would know it
    let looks = |file: &[u8]| {
        let model = step::read(file).expect("a STEP file").model;
        let (mut looks, mut worn): (Vec<Look>, Vec<Worn>) = (Vec::new(), Vec::new());
        for one in model.placed(100).expect("a few bodies") {
            let mut number = |color: &io::exact::Color| {
                looks.iter().position(|look| look.color == *color).unwrap_or_else(|| {
                    looks.push(Look { color: color.clone(), metalness: 0.0, roughness: 0.5 });
                    looks.len() - 1
                })
            };
            let look = one.body.color.as_ref().map(&mut number);
            let faces = one.body.faces.iter().enumerate();
            let faces = faces.filter_map(|(face, one)| Some((face as u32, number(one.color.as_ref()?)))).collect();
            worn.push(Worn { look, faces });
        }
        (looks, worn)
    };
    let kept = desk.app.change(|session| kept(session, "Desk.step"))?;
    let file = write()?;
    let (first, worn) = looks(&file);
    assert_eq!((first.len(), worn.len()), (1, 7));
    assert!(from_store(&kept, first, |place, _| worn[place].clone())? == file);

    // One of four lids and a face of the plate get another look afterwards: the bodies in the store stay as they are
    let library = Application::get(&desk.app)?.material_libraries()?.item(0)?.appearances()?;
    let black = library.item_by_name("Plastic, glossy black")?.expect("a look of the library");
    case.occurrences()?.item(1)?.set_appearance(Some(&black))?;
    desk.plate.faces()?.item(0)?.set_appearance(Some(&black))?;
    let file = write()?;
    let (second, worn) = looks(&file);
    assert_eq!((second.len(), step::read(&file).expect("a STEP file").model.products.len()), (2, 5));
    assert!(from_store(&kept, second, |place, _| worn[place].clone())? == file);
    Ok(())
}
