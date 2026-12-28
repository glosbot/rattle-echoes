// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The page of the build book: the numbers S01 to S73 beside their strokes, two large dimensions, a bar for the scale, a
//! title block and a frame around all. Lengths are in millimetres, texts too.

use super::drawing::{measured, on_ground};
use super::feet::feet_and_inches;
use super::labels::labels;
use crate::artwork::{LINES, Size};
use crate::layer::draw as deferred;
use crate::plane::{Point, distance};
use cad::python::sum;
use cad::*;

/// How far the dimension lines stand away from the sign.
const AWAY: f64 = 180.0;
/// The lines that lead to a dimension leave a gap at the sign and go on a little behind the dimension.
const GAP: f64 = 25.0;
/// The length of an arrowhead.
const ARROW: f64 = 35.0;
/// The height of the letters of a dimension.
const DIMENSION_LETTERS: f64 = 45.0;
/// The bar that shows the scale lies so far below the sign.
const SCALE_AT: f64 = -430.0;
/// The size of the title block.
const TITLE_BLOCK: (f64, f64) = (1800.0, 640.0);

/// Draws the page.
pub fn draw(component: &Component, size: Size) -> Result<()> {
    let sketch = component.sketches()?.add(&component.x_y_construction_plane()?)?;
    sketch.set_name("TE_Sign_Build_Book")?;
    deferred(&sketch, || {
        let page = Page { lines: sketch.sketch_curves()?.sketch_lines()?, texts: sketch.sketch_texts()? };
        for (number, (x, y)) in (1..).zip(labels(size)) {
            page.text(&format!("S{number:02}"), (x - 50.0, y - 20.0), (100.0, 40.0), 30.0, CENTRE)?;
        }
        page.width(size)?;
        page.height(size)?;
        page.scale()?;
        page.title_block(size)?;
        page.frame(size)
    })
}

/// Where a text stands in its box.
type Alignment = (HorizontalAlignments, VerticalAlignments);
const CENTRE: Alignment =
    (HorizontalAlignments::CenterHorizontalAlignment, VerticalAlignments::MiddleVerticalAlignment);
const LEFT: Alignment = (HorizontalAlignments::LeftHorizontalAlignment, VerticalAlignments::MiddleVerticalAlignment);
const RIGHT: Alignment = (HorizontalAlignments::RightHorizontalAlignment, VerticalAlignments::MiddleVerticalAlignment);
const TOP_LEFT: Alignment = (HorizontalAlignments::LeftHorizontalAlignment, VerticalAlignments::TopVerticalAlignment);

/// The sketch while it is drawn.
struct Page {
    lines: SketchLines,
    texts: SketchTexts,
}

impl Page {
    fn line(&self, from: Point, to: Point) -> Result<()> {
        self.lines.add_by_two_points(&on_ground(from), &on_ground(to))?.set_is_construction(false)
    }

    /// The lines from each point to the next.
    fn path(&self, points: &[Point]) -> Result<()> {
        points.windows(2).try_for_each(|pair| self.line(pair[0], pair[1]))
    }

    /// A text in a box. `at` is the lower left corner of the box, `letters` the height of a letter.
    fn text(&self, text: &str, at: Point, size: (f64, f64), letters: f64, alignment: Alignment) -> Result<()> {
        let input = self.texts.create_input2(text, mm(letters))?;
        let far = (at.0 + size.0, at.1 + size.1);
        input.set_as_multi_line(&on_ground(at), &on_ground(far), alignment.0, alignment.1, 0.0)?;
        self.texts.add(&input)?;
        Ok(())
    }

    /// An arrowhead that points along `(dx, dy)`, a step of length 1.
    fn arrowhead(&self, (x, y): Point, (dx, dy): (f64, f64)) -> Result<()> {
        let (side_x, side_y) = (-dy, dx);
        let back = (x - dx * ARROW, y - dy * ARROW);
        self.line((x, y), (back.0 + side_x * ARROW * 0.4, back.1 + side_y * ARROW * 0.4))?;
        self.line((x, y), (back.0 - side_x * ARROW * 0.4, back.1 - side_y * ARROW * 0.4))
    }

    /// The width, below the sign.
    fn width(&self, size: Size) -> Result<()> {
        let (width, y) = (size.width, -AWAY);
        self.line((0.0, -GAP), (0.0, y - GAP))?;
        self.line((width, -GAP), (width, y - GAP))?;
        self.line((0.0, y), (width, y))?;
        self.arrowhead((0.0, y), (-1.0, 0.0))?;
        self.arrowhead((width, y), (1.0, 0.0))?;
        let text = format!("{width:.2} mm  ({})", feet_and_inches(width));
        self.text(&text, (width / 2.0 - 500.0, y + 15.0), (1000.0, 60.0), DIMENSION_LETTERS, CENTRE)
    }

    /// The height, left of the sign.
    fn height(&self, size: Size) -> Result<()> {
        let (height, x) = (size.height, -AWAY);
        self.line((-GAP, 0.0), (x - GAP, 0.0))?;
        self.line((-GAP, height), (x - GAP, height))?;
        self.line((x, 0.0), (x, height))?;
        self.arrowhead((x, 0.0), (0.0, -1.0))?;
        self.arrowhead((x, height), (0.0, 1.0))?;
        let text = format!("{height:.2} mm\n({})", feet_and_inches(height));
        self.text(&text, (x - 620.0, height / 2.0 - 70.0), (580.0, 140.0), DIMENSION_LETTERS, RIGHT)
    }

    /// A bar of half a metre with a mark every 100 mm.
    fn scale(&self) -> Result<()> {
        self.line((0.0, SCALE_AT), (500.0, SCALE_AT))?;
        for x in [0.0, 100.0, 200.0, 300.0, 400.0, 500.0] {
            self.line((x, SCALE_AT), (x, SCALE_AT + 25.0))?;
        }
        self.text("0", (-30.0, SCALE_AT - 70.0), (60.0, 50.0), 35.0, CENTRE)?;
        self.text("500 mm", (380.0, SCALE_AT - 70.0), (260.0, 50.0), 35.0, CENTRE)?;
        self.text("SCALE 1:1 (FULL SIZE)", (0.0, SCALE_AT + 40.0), (700.0, 60.0), 40.0, LEFT)
    }

    /// The title block, at the lower right.
    fn title_block(&self, size: Size) -> Result<()> {
        let (wide, high) = TITLE_BLOCK;
        let right = size.width + 330.0;
        let (left, top) = (right - wide, -280.0);
        let bottom = top - high;
        self.path(&[(left, bottom), (right, bottom), (right, top), (left, top), (left, bottom)])?;
        let text = format!(
            "TE SIGN - BUILD BOOK (CNC CUT MAP)\n{}\nSegments: {}  |  centerline {:.2} m\n\
             Total centerline = LED channel length\nIDs S01..S73 match the cut list\nCut list: out/te_sign_v3_cut_list.csv\n\
             Centerline map - no thickness",
            measured(size),
            LINES.len(),
            length_of_strokes(size) / 1000.0,
        );
        self.text(&text, (left + 40.0, bottom + 20.0), (wide - 80.0, high - 40.0), 42.0, TOP_LEFT)
    }

    /// The frame around the page.
    fn frame(&self, size: Size) -> Result<()> {
        let (left, bottom, right, top) = (-860.0, -1000.0, size.width + 380.0, size.height + 150.0);
        self.path(&[(left, bottom), (right, bottom), (right, top), (left, top), (left, bottom)])
    }
}

/// All strokes one after the other, in millimetres: also the length of the light strip.
fn length_of_strokes(size: Size) -> f64 {
    sum(LINES.iter().map(|(from, to)| distance(size.place(*from), size.place(*to))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strokes_are_26_metres_long() {
        let length = length_of_strokes(Size { width: 1972.6274999999998, height: 2509.52 });
        assert_eq!(format!("{length:.2}"), "26564.90");
    }
}
