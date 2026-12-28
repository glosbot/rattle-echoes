// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Which number each of the bodies has that one extrude makes of areas that do not touch.

use super::*;

/// One extrude of all the rectangles: for each body, in the order of their numbers, the place of its rectangle in the
/// drawing, counted from 1. And what the build had to assume.
fn numbers(rectangles: &[[f64; 4]]) -> Result<(Vec<usize>, Vec<String>)> {
    let (app, root) = empty()?;
    let profiles = sketch(&root, rectangles)?.profiles()?.all()?;
    // The areas in the order of the drawing, whatever order the sketch lists them in.
    let mut areas = Vec::new();
    for [left, ..] in rectangles {
        for profile in &profiles {
            if (profile.bounding_box()?.min_point()?.x()? - left).abs() < 1e-6 {
                areas.push(profile.clone());
            }
        }
    }
    assert_eq!(areas.len(), rectangles.len());
    let made = extrude(&root, &all_of(&areas)?, 1.0, NewBodyFeatureOperation, None)?.bodies()?;
    let mut places = Vec::new();
    for body in made.all()? {
        let left = body.bounding_box()?.min_point()?.x()?;
        places
            .extend(rectangles.iter().position(|rectangle| (rectangle[0] - left).abs() < 1e-6).map(|place| place + 1));
    }
    Ok((places, app.report()?.assumed))
}

/// Squares of one size in a row.
fn squares(count: usize) -> Vec<[f64; 4]> {
    (0..count).map(|i| 2.0 * i as f64).map(|x| [x, 0.0, x + 1.0, 1.0]).collect()
}

/// Read from the names of the bodies in STEP files of Fusion: 24 parts of 8 October 2026, 10:45, and 20 parts of the
/// same day, 14:03. Both are equal rectangles, drawn in the order 1, 2, 3, ... around a loop.
#[test]
fn equal_bodies_of_one_extrude_have_the_numbers_of_fusion() -> Result<()> {
    let of_24 = [23, 21, 19, 17, 15, 13, 12, 10, 8, 6, 4, 2, 3, 5, 7, 9, 11, 1, 14, 16, 18, 20, 22, 24];
    let of_20 = [19, 17, 15, 13, 11, 10, 8, 6, 4, 2, 3, 5, 7, 9, 1, 12, 14, 16, 18, 20];
    assert_eq!(numbers(&squares(24))?, (of_24.to_vec(), vec![]));
    assert_eq!(numbers(&squares(20))?, (of_20.to_vec(), vec![]));
    Ok(())
}

/// No file of Fusion shows these, so the build says that the order is assumed.
#[test]
fn an_order_that_no_file_shows_is_said() -> Result<()> {
    let rule = "the order of the bodies of one extrude: seen only for equal areas, and for a multiple of four";
    assert_eq!(numbers(&squares(1))?, (vec![1], vec![]));
    assert_eq!(numbers(&squares(2))?, (vec![1, 2], vec![rule.to_string()]));
    assert_eq!(numbers(&squares(6))?, (vec![5, 1, 2, 3, 4, 6], vec![rule.to_string()]));
    let sizes = [[0.0, 0.0, 1.0, 1.0], [3.0, 0.0, 6.0, 1.0], [9.0, 0.0, 11.0, 1.0]];
    assert_eq!(numbers(&sizes)?, (vec![2, 3, 1], vec![rule.to_string()]), "from large to small");
    Ok(())
}
