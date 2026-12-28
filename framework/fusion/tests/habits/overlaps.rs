// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies that take up the same room.

use super::*;

/// The names of both, the box of the shared room in centimetres, and its volume.
type Hit = (String, String, [[f64; 3]; 2], f64);

fn hits(app: &App, entities: &[Base]) -> Result<Vec<Hit>> {
    let input = app.root()?.parent_design()?.create_interference_input(&all_of(entities)?)?;
    assert!(!input.are_coincident_faces_included()?);
    found(app, &input)
}

fn found(app: &App, input: &InterferenceInput) -> Result<Vec<Hit>> {
    let design = app.root()?.parent_design()?;
    let name = |entity: Base| match BRepBody::cast(&entity) {
        Some(body) => body.name(),
        None => Occurrence::of(&entity).name(),
    };
    let rounded = |value: f64| (value * 1e9).round() / 1e9 + 0.0;
    let results = design.analyze_interference(input)?.all()?;
    results
        .iter()
        .map(|result| {
            let body = result.interference_body()?;
            let span = body.bounding_box()?;
            let span = [xyz(&span.min_point()?)?.map(rounded), xyz(&span.max_point()?)?.map(rounded)];
            Ok((name(result.entity_one()?)?, name(result.entity_two()?)?, span, rounded(body.volume()?)))
        })
        .collect()
}

/// The first corner of the shared room at (3, 0, 0), as tests check Fusion's own: a cube of 1 cm in
/// common, a gap, and faces that touch.
#[test]
fn each_pair_that_shares_room_is_found_once() -> Result<()> {
    let (app, root) = empty()?;
    let long = body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
    let over = body(&root, [3.0, 0.0, 6.0, 1.0], 2.0)?;
    let far = body(&root, [6.5, 0.0, 7.0, 1.0], 1.0)?;
    let beside = body(&root, [0.0, 1.0, 4.0, 2.0], 1.0)?;
    let all = [&long, &over, &far, &beside].map(|body| body.base().clone());
    let shared = [[3.0, 0.0, 0.0], [4.0, 1.0, 1.0]];
    assert_eq!(hits(&app, &all)?, [("Body1".into(), "Body2".into(), shared, 1.0)]);
    assert_eq!(hits(&app, &all[1..])?, []);
    assert_eq!((root.b_rep_bodies()?.count()?, root.features()?.count()?), (4, 4));
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

/// The bodies of one occurrence overlap among each other, which does not count.
#[test]
fn an_occurrence_is_compared_where_it_stands() -> Result<()> {
    let (app, root) = empty()?;
    let matrix = Matrix3D::create()?;
    matrix.set_translation(&Vector3D::create(3.0, 0.0, 0.0)?)?;
    let case = root.occurrences()?.add_new_component(&matrix)?;
    for right in [1.0, 2.0] {
        body(&case.component()?, [0.0, 0.0, right, 1.0], 1.0)?;
    }
    let plate = body(&root, [0.0, 0.0, 3.5, 1.0], 1.0)?;
    let hit = ("Body1".into(), "Component1:1".into(), [[3.0, 0.0, 0.0], [3.5, 1.0, 1.0]], 0.5);
    let both = [plate.base().clone(), case.base().clone()];
    assert_eq!(hits(&app, &both)?, [hit.clone(), hit]);
    assert_eq!(hits(&app, &both[1..])?, []);
    Ok(())
}

/// Three blocks beside each other, 4 and 3 cm long at the side where they touch, 1 and 2 cm high, a fourth that has 0.5 cm
/// of the first one, and a fifth at an edge of the first.
#[test]
fn faces_that_touch_count_when_asked_for() -> Result<()> {
    let (app, root) = empty()?;
    let blocks = [
        ([0.0, 0.0, 4.0, 1.0], 1.0),
        ([1.0, 1.0, 4.0, 2.0], 2.0),
        ([4.0, 1.0, 5.0, 3.0], 1.0),
        ([-1.0, 0.0, 0.5, 1.0], 1.0),
        ([4.0, -1.0, 5.0, 0.0], 1.0),
    ];
    let blocks = blocks.into_iter().map(|(rectangle, height)| Ok(body(&root, rectangle, height)?.base().clone()));
    let input = root.parent_design()?.create_interference_input(&all_of(&blocks.collect::<Result<Vec<Base>>>()?)?)?;
    let hit = |one: &str, two: &str, span, volume| -> Hit { (one.into(), two.into(), span, volume) };
    let shared = hit("Body1", "Body4", [[0.0; 3], [0.5, 1.0, 1.0]], 0.5);
    assert_eq!(found(&app, &input)?, [shared.clone()]);
    assert_eq!(app.report()?.assumed, [""; 0]);

    input.set_are_coincident_faces_included(true)?;
    let touching = [
        hit("Body1", "Body2", [[1.0, 1.0, 0.0], [4.0, 1.0, 1.0]], 0.0),
        shared,
        hit("Body2", "Body3", [[4.0, 1.0, 0.0], [4.0, 2.0, 1.0]], 0.0),
    ];
    assert_eq!(found(&app, &input)?, touching);
    let results = root.parent_design()?.analyze_interference(&input)?;
    for (number, area, solid) in [(0, 3.0, false), (1, 4.0, true), (2, 1.0, false)] {
        let body = results.item(number)?.interference_body()?;
        assert_eq!(((body.area()? * 1e9).round() / 1e9, body.is_solid()?), (area, solid));
    }
    assert_eq!(app.report()?.assumed.len(), 1);
    assert_eq!(root.b_rep_bodies()?.count()?, 5);
    Ok(())
}

#[test]
fn what_cannot_interfere_is_refused() -> Result<()> {
    let (app, root) = empty()?;
    let design = app.root()?.parent_design()?;
    let sketch = design.create_interference_input(&all_of(&[sketch(&root, &[])?])?)?;
    let refused = design.analyze_interference(&sketch).unwrap_err();
    assert_eq!(refused.text, "an interference takes bodies and occurrences, not a Sketch");
    Ok(())
}
