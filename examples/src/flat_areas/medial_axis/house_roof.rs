// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A model house: the roof lines come from the outline alone.

use super::to_border;
use crate::draw::{at, level, polygon, raise, rectangle, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3,
    area::{self, cut},
    measure, moved,
    sketch::{Area, Border, Corners, medial_axis, offset_areas, roof},
    surface::sew,
};

pub(super) const EXAMPLE: Example = Example {
    key: "house_roof",
    name: "House with a hip roof",
    about: "An architect's model of a house with a plan shaped like an L, a T or a ring around a court. Nobody has to \
            construct the roof: from the outline of the eaves the operation gives every hip, valley and ridge. In \
            front lies the plan, with the roof lines in black and the middle line of the same outline in orange.",
    look_at: "Change the shape of the plan and watch the roof follow. On the board see where the two kinds of lines \
              differ: at an inner corner the valley of the roof is straight and the middle line bends.",
    variants: &["all places equally far from two sides (medial axis), straight roof over an outline"],
    settings: &[
        Setting::choice("plan", "Shape of the plan", &["L shaped", "T shaped", "Around a court"]),
        Setting::length("wing", "Width of the wings", 56.0, 40.0, 58.0),
        Setting::angle("pitch", "Slope of the roof", 38.0, 20.0, 55.0),
        Setting::length("eaves", "Eaves beyond the walls", 6.0, 1.0, 10.0),
    ],
    build,
};

const LONG: f64 = 160.0;
const DEEP: f64 = 130.0;
const HIGH: f64 = 34.0;
const WALL: f64 = 4.0;

fn plan(shape: &str, wing: f64) -> Result<Vec<Border>> {
    let (x, y) = (LONG / 2.0, DEEP / 2.0);
    let low = -y + wing;
    Ok(match shape {
        "L shaped" => {
            vec![polygon(&[at(-x, -y), at(x, -y), at(x, low), at(-x + wing, low), at(-x + wing, y), at(-x, y)])?]
        }
        "T shaped" => {
            let (half, bar) = (wing / 2.0, y - wing);
            vec![polygon(&[
                at(-half, -y),
                at(half, -y),
                at(half, bar),
                at(x, bar),
                at(x, y),
                at(-x, y),
                at(-x, bar),
                at(-half, bar),
            ])?]
        }
        _ => {
            let narrow = wing.min(48.0);
            let inner = [
                at(-x + narrow, -y + narrow),
                at(-x + narrow, y - narrow),
                at(x - narrow, y - narrow),
                at(x - narrow, -y + narrow),
            ];
            vec![rectangle(at(-x, -y), at(x, y))?, polygon(&inner)?]
        }
    })
}

/// The only area that these borders (outer one first) enclose.
fn one_area(borders: &[Border]) -> Result<Area> {
    let joined = area::join(borders)?;
    let [area] = joined.as_slice() else { return Err(Error::broken("the plan is not one area")) };
    Ok(Area { place: Frame::WORLD, borders: area.borders.clone(), size: area.size, centre: Vec3::ZERO })
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (shape, wing) = (values.choice("plan")?, values.number("wing")?);
    let (pitch, eaves) = (values.angle("pitch")?, values.number("eaves")?);
    let house = one_area(&plan(shape, wing)?)?;

    stage.step("Ground", "A lawn under the house and in front of it.");
    let lawn = rectangle(at(-LONG / 2.0 - 24.0, -DEEP / 2.0 - 162.0), at(LONG / 2.0 + 24.0, DEEP / 2.0 + 20.0))?;
    let lawn = raise(&mut stage.shapes, &level(-4.0), &[lawn], 4.0)?;
    stage.show("Lawn", Look::Green, lawn)?;

    stage.step(
        "Walls",
        "What the plan covers and the plan shrunk by 4 mm does not, pushed up, with windows and a door.",
    );
    let inside = offset_areas(std::slice::from_ref(&house), -WALL, Corners::Sharp)?;
    let inside: Vec<Border> = inside.into_iter().flat_map(|area| area.borders).collect();
    let ring = cut(&house.borders, &inside)?;
    let ring: Vec<Border> = ring.into_iter().flat_map(|area| area.borders).collect();
    let walls = raise(&mut stage.shapes, &level(0.0), &ring, HIGH)?;
    let (mut holes, mut panes) = (Vec::new(), Vec::new());
    // The longest side that looks to the front gets the door.
    let sides: Vec<_> =
        house.borders.iter().flatten().map(|(_, piece)| (piece.start_point(), piece.end_point())).collect();
    let front = sides.iter().filter(|(a, b)| (a.y - b.y).abs() < 1e-9 && a.x < b.x);
    let front = front.min_by(|a, b| a.0.y.total_cmp(&b.0.y)).ok_or_else(|| Error::broken("no front"))?;
    for side in &sides {
        let (from, to) = *side;
        let length = (to - from).length();
        let way = (to - from) * (1.0 / length);
        let inward = at(-way.y, way.x);
        let slab = |start: f64, wide: f64, near: f64, far: f64| {
            let a = from + way * start;
            let b = from + way * (start + wide);
            polygon(&[a + inward * near, b + inward * near, b + inward * far, a + inward * far])
        };
        let count = ((length - 8.0) / 25.0).floor().max(0.0) as u32;
        for i in 0..count {
            let start = length * (f64::from(i) + 0.5) / f64::from(count) - 6.0;
            let is_door = side == front && i == count / 2;
            let (low, height) = if is_door { (0.0, 26.0) } else { (12.0, 13.0) };
            let hole = slab(start, 12.0, -2.0, WALL + 2.0)?;
            holes.push(raise(
                &mut stage.shapes,
                &level(low - if is_door { 1.0 } else { 0.0 }),
                &[hole],
                height + if is_door { 1.0 } else { 0.0 },
            )?);
            let pane = slab(start, 12.0, 1.4, 2.6)?;
            let pane = raise(&mut stage.shapes, &level(low), &[pane], height)?;
            panes.push((is_door, pane));
        }
    }
    let walls = echoes_kernel::cut(&stage.shapes, &walls, &holes.iter().collect::<Vec<_>>())?;
    stage.show("Walls", Look::White, walls)?;
    for (number, (is_door, pane)) in panes.into_iter().enumerate() {
        let (name, look) = match is_door {
            true => ("Door".to_string(), Look::Wood),
            false => (format!("Window {}", number + 1), Look::Blue),
        };
        stage.show(name, look, pane)?;
    }

    stage.step("Roof", "The outline grown by the eaves, and the straight roof over it, sewn from its faces.");
    let grown = offset_areas(std::slice::from_ref(&house), eaves, Corners::Sharp)?;
    let [grown] = grown.as_slice() else { return Err(Error::broken("the eaves are not one area")) };
    let lines = roof(grown)?;
    let solid = sew(&mut stage.shapes, &lines.solid(pitch)?)?;
    let surface = measure(&stage.shapes, &solid)?.area - grown.size;
    // Every face rises equally steeply, so the roof is larger than its outline by the same factor everywhere.
    stage.proof("Surface of the roof", surface, "mm²", grown.size / pitch.cos());
    let up = Matrix { origin: Vec3::Z * HIGH, ..Matrix::IDENTITY };
    let solid = moved(&mut stage.shapes, &solid, &up)?;
    stage.show("Roof", Look::Red, solid)?;
    let top = |node: u32| {
        let node = lines.nodes[node as usize];
        node.place + Vec3::Z * (HIGH + node.distance * pitch.tan())
    };
    for (number, edge) in lines.edges.iter().enumerate() {
        let tiles = rod(&mut stage.shapes, top(edge.nodes[0]), top(edge.nodes[1]), 1.1)?;
        stage.show(format!("Ridge tiles {}", number + 1), Look::Black, tiles)?;
    }

    stage.step("Chimney", "Beside the highest ridge.");
    let high = lines.nodes.iter().map(|node| node.distance).fold(0.0, f64::max);
    let level_edges = lines
        .edges
        .iter()
        .filter(|edge| edge.nodes.iter().all(|&node| (lines.nodes[node as usize].distance - high).abs() < 1e-6));
    let ridge = level_edges.map(|edge| edge.nodes.map(|node| lines.nodes[node as usize].place)).next();
    let spot = match ridge {
        Some([a, b]) => a + (b - a) * 0.7,
        None => lines.nodes.iter().find(|node| node.distance == high).map_or(Vec3::ZERO, |node| node.place),
    };
    let chimney = rectangle(spot - at(5.0, 5.0), spot + at(5.0, 5.0))?;
    let peak = HIGH + high * pitch.tan();
    let chimney = raise(&mut stage.shapes, &level(HIGH), &[chimney], peak - HIGH + 10.0)?;
    stage.show("Chimney", Look::Copper, chimney)?;

    stage.step("Plan", "The outline flat on the ground, with the roof lines in black and its middle line in orange.");
    let shift = at(0.0, -DEEP - 16.0);
    let paper = Matrix { origin: shift, ..Matrix::IDENTITY };
    let sheet = raise(&mut stage.shapes, &level(0.0), &grown.borders, 1.0)?;
    let sheet = moved(&mut stage.shapes, &sheet, &paper)?;
    stage.show("Plan", Look::White, sheet)?;
    for (number, edge) in lines.edges.iter().enumerate() {
        let [a, b] = edge.nodes.map(|node| lines.nodes[node as usize].place + shift + Vec3::Z * 1.6);
        let drawn = rod(&mut stage.shapes, a, b, 1.3)?;
        stage.show(format!("Roof line {}", number + 1), Look::Black, drawn)?;
    }
    let axis = medial_axis(grown)?;
    let farthest = axis.nodes.iter().map(|node| node.radius).fold(0.0, f64::max);
    // A second way: from every place of the middle line the nearest side is as far as it says.
    let off = axis.nodes.iter().map(|node| (to_border(&grown.borders, node.place) - node.radius).abs() / farthest);
    stage.proof("Middle line: largest error of a distance", off.fold(0.0, f64::max), "", 0.0);
    let lift = Matrix { origin: shift + Vec3::Z * 2.6, ..Matrix::IDENTITY };
    for (number, edge) in axis.edges.iter().enumerate() {
        let wire = wires(&mut stage.shapes, [&edge.curve], 2.4)?;
        let wire = moved(&mut stage.shapes, &wire, &lift)?;
        stage.mark(format!("Middle line {}", number + 1), wire)?;
    }
    Ok(())
}
