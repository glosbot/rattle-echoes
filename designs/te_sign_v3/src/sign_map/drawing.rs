// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The strokes in full size, and the size of the sign beside them.

use super::feet::feet_and_inches;
use super::sheet;
use crate::artwork::{LINES, Size};
use crate::layer::draw as deferred;
use cad::*;

/// What is written beside the drawing.
#[derive(Clone, Copy, Debug)]
pub struct Notes {
    /// The size of the sign, with a title.
    pub size: bool,
    /// The page of the build book, which has a title of its own.
    pub page: bool,
}

/// How far the dimensions stand away from the sign, in millimetres.
const AWAY: f64 = 150.0;

/// Draws the map of the sign with its lower left corner in the origin. Gives the sketch with the strokes.
pub fn draw(component: &Component, size: Size, notes: Notes) -> Result<Sketch> {
    let sketches = component.sketches()?;
    let strokes = sketches.add(&component.x_y_construction_plane()?)?;
    strokes.set_name("TE_Sign_v3")?;
    deferred(&strokes, || {
        let lines = strokes.sketch_curves()?.sketch_lines()?;
        for (from, to) in LINES {
            lines.add_by_two_points(&on_ground(size.place(from)), &on_ground(size.place(to)))?;
        }
        Ok(())
    })?;

    if notes.size {
        let sketch = sketches.add(&component.x_y_construction_plane()?)?;
        sketch.set_name("TE_Sign_GT_Map")?;
        dimensions(&sketch, size)?;
        if !notes.page {
            title(&sketch, size)?;
        }
    }
    if notes.page {
        sheet::draw(component, size)?;
    }
    Ok(strokes)
}

/// A point of the sign in the plane XY.
pub fn on_ground(at: (f64, f64)) -> Point3D {
    point(mm(at.0), mm(at.1), 0.0)
}

/// A box around the sign with its width and its height. They only show the size, they do not drive it.
fn dimensions(sketch: &Sketch, size: Size) -> Result<()> {
    let lines = sketch.sketch_curves()?.sketch_lines()?;
    let sides = lines.add_two_point_rectangle(&on_ground((0.0, 0.0)), &on_ground((size.width, size.height)))?;
    for i in 0..sides.count()? {
        sides.item(i)?.set_is_construction(true)?;
    }
    // The four sides are the lower, the right, the upper and the left one.
    let (bottom, left) = (sides.item(0)?, sides.item(3)?);
    let dimensions = sketch.sketch_dimensions()?;
    let width = dimensions.add_distance_dimension(
        &bottom.start_sketch_point()?,
        &bottom.end_sketch_point()?,
        DimensionOrientations::HorizontalDimensionOrientation,
        &point(mm(size.width) / 2.0, -mm(AWAY), 0.0),
    )?;
    let height = dimensions.add_distance_dimension(
        &left.start_sketch_point()?,
        &left.end_sketch_point()?,
        DimensionOrientations::VerticalDimensionOrientation,
        &point(-mm(AWAY), mm(size.height) / 2.0, 0.0),
    )?;
    width.set_is_driving(false)?;
    height.set_is_driving(false)
}

/// The title below the dimension of the width.
fn title(sketch: &Sketch, size: Size) -> Result<()> {
    let title = format!(
        "TE SIGN - GT MAP\n{}\nTrace only ({} centerline segments) - CNC cut / review map, no thickness",
        measured(size),
        LINES.len()
    );
    let texts = sketch.sketch_texts()?;
    let text = texts.create_input2(&title, 6.0)?;
    text.set_as_multi_line(
        &point(0.0, -mm(AWAY) - 40.0, 0.0),
        &point(mm(size.width), -mm(AWAY) - 5.0, 0.0),
        HorizontalAlignments::LeftHorizontalAlignment,
        VerticalAlignments::TopVerticalAlignment,
        0.0,
    )?;
    texts.add(&text)?;
    Ok(())
}

/// The lines of a title block with the size of the sign.
pub fn measured(size: Size) -> String {
    let line = |what: &str, length: f64| format!("GT {what}: {} = {length:.2} mm", feet_and_inches(length));
    format!("{}\n{}", line("width  (L-R)", size.width), line("height (U-D)", size.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_in_both_units() {
        let size = Size { width: 1972.6274999999998, height: 2509.52 };
        assert_eq!(
            measured(size),
            "GT width  (L-R): 6'-5 21/32\" = 1972.63 mm\nGT height (U-D): 8'-2 13/16\" = 2509.52 mm"
        );
    }
}
