// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A body from a table of heights and from a picture against OpenCascade, OpenSCAD and formulas.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::Shapes;
use feature::{Floor, Heights, Pixels, heights_facets, heights_smooth, picture_heights};
use judged::Case;
use num::Result;

fn floor(case: &Case) -> Floor {
    let word = case.word("floor");
    match word.parse() {
        Ok(z) => Floor::At(z),
        Err(_) => Floor::Openscad,
    }
}

fn picture(case: &Case) -> Result<Vec<Vec<f64>>> {
    let (width, height) = (case.number("width") as usize, case.number("height") as usize);
    let dots = case.rows("dots");
    let invert = case.number("invert") > 0.5;
    if case.number("colours") > 0.5 {
        let dots: Vec<[u8; 3]> = dots.iter().map(|d| [d[0] as u8, d[1] as u8, d[2] as u8]).collect();
        picture_heights(width, height, Pixels::Colours(&dots), 100.0, invert)
    } else {
        let dots: Vec<u8> = dots.iter().flatten().map(|&d| d as u8).collect();
        picture_heights(width, height, Pixels::Grey(&dots), 100.0, invert)
    }
}

#[test]
fn openscad_heights() {
    judged::compare("openscad_heights", |case| {
        let mut shapes = Shapes::default();
        let body = if case.name.starts_with("picture") {
            let rows = picture(case)?;
            let table = Heights { rows: &rows, cell: [1.0, 1.0], floor: Floor::Openscad, centred: false };
            heights_facets(&mut shapes, &table)?
        } else {
            let rows = case.rows("rows");
            let table = Heights {
                rows: &rows,
                cell: case.two("cell"),
                floor: floor(case),
                centred: case.number("centred") > 0.5,
            };
            if case.name.starts_with("smooth") {
                heights_smooth(&mut shapes, &table)?
            } else {
                heights_facets(&mut shapes, &table)?
            }
        };
        ours::body(&shapes, &body)
    });
}
