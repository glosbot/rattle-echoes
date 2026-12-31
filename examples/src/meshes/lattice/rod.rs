// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A connecting rod whose shaft is a frame around a lattice of bars.

use crate::draw::{at, circle, level, polygon, raise, rod, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Matrix, Result, Vec3, cut, join,
    lattice::{Lattice, Struts, bars, fill_body, repeat, struts},
    measure,
};

pub(super) const EXAMPLE: Example = Example {
    key: "rod",
    name: "Light connecting rod",
    about: "The rod between a crank and a piston, printed in metal. Its shaft is a frame, and the window in the frame is \
            filled with bars that repeat from cell to cell and grow into the metal around them.",
    look_at: "The lattice floats above its window once more. Choose another kind of cell: 1 cubic, 2 body centred, 3 face centred, 4 \
              octet. Then change the size of the cells and the thickness of the bars.",
    variants: &["gyroid and strut lattices, by a function in space, as a mesh"],
    settings: &[
        Setting::count("kind", "Kind of cell", 2, 1, 4),
        Setting::length("cell", "Size of a cell", 20.0, 17.0, 26.0),
        Setting::length("bar", "Diameter of the bars", 5.0, 4.0, 6.0),
    ],
    build,
};

/// From the middle of the large eye to that of the small one, and the thickness.
const LENGTH: f64 = 120.0;
const THICK: f64 = 15.0;
/// The radii of the two eyes, outside and inside.
const LARGE: [f64; 2] = [34.0, 24.0];
const SMALL: [f64; 2] = [19.0, 11.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Rod", "Two eyes and a shaft that gets narrower, 15 mm thick.");
    let shapes = &mut stage.shapes;
    // The outline of the shaft at a distance inside of the frame.
    let shaft = |from: f64, to: f64, inside: f64| {
        let half = |x: f64| 26.0 - 10.0 * x / LENGTH - inside;
        polygon(&[at(from, -half(from)), at(to, -half(to)), at(to, half(to)), at(from, half(from))])
    };
    let low = level(-THICK / 2.0);
    let large = raise(shapes, &low, &[circle(Vec3::ZERO, LARGE[0])], THICK)?;
    let small = raise(shapes, &low, &[circle(at(LENGTH, 0.0), SMALL[0])], THICK)?;
    let middle = raise(shapes, &low, &[shaft(5.0, LENGTH - 5.0, 0.0)?], THICK)?;
    let whole = join(shapes, &[&large, &small, &middle])?;
    let bore = |x: f64, radius: f64| [Vec3::new(x, 0.0, -20.0), Vec3::new(x, 0.0, 20.0)].map(|p| (p, radius));
    let mut bored = whole;
    for [(from, radius), (to, _)] in [bore(0.0, LARGE[1]), bore(LENGTH, SMALL[1])] {
        let tool = rod(shapes, from, to, radius)?;
        bored = cut(shapes, &bored, &[&tool])?;
    }
    stage.before("Rod of solid metal", bored.clone())?;
    let heavy = measure(&stage.shapes, &bored)?.volume;

    stage.step("Window", "The shaft is opened and keeps a frame of 4 mm.");
    let shapes = &mut stage.shapes;
    let (from, to) = (LARGE[0] + 3.0, LENGTH - SMALL[0] - 3.0);
    let window = raise(shapes, &level(-THICK), &[shaft(from, to, 4.0)?], 2.0 * THICK)?;
    let frame = cut(shapes, &bored, &[&window])?;
    stage.tool("Cut out of the shaft", window)?;

    stage.step(
        "Lattice",
        "The window filled with bars, as a closed mesh. One layer of whole cells is as high as the frame and reaches 1 mm into it.",
    );
    let kind = match values.count("kind")? {
        1 => Struts::Cubic,
        2 => Struts::BodyCentred,
        3 => Struts::FaceCentred,
        4 => Struts::Octet,
        _ => return Err(Error::argument("there are four kinds of cells")),
    };
    let size = values.number("cell")?;
    let radius = values.number("bar")? / 2.0;
    // The bars on both sides of the layer touch the upper and the lower plane of the frame from inside.
    let cell = Vec3::new(size, size, THICK - 2.0 * radius);
    let count = [8, 6, 1];
    let bars = bars(&repeat(&struts(kind, cell, radius)?, cell, count)?)?;
    // A corner of the cells lies in the middle of the window, and there are more cells than fit into it.
    let first = Vec3::new((from + to) / 2.0 - 4.0 * size, -3.0 * size, -cell.z / 2.0);
    let place = raise(&mut stage.shapes, &level(-THICK / 2.0), &[shaft(from - 1.0, to + 1.0, 3.0)?], THICK)?;
    let lattice = fill_body(&mut stage.shapes, &place, &|p| bars(p - first), 0.0, 5.0, 0.8)?;
    let bare = measure(&stage.shapes, &lattice)?;
    stage.note("Triangles of the lattice", lattice.mesh.triangles.len() as f64, "");
    stage.note("Part of the window that is metal", bare.volume / measure(&stage.shapes, &place)?.volume, "");

    stage.step("Grown together", "Frame and lattice become one body.");
    let light = join(&stage.shapes, &[&frame, &lattice])?;
    let shared = echoes_kernel::common(&stage.shapes, &[&frame, &lattice])?;
    let [all, both, metal] = [&light, &shared, &frame].map(|body| measure(&stage.shapes, body).map(|m| m.volume));
    let (all, both, metal) = (all?, both?, metal?);
    stage.proof("Volume of the light rod", all, "mm³", metal + bare.volume - both);
    stage.note("Weight against the solid rod", all / heavy, "");
    stage.show("Light rod", Look::Steel, light)?;

    stage.step("Lattice by itself", "A copy of the lattice floats above the window.");
    let above = Matrix { origin: Vec3::Z * 42.0, ..Matrix::IDENTITY };
    let copy = Lattice::of(&lattice)?.moved(&above)?.body(&mut stage.shapes)?;
    stage.show("Lattice by itself", Look::Yellow, copy)?;

    stage.step("Bearings", "A bush in each eye, for the crank and the pin of the piston.");
    for (name, x, [_, radius]) in [("Bearing of the crank", 0.0, LARGE), ("Bush of the pin", LENGTH, SMALL)] {
        let rings = [circle(at(x, 0.0), radius), round_hole(at(x, 0.0), radius - 2.0)];
        let bush = raise(&mut stage.shapes, &low, &rings, THICK)?;
        stage.show(name, Look::Brass, bush)?;
    }
    Ok(())
}
