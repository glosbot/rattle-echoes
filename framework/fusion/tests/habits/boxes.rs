// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The boxes around faces, borders and profiles.

use super::*;

/// The lowest and the highest corner, in centimetres.
fn corners(found: BoundingBox3D) -> Result<[[f64; 3]; 2]> {
    let tidy = |p: [f64; 3]| p.map(|x| (x * 1e8).round() / 1e8 + 0.0);
    Ok([tidy(xyz(&found.min_point()?)?), tidy(xyz(&found.max_point()?)?)])
}

/// A plate with a round hole, 3 cm above the plane of its sketch, in a part that stands 10 cm aside.
#[test]
fn the_box_of_a_face_a_border_and_a_profile() -> Result<()> {
    let (app, root) = empty()?;
    let aside = Matrix3D::create()?;
    aside.set_translation(&Vector3D::create(10.0, 0.0, 0.0)?)?;
    let occurrence = root.occurrences()?.add_new_component(&aside)?;
    let part = occurrence.component()?;
    let sketch = sketch(&part, &[[0.0, 0.0, 6.0, 4.0]])?;
    sketch.sketch_curves()?.sketch_circles()?.add_by_center_radius(&Point3D::create(2.0, 1.5, 0.0)?, 1.0)?;
    let plates = sketch.profiles()?.all()?.into_iter();
    let plate = plates.map(|p| Ok((p.profile_loops()?.count()?, p))).collect::<Result<Vec<_>>>()?;
    let (_, plate) = plate.into_iter().find(|(loops, _)| *loops == 2).expect("a plate with a hole");
    assert_eq!(corners(plate.bounding_box()?)?, [[0.0, 0.0, 0.0], [6.0, 4.0, 0.0]]);

    extrude(&part, &plate, 3.0, NewBodyFeatureOperation, None)?;
    for (body, x) in [(part.b_rep_bodies()?.item(0)?, 0.0), (occurrence.b_rep_bodies()?.item(0)?, 10.0)] {
        let mut found = Vec::new();
        for face in body.faces()?.all()? {
            let own = corners(face.bounding_box()?)?;
            found.push(own);
            // Both rims together are as large as the round wall, and the outer border as a flat face.
            for border in face.loops()?.all()?.iter().filter(|border| border.is_outer().unwrap_or(false)) {
                let border = corners(border.bounding_box()?)?;
                assert!(
                    (0..2).all(|k| border[0][k] == own[0][k] && border[1][k] == own[1][k]),
                    "{border:?} in {own:?}"
                );
            }
        }
        found.sort_by(|a, b| a.partial_cmp(b).expect("numbers"));
        let mut wanted = [
            [[x, 0.0, 0.0], [x + 6.0, 4.0, 0.0]],
            [[x, 0.0, 3.0], [x + 6.0, 4.0, 3.0]],
            [[x, 0.0, 0.0], [x + 6.0, 0.0, 3.0]],
            [[x, 4.0, 0.0], [x + 6.0, 4.0, 3.0]],
            [[x, 0.0, 0.0], [x, 4.0, 3.0]],
            [[x + 6.0, 0.0, 0.0], [x + 6.0, 4.0, 3.0]],
            [[x + 1.0, 0.5, 0.0], [x + 3.0, 2.5, 3.0]],
        ];
        wanted.sort_by(|a, b| a.partial_cmp(b).expect("numbers"));
        assert_eq!(found, wanted);
    }
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

/// A plate that stands 0.1 + 0.2 cm high, which is a little more than 0.3 for a computer. A design that asks for all edges
/// up to 0.3 cm means the four at its foot.
#[test]
fn the_box_of_an_edge_can_be_compared_with_its_height() -> Result<()> {
    let (_app, root) = empty()?;
    let up = Matrix3D::create()?;
    up.set_translation(&Vector3D::create(0.0, 0.0, 0.1 + 0.2)?)?;
    let occurrence = root.occurrences()?.add_new_component(&up)?;
    let part = occurrence.component()?;
    let plate = sketch(&part, &[[0.0, 0.0, 6.0, 4.0]])?.profiles()?.item(0)?;
    extrude(&part, &plate, 1.0, NewBodyFeatureOperation, None)?;
    let edges = occurrence.b_rep_bodies()?.item(0)?.edges()?.all()?;
    let heights = edges.iter().map(|edge| edge.bounding_box()?.max_point()?.z()).collect::<Result<Vec<_>>>()?;
    assert_eq!(heights.iter().filter(|z| **z <= 0.3).count(), 4, "{heights:?}");
    Ok(())
}
