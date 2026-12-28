// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies that a model puts together by hand, the way designs do it: a border goes with the normal of its plane, and the
//! face looks against it.

use super::*;
use num::Vec3;

/// The corner of a cube of 1 cm: three small faces and a slanted one, all bordered counterclockwise from outside.
const CORNERS: [[f64; 3]; 4] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
const FACES: [[usize; 3]; 4] = [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];

fn made(app: &App, faces: &[[usize; 3]], healing: bool) -> Result<Option<BRepBody>> {
    let whole = BRepBodyDefinition::create(app)?;
    whole.set_do_full_healing(healing)?;
    let mut corners = Vec::new();
    for [x, y, z] in CORNERS {
        corners.push(whole.create_vertex_definition(&Point3D::create(x, y, z)?)?);
    }
    let mut edges: Vec<([usize; 2], BRepEdgeDefinition)> = Vec::new();
    let shell = whole.lump_definitions()?.add()?.shell_definitions()?.add()?;
    for face in faces {
        let [a, b, c] = face.map(|i| Vec3::new(CORNERS[i][0], CORNERS[i][1], CORNERS[i][2]));
        let normal = (b - a).cross(c - a);
        let normal = Vector3D::create(normal.x, normal.y, normal.z)?;
        let plane = Plane::create(&corners[face[0]].position()?, &normal)?;
        let sides = shell.face_definitions()?.add(&plane, true)?.loop_definitions()?.add()?;
        for i in 0..3 {
            let (from, to) = (face[i], face[(i + 1) % 3]);
            let ends = [from.min(to), from.max(to)];
            let edge = match edges.iter().find(|(known, _)| *known == ends) {
                Some((_, edge)) => edge.clone(),
                None => {
                    let line = Line3D::create(&corners[from].position()?, &corners[to].position()?)?;
                    let edge = whole.create_edge_definition_by_curve(&corners[from], &corners[to], &line)?;
                    edges.push((ends, edge.clone()));
                    edge
                }
            };
            let opposed = edge.field::<BRepVertexDefinition>("_startVertex")? != corners[from];
            sides.b_rep_co_edge_definitions()?.add(&edge, opposed)?;
        }
    }
    whole.create_body()
}

#[test]
fn closed_faces_make_a_solid() -> Result<()> {
    let (app, root) = empty()?;
    // From outside and from inside
    let inwards = FACES.map(|[a, b, c]| [a, c, b]);
    for faces in [FACES, inwards] {
        let body = made(&app, &faces, false)?.expect("the faces fit");
        assert_eq!((body.is_solid()?, body.faces()?.count()?, body.edges()?.count()?), (true, 4, 6));
        // By hand: a sixth of the cube, three halves of a square and a triangle with sides of the root of 2
        let size = body.physical_properties()?;
        assert!((size.volume()? - 1.0 / 6.0).abs() < 1e-12);
        assert!((size.area()? - (3.0 + 3f64.sqrt()) / 2.0).abs() < 1e-12);
        // It is temporary: no component has it
        assert_eq!(body.parent_component()?, None);
    }
    assert_eq!(root.b_rep_bodies()?.count()?, 0);
    Ok(())
}

#[test]
fn faces_that_look_to_different_sides_need_healing() -> Result<()> {
    let (app, _) = empty()?;
    let mut faces = FACES;
    faces[3].reverse();
    assert!(made(&app, &faces, false)?.is_none());
    assert!(app.report()?.refused.iter().any(|text| text.contains("look to different sides")));
    let body = made(&app, &faces, true)?.expect("healing turns the face");
    assert!(body.is_solid()? && (body.volume()? - 1.0 / 6.0).abs() < 1e-12);
    Ok(())
}

#[test]
fn an_open_body_is_a_surface() -> Result<()> {
    let (app, _) = empty()?;
    let body = made(&app, &FACES[..3], true)?.expect("the faces fit");
    assert_eq!((body.is_solid()?, body.faces()?.count()?), (false, 3));
    assert!((body.physical_properties()?.area()? - 1.5).abs() < 1e-12);
    Ok(())
}
