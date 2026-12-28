// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Several open documents. Their designs know nothing of each other.

use super::*;

const DESIGN: DocumentTypes = DocumentTypes::FusionDesignDocumentType;

fn design_of(document: &Document) -> Result<Design> {
    let product = document.products()?.item_by_product_type("DesignProductType")?;
    Ok(Design::cast(product.expect("every document has a design").base()).expect("it is one"))
}

fn at(x: f64, y: f64) -> Result<Point3D> {
    Point3D::create(x, y, 0.0)
}

fn is_near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} is not {b}");
}

#[test]
fn a_document_can_have_another_name() -> Result<()> {
    let (app, _) = empty()?;
    let application = Application::get(&app)?;
    let (documents, active) = (application.documents()?, application.active_document()?);
    assert_eq!((documents.count()?, documents.item(0)?), (1, active.clone()));
    assert!(documents.item(1).is_err());
    assert_eq!((active.name()?.as_str(), active.is_saved()?), ("Untitled", false));
    active.set_name("Desk lamp")?;
    assert_eq!((application.active_document()?.name()?.as_str(), active.activate()?), ("Desk lamp", true));
    assert!(active.save("first").is_err());
    assert_eq!(app.report()?.assumed, [""; 0]);
    Ok(())
}

#[test]
fn a_second_document_has_a_design_of_its_own() -> Result<()> {
    let (app, root) = empty()?;
    let application = Application::get(&app)?;
    let (documents, first) = (application.documents()?, application.active_document()?);
    body(&root, [0.0, 0.0, 1.0, 1.0], 1.0)?;

    let second = documents.add(DESIGN, true, None)?;
    assert_eq!((documents.count()?, documents.item(1)?), (2, second.clone()));
    assert_eq!((application.active_document()?, second.name()?.as_str()), (second.clone(), "Untitled"));
    let other = design_of(&second)?.root_component()?;
    assert_eq!(other.b_rep_bodies()?.count()?, 0);
    assert_eq!(Design::cast(application.active_product()?.base()).expect("a design").root_component()?, other);
    // Both roots have the same number, and so have the first bodies.
    assert_ne!(other, root);
    body(&other, [0.0, 0.0, 2.0, 2.0], 1.0)?;
    body(&other, [5.0, 0.0, 6.0, 1.0], 1.0)?;
    assert_ne!(other.b_rep_bodies()?.item(0)?, root.b_rep_bodies()?.item(0)?);
    assert_eq!((root.b_rep_bodies()?.count()?, other.b_rep_bodies()?.count()?), (1, 2));
    assert_eq!(root.b_rep_bodies()?.item(0)?.volume()?, 1.0);

    assert!(first.activate()?);
    assert_eq!((application.active_document()?, documents.count()?), (first.clone(), 2));
    application.active_viewport()?.set_visual_style(VisualStyles::WireframeVisualStyle)?;
    second.activate()?;
    assert!(application.active_viewport()?.visual_style().is_err(), "each has a window of its own");
    assert_eq!(app.report()?.missing.len(), 1);
    Ok(())
}

/// 2 in are 5.08 cm. A document that nobody has told its unit has millimetres. Both ways the report names each kind of
/// place where the unit decides, and it says nothing of a length that has a unit of its own.
#[test]
fn a_new_document_has_the_unit_of_the_setting() -> Result<()> {
    for (setting, length, why) in [
        (Some("in"), 5.08, "in, as the setting for new documents says"),
        (None, 0.2, "mm, but nobody has looked it up"),
    ] {
        let mut app = App::new(Rc::new(design::Rattle));
        if let Some(unit) = setting {
            app = app.with_unit_of_new_documents(design::Unit::named(unit)?);
        }
        let new = design_of(&Application::get(&app)?.documents()?.add(DESIGN, true, None)?)?;
        let height = |root: &Component, text: &str| -> Result<f64> {
            let planes = root.construction_planes()?;
            let input = planes.create_input(None)?;
            input.set_by_offset(&root.x_y_construction_plane()?, &ValueInput::create_by_string(text)?)?;
            planes.add(&input)?.geometry()?.origin()?.z()
        };
        let root = new.root_component()?;
        is_near(height(&root, "20 mm - 1 cm * 1.5")?, 0.5);
        assert_eq!(app.report()?.assumed, [""; 0]);
        is_near(height(&root, "2")?, length);
        is_near(height(&root, "2 + 0 mm")?, length);
        let place = format!("the unit of the document, in which a number without a unit is meant: {why}");
        assert_eq!(app.report()?.assumed, [place.clone()]);

        // A dimension has the unit of the document too.
        let sketch = sketch(&root, &[])?;
        let line = sketch.sketch_curves()?.sketch_lines()?.add_by_two_points(&at(1.0, 1.0)?, &at(4.0, 1.0)?)?;
        let (from, to) = (line.start_sketch_point()?, line.end_sketch_point()?);
        let along = DimensionOrientations::AlignedDimensionOrientation;
        let size = sketch.sketch_dimensions()?.add_distance_dimension(&from, &to, along, &at(2.0, 2.0)?, true)?;
        size.parameter()?.set_expression("2")?;
        is_near(from.geometry()?.distance_to(&to.geometry()?)?, length);

        // A design that says its unit leaves nothing to the setting.
        let manager = FusionUnitsManager::of(new.units_manager()?.base());
        manager.set_distance_display_units(DistanceUnits::CentimeterDistanceUnits)?;
        assert_eq!(manager.default_length_units()?, "cm");
        is_near(height(&root, "2")?, 2.0);
        assert_eq!(app.report()?.assumed, [place]);
        // The first document is not a new one, and the caller has given it its unit.
        is_near(height(&app.root()?, "2")?, 0.2);
        assert_eq!(app.report()?.assumed.len(), 1);
    }
    Ok(())
}

/// The first bodies of two documents have the same number. A design file gets an error when it mixes them up.
#[test]
fn things_of_two_documents_do_not_mix() -> Result<()> {
    let (app, root) = empty()?;
    let mine = body(&root, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    let second = Application::get(&app)?.documents()?.add(DESIGN, true, None)?;
    let other = design_of(&second)?.root_component()?;
    body(&other, [0.0, 0.0, 2.0, 2.0], 1.0)?;
    let (features, target) = (other.features()?, other.b_rep_bodies()?.item(0)?);

    let refuses = |object: &Base, name: &str, values: &[Value]| {
        let error = table::call_method(object, name, values, &[]).unwrap_err();
        assert_eq!(
            (error.fault, error.text.contains("a BRepBody of another document")),
            (Fault::Missing, true),
            "{name}"
        );
    };
    refuses(features.remove_features()?.base(), "add", &[mine.as_value()]);
    let combines = features.combine_features()?;
    let tools = all_of(&[mine.clone()])?;
    refuses(combines.base(), "createInput", &[target.as_value(), tools.as_value()]);
    refuses(combines.base(), "add", &[combines.create_input(&target, &tools)?.as_value()]);
    let extrudes = features.extrude_features()?;
    let profile = sketch(&other, &[[0.0, 0.0, 1.0, 1.0]])?.profiles()?.item(0)?;
    let cut = extrudes.create_input(&profile, FeatureOperations::CutFeatureOperation)?;
    table::set_property(cut.base(), "participantBodies", &Value::List(vec![mine.as_value()]))?;
    refuses(extrudes.base(), "add", &[cut.as_value()]);
    assert_eq!((root.b_rep_bodies()?.count()?, other.b_rep_bodies()?.count()?), (1, 1));
    // A list can hold itself.
    let endless = ObjectCollection::create()?;
    endless.add(&endless)?;
    endless.add(&mine)?;
    refuses(combines.base(), "createInput", &[target.as_value(), endless.as_value()]);
    // A token is good in its own document.
    let design = |part: &Component| part.parent_design();
    assert_eq!(design(&root)?.find_entity_by_token(&mine.entity_token()?)?.len(), 1);
    assert_eq!(design(&other)?.find_entity_by_token(&mine.entity_token()?)?.len(), 0);
    let face = target.faces()?.item(0)?;
    assert_eq!(design(&other)?.find_entity_by_token(&face.entity_token()?)?.len(), 1);
    assert_eq!(design(&root)?.find_entity_by_token(&face.entity_token()?)?.len(), 0);

    // Points belong to nobody, and a cast only looks.
    let place = Point3D::create(0.5, 0.5, 0.5)?;
    assert_eq!(mine.point_containment(&place)?, target.point_containment(&place)?);
    let cast = table::call_static(&app, BRepBody::class(), "cast", &[mine.as_value()], &[])?;
    assert_eq!(cast, mine.as_value());
    // What has no object belongs to the document in front.
    let temporary = table::call_static(&app, TemporaryBRepManager::class(), "get", &[], &[])?;
    let Value::Object(temporary) = temporary else { panic!("{temporary:?}") };
    table::call_method(&temporary, "copy", &[target.as_value()], &[])?;
    refuses(&temporary, "copy", &[mine.as_value()]);
    Ok(())
}

#[test]
fn a_closed_document_is_gone() -> Result<()> {
    let (app, root) = empty()?;
    let application = Application::get(&app)?;
    let (documents, first) = (application.documents()?, application.active_document()?);
    let lid = body(&root, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    app.say("first".to_string())?;
    let second = documents.add(DESIGN, true, None)?;
    let third = documents.add(DESIGN, true, None)?;
    second.activate()?;

    assert!(second.close(true).is_err(), "it was never saved");
    assert!(second.close(false)?);
    // It was second, third, second: now it is the third one.
    assert_eq!((documents.count()?, application.active_document()?), (2, third.clone()));
    assert_eq!((second.is_valid()?, third.is_valid()?, application.is_valid()?), (false, true, true));
    assert!(second.name().is_err() && second.activate().is_err() && second.close(false).is_err());

    assert!(first.close(false)?);
    assert_eq!((lid.is_valid()?, application.active_document()?), (false, third.clone()));
    assert_eq!(lid.volume().unwrap_err().fault, Fault::Refused);
    // What was said and found there is not forgotten.
    app.say("last".to_string())?;
    let report = app.report()?;
    assert_eq!(report.said, ["first", "last"]);
    assert!(report.refused.iter().any(|text| text == "the document \"Untitled\" is closed"), "{:?}", report.refused);

    // Fusion never stands without a document.
    assert!(third.close(false)?);
    let new = application.active_document()?;
    assert_eq!((documents.count()?, new == third, new.name()?.as_str()), (1, false, "Untitled"));
    assert_eq!(design_of(&new)?.root_component()?.b_rep_bodies()?.count()?, 0);
    Ok(())
}

/// The objects of a design file can hold each other for ever, and so its Fusion. The solids have to go all the same, also
/// those that only the history still has.
#[test]
fn a_cleared_fusion_keeps_no_solids() -> Result<()> {
    let (app, root) = empty()?;
    let second = Application::get(&app)?.documents()?.add(DESIGN, true, None)?;
    let roots = [root, design_of(&second)?.root_component()?];
    let first_shape = |root: &Component| {
        root.base().app()?.read(|session| {
            let body = session.component(session.root())?.bodies[0];
            Ok(Rc::downgrade(&session.body(body)?.shape))
        })
    };
    let mut shapes = Vec::new();
    for root in &roots {
        body(root, [0.0, 0.0, 2.0, 2.0], 1.0)?;
        shapes.push(first_shape(root)?);
        block(root, [0.0, 0.0, 1.0, 1.0], 1.0, CutFeatureOperation, None)?;
        shapes.push(first_shape(root)?);
    }
    assert!(shapes.iter().all(|shape| shape.upgrade().is_some()));

    app.clear();
    assert!(shapes.iter().all(|shape| shape.upgrade().is_none()));
    for root in &roots {
        assert_eq!(root.b_rep_bodies()?.count()?, 0);
    }
    Ok(())
}
