// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Solar panels on a roof: a panel is laid only where all of it lies on the roof, and not over a window or the chimney.

use crate::draw::{at, block, line, polygon, raise, rectangle, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Error, Frame, Result, Shapes, Vec3, cut, measures::Patch, surface, topology};

pub(super) const EXAMPLE: Example = Example {
    key: "solar_roof",
    name: "Solar panels around the roof windows",
    about: "A house gets as many solar panels as fit. The sunny side of its roof is one face with holes where the windows \
            and the chimney are. The panels stand in a grid, and for places all over each panel the operation is asked: is \
            this place on the face? A panel is laid only when all of them are. The others stay as thin outlines.",
    look_at: "Look at the orange outlines: each one covers a window, the chimney or the border of the roof. Change the size of \
              the panels or the number of windows, and the panels are chosen anew.",
    variants: &["on a face"],
    settings: &[
        Setting::length("wide", "Width of a panel", 15.0, 10.0, 24.0),
        Setting::length("high", "Height of a panel", 11.0, 8.0, 20.0),
        Setting::count("windows", "Roof windows", 2, 0, 3),
        Setting::angle("slope", "Slope of the roof", 38.0, 25.0, 45.0),
    ],
    build,
};

/// The house: length, depth, height of the walls, and how far the roof reaches over them.
const LONG: f64 = 200.0;
const DEEP: f64 = 110.0;
const WALLS: f64 = 55.0;
const OVER: f64 = 8.0;
const THICK: f64 = 5.0;
/// Room between two panels, and between the panels and every border.
const GAP: f64 = 1.5;
/// Width and height of a roof window; the chimney from its middle, and half its width.
const WINDOW: [f64; 2] = [22.0, 26.0];
const CHIMNEY: [f64; 2] = [64.0, 9.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let slope = values.angle("slope")?;
    let run = DEEP / 2.0 + OVER;
    // The plane of the sunny side. Its origin is the lower left corner of the roof, x goes along, y up to the ridge.
    let eaves = WALLS - OVER * slope.tan();
    let origin = Vec3::new(-LONG / 2.0 - OVER, -run, eaves);
    let out = Vec3::new(0.0, -slope.sin(), slope.cos());
    let sunny = Frame::new(origin, out, Vec3::X).ok_or_else(|| Error::broken("no roof"))?;
    let size = [LONG + 2.0 * OVER, run / slope.cos()];

    stage.step("House", "Walls of 200 x 110 mm, and a roof of 5 mm that reaches over them by 8 mm.");
    let tip = eaves + run * slope.tan();
    let under = THICK / slope.cos();
    let walls = house(&mut stage.shapes, tip - under, slope)?;
    let slabs =
        [(-run, eaves - under), (0.0, tip - under), (run, eaves - under), (run, eaves), (0.0, tip), (-run, eaves)];
    let roof = across(&mut stage.shapes, &slabs.map(|(y, z)| at(y, z)), LONG / 2.0 + OVER)?;
    stage.before("Roof without openings", roof.clone())?;

    stage.step("Openings", "Windows in the sunny side of the roof, and a chimney through it.");
    let count = values.count("windows")?;
    // Each opening by its lowest and highest x and y in the plane of the roof.
    let mut holes = Vec::new();
    for number in 0..count {
        let middle = size[0] * (0.42 + 0.23 * (f64::from(number) - f64::from(count - 1) / 2.0));
        let low = size[1] * 0.34;
        holes.push([middle - WINDOW[0] / 2.0, middle + WINDOW[0] / 2.0, low, low + WINDOW[1]]);
    }
    let (mut knives, mut panes) = (Vec::new(), Vec::new());
    for [left, right, low, high] in &holes {
        let outline = [rectangle(at(*left, *low), at(*right, *high))?];
        knives.push(raise(&mut stage.shapes, &beside(&sunny, -30.0), &outline, 60.0)?);
        let pane = [rectangle(at(left + 0.5, low + 0.5), at(right - 0.5, high - 0.5))?];
        panes.push(raise(&mut stage.shapes, &beside(&sunny, -4.0), &pane, 2.5)?);
    }
    // The chimney comes through a hole that is a little larger, from the walls up.
    let [x, half] = CHIMNEY;
    let (low, high) = (Vec3::new(x - half, -14.0 - half, WALLS), Vec3::new(x + half, -14.0 + half, tip + 14.0));
    let more = Vec3::new(1.0, 1.0, 0.0);
    let shaft = block(&mut stage.shapes, low - more, high + more)?;
    let walls = cut(&stage.shapes, &walls, &[&shaft])?;
    knives.push(shaft);
    let up = |y: f64| (y + run) / slope.cos();
    holes.push([low.x - 1.0 - origin.x, high.x + 1.0 - origin.x, up(low.y - 1.0), up(high.y + 1.0)]);
    let roof = cut(&stage.shapes, &roof, &knives.iter().collect::<Vec<_>>())?;
    let chimney = block(&mut stage.shapes, low + Vec3::Z * 0.5, high)?;
    stage.show("House", Look::White, walls)?;
    stage.show("Roof", Look::Grey, roof.clone())?;
    stage.show("Chimney", Look::Red, chimney)?;
    if !panes.is_empty() {
        stage.show("Windows", Look::Clear, together(&panes)?)?;
    }

    stage
        .step("Ask the face", "49 places on every panel, its border and the room around it: are they all on the face?");
    let faces = topology(&stage.shapes, &roof)?;
    let is_sunny = |face: &echoes_kernel::Face| {
        matches!(&stage.shapes.surfaces[face.surface as usize],
        surface::Surface::Plane { frame } if frame.z.cross(out).length() < 1e-9 && (frame.origin - origin).dot(out).abs() < 1e-6)
    };
    let sunny_face =
        faces.faces.iter().position(is_sunny).ok_or_else(|| Error::broken("the roof has no sunny side"))?;
    let face = Patch::new(&stage.shapes, &roof.mesh, &faces, sunny_face)?;
    let on_roof = |x: f64, y: f64| {
        let foot = face.surface().nearest(sunny.point(at(x, y)));
        face.has(foot.u, foot.v)
    };
    let panel = [values.number("wide")?, values.number("high")?];
    let counts = [0, 1].map(|i| ((size[i] - GAP) / (panel[i] + GAP)).ceil() as i32);
    let (mut laid, mut left_out, mut expected) = (Vec::new(), Vec::new(), 0);
    for row in 0..counts[1] {
        for column in 0..counts[0] {
            let low = [GAP + f64::from(column) * (panel[0] + GAP), GAP + f64::from(row) * (panel[1] + GAP)];
            let all = (0..49).all(|n| {
                let place = |i: usize, step: i32| low[i] - GAP + (panel[i] + 2.0 * GAP) * f64::from(step) / 6.0;
                on_roof(place(0, n % 7), place(1, n / 7))
            });
            if all {
                laid.push(low)
            } else {
                left_out.push(low)
            }
            expected += u32::from(is_free(low, panel, size, &holes));
        }
    }
    stage.proof("Panels laid", laid.len() as f64, "", f64::from(expected));
    stage.note("Places without a panel", left_out.len() as f64, "");

    stage.step("Panels", "Plates of 2 mm, a little above the roof, and outlines where none can be.");
    let mut plates = Vec::new();
    for low in &laid {
        let outline = rectangle(at(low[0], low[1]), at(low[0] + panel[0], low[1] + panel[1]))?;
        plates.push(raise(&mut stage.shapes, &beside(&sunny, 1.0), &[outline], 2.0)?);
    }
    stage.show("Panels", Look::Blue, together(&plates)?)?;
    let mut outlines = Vec::new();
    for low in &left_out {
        let (right, high) = (low[0] + panel[0], low[1] + panel[1]);
        let corners = [at(low[0], low[1]), at(right, low[1]), at(right, high), at(low[0], high)];
        let corners = corners.map(|corner| beside(&sunny, 2.0).point(corner));
        for (from, to) in corners.iter().zip(corners.iter().cycle().skip(1)) {
            outlines.push(line(*from, *to)?);
        }
    }
    let outlines = wires(&mut stage.shapes, &outlines, 0.7)?;
    stage.mark("No panel here", outlines)
}

/// By hand: the panel with the room around it lies on the roof and overlaps none of the openings.
fn is_free(low: [f64; 2], panel: [f64; 2], size: [f64; 2], holes: &[[f64; 4]]) -> bool {
    let [left, bottom] = low.map(|x| x - GAP);
    let (right, top) = (low[0] + panel[0] + GAP, low[1] + panel[1] + GAP);
    let on_roof = right <= size[0] + 1e-6 && top <= size[1] + 1e-6;
    on_roof && holes.iter().all(|hole| right <= hole[0] || left >= hole[1] || top <= hole[2] || bottom >= hole[3])
}

/// The same plane, this far above the roof.
fn beside(plane: &Frame, distance: f64) -> Frame {
    Frame { origin: plane.origin + plane.z * distance, ..*plane }
}

/// An outline in the plane across the house, y first and then z, pushed along the house to both sides.
fn across(shapes: &mut Shapes, corners: &[Vec3], half: f64) -> Result<Body> {
    let place = Frame::new(Vec3::X * -half, Vec3::X, Vec3::Y).ok_or_else(|| Error::broken("no plane"))?;
    raise(shapes, &place, &[polygon(corners)?], 2.0 * half)
}

/// Walls with gables up to the tip, a door and windows.
fn house(shapes: &mut Shapes, tip: f64, slope: f64) -> Result<Body> {
    let deep = DEEP / 2.0;
    let walls = tip - deep * slope.tan();
    let corners = [at(-deep, 0.0), at(deep, 0.0), at(deep, walls), at(0.0, tip), at(-deep, walls)];
    let whole = across(shapes, &corners, LONG / 2.0)?;
    let mut holes = vec![block(shapes, Vec3::new(-9.0, -deep - 1.0, -1.0), Vec3::new(9.0, -deep + 4.0, 34.0))?];
    for x in [-75.0, -40.0, 40.0, 75.0] {
        holes.push(block(shapes, Vec3::new(x - 9.0, -deep - 1.0, 14.0), Vec3::new(x + 9.0, -deep + 4.0, 34.0))?);
    }
    cut(shapes, &whole, &holes.iter().collect::<Vec<_>>())
}
