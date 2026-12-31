// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the designs out of SVG drawings share.

use echoes_kernel::{
    Body, Matrix, Result, Shapes,
    file::svg::{self, Svg},
    join, moved,
    solid::{Extrude, extrude},
};

/// The shapes of an element or a layer of the file.
pub(super) fn only(text: &str, name: &str) -> Result<Svg> {
    Ok(svg::read(text.as_bytes(), &svg::Way { only: Some(name.into()), ..svg::Way::default() })?)
}

/// Everything that is painted, pushed up from one height to another and put in its place, as one body; and its area.
pub(super) fn raised(shapes: &mut Shapes, svg: &Svg, [start, end]: [f64; 2], place: &Matrix) -> Result<(Body, f64)> {
    let mut size = 0.0;
    let mut plates = Vec::new();
    for drawn in &svg.shapes {
        for area in drawn.areas()? {
            let step = Extrude { place: area.place, borders: &area.borders, start, end, taper: [0.0; 2], solid: true };
            plates.push(extrude(shapes, &step)?);
            size += area.size;
        }
    }
    let one = join(shapes, &plates.iter().collect::<Vec<_>>())?;
    Ok((moved(shapes, &one, place)?, size))
}
