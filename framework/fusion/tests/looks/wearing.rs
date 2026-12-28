// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a model puts on parts and what it reads there.

use crate::{app, library_look, refusal};
use body::{Body, Mesh};
use design::{By, Wearer};
use fusion::*;
use num::Matrix;

fn nothing() -> Body {
    Body { mesh: Mesh { points: Vec::new(), triangles: Vec::new(), surfaces: Vec::new() }, solid: true }
}

/// A body in a component in the root, seen through the occurrence of the component.
fn inside(app: &App) -> Result<(Component, Occurrence, BRepBody)> {
    let (occurrence, component, body) = app.change(|session| {
        let occurrence = session.add_new_component(session.root(), Matrix::IDENTITY)?;
        let component = session.occurrence(occurrence)?.component;
        Ok((OccurrenceId(occurrence.0), component, session.add_body(component, nothing())?))
    })?;
    let base = Base::new::<BRepBody>(app, Item::Body(body)).seen_through(&[occurrence]);
    let component = Component::of(&Base::new::<Component>(app, Item::Component(component)));
    Ok((component, Occurrence::of(&Base::new::<Occurrence>(app, Item::Occurrence(occurrence))), BRepBody::of(&base)))
}

/// Fusion makes new bodies of steel.
#[test]
fn a_new_body_answers_steel_and_the_program_knows_that_nobody_set_it() -> Result<()> {
    let app = app();
    let (component, occurrence, body) = inside(&app)?;
    assert_eq!((body.appearance()?.name()?.as_str(), body.material()?.name()?.as_str()), ("Metal, satin", "Steel"));
    assert_eq!(component.material()?.name()?, "Steel");
    assert!(occurrence.appearance()?.is_none());
    assert_eq!((body.opacity()?, component.opacity()?), (1.0, 1.0));
    let Item::Body(id) = *body.base().item() else { panic!("a body") };
    assert!(app.read(|session| Ok(session.dress(By::Model, Wearer::Body(id))?.is_none()))?);
    Ok(())
}

/// The inner part goes first, and a material counts only where no look was set.
#[test]
fn a_body_reads_the_nearest_look() -> Result<()> {
    let app = app();
    let (component, occurrence, body) = inside(&app)?;
    let seen = |name: &str| {
        assert_eq!(body.appearance()?.name()?, name);
        Ok::<_, Error>(())
    };
    let titanium = Application::get(&app)?.material_libraries()?.item(2)?.materials()?;
    component.set_material(&titanium.item_by_name("Titanium grade 5 (Ti-6Al-4V)")?.expect("titanium"))?;
    let of_titanium = body.appearance()?.name()?;
    assert_ne!(of_titanium, "Metal, satin");
    assert_eq!(body.material()?.name()?, "Titanium grade 5 (Ti-6Al-4V)");
    occurrence.set_appearance(Some(&library_look(&app, "Wood, light")?))?;
    seen("Wood, light")?;
    body.set_appearance(Some(&library_look(&app, "Wood, dark")?))?;
    seen("Wood, dark")?;
    body.set_appearance(None)?;
    seen("Wood, light")?;
    occurrence.set_appearance(None)?;
    seen(&of_titanium)
}

/// The user's look is the user's: a model that asks gets what the model has set.
#[test]
fn a_model_does_not_see_what_the_user_put_on() -> Result<()> {
    let app = app();
    let (_, _, body) = inside(&app)?;
    body.set_appearance(Some(&library_look(&app, "Wood, light")?))?;
    let Item::Body(id) = *body.base().item() else { panic!("a body") };
    app.change(|session| session.set_look(By::User, Wearer::Body(id), Some("metal-satin")))?;
    assert_eq!(body.appearance()?.name()?, "Wood, light");
    body.set_appearance(None)?;
    app.read(|session| {
        let look = session.dress(By::User, Wearer::Body(id))?.and_then(|dress| dress.look.clone());
        assert_eq!(look.as_deref(), Some("metal-satin"));
        Ok(())
    })
}

/// 0.38 is the opacity of parts that are only hinted at.
#[test]
fn opacity_belongs_to_the_part_alone() -> Result<()> {
    let app = app();
    let (component, _, body) = inside(&app)?;
    body.set_opacity(0.38)?;
    component.set_opacity(0.5)?;
    assert_eq!((body.opacity()?, component.opacity()?), (0.38, 0.5));
    assert_eq!(body.set_opacity(1.2).unwrap_err().fault, Fault::Argument);
    assert_eq!(body.opacity()?, 0.38);
    Ok(())
}

/// Assumed for Fusion: a copy keeps what was set on the body and on its faces, and gets the material of the component
/// that it is put into.
#[test]
fn a_temporary_copy_keeps_its_own_looks() -> Result<()> {
    let app = app();
    let root = app.root()?;
    let titanium = Application::get(&app)?.material_libraries()?.item(2)?.materials()?;
    root.set_material(&titanium.item_by_name("Titanium grade 5 (Ti-6Al-4V)")?.expect("titanium"))?;
    let body = block(&root)?;
    body.set_appearance(Some(&library_look(&app, "Wood, light")?))?;
    body.faces()?.item(2)?.set_appearance(Some(&library_look(&app, "Wood, dark")?))?;
    let copy = TemporaryBRepManager::get(&app)?.copy(&body)?;
    let base = root.features()?.base_features()?.add()?;
    let added = root.b_rep_bodies()?.add(&copy, Some(&base))?;
    for (copy, material) in [(copy, "Steel"), (added, "Titanium grade 5 (Ti-6Al-4V)")] {
        assert_eq!(copy.material()?.name()?, material);
        for (i, face) in copy.faces()?.all()?.iter().enumerate() {
            assert_eq!(face.appearance()?.name()?, if i == 2 { "Wood, dark" } else { "Wood, light" });
        }
    }
    Ok(())
}

/// 2 by 1 by 1 cm.
fn block(root: &Component) -> Result<BRepBody> {
    let sketch = root.sketches()?.add(&root.x_y_construction_plane()?, None)?;
    let [a, b] = [Point3D::create(0.0, 0.0, 0.0)?, Point3D::create(2.0, 1.0, 0.0)?];
    sketch.sketch_curves()?.sketch_lines()?.add_two_point_rectangle(&a, &b)?;
    let extrudes = root.features()?.extrude_features()?;
    let new = FeatureOperations::NewBodyFeatureOperation;
    let input = extrudes.create_input(&sketch.profiles()?.item(0)?, new)?;
    input.set_distance_extent(false, &ValueInput::create_by_real(1.0)?)?;
    extrudes.add(&input)?.bodies()?.item(0)
}

#[test]
fn a_face_wears_its_own_look_or_that_of_the_body() -> Result<()> {
    let app = app();
    let body = block(&app.root()?)?;
    let faces = body.faces()?.all()?;
    body.set_appearance(Some(&library_look(&app, "Wood, light")?))?;
    faces[2].set_appearance(Some(&library_look(&app, "Wood, dark")?))?;
    for (i, face) in faces.iter().enumerate() {
        assert_eq!(face.appearance()?.name()?, if i == 2 { "Wood, dark" } else { "Wood, light" });
    }
    faces[2].set_appearance(None)?;
    assert_eq!(faces[2].appearance()?.name()?, "Wood, light");
    // The face of a shape that is gone.
    app.change(|session| session.change_body(body_id(&body), nothing()))?;
    refusal(faces[2].set_appearance(None));
    assert_eq!(body.appearance()?.name()?, "Wood, light");
    Ok(())
}

fn body_id(body: &BRepBody) -> design::BodyId {
    match *body.base().item() {
        Item::Body(id) => id,
        _ => panic!("a body"),
    }
}
