// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cooling plate whose channel runs in the middle of the metal between its holes and edges.

use super::to_border;
use crate::draw::{at, level, line, raise, round_hole, rounded_rectangle, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3,
    area::{self, cut, join},
    curve,
    sketch::{Area, Border, Corners, Curve, CurveKind, Drawing, Ends, areas, medial_axis, outline_around},
    solid::{End, cone},
};

pub(super) const EXAMPLE: Example = Example {
    key: "cold_plate",
    name: "Cooling plate with a water channel",
    about: "A plate under power electronics, with openings for screws and plugs. The water has to stay well away from \
            each opening and from the edge. So the channel is milled along the middle line of the plate: the rounds of \
            it, without the dead ends, and a way in and out.",
    look_at: "The clear cover floats above the open channel. Change the size of the openings and the channel moves to \
              stay in the middle. Orange marks the dead ends that were left out.",
    variants: &["all places equally far from two sides (medial axis), straight roof over an outline"],
    settings: &[
        Setting::length("opening", "Radius of the round openings", 15.0, 10.0, 19.0),
        Setting::length("channel", "Width of the channel", 7.0, 4.0, 9.0),
        Setting::length("slot", "Half length of the plug slot", 22.0, 12.0, 30.0),
        Setting::length("lift", "Height of the cover above the plate", 75.0, 2.0, 100.0),
    ],
    build,
};

const WIDE: f64 = 220.0;
const DEEP: f64 = 140.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (opening, channel) = (values.number("opening")?, values.number("channel")?);
    let (slot, lift) = (values.number("slot")?, values.number("lift")?);

    stage.step("Drawing", "A plate of 220 by 140 mm with three round openings and a slot for a plug.");
    let mut borders = vec![rounded_rectangle(at(-WIDE / 2.0, -DEEP / 2.0), at(WIDE / 2.0, DEEP / 2.0), 16.0)?];
    for centre in [at(-55.0, 20.0), at(0.0, -22.0), at(58.0, 18.0)] {
        borders.push(round_hole(centre, opening));
    }
    let turned = |border: Border| border.iter().rev().map(|(n, piece)| (*n, piece.reversed())).collect::<Border>();
    borders.push(turned(rounded_rectangle(at(-slot, 30.0), at(slot, 42.0), 5.9)?));
    let found = join(&borders)?;
    let [found] = found.as_slice() else { return Err(Error::broken("the plate is not one area")) };
    let plate = Area { place: Frame::WORLD, borders: found.borders.clone(), size: found.size, centre: Vec3::ZERO };
    let base = raise(&mut stage.shapes, &level(0.0), &plate.borders, 6.0)?;
    stage.show("Bottom of the plate", Look::Aluminium, base)?;

    stage.step("Middle line", "All places of the plate that have two nearest places on its edges.");
    let axis = medial_axis(&plate)?;
    let farthest = axis.nodes.iter().map(|node| node.radius).fold(0.0, f64::max);
    let off = axis.nodes.iter().map(|node| (to_border(&plate.borders, node.place) - node.radius).abs() / farthest);
    stage.proof("Largest error of a distance to the edge", off.fold(0.0, f64::max), "", 0.0);
    // Take dead ends off one after the other: what stays are rounds, in which water can run.
    let mut kept: Vec<bool> = vec![true; axis.edges.len()];
    loop {
        let ends = |node: u32| {
            let edges = axis.edges.iter().zip(&kept).filter(|(_, kept)| **kept);
            edges.map(|(edge, _)| edge.nodes.iter().filter(|&&n| n == node).count()).sum::<usize>()
        };
        let dead = axis.edges.iter().enumerate().find(|(i, edge)| kept[*i] && edge.nodes.iter().any(|&n| ends(n) == 1));
        let Some((dead, _)) = dead else { break };
        kept[dead] = false;
    }
    stage.note("Lines of the middle", axis.edges.len() as f64, "");
    stage.note("Lines that carry water", kept.iter().filter(|kept| **kept).count() as f64, "");

    stage.step("Channel", "Around each kept line its outline, half the width on both sides, and all of them joined.");
    let mut strips: Vec<Border> = Vec::new();
    let mut curves: Vec<curve::Segment> =
        axis.edges.iter().zip(&kept).filter(|(_, kept)| **kept).map(|(edge, _)| edge.curve.clone()).collect();
    // The way in from the left and out to the right: from the edge of the plate to the nearest meeting of lines.
    for side in [-1.0, 1.0] {
        let edge = at(side * (WIDE / 2.0 + 4.0), 0.0);
        let nodes = axis.edges.iter().zip(&kept).filter(|(_, kept)| **kept).flat_map(|(edge, _)| edge.nodes);
        let near = nodes.map(|n| axis.nodes[n as usize].place);
        let near = near.min_by(|a, b| (*a - edge).length().total_cmp(&(*b - edge).length()));
        curves.push(line(edge, near.ok_or_else(|| Error::broken("no rounds"))?)?);
    }
    for curve in &curves {
        strips.extend(around(curve, channel)?);
    }
    let water = join(&strips)?;
    let water: Vec<Border> = water.into_iter().flat_map(|area| area.borders).collect();
    let top = cut(&plate.borders, &water)?;
    for (number, area) in top.iter().enumerate() {
        let body = raise(&mut stage.shapes, &level(6.0), &area.borders, 7.0)?;
        stage.show(format!("Top of the plate {}", number + 1), Look::Aluminium, body)?;
    }
    for (number, area) in area::common(&water, &plate.borders)?.iter().enumerate() {
        let body = raise(&mut stage.shapes, &level(6.0), &area.borders, 4.0)?;
        stage.show(format!("Water {}", number + 1), Look::Blue, body)?;
    }
    for (number, (edge, _)) in axis.edges.iter().zip(&kept).filter(|(_, kept)| !**kept).enumerate() {
        let wire = wires(&mut stage.shapes, [&edge.curve], 1.4)?;
        let up = echoes_kernel::Matrix { origin: Vec3::Z * 13.8, ..Matrix::IDENTITY };
        let wire = echoes_kernel::moved(&mut stage.shapes, &wire, &up)?;
        stage.mark(format!("Dead end {}", number + 1), wire)?;
    }

    stage.step("Cover and nipples", "A clear cover that closes the channel, and a nipple for each hose.");
    let lid = raise(&mut stage.shapes, &level(13.0 + lift), &plate.borders, 3.0)?;
    stage.show("Cover", Look::Clear, lid)?;
    for (number, side) in [-1.0, 1.0].into_iter().enumerate() {
        let end = |x: f64, radius: f64| End { centre: Vec3::new(side * x, 0.0, 9.0), radius };
        let nipple = cone(&mut stage.shapes, end(WIDE / 2.0 + 0.5, 5.0), end(WIDE / 2.0 + 20.0, 4.0))?;
        stage.show(format!("Nipple {}", number + 1), Look::Brass, nipple)?;
    }
    Ok(())
}

/// The outline around a curve, as wide as the channel, with round ends.
fn around(curve: &curve::Segment, wide: f64) -> Result<Vec<Border>> {
    let mut drawing = Drawing::default();
    let (start, end) = (drawing.point(curve.start_point()), drawing.point(curve.end_point()));
    let kind = CurveKind::Exact { curve: curve.clone(), start, end };
    drawing.curves.push(Curve { kind, construction: false, reference: false });
    let towards = curve.curve.point((curve.start + curve.end) / 2.0) + Vec3::new(0.37, 0.91, 0.0);
    outline_around(&mut drawing, &[0], towards, [wide / 2.0, wide / 2.0], Corners::Round, Ends::Round)?;
    // Only now: what was drawn beside a construction curve would be construction curves too.
    drawing.curves[0].construction = true;
    Ok(areas(&drawing)?.into_iter().flat_map(|area| area.borders).collect())
}
