// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A maple leaf whose veins are its middle line.

use super::to_border;
use crate::draw::{at, polygon, raise, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Frame, Matrix, Result, Vec3, area, moved,
    sketch::{Area, medial_axis},
    solid::torus,
};

pub(super) const EXAMPLE: Example = Example {
    key: "maple_leaf",
    name: "Maple leaf with its veins",
    about: "A leaf cut from a plate. Only its jagged outline is drawn. Its veins are the middle line of this outline: \
            they run into every point of the leaf by themselves, thickest where the leaf is widest.",
    look_at: "Orange rings are the largest circles that fit at places where veins meet: each touches the edge of the \
              leaf three times. Cut the bays deeper or make the leaf wider and the veins follow.",
    variants: &["all places equally far from two sides (medial axis), straight roof over an outline"],
    settings: &[
        Setting::factor("cut", "Depth of the bays between the lobes", 0.6, 0.0, 1.0),
        Setting::factor("width", "Width of the leaf", 1.0, 0.8, 1.25),
        Setting::factor("vein", "Thickness of the veins", 1.0, 0.5, 1.6),
        Setting::count("rings", "Touching circles shown", 3, 0, 5),
    ],
    build,
};

/// The right half from the stem to the tip: x, y, and whether it is the bottom of a bay.
const HALF: [(f64, f64, bool); 14] = [
    (3.0, -52.0, false),
    (6.0, -30.0, true),
    (36.0, -44.0, false),
    (33.0, -30.0, false),
    (58.0, -10.0, false),
    (46.0, -7.0, false),
    (54.0, 6.0, false),
    (24.0, 6.0, true),
    (50.0, 36.0, false),
    (37.0, 34.0, false),
    (36.0, 47.0, false),
    (14.0, 34.0, true),
    (19.0, 60.0, false),
    (8.0, 56.0, false),
];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (deep, width) = (values.number("cut")?, values.number("width")?);
    let (vein, rings) = (values.number("vein")?, values.count("rings")?);

    stage.step("Outline", "Straight sides from the stem to the tip, the same on both halves.");
    let half = |side: f64| {
        HALF.iter().map(move |&(x, y, bay)| {
            // A deeper bay moves its bottom towards the middle of the leaf.
            let pull = if bay { 1.0 - 0.45 * (deep - 0.5) } else { 1.0 };
            at(side * width * x * pull, y * pull)
        })
    };
    let mut points = vec![at(-3.0, -80.0), at(3.0, -80.0)];
    points.extend(half(1.0));
    points.push(at(0.0, 80.0));
    points.extend(half(-1.0).rev());
    let outline = polygon(&points)?;
    let found = area::join(std::slice::from_ref(&outline))?;
    let [found] = found.as_slice() else { return Err(Error::broken("the leaf is not one area")) };
    let leaf = Area { place: Frame::WORLD, borders: found.borders.clone(), size: found.size, centre: Vec3::ZERO };
    // Stands upright: x to the right, y up.
    let stand = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::ZERO };
    let blade = raise(&mut stage.shapes, &Frame::WORLD, &leaf.borders, 3.0)?;
    let blade = moved(&mut stage.shapes, &blade, &stand)?;
    stage.show("Leaf", Look::Copper, blade)?;

    stage.step("Middle line", "All places of the leaf that have two nearest places on the edge.");
    let axis = medial_axis(&leaf)?;
    let farthest = axis.nodes.iter().map(|node| node.radius).fold(0.0, f64::max);
    stage.note("Lines of the middle", axis.edges.len() as f64, "");
    stage.note("Widest circle in the leaf", 2.0 * farthest, "mm");
    let off = axis.nodes.iter().map(|node| (to_border(&leaf.borders, node.place) - node.radius).abs() / farthest);
    stage.proof("Largest error of a distance to the edge", off.fold(0.0, f64::max), "", 0.0);

    stage.step("Veins", "A round rod along every line, thicker where the leaf around it is wider.");
    for (number, edge) in axis.edges.iter().enumerate() {
        let wide = edge.nodes.map(|node| axis.nodes[node as usize].radius);
        let thick = vein * (0.8 + 3.0 * (wide[0] + wide[1]) / 2.0 / farthest);
        let rod = wires(&mut stage.shapes, [&edge.curve], thick)?;
        let rod = moved(&mut stage.shapes, &rod, &Matrix { origin: Vec3::Z * 3.0, ..Matrix::IDENTITY })?;
        let rod = moved(&mut stage.shapes, &rod, &stand)?;
        stage.show(format!("Vein {}", number + 1), Look::Yellow, rod)?;
    }

    stage.step("Touching circles", "The largest circle around a meeting place of veins: it touches the edge thrice.");
    let mut meeting: Vec<usize> = (0..axis.nodes.len())
        .filter(|&node| axis.edges.iter().filter(|edge| edge.nodes.contains(&(node as u32))).count() > 2)
        .collect();
    meeting.sort_by(|&a, &b| axis.nodes[b].radius.total_cmp(&axis.nodes[a].radius));
    // Those that lie apart, the largest first, so that the rings do not hide each other.
    let mut chosen: Vec<usize> = Vec::new();
    for node in meeting {
        let apart = |&other: &usize| {
            let way = axis.nodes[node].place - axis.nodes[other].place;
            way.length() > 0.8 * (axis.nodes[node].radius + axis.nodes[other].radius)
        };
        if chosen.len() < rings as usize && chosen.iter().all(apart) {
            chosen.push(node);
        }
    }
    for (number, node) in chosen.into_iter().enumerate() {
        let node = axis.nodes[node];
        let centre = stand.x * node.place.x + stand.y * node.place.y + stand.z * 4.0;
        let around = Axis { origin: centre, direction: stand.z };
        let ring = torus(&mut stage.shapes, &around, node.radius, 0.7)?;
        stage.mark(format!("Circle {}", number + 1), ring)?;
    }
    Ok(())
}
