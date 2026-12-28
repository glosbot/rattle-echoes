// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An arched garden door in a stone wall, with a handle that stands off the plane of its sketch.

use super::{exact, segment, stood, tube};
use crate::draw::{at, block, dots, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Frame, Matrix, Result, Vec3,
    curve::Segment,
    cut, measure, moved,
    sketch::{Drawing, areas, paths, shapes},
    turn,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "garden_door",
    name: "Arched garden door",
    about: "A round-headed door in a stone wall. The opening is an arc through three points, the door follows it with \
            an arc from its centre, and the band of stones is an arc by its start and angle. The handle is an arc that \
            stands out of the plane of the door.",
    look_at: "Open the door to see how thick the wall is. A wider opening or a higher arch moves all arcs together. \
              The orange sketch on the left shows the lines and arcs, with the handle standing off its plane.",
    variants: &[
        "through three points",
        "by centre, start and end",
        "by centre, start and angle",
        "off the plane of the sketch",
        "going on from a curve without a corner",
    ],
    settings: &[
        Setting::length("width", "Width of the opening", 90.0, 74.0, 110.0),
        Setting::length("rise", "Height of the arch", 34.0, 18.0, 36.0),
        Setting::angle("open", "Opening of the door", 32.0, 0.0, 80.0),
    ],
    build,
};

/// The height at which the arch begins, the thickness of the wall and of the door.
const SPRING: f64 = 110.0;
const WALL: f64 = 22.0;
const DOOR: f64 = 7.0;
const WINDOW: f64 = 14.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (width, rise, open) = (values.number("width")?, values.number("rise")?, values.angle("open")?);
    let half = width / 2.0;
    let radius = (half * half + rise * rise) / (2.0 * rise);
    let centre = at(0.0, SPRING + rise - radius);
    let top = SPRING + rise + 34.0;
    // Sketches stand upright: x across and y up, seen from the front.
    let front = |y: f64| Frame { origin: Vec3::Y * y, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let upright = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::ZERO };

    stage.step("Opening", "Lines for the wall, and an arc through the two ends of the arch and its highest point.");
    let mut wall = Drawing::default();
    shapes::arc(&mut wall, at(half, SPRING), at(0.0, SPRING + rise), at(-half, SPRING))?;
    let side = half + 40.0;
    let outline = [
        (-half, SPRING),
        (-half, 0.0),
        (-side, 0.0),
        (-side, top),
        (side, top),
        (side, 0.0),
        (half, 0.0),
        (half, SPRING),
    ];
    shapes::outline(&mut wall, &outline.map(|(x, y)| at(x, y)), false)?;
    let found = areas(&wall)?.remove(0);
    let stone = raise(&mut stage.shapes, &front(WALL), &found.borders, WALL)?;
    let opening = width * SPRING + segment(radius, half);
    let volume = measure(&stage.shapes, &stone)?.volume;
    stage.proof("Volume of the wall", volume, "mm³", (2.0 * side * top - opening) * WALL);
    stage.show("Wall", Look::Grey, stone)?;

    stage.step("Stone arch", "Two arcs from the same centre, each by where it starts and how far it turns.");
    let mut band = Drawing::default();
    let start = (SPRING - centre.y).atan2(half);
    let sweep = PI - 2.0 * start;
    for r in [radius, radius + 15.0] {
        let from = centre + at(start.cos(), start.sin()) * r;
        shapes::arc_swept(&mut band, centre, from, sweep)?;
    }
    for angle in [start, PI - start] {
        let way = at(angle.cos(), angle.sin());
        shapes::line(&mut band, centre + way * radius, centre + way * (radius + 15.0))?;
    }
    let found = areas(&band)?.remove(0);
    let mut stones = raise(&mut stage.shapes, &front(0.0), &found.borders, 4.0)?;
    let joints = 7;
    let mut slits = vec![];
    for k in 1..joints {
        let angle = start + sweep * f64::from(k) / f64::from(joints);
        let way = Vec3::new(angle.cos(), 0.0, angle.sin());
        let foot = upright.point(centre);
        slits.push(rod(&mut stage.shapes, foot + way * (radius - 2.0), foot + way * (radius + 17.0), 0.7)?);
    }
    let lift = Matrix { origin: -Vec3::Y * 4.0, ..Matrix::IDENTITY };
    for slit in &mut slits {
        *slit = moved(&mut stage.shapes, slit, &lift)?;
    }
    stones = cut(&stage.shapes, &stones, &slits.iter().collect::<Vec<_>>())?;
    stage.show("Arch stones", Look::White, stones)?;

    stage.step("Door", "Its top is an arc given by centre, start and end. The window is an arc and a line.");
    let mut leaf = Drawing::default();
    let (wide, round) = (half - 2.0, radius - 2.0);
    let shoulder = centre.y + (round * round - wide * wide).sqrt();
    shapes::arc_by_centre(&mut leaf, centre, at(wide, shoulder), at(-wide, shoulder))?;
    shapes::outline(&mut leaf, &[at(-wide, shoulder), at(-wide, 3.0), at(wide, 3.0), at(wide, shoulder)], false)?;
    let sill = SPRING - 12.0;
    shapes::arc_swept(&mut leaf, at(0.0, sill), at(WINDOW, sill), PI)?;
    shapes::line(&mut leaf, at(-WINDOW, sill), at(WINDOW, sill))?;
    let found = areas(&leaf)?.into_iter().max_by_key(|area| area.borders.len());
    let found = found.ok_or_else(|| Error::refused("the door is open"))?;
    let plank = raise(&mut stage.shapes, &front(DOOR), &found.borders, DOOR)?;
    let area = 2.0 * wide * (shoulder - 3.0) + segment(round, wide) - PI / 2.0 * WINDOW * WINDOW;
    let volume = measure(&stage.shapes, &plank)?.volume;
    stage.proof("Volume of the door before its grooves", volume, "mm³", area * DOOR);
    let grooves = (1..5).map(|k| -wide + 2.0 * wide * f64::from(k) / 5.0);
    let grooves =
        grooves.map(|x| block(&mut stage.shapes, Vec3::new(x - 0.6, -1.0, -5.0), Vec3::new(x + 0.6, 1.2, top)));
    let grooves = grooves.collect::<Result<Vec<_>>>()?;
    let plank = cut(&stage.shapes, &plank, &grooves.iter().collect::<Vec<_>>())?;

    stage.step("Iron work", "Two hinge straps end in curls of arcs that go on. The handle stands off the door.");
    let mut iron = vec![];
    for z in [22.0, 62.0] {
        let mut strap = Drawing::default();
        let x = -wide + 2.0;
        let bar = shapes::line(&mut strap, at(x, z), at(x + 28.0, z))?;
        let one = shapes::arc_onwards(&mut strap, bar, at(x + 28.0, z), at(x + 38.0, z + 10.0))?;
        let two = shapes::arc_onwards(&mut strap, one, at(x + 38.0, z + 10.0), at(x + 31.0, z + 17.0))?;
        let three = shapes::arc_onwards(&mut strap, two, at(x + 31.0, z + 17.0), at(x + 26.0, z + 12.0))?;
        let path = paths(&strap, &[bar, one, two, three])?.remove(0);
        let body = tube(&mut stage.shapes, &stood(&path), 3.6)?;
        iron.push(moved(&mut stage.shapes, &body, &Matrix { origin: -Vec3::Y * 1.0, ..Matrix::IDENTITY })?);
        for (_, piece) in path {
            wall.curves.push(exact(&mut wall.points, piece));
        }
    }
    let knob = wide - 12.0;
    let ends = [Vec3::new(knob, -0.5, 45.0), Vec3::new(knob, -0.5, 75.0)];
    let bow = Segment::arc_through([ends[0], Vec3::new(knob, -13.0, 60.0), ends[1]])?;
    let handle = tube(&mut stage.shapes, std::slice::from_ref(&bow), 4.5)?;
    for end in ends {
        iron.push(rod(&mut stage.shapes, end + Vec3::Y * 0.5, end - Vec3::Y * 1.5, 5.0)?);
    }
    for x in [-6.0, 6.0] {
        let bar = rod(
            &mut stage.shapes,
            Vec3::new(x, 3.5, sill),
            Vec3::new(x, 3.5, sill + (WINDOW * WINDOW - x * x).sqrt()),
            1.2,
        )?;
        iron.push(bar);
    }
    let spin = turn(&Axis { origin: Vec3::new(-wide, 0.0, 0.0), direction: Vec3::Z }, -open)?;
    let plank = moved(&mut stage.shapes, &plank, &spin)?;
    stage.show("Door", Look::Wood, plank)?;
    let irons = together(&iron)?;
    let irons = moved(&mut stage.shapes, &irons, &spin)?;
    stage.show("Hinges, rose plates and bars", Look::Black, irons)?;
    let handle = moved(&mut stage.shapes, &handle, &spin)?;
    stage.show("Handle", Look::Brass, handle)?;
    let step = block(&mut stage.shapes, Vec3::new(-side - 6.0, -30.0, -7.0), Vec3::new(side + 6.0, WALL + 4.0, 0.0))?;
    stage.show("Step", Look::Aluminium, step)?;

    // The sketch floats to the left, the handle standing off it as in the door.
    let aside = Vec3::new(-2.0 * side - 20.0, 0.0, 0.0);
    let mut drawn = vec![];
    for sketch in [&wall, &band, &leaf] {
        for number in 0..sketch.curves.len() {
            drawn.push(sketch.segment(number as u32)?);
        }
    }
    let flat = wires(&mut stage.shapes, &drawn, 1.0)?;
    let flat = moved(&mut stage.shapes, &flat, &Matrix { origin: aside, ..upright })?;
    stage.mark("Sketch of wall, arch and door", flat)?;
    let bent = wires(&mut stage.shapes, std::slice::from_ref(&bow), 1.6)?;
    let bent = moved(&mut stage.shapes, &bent, &Matrix { origin: aside, ..Matrix::IDENTITY })?;
    stage.mark("Arc of the handle", bent)?;
    let three = [at(half, SPRING), at(0.0, SPRING + rise), at(-half, SPRING), centre];
    let three = three.map(|p| upright.point(p) + aside);
    let points = dots(&mut stage.shapes, &three, 4.0)?;
    stage.mark("Three points of the arch and the centre", points)
}
