// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Tokens of faces and edges: what designs compare to learn whether two parts are the same, and find them by again.

use super::*;

/// The parts of a list with their tokens.
fn tokens<L: Collection>(list: &L, token: impl Fn(&L::Part) -> Result<String>) -> Result<Vec<String>> {
    list.all()?.iter().map(token).collect()
}

/// The face beyond an edge is found by comparing the tokens of the two faces there with that of the face itself.
#[test]
fn the_faces_of_an_edge_have_the_tokens_of_the_faces_of_the_body() -> Result<()> {
    let (_app, root) = empty()?;
    let block = body(&root, [0.0, 0.0, 3.0, 2.0], 1.0)?;
    let faces = tokens(&block.faces()?, BRepFace::entity_token)?;
    let edges = tokens(&block.edges()?, BRepEdge::entity_token)?;
    let mut different: Vec<&String> = faces.iter().chain(&edges).collect();
    different.sort();
    different.dedup();
    assert_eq!(different.len(), 6 + 12);

    let top = block.faces()?.item(0)?;
    for edge in top.edges()?.all()? {
        let beside = tokens(&edge.faces()?, BRepFace::entity_token)?;
        assert_eq!(beside.len(), 2);
        assert_eq!(beside.iter().filter(|&token| *token == faces[0]).count(), 1);
        assert!(beside.iter().all(|token| faces.contains(token)));
    }
    Ok(())
}

#[test]
fn a_face_and_an_edge_are_found_by_their_tokens() -> Result<()> {
    let (_app, root) = empty()?;
    let place = Matrix3D::create()?;
    place.set_translation(&Vector3D::create(5.0, 0.0, 0.0)?)?;
    let part = root.occurrences()?.add_new_component(&place)?;
    let own = body(&part.component()?, [0.0, 0.0, 3.0, 2.0], 1.0)?;
    let seen = own.create_for_assembly_context(&part)?;
    let design = root.parent_design()?;
    let mut all = Vec::new();
    for body in [&own, &seen] {
        let (face, edge) = (body.faces()?.item(3)?, body.edges()?.item(7)?);
        for (token, thing) in [(face.entity_token()?, face.base()), (edge.entity_token()?, edge.base())] {
            assert_eq!(design.find_entity_by_token(&token)?, vec![thing.clone()], "{token}");
            all.push(token);
        }
    }
    all.dedup();
    assert_eq!(all.len(), 4, "a face that is seen through an occurrence is another one");

    // The body is another shape afterwards, and nobody knows which of its faces this one was
    block(&part.component()?, [1.0, 1.0, 4.0, 4.0], 1.0, CutFeatureOperation, Some(&[own.clone()]))?;
    assert_eq!(design.find_entity_by_token(&all[0]).unwrap_err().fault, Fault::Missing);
    own.delete_me()?;
    assert_eq!(design.find_entity_by_token(&all[0])?, []);
    assert_eq!(design.find_entity_by_token(&all[1])?, []);

    for text in ["", "face-000001", "face-000000.1.2", "edge-000001.1.2/at=1,2", "edge-000001.1.2/up"] {
        assert_eq!(design.find_entity_by_token(text)?, [], "{text}");
    }
    Ok(())
}

/// Designs take the tokens of several edges and then round one edge after the other.
#[test]
fn an_edge_is_found_after_its_body_was_changed_elsewhere() -> Result<()> {
    let (app, root) = empty()?;
    let bar = body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
    let design = root.parent_design()?;
    let bottom = |y: f64| -> Result<String> {
        for edge in bar.edges()?.all()? {
            let (_, from, to) = edge.evaluator()?.get_end_points()?;
            let ([a, b, c], [d, e, f]) = (xyz(&from)?, xyz(&to)?);
            if [b, c, e, f] == [y, 0.0, y, 0.0] && a != d {
                return edge.entity_token();
            }
        }
        panic!("the bar has a long edge at the bottom");
    };
    let (front, back) = (bottom(0.0)?, bottom(1.0)?);
    let lengths = |token: &str| -> Result<Vec<f64>> {
        let edges = design.find_entity_by_token(token)?;
        let length = |edge: &Base| Ok((BRepEdge::cast(edge).unwrap().length()? * 1e6).round() / 1e6);
        let mut lengths = edges.iter().map(length).collect::<Result<Vec<f64>>>()?;
        lengths.sort_by(f64::total_cmp);
        Ok(lengths)
    };
    let cut = |rectangle: [f64; 4]| block(&root, rectangle, 1.0, CutFeatureOperation, Some(&[bar.clone()]));

    cut([0.0, 0.0, 1.0, 0.5])?;
    assert_eq!((lengths(&front)?, lengths(&back)?), (vec![3.0], vec![4.0]));
    cut([2.0, 0.0, 2.5, 0.5])?;
    assert_eq!((lengths(&front)?, lengths(&back)?), (vec![1.0, 1.5], vec![4.0]));
    assert_eq!(app.report()?.assumed, [""; 0]);

    cut([0.0, 0.0, 4.0, 0.25])?;
    assert_eq!((lengths(&front)?, lengths(&back)?), (vec![], vec![4.0]));
    assert_eq!(app.report()?.assumed, ["an edge of 'Body1' is gone: nothing runs where its token says"]);
    Ok(())
}
