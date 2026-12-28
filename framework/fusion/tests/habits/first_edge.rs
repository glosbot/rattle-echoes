// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! With which edge the list of the edges of a face begins. The squares stand in meshes that came out of Fusion.

use super::*;

/// The sides of a face, in the order of its edges.
fn sides(face: &BRepFace) -> Result<Vec<&'static str>> {
    let centre = xyz(&face.centroid()?)?;
    let side = |edge: BRepEdge| {
        let [start, end] = [xyz(&edge.start_vertex()?.geometry()?)?, xyz(&edge.end_vertex()?.geometry()?)?];
        let [x, y] = [0, 1].map(|axis| (start[axis] + end[axis]) / 2.0 - centre[axis]);
        Ok(match (x.abs() > y.abs(), x > 0.0, y > 0.0) {
            (true, false, _) => "left",
            (true, true, _) => "right",
            (false, _, false) => "front",
            (false, _, true) => "back",
        })
    };
    face.edges()?.all()?.into_iter().map(side).collect()
}

/// The highest face of the last body. Without a history there is no step that could be asked for its end.
fn top_of_last(root: &Component) -> Result<BRepFace> {
    let body = root.b_rep_bodies()?.all()?.pop().expect("a body");
    let faces = body.faces()?.all()?.into_iter().map(|face| Ok((face.centroid()?.z()?, face)));
    let faces = faces.collect::<Result<Vec<_>>>()?;
    Ok(faces.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).expect("a face").1)
}

/// The first side of the top of each square, column by column from the left, each from the front to the back. The squares
/// are drawn in the same order in one sketch.
fn grid(count: usize, design_type: DesignTypes) -> Result<Vec<&'static str>> {
    let (_, root) = empty()?;
    root.parent_design()?.set_design_type(design_type)?;
    let places: Vec<[f64; 2]> =
        (0..count).flat_map(|column| (0..count).map(move |row| [column as f64, row as f64])).collect();
    let drawn = sketch(&root, &places.iter().map(|[x, y]| [*x, *y, x + 1.0, y + 1.0]).collect::<Vec<_>>())?;
    let mut first = vec![""; places.len()];
    for (height, profile) in drawn.profiles()?.all()?.iter().enumerate() {
        extrude(&root, profile, 1.0 + height as f64, NewBodyFeatureOperation, None)?;
        let top = top_of_last(&root)?;
        let [x, y, _] = xyz(&top.centroid()?)?;
        let at = places.iter().position(|place| (place[0] + 0.5 - x).hypot(place[1] + 0.5 - y) < 1e-9);
        first[at.expect("a square of the grid")] = sides(&top)?[0];
    }
    Ok(first)
}

#[test]
fn a_rectangle_alone_begins_at_the_line_that_closes_it() -> Result<()> {
    let (_, root) = empty()?;
    block(&root, [3.0, -2.0, 5.0, 4.0], 1.0, NewBodyFeatureOperation, None)?;
    let top = top_of_last(&root)?;
    assert_eq!(sides(&top)?, ["left", "front", "right", "back"]);
    assert_eq!(top.loops()?.item(0)?.edges()?.all()?, top.edges()?.all()?);
    Ok(())
}

/// A step that also takes two squares that touch, and so has fewer outlines than areas, changes nothing for the rectangle
/// that stands alone. It is drawn from each of its corners, so that it closes at each side once.
#[test]
fn a_rectangle_alone_keeps_its_first_edge_beside_others_that_touch() -> Result<()> {
    let mut begun = Vec::new();
    for alone in [[5.0, 0.0, 8.0, 2.0], [8.0, 0.0, 5.0, 2.0], [5.0, 2.0, 8.0, 0.0], [8.0, 2.0, 5.0, 0.0]] {
        let first = |touching: &[[f64; 4]]| -> Result<&'static str> {
            let (_, root) = empty()?;
            let areas = sketch(&root, &[touching, &[alone]].concat())?.profiles()?.all()?;
            extrude(&root, &all_of(&areas)?, 1.0, NewBodyFeatureOperation, None)?;
            for body in root.b_rep_bodies()?.all()? {
                for face in body.faces()?.all()? {
                    let [x, _, z] = xyz(&face.centroid()?)?;
                    if x > 5.0 && z > 0.99 {
                        return Ok(sides(&face)?[0]);
                    }
                }
            }
            panic!("the rectangle has no top")
        };
        let side = first(&[])?;
        assert_eq!(first(&[[0.0, 0.0, 1.0, 1.0], [1.0, 0.0, 2.0, 1.0]])?, side);
        begun.push(side);
    }
    begun.sort();
    begun.dedup();
    assert!(begun.len() > 1, "all begin at the same side, so the test shows nothing");
    Ok(())
}

/// Opposite to the edge that a square drawn later has in common with it, the last of them.
#[test]
fn a_square_among_others_begins_opposite_to_the_last_line() -> Result<()> {
    let nine = ["left", "left", "left", "left", "left", "left", "front", "front", "left"];
    for kind in [DesignTypes::ParametricDesignType, DesignTypes::DirectDesignType] {
        assert_eq!(grid(2, kind)?, ["left", "left", "front", "left"]);
        assert_eq!(grid(3, kind)?, nine);
    }
    Ok(())
}
