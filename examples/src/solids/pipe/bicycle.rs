// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Every part of a bicycle that carries or rolls is a tube: the frame, the fork, the bar, the rims and the tyres.

use super::{VARIANT, bent, length, plain, running, section_area};
use crate::draw::{line, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Result, Shapes, Vec3, cut, measure,
    solid::{Pipe, PipeSection, pipe},
};

pub(super) const EXAMPLE: Example = Example {
    key: "bicycle",
    name: "Bicycle with a tube frame",
    about: "A road bicycle built almost wholly of pipes. Every frame tube is a hollow pipe of its own, the drop bar is one \
            pipe along a path with rounded corners, the rims are hollow squares and the tyres round rings.",
    look_at: "Hide the seat post and the steerer and look into the frame tubes: they are hollow. The piece in front is a length \
              of the lower tube cut open. Change its section and the wall, or the bends of the bar.",
    variants: &[VARIANT],
    settings: &[
        Setting::choice("section", "Section of the lower tube", &["round", "square", "triangle"]),
        Setting::length("size", "Width of the lower tube", 36.0, 28.0, 42.0),
        Setting::length("wall", "Wall of the frame tubes", 2.5, 1.0, 4.0),
        Setting::length("bend", "Radius of the bends of the bar", 42.0, 24.0, 45.0),
    ],
    build,
};

/// Axles, bottom bracket, top of the seat tube and both ends of the head tube.
pub(super) const REAR: (f64, f64) = (0.0, 340.0);
pub(super) const FRONT: (f64, f64) = (1000.0, 340.0);
pub(super) const CRANK: (f64, f64) = (420.0, 280.0);
pub(super) const SEAT: (f64, f64) = (268.0, 777.0);
const HEAD_LOW: (f64, f64) = (845.0, 650.0);
const HEAD_HIGH: (f64, f64) = (805.0, 785.0);

/// A point of the side view, moved sideways by `y`.
pub(super) fn p((x, z): (f64, f64), y: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A full round bar or a hollow tube along straight pieces.
pub(super) fn tube(shapes: &mut Shapes, from: Vec3, to: Vec3, section: PipeSection, size: f64) -> Result<Body> {
    pipe(shapes, &plain(&[line(from, to)?], section, size))
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let section = match values.choice("section")? {
        "square" => PipeSection::Square,
        "triangle" => PipeSection::Triangle,
        _ => PipeSection::Round,
    };
    let (size, wall) = (values.number("size")?, values.number("wall")?);
    frame(stage, section, size, wall)?;
    fork_and_bar(stage, wall, values.number("bend")?)?;
    running::wheels(stage)?;
    running::drive_and_saddle(stage)?;
    sample(stage, section, size, wall)
}

fn frame(stage: &mut Stage, section: PipeSection, size: f64, wall: f64) -> Result<()> {
    stage.step(
        "Frame tubes",
        format!("Each tube is one hollow pipe with a wall of {wall} mm. It ends at the shell or tube that it meets."),
    );
    // Name, the two ends, how far each end stops short of them, shape and width
    let mut tubes = vec![
        ("Top tube".to_owned(), p((272.0, 765.0), 0.0), p((818.0, 764.0), 0.0), [14.0, 20.0], PipeSection::Round, 29.0),
        ("Lower tube".to_owned(), p(CRANK, 0.0), p((838.0, 672.0), 0.0), [23.0, 21.0], section, size),
        ("Seat tube".to_owned(), p(CRANK, 0.0), p(SEAT, 0.0), [23.0, 0.0], PipeSection::Round, 31.0),
        ("Head tube".to_owned(), p(HEAD_LOW, 0.0), p(HEAD_HIGH, 0.0), [0.0, 0.0], PipeSection::Round, 44.0),
    ];
    for (name, side) in [("right", -1.0), ("left", 1.0)] {
        let axle = p(REAR, 62.0 * side);
        tubes.push((format!("Chain stay, {name}"), p(CRANK, 24.0 * side), axle, [22.0, 0.0], PipeSection::Round, 19.0));
        let top = p((284.0, 726.0), 15.0 * side);
        tubes.push((format!("Seat stay, {name}"), top, axle, [8.0, 0.0], PipeSection::Round, 16.0));
    }
    for (name, from, to, short, shape, size) in tubes {
        let way = (to - from).unit().ok_or_else(|| Error::argument("a tube without length"))?;
        let path = [line(from + way * short[0], to - way * short[1])?];
        let inside = wall.min(size / 6.0);
        let tube = pipe(&mut stage.shapes, &Pipe { wall: Some(inside), ..plain(&path, shape, size) })?;
        stage.show(name, Look::Blue, tube)?;
    }

    stage.step(
        "Shell and dropouts",
        "The crank shell joins three tubes at the bottom; small plates hold the rear axle.",
    );
    let shell = [line(p(CRANK, -36.0), p(CRANK, 36.0))?];
    let shell = pipe(&mut stage.shapes, &Pipe { wall: Some(4.0), ..plain(&shell, PipeSection::Round, 48.0) })?;
    stage.show("Crank shell", Look::Blue, shell)?;
    let mut plates = Vec::new();
    for side in [-1.0, 1.0] {
        plates.push(rod(&mut stage.shapes, p(REAR, 58.0 * side), p(REAR, 68.0 * side), 16.0)?);
    }
    stage.show("Dropouts", Look::Aluminium, together(&plates)?)
}

fn fork_and_bar(stage: &mut Stage, wall: f64, bend: f64) -> Result<()> {
    stage.step(
        "Fork",
        "Two blades bent forwards near the wheel, a crown, and a steerer that turns inside the head tube.",
    );
    let down = (p(HEAD_LOW, 0.0) - p(HEAD_HIGH, 0.0)).unit().ok_or_else(|| Error::broken("the head tube"))?;
    let crown = p(HEAD_LOW, 0.0) + down * 30.0;
    for (name, side) in [("right", -1.0), ("left", 1.0)] {
        let y = Vec3::Y * 44.0 * side;
        let path = bent(&[crown + y, crown + down * 190.0 + y, p(FRONT, 55.0 * side)], 150.0)?;
        let blade = Pipe { wall: Some(wall.min(2.0)), ..plain(&path, PipeSection::Round, 23.0) };
        let blade = pipe(&mut stage.shapes, &blade)?;
        stage.show(format!("Fork blade, {name}"), Look::Steel, blade)?;
    }
    let bar = rod(&mut stage.shapes, crown - Vec3::Y * 58.0, crown + Vec3::Y * 58.0, 15.0)?;
    stage.show("Fork crown", Look::Steel, bar)?;
    let top = p(HEAD_HIGH, 0.0) - down * 40.0;
    let axis = [line(crown, top)?];
    let steerer = pipe(&mut stage.shapes, &Pipe { wall: Some(2.0), ..plain(&axis, PipeSection::Round, 30.0) })?;
    stage.show("Steerer", Look::Aluminium, steerer)?;

    stage.step(
        "Stem and drop bar",
        format!("The bar is one pipe of 24 mm along a path whose corners are bends of {bend} mm."),
    );
    let (mid, high) = (880.0, 850.0);
    let stem = [line(top, Vec3::new(mid, 0.0, high))?];
    let stem = pipe(&mut stage.shapes, &plain(&stem, PipeSection::Square, 26.0))?;
    stage.show("Stem", Look::Black, stem)?;
    let (w, out, drop) = (205.0, 985.0, 722.0);
    let points = [
        Vec3::new(850.0, -w, drop),
        Vec3::new(out, -w, drop),
        Vec3::new(out, -w, high),
        Vec3::new(mid, -w, high),
        Vec3::new(mid, w, high),
        Vec3::new(out, w, high),
        Vec3::new(out, w, drop),
        Vec3::new(850.0, w, drop),
    ];
    let path = bent(&points, bend)?;
    let bar = pipe(&mut stage.shapes, &plain(&path, PipeSection::Round, 24.0))?;
    stage.note("Length of the bar", length(&path), "mm");
    let wires = crate::draw::wires(&mut stage.shapes, &path, 3.0)?;
    stage.tool("Path of the bar", wires)?;
    stage.show("Drop bar", Look::Black, bar)
}

/// A length of the lower tube, cut open along its middle and laid in front of the bicycle.
fn sample(stage: &mut Stage, section: PipeSection, size: f64, wall: f64) -> Result<()> {
    stage.step(
        "A piece of the tube cut open",
        format!("180 mm of the lower tube at three times its width, with walls of {wall} mm, cut lengthwise."),
    );
    let (long, big, thick) = (300.0, size * 3.0, wall * 3.0);
    let from = Vec3::new(330.0, -330.0, 70.0);
    let path = [line(from, from + Vec3::X * long)?];
    let piece = pipe(&mut stage.shapes, &Pipe { wall: Some(thick), ..plain(&path, section, big) })?;
    let knife = crate::draw::block(
        &mut stage.shapes,
        from + Vec3::new(-1.0, -big, -big),
        from + Vec3::new(long + 1.0, 0.0, big),
    )?;
    let half = cut(&stage.shapes, &piece, &[&knife])?;
    let volume = measure(&stage.shapes, &half)?.volume;
    stage.proof("Volume of the cut piece", volume, "mm³", section_area(section, big, Some(thick)) * long / 2.0);
    stage.show("Tube cut open", Look::Yellow, half)
}
