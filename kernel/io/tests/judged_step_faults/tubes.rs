// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Wires along closed splines, coils and open splines, and grooves along them.

use crate::judged::Case;
use crate::make::{block, v, without};
use crate::seam::{closed, open, segment};
use body::{Body, Shapes, cut};
use feature::{Across, Axis, Beside, Coil, CoilSize, PathCorners, Pipe, PipeSection, Wire};
use geom::{Frame, Segment};
use num::{Result, Vec3};

fn wire(shapes: &mut Shapes, path: Segment, r: f64) -> Result<Body> {
    let step = Pipe {
        path: &[path],
        section: PipeSection::Round,
        size: 2.0 * r,
        wall: None,
        corners: PathCorners::Cut,
        part: 1.0,
    };
    feature::pipe(shapes, &step)
}

fn coil(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let border = feature::wire(Wire::Round(2.0 * case.number("r")), Beside::On)?;
    let step = Coil {
        axis: Frame::WORLD,
        borders: &[border],
        radius: case.number("radius"),
        size: CoilSize::TurnsPitch { turns: case.number("turns"), pitch: case.number("pitch") },
        taper: 0.0,
        across: Across::Wire,
        left: false,
    };
    feature::coil(shapes, &step)
}

/// A plate under the plane z = 0, in the middle of the axis.
fn plate(shapes: &mut Shapes, case: &Case) -> Body {
    let [w, d, h] = case.three("size");
    block(shapes, v(-w / 2.0, -d / 2.0, -h), v(w / 2.0, d / 2.0, 0.0))
}

/// A ball from which a ring of radius `r` around a circle of radius `ring` is cut, the circle `high` along `axis`.
fn grooved_ball(shapes: &mut Shapes, case: &Case, ring: f64, high: f64) -> Result<Body> {
    let ball = feature::sphere(shapes, Vec3::ZERO, case.number("ball"))?;
    let [x, y, z] = case.three("axis");
    let up = v(x, y, z) / v(x, y, z).length();
    let axis = Axis { origin: up * high, direction: up };
    let tool = feature::torus(shapes, &axis, ring, case.number("r"))?;
    cut(shapes, &ball, &[&tool])
}

pub fn make(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let n = |name: &str| case.number(name);
    Ok(match case.name.as_str() {
        "tube_closed_flat" | "tube_closed_space" => wire(shapes, segment(closed(&case.rows("poles"))), n("r"))?,
        "tube_open_space" => wire(shapes, segment(open(&case.rows("poles"))), n("r"))?,
        "coil_three_turns" | "coil_eight_turns" => coil(shapes, case)?,
        "tube_cut_level" => {
            let tube = wire(shapes, segment(open(&case.rows("poles"))), n("r"))?;
            without(shapes, &tube, v(-100.0, -100.0, n("z")), v(100.0, 100.0, n("z") + 100.0))
        }
        "groove_plate_spline" => {
            let plate = plate(shapes, case);
            let tube = wire(shapes, segment(closed(&case.rows("poles"))), n("r"))?;
            cut(shapes, &plate, &[&tube])?
        }
        "groove_plate_circle" => {
            let plate = plate(shapes, case);
            let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
            let tool = feature::torus(shapes, &axis, n("ring"), n("r"))?;
            cut(shapes, &plate, &[&tool])?
        }
        "groove_ball_great" => grooved_ball(shapes, case, n("ball"), 0.0)?,
        "groove_ball_small" => grooved_ball(shapes, case, n("ring"), n("high"))?,
        name => panic!("no body for the case {name}"),
    })
}
