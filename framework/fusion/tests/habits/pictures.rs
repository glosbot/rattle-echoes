// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Pictures to draw over, the window with its camera, and the views with a name.

use super::*;
use std::cell::RefCell;
use std::io::{Error as ReadError, ErrorKind, Result as Read};

/// A picture and a text. Of a picture only the first bytes are looked at.
struct Drawer;

impl Files for Drawer {
    fn read(&self, path: &str) -> Read<Vec<u8>> {
        match path {
            r"C:\drawer\front.jpeg" => Ok(vec![0xff, 0xd8, 0xff, 0xe0, 0, 16]),
            r"C:\drawer\notes.txt" => Ok(b"front view".to_vec()),
            _ => Err(ReadError::from(ErrorKind::NotFound)),
        }
    }

    fn write(&self, _: &str, _: &[u8]) -> Read<()> {
        Err(ReadError::from(ErrorKind::PermissionDenied))
    }
}

fn close(point: &Point3D, wanted: [f64; 3]) -> Result<()> {
    let found = [point.x()?, point.y()?, point.z()?];
    assert!(found.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-12), "{found:?} is not {wanted:?}");
    Ok(())
}

#[test]
fn a_picture_lies_on_a_plane() -> Result<()> {
    let (app, root) = empty()?;
    app.open_files(Rc::new(Drawer));
    let canvases = root.canvases()?;
    let input = canvases.create_input(r"C:\drawer\front.jpeg", &root.x_y_construction_plane()?)?;
    assert_eq!((input.opacity()?, input.is_displayed_through()?, input.is_selectable()?), (50, true, false));
    input.set_opacity(140)?;
    let canvas = canvases.add(&input)?;
    canvas.set_name("Front")?;
    assert_eq!((canvases.count()?, canvas.opacity()?, canvas.name()?.as_str()), (1, 100, "Front"));
    assert!(canvas.transform().is_err(), "how large a new picture is, is not known");

    // 3 cm wide, 4 cm high, its lower left corner at (-1.5, -2)
    let place = Matrix2D::create()?;
    place.set_with_array(&[3.0, 0.0, -1.5, 0.0, 4.0, -2.0, 0.0, 0.0, 1.0])?;
    canvas.set_transform(&place)?;
    assert_eq!(canvas.transform()?.as_array()?, [3.0, 0.0, -1.5, 0.0, 4.0, -2.0, 0.0, 0.0, 1.0]);
    // One that is pushed askew.
    place.set_with_array(&[3.0, 1.0, 0.0, 0.0, 4.0, 0.0, 0.0, 0.0, 1.0])?;
    assert!(canvas.set_transform(&place).is_err());
    assert_eq!(canvas.transform()?.as_array()?[0], 3.0);

    assert!(canvas.delete_me()?);
    assert_eq!((canvases.count()?, canvas.is_valid()?), (0, false));
    Ok(())
}

#[test]
fn only_a_picture_becomes_a_canvas() -> Result<()> {
    let (app, root) = empty()?;
    app.open_files(Rc::new(Drawer));
    let canvases = root.canvases()?;
    for file in [r"C:\drawer\notes.txt", r"C:\drawer\back.jpeg"] {
        let input = canvases.create_input(file, &root.x_y_construction_plane()?)?;
        assert!(canvases.add(&input).is_err(), "{file}");
    }
    assert_eq!(canvases.count()?, 0);
    Ok(())
}

/// Nobody may take a picture that lies there from an earlier day for the one that the model asked for.
#[test]
fn a_picture_that_is_not_drawn_is_missing() -> Result<()> {
    struct Shelf(RefCell<Vec<(String, String)>>);
    impl Files for Shelf {
        fn read(&self, _: &str) -> Read<Vec<u8>> {
            Ok(vec![0xff, 0xd8, 0xff])
        }
        fn write(&self, _: &str, _: &[u8]) -> Read<()> {
            Ok(())
        }
        fn not_made(&self, path: &str, reason: &str) {
            self.0.borrow_mut().push((path.to_string(), reason.to_string()));
        }
    }
    let (app, _) = empty()?;
    let viewport = Application::get(&app)?.active_viewport()?;
    viewport.set_visual_style(VisualStyles::WireframeVisualStyle)?;
    assert!(!viewport.save_as_image_file(r"C:\shelf\side.png", 800, 600)?, "also where a model reaches no files");
    let shelf = Rc::new(Shelf(RefCell::default()));
    app.open_files(shelf.clone());
    assert!(!viewport.save_as_image_file(r"C:\shelf\front.png", 1600, 1200)?);
    let report = app.report()?;
    let texts = ["side", "front"].map(|name| {
        format!(
            r"Viewport.saveAsImageFile for C:\shelf\{name}.png, in a style without faces, is not written yet (package fusion)"
        )
    });
    assert_eq!(report.missing, texts, "each picture for itself");
    assert!(report.said.is_empty());
    assert_eq!(*shelf.0.borrow(), [(String::from(r"C:\shelf\front.png"), texts[1].clone())]);
    Ok(())
}

/// The camera is a copy, as in Fusion.
#[test]
fn the_camera_keeps_what_was_set() -> Result<()> {
    let (app, _) = empty()?;
    let viewport = Application::get(&app)?.active_viewport()?;
    let camera = viewport.camera()?;
    assert!(camera.eye().is_err(), "without a window nobody knows where it stands");
    camera.set_camera_type(CameraTypes::OrthographicCameraType)?;
    camera.set_eye(&Point3D::create(0.0, -30.0, 5.0)?)?;
    camera.set_target(&Point3D::create(0.0, 0.0, 5.0)?)?;
    camera.set_up_vector(&Vector3D::create(0.0, 0.0, 1.0)?)?;
    camera.set_view_extents(12.0)?;
    assert!(viewport.camera()?.eye().is_err());
    viewport.set_camera(&camera)?;

    let seen = viewport.camera()?;
    close(&seen.eye()?, [0.0, -30.0, 5.0])?;
    assert_eq!((seen.camera_type()?, seen.is_fit_view()?), (CameraTypes::OrthographicCameraType, false));
    assert!((seen.view_extents()? - 12.0).abs() < 1e-12);

    // Everything is to be seen: the direction stays, the place is the window's.
    seen.set_is_fit_view(true)?;
    viewport.set_camera(&seen)?;
    let fitted = viewport.camera()?;
    assert!(fitted.eye().is_err() && fitted.view_extents().is_err());
    assert!((fitted.up_vector()?.z()? - 1.0).abs() < 1e-12);
    Ok(())
}

/// How large the picture is can be said in two ways. The last one counts.
#[test]
fn only_a_flat_camera_has_extents() -> Result<()> {
    let (app, _) = empty()?;
    let viewport = Application::get(&app)?.active_viewport()?;
    let camera = viewport.camera()?;
    camera.set_camera_type(CameraTypes::PerspectiveCameraType)?;
    let error = camera.set_extents(6.0, 4.0).unwrap_err();
    assert_eq!((error.fault, error.text.as_str()), (Fault::Refused, "Camera type must be orthographic for extents"));
    camera.set_camera_type(CameraTypes::OrthographicCameraType)?;
    camera.set_view_extents(12.0)?;
    assert!(camera.set_extents(6.0, 4.0)?);
    viewport.set_camera(&camera)?;
    assert_eq!(app.read(|session| Ok(session.window.camera.frame))?, Some([60.0, 40.0]));
    assert!(viewport.camera()?.view_extents().is_err());
    let camera = viewport.camera()?;
    camera.set_view_extents(12.0)?;
    viewport.set_camera(&camera)?;
    assert_eq!(
        app.read(|session| Ok((session.window.camera.frame, session.window.camera.height)))?,
        (None, Some(120.0))
    );
    Ok(())
}

#[test]
fn a_window_knows_what_it_was_told() -> Result<()> {
    let (app, _) = empty()?;
    let viewport = Application::get(&app)?.active_viewport()?;
    assert!(viewport.visual_style().is_err());
    viewport.set_visual_style(VisualStyles::ShadedWithVisibleEdgesOnlyVisualStyle)?;
    assert_eq!(viewport.visual_style()?, VisualStyles::ShadedWithVisibleEdgesOnlyVisualStyle);
    assert_eq!(viewport.width().unwrap_err().fault, Fault::Missing);
    app.change(|session| {
        session.window.size = Some([1500, 1000]);
        Ok(())
    })?;
    assert_eq!((viewport.width()?, viewport.height()?), (1500, 1000));
    Ok(())
}

#[test]
fn a_side_to_look_from_replaces_the_rest() -> Result<()> {
    let (app, _) = empty()?;
    let viewport = Application::get(&app)?.active_viewport()?;
    let camera = viewport.camera()?;
    camera.set_camera_type(CameraTypes::PerspectiveCameraType)?;
    camera.set_eye(&Point3D::create(1.0, 2.0, 3.0)?)?;
    camera.set_view_orientation(ViewOrientations::FrontViewOrientation)?;
    assert!(camera.eye().is_err());
    assert_eq!(camera.camera_type()?, CameraTypes::PerspectiveCameraType);
    viewport.set_camera(&camera)?;
    let seen = viewport.camera()?;
    assert!(seen.eye().is_err());
    assert!((seen.up_vector()?.z()? - 1.0).abs() < 1e-12);
    Ok(())
}

#[test]
fn views_with_a_name() -> Result<()> {
    let (app, root) = empty()?;
    let (viewport, views) = (Application::get(&app)?.active_viewport()?, root.parent_design()?.named_views()?);
    let camera = viewport.camera()?;
    let lid = views.add(&camera, "Lid")?;
    views.add(&camera, "Base")?;
    assert!(views.add(&camera, "Lid").is_err(), "the name is taken");
    assert_eq!((views.count()?, views.item(1)?.name()?.as_str(), views.item(0)?), (2, "Base", lid.clone()));
    assert!(views.item(2).is_err());
    assert!(lid.delete_me()?);
    assert_eq!((views.count()?, lid.is_valid()?, views.item(0)?.name()?.as_str()), (1, false, "Base"));
    Ok(())
}
