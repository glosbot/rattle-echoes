// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What `Viewport.saveAsImageFile` draws.

use crate::{library_look, own_looks, property};
use design::Wearer;
use fusion::*;
use geom::Frame;
use io::png::{self, Picture};
use material::{By, Library};
use num::{Matrix, Vec3};
use std::cell::RefCell;
use std::io::{Error as Fault, ErrorKind, Result as Done};
use std::rc::Rc;

#[derive(Default)]
struct Album(RefCell<Vec<(String, Vec<u8>)>>);

impl Files for Album {
    fn read(&self, _: &str) -> Done<Vec<u8>> {
        Err(Fault::from(ErrorKind::NotFound))
    }

    fn write(&self, path: &str, bytes: &[u8]) -> Done<()> {
        self.0.borrow_mut().push((path.to_string(), bytes.to_vec()));
        Ok(())
    }
}

/// A box of 20 x 10 x 5 mm in a component, which stands twice: at the origin and 30 mm to the right.
fn desk() -> Result<(App, Rc<Album>)> {
    let library = Library::plain().expect("the library is in order");
    let app = App::new(Rc::new(design::Rattle)).with_library(library);
    app.change(|session| {
        let place = Frame { origin: Vec3::new(10.0, 5.0, 2.5), ..Frame::WORLD };
        let shape = feature::cuboid(&mut session.shapes, &place, Vec3::new(20.0, 10.0, 5.0))?;
        let first = session.add_new_component(session.root(), Matrix::IDENTITY)?;
        let component = session.occurrence(first)?.component;
        session.add_body(component, shape)?;
        let beside = Matrix { origin: Vec3::new(30.0, 0.0, 0.0), ..Matrix::IDENTITY };
        session.add_occurrence(session.root(), component, beside).map(|_| ())
    })?;
    let album = Rc::new(Album::default());
    app.open_files(album.clone());
    Ok((app, album))
}

/// Looks along y onto the point 25, 0, 0; the picture shows 40 mm from top to bottom.
fn look_from_the_front(viewport: &Viewport) -> Result<()> {
    let camera = viewport.camera()?;
    camera.set_camera_type(CameraTypes::OrthographicCameraType)?;
    camera.set_eye(&Point3D::create(2.5, -30.0, 0.0)?)?;
    camera.set_target(&Point3D::create(2.5, 0.0, 0.0)?)?;
    camera.set_up_vector(&Vector3D::create(0.0, 0.0, 1.0)?)?;
    camera.set_view_extents(4.0)?;
    viewport.set_camera(&camera)?;
    viewport.set_visual_style(VisualStyles::ShadedVisualStyle)
}

/// The columns in a row whose dots are not those of the left edge, as first and last of each run.
fn runs(picture: &Picture, row: usize) -> Vec<[usize; 2]> {
    let mut found: Vec<[usize; 2]> = Vec::new();
    let row = &picture.dots[row * picture.width..][..picture.width];
    for column in (0..picture.width).filter(|&column| row[column] != row[0]) {
        match found.last_mut() {
            Some([_, last]) if *last + 1 == column => *last = column,
            _ => found.push([column, column]),
        }
    }
    found
}

/// 5 dots for a millimetre: the boxes begin at 0 and 30 mm, which is 125 dots to the left and 25 to the right of the
/// middle, and are 100 dots wide.
#[test]
fn a_picture_shows_what_is_seen() -> Result<()> {
    let (app, album) = desk()?;
    let viewport = Application::get(&app)?.active_viewport()?;
    look_from_the_front(&viewport)?;
    assert!(viewport.save_as_image_file(r"C:\album\all.png", 300, 200)?);
    let occurrences = app.root()?.occurrences()?;
    occurrences.item(1)?.set_is_light_bulb_on(false)?;
    assert!(viewport.save_as_image_file(r"C:\album\first.PNG", 300, 200)?);
    let album = album.0.borrow();
    assert_eq!(
        album.iter().map(|(path, _)| path.as_str()).collect::<Vec<_>>(),
        [r"C:\album\all.png", r"C:\album\first.PNG"]
    );
    let [all, first] = [0, 1].map(|i| png::read(&album[i].1).expect("a PNG file"));
    assert_eq!((all.width, all.height), (300, 200));
    assert_eq!(runs(&all, 80), [[25, 124], [175, 274]]);
    assert_eq!(runs(&first, 80), [[25, 124]]);
    // The top of the boxes is 25 dots above the middle
    assert_eq!((runs(&all, 74).len(), runs(&all, 75).len(), runs(&all, 99).len(), runs(&all, 100).len()), (0, 2, 2, 0));
    let report = app.report()?;
    assert!(report.missing.is_empty(), "{:?}", report.missing);
    Ok(())
}

/// Seen from the front the box around both boxes is 50 mm wide. After a fit it fills 92 % of the 300 columns, which are the
/// 276 from 12 to 287, with 5.52 dots for a millimetre.
#[test]
fn after_a_fit_the_whole_design_is_seen() -> Result<()> {
    let (app, album) = desk()?;
    let viewport = Application::get(&app)?.active_viewport()?;
    look_from_the_front(&viewport)?;
    assert!(viewport.fit()?);
    // What comes later is not in the box
    app.root()?.occurrences()?.item(1)?.set_is_light_bulb_on(false)?;
    assert!(viewport.save_as_image_file("fitted.png", 300, 200)?);
    app.root()?.occurrences()?.item(1)?.set_is_light_bulb_on(true)?;
    assert!(viewport.save_as_image_file("both.png", 300, 200)?);
    let pictures = album.0.borrow().iter().map(|(_, bytes)| png::read(bytes).expect("a PNG file")).collect::<Vec<_>>();
    assert_eq!([runs(&pictures[0], 100), runs(&pictures[1], 100)], [vec![[12, 122]], vec![[12, 122], [177, 287]]]);
    let rule = "the box of all bodies fills 92 % of a picture that shows the whole design";
    let report = app.report()?;
    assert!(report.assumed.iter().any(|said| said == rule) && report.missing.is_empty(), "{:?}", report.missing);
    Ok(())
}

/// A design that has said nothing about its window: from a corner, with edges, as large as asked for.
#[test]
fn a_picture_needs_no_camera() -> Result<()> {
    let (app, album) = desk()?;
    let viewport = Application::get(&app)?.active_viewport()?;
    assert!(viewport.save_as_image_file("home.png", 0, 100)?);
    let picture = png::read(&album.0.borrow()[0].1).expect("a PNG file");
    assert_eq!((picture.width, picture.height), (1600, 100));
    assert!(!runs(&picture, 50).is_empty());
    assert!(picture.dots.contains(&[0, 0, 0, 255]), "its edges are black");
    let assumed = app.report()?.assumed;
    let window =
        ["the visible edges", "1600 x 1000 dots", "from the front, the right and above", "no perspective", "92 %"];
    for rule in window.into_iter().chain(["ours and not Fusion's"]) {
        assert!(assumed.iter().any(|said| said.contains(rule)), "{rule}: {assumed:?}");
    }
    Ok(())
}

/// The same boxes at the same places, on the ground that the program has chosen.
#[test]
fn a_program_draws_the_design_from_its_own_camera() -> Result<()> {
    let (app, album) = desk()?;
    let target = Vec3::new(25.0, 0.0, 0.0);
    let eye = target - Vec3::Y * 300.0;
    let camera = picture::Camera { eye, target, up: Vec3::Z, lens: picture::Lens::Flat { height: 40.0 } };
    let background = material::Colour([250, 249, 246]);
    let style = picture::Style { background, floor: None, edges: false, corners: false };
    let picture = app.picture(&camera, [300, 200], &style)?;
    assert_eq!((picture.width, picture.height, &picture.dots[0][..3]), (300, 200, &[250, 249, 246][..]));
    assert_eq!(runs(&picture, 90), [[25, 124], [175, 274]]);
    assert!(album.0.borrow().is_empty() && app.report()?.assumed.is_empty(), "no file, and nothing is assumed");
    Ok(())
}

/// The white look in a colour, as a design makes it, and the id that parts wear it by.
fn painted(app: &App, name: &str, [red, green, blue]: [i64; 3]) -> Result<String> {
    let look = own_looks(app)?.add_by_copy(&library_look(app, "Plastic, matte white")?, name)?;
    let colour = property::<ColorProperty>(&look.appearance_properties()?, "opaque_albedo")?;
    colour.set_value(&Color::create(red, green, blue, 255)?)?;
    let made = app.scene_looks()?.into_iter().find(|made| made.look().head.name == name);
    Ok(made.expect("the design has made it").look().head.id.clone())
}

/// The front of the first box is seen in the middle of its place in the picture, at column 75.
#[test]
fn a_picture_shows_looks_and_opacities() -> Result<()> {
    let (app, album) = desk()?;
    let viewport = Application::get(&app)?.active_viewport()?;
    look_from_the_front(&viewport)?;
    let (blue_look, red_look) = (painted(&app, "Blue", [20, 60, 200])?, painted(&app, "Red", [200, 30, 20])?);
    let body = app.change(|session| {
        let body = session
            .component(session.occurrence(session.component(session.root())?.occurrences[0])?.component)?
            .bodies[0];
        session.set_look(By::Model, Wearer::Body(body), Some(&blue_look))?;
        Ok(body)
    })?;
    let seen = || -> Result<[u8; 4]> {
        assert!(viewport.save_as_image_file("look.png", 300, 200)?);
        let picture = png::read(&album.0.borrow().last().expect("a file").1).expect("a PNG file");
        Ok(picture.dots[90 * 300 + 75])
    };
    let [red, _, blue, _] = seen()?;
    assert!(blue > red.saturating_add(40), "{red} {blue}");
    let behind = png::read(&album.0.borrow()[0].1).expect("a PNG file").dots[0][2];
    app.change(|session| session.set_opacity(By::Model, Wearer::Body(body), Some(0.5)))?;
    let half = seen()?[2];
    assert!(half > behind + 10 && blue > half + 10, "half of what is behind comes through: {behind} {half} {blue}");
    // The front lies at y = 0, and only the front is red
    app.change(|session| {
        session.set_opacity(By::Model, Wearer::Body(body), None)?;
        let faces = &session.topology(body)?.faces;
        let front = faces.iter().position(|face| face.centre.y < 1e-6).expect("a front");
        session.set_look(By::Model, Wearer::Face(body, front as u32), Some(&red_look))
    })?;
    let [red, _, blue, _] = seen()?;
    assert!(red > blue.saturating_add(40), "{red} {blue}");
    Ok(())
}

#[test]
fn a_picture_that_cannot_be_drawn_is_in_the_report() -> Result<()> {
    let (app, album) = desk()?;
    let viewport = Application::get(&app)?.active_viewport()?;
    look_from_the_front(&viewport)?;
    assert!(!viewport.save_as_image_file(r"C:\album\all.jpg", 300, 200)?);
    assert!(!viewport.save_as_image_file(r"C:\album\all.png", -3, 200)?);
    let report = app.report()?;
    let missing =
        r"Viewport.saveAsImageFile for C:\album\all.jpg, which is no PNG file, is not written yet (package fusion)";
    assert_eq!(report.missing, [missing]);
    assert_eq!(report.refused, ["a picture of 0 x 200 dots cannot be drawn"]);
    assert!(album.0.borrow().is_empty());
    Ok(())
}
