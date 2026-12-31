// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rules and sizes that a drawn sketch gets by itself against OpenCascade, OpenSCAD and formulas: the cases of
//! `kernel/cases/judged/sketch-auto_rules.txt`. The judges have the figure that was meant, we have one that is a little off.
//!
//! The reader finds the cases by CARGO_MANIFEST_DIR. `kernel/build.py` gives that only to tests that name it.

mod auto_figures;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use auto_figures::drawn;
use body::Shapes;
use feature::{Extrude, extrude};
use geom::Frame;
use judged::{Case, Ours, compare};
use num::{Result, Vec3};
use sketch::auto::{Limits, propose};
use sketch::solver::{Shape, Size, Sketch};
use sketch::{Area, Curve, CurveKind, Drawing, areas};

fn drawing_of(sketch: &Sketch) -> Drawing {
    let mut drawing = Drawing::default();
    for point in &sketch.points {
        drawing.point(Vec3::new(point.at.x, point.at.y, 0.0));
    }
    for curve in &sketch.curves {
        let kind = match curve.shape {
            Shape::Line { start, end } => CurveKind::Line { start: start as u32, end: end as u32 },
            Shape::Circle { centre, radius } => CurveKind::Circle { centre: centre as u32, radius },
            Shape::Arc { centre, start, end } => {
                CurveKind::Arc { centre: centre as u32, start: start as u32, end: end as u32 }
            }
            _ => panic!("the cases have lines, circles and arcs only"),
        };
        drawing.curves.push(Curve { kind, construction: false, reference: false });
    }
    drawing
}

fn plate(case: &Case) -> Result<Ours> {
    let mut sketch = Sketch::default();
    for place in case.rows("points") {
        sketch.point(place[0], place[1]);
    }
    for row in case.rows("curves") {
        let [a, b, c] = [row[1], row[2], row[3]].map(|x| x as usize);
        match row[0] as u32 {
            1 => sketch.line(a, b),
            5 => sketch.circle(a, row[2]),
            _ => sketch.arc(a, b, c),
        };
    }
    if case.name == "contradiction" {
        for row in case.rows("lengths") {
            sketch.dimension(Size::Length(row[0] as usize), row[1]);
        }
    }
    let by = case.number("by");
    let drawn = drawn(&sketch, by, case.number("first") as usize);
    let limits = Limits { place: case.number("limit"), ..Limits::default() };
    let found = propose(&drawn, &limits)?;
    assert!(found.state.free == 0 && found.state.repeated.is_empty());
    let drawing = drawing_of(&found.sketch);
    // The plate is the area beside the first curve; what lies in its holes is another one
    let has_first = |area: &Area| area.borders.iter().flatten().any(|(curve, _)| *curve == 0);
    let borders = areas(&drawing)?.into_iter().find(has_first).map(|area| area.borders).unwrap_or_default();
    let mut shapes = Shapes::default();
    let step = Extrude { place: Frame::WORLD, borders: &borders, start: 0.0, end: 4.0, taper: [0.0; 2], solid: true };
    let body = extrude(&mut shapes, &step)?;
    ours::body(&shapes, &body)
}

#[test]
fn the_figure_that_was_meant() {
    compare("sketch-auto_rules", plate);
}
