// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A branch pipe that is coped to sit on a header pipe, with its marking-out. The STEP file holds the cut twice, in
//! space and on the unrolled map of the branch (a curve on a surface), and beside the bodies single curves and points:
//! centre lines, a scribed line and punch marks.

use super::pcurve::{template, with_curve_on_surface};
use super::{Named, file_of, read_back};
use crate::draw::{dots, line, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Matrix, Result, Shapes, Vec3, cut,
    file::{
        self, exact,
        exact::Color,
        step::{Extra, Reading, Shape, Single},
    },
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "coped_branch",
    name: "Coped branch with its marking-out",
    about: "A branch is cut so that it sits on a header pipe. The STEP file also holds the cut as a curve on the \
            surface of the branch, centre lines and a scribed line as single curves, and punch marks as single points. \
            The design writes the curve on the surface into the file text itself, then reads all of it.",
    look_at: "Red is the cut as read from the map of the branch: around the pipe, and unrolled beside it as the \
              template that a pipe fitter wraps around the tube. Blue lines and yellow dots are the single curves and \
              points that were read. Change the two diameters.",
    variants: &["read curves on surfaces, single curves and points", "write single curves and points"],
    settings: &[
        Setting::length("header", "Outer diameter of the header", 60.0, 56.0, 80.0),
        Setting::length("branch", "Outer diameter of the branch", 42.0, 30.0, 50.0),
        Setting::count("marks", "Punch marks around the cut", 8, 4, 12),
    ],
    build,
};

/// The height of the branch over the axis of the header, and how far it is lifted off it.
const TOP: f64 = 62.0;
const LIFT: f64 = 38.0;
/// The wall of both pipes.
const WALL: f64 = 3.0;

/// The pipes: the header along x, the branch along z, cut to the outside of the header.
fn pipes(shapes: &mut Shapes, header: f64, branch: f64) -> Result<[Named; 2]> {
    let tube = |shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64| {
        let outer = rod(shapes, from, to, radius)?;
        let bore = rod(shapes, from * 1.1 - to * 0.1, to * 1.1 - from * 0.1, radius - WALL)?;
        cut(shapes, &outer, &[&bore])
    };
    let main = tube(shapes, -Vec3::X * 70.0, Vec3::X * 70.0, header)?;
    let stub = tube(shapes, Vec3::ZERO, Vec3::Z * TOP, branch)?;
    let saddle = rod(shapes, -Vec3::X * 90.0, Vec3::X * 90.0, header)?;
    let stub = cut(shapes, &stub, &[&saddle])?;
    Ok([("Header", Look::Steel, main), ("Branch", Look::Aluminium, stub)].map(|(name, look, body)| Named {
        name,
        look,
        body,
    }))
}

/// What stands beside the bodies: centre lines and a scribed line, and points at the crossing and around the cut.
fn singles(model: &exact::Model, header: f64, branch: f64, marks: u32) -> Result<Vec<Single>> {
    let named = |name: &str| {
        let found = model.products.iter().position(|product| product.name == name);
        found.ok_or_else(|| Error::broken(format!("the file has no {name}")))
    };
    let (main, stub) = (named("Header")?, named("Branch")?);
    let paint = |name: &str, rgb| Some(Color { name: name.into(), rgb, opacity: 1.0 });
    let one = |product, name: &str, color: &Option<Color>, shape| Single {
        product,
        name: name.into(),
        color: color.clone(),
        shape,
    };
    let (blue, yellow) = (paint("Blue", [0.25, 0.45, 0.7]), paint("Yellow", [0.95, 0.75, 0.1]));
    let straight = |a, b| Ok::<_, Error>(Shape::Curve(vec![line(a, b)?]));
    let along = |x| Vec3::new(x, -header * 0.5, header * 0.866);
    let mut all = vec![
        one(main, "Axis of the header", &blue, straight(-Vec3::X * 90.0, Vec3::X * 90.0)?),
        one(stub, "Axis of the branch", &blue, straight(Vec3::ZERO, Vec3::Z * (TOP + 14.0))?),
        one(main, "Scribed line", &blue, straight(along(-70.0), along(70.0))?),
        one(main, "Crossing of the axes", &yellow, Shape::Point(Vec3::ZERO)),
    ];
    for k in 0..marks {
        let angle = TAU * f64::from(k) / f64::from(marks);
        let (x, y) = (branch * angle.cos(), branch * angle.sin());
        let at = Vec3::new(x, y, (header * header - y * y).sqrt());
        all.push(one(stub, "Punch mark", &yellow, Shape::Point(at)));
    }
    Ok(all)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (header, branch) = (values.number("header")? / 2.0, values.number("branch")? / 2.0);
    let marks = values.count("marks")?;
    stage.step("Cope the branch", "The branch is cut with the outside of the header, so that it sits on it.");
    let named = pipes(&mut stage.shapes, header, branch)?;
    let lifted = Matrix { origin: Vec3::Z * LIFT, ..Matrix::IDENTITY };
    let places = [("Header".to_string(), 0, Matrix::IDENTITY), ("Branch".to_string(), 1, lifted)];

    stage.step("Write the file", "Bodies, centre lines, a scribed line and punch marks; then the cut on its surface.");
    let plain = file::step::read(&file_of(&stage.shapes, &named, &places)?)?;
    let written = singles(&plain.model, header, branch, marks)?;
    let count = written.len();
    let extra = Extra { singles: written, ..Default::default() };
    let data = file::step::write_with(&plain.model, &plain.header, &extra)?;
    let (data, put) = with_curve_on_surface(&data, &plain.model, header, branch)?;

    stage.step("Read the file", "Asked for curves on surfaces, the reader gives each as u and v of its face.");
    let want = Reading { curves_on_surfaces: true, ..Default::default() };
    let step = file::step::read_with(&data, &want)?;
    for one in read_back(&mut stage.shapes, &data)? {
        stage.show(one.name, one.look, one.body)?;
    }
    let traces = &step.extra.traces;
    let gap = traces.iter().fold(0.0, |most: f64, one| most.max(one.gap));
    stage.proof("Curves on surfaces read", traces.len() as f64, "", put as f64);
    stage.proof("Farthest that one lies beside its edge", gap, "mm", 0.0);
    stage.proof("Single curves and points read", step.extra.singles.len() as f64, "", count as f64);

    stage.step("Wrap the curve around", "u and v that were read, put onto the surface and, beside it, laid out flat.");
    // Where a product stands, as the file says it.
    let root = &step.model.products[step.model.roots[0]];
    let place = |product: usize| {
        root.parts.iter().find(|part| part.product == product).map_or(Matrix::IDENTITY, |part| part.place)
    };
    let trace = traces.first().ok_or_else(|| Error::broken("no curve on a surface was read"))?;
    let lowest = template(stage, &step, trace, branch, &place(trace.spot.product))?;
    stage.proof("Lowest v of the cut", lowest.low, "mm", (header * header - branch * branch).sqrt() - lowest.top);

    stage.step("Show the single curves and points", "Lines as thin bars and points as balls, at their places.");
    let (mut lines, mut balls, mut stamped) = (Vec::new(), Vec::new(), Vec::new());
    for single in &step.extra.singles {
        let at = place(single.product);
        match &single.shape {
            Shape::Curve(pieces) => {
                for piece in pieces {
                    let ends = [at.point(piece.start_point()), at.point(piece.end_point())];
                    lines.push(rod(&mut stage.shapes, ends[0], ends[1], 0.7)?);
                }
            }
            Shape::Point(p) => {
                balls.push(at.point(*p));
                // A punch mark goes onto the template too
                if single.product == trace.spot.product && single.name == "Punch mark" {
                    stamped.push(lowest.on_sheet(*p));
                }
            }
        }
    }
    stage.show("Single curves: axes and scribed line", Look::Blue, together(&lines)?)?;
    let balls = dots(&mut stage.shapes, &balls, 4.0)?;
    stage.show("Single points: punch marks", Look::Yellow, balls)?;
    let stamped = dots(&mut stage.shapes, &stamped, 3.0)?;
    stage.show("Punch marks on the template", Look::Yellow, stamped)
}
