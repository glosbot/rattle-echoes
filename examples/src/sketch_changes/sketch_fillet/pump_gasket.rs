// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The gasket of a water pump: arcs and lines, with every corner between them rounded.

use super::{Corner, arcs_of, on_face, round};
use crate::draw::{at, circle, level, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3, cut,
    sketch::{
        self, Drawing,
        shapes::{arc_by_centre, circle as whole, line},
    },
};

pub(super) const EXAMPLE: Example = Example {
    key: "pump_gasket",
    name: "Gasket of a water pump",
    about: "The gasket between a pump and its cover. It was drawn as a large round middle, three small ears for the \
            screws and a straight tab with a fourth hole. Rounding every corner where they meet gives one smooth \
            outline, so that the sheet does not tear and no tool has to reach into a sharp notch.",
    look_at: "The orange pieces on the gasket show the sharp notches between the circles and lines, the yellow arcs \
              what replaced them. Make the radius larger or move the ears out.",
    variants: &["line and arc, arc and arc", "line and line"],
    settings: &[
        Setting::length("round", "Radius of the notches", 7.0, 2.0, 10.0),
        Setting::length("ears", "Distance of the ears from the middle", 36.0, 33.0, 39.0),
        Setting::length("tab", "Radius at the end of the tab", 6.0, 2.0, 9.0),
        Setting::length("bore", "Radius of the opening", 19.0, 14.0, 22.0),
    ],
    build,
};

/// The radius of the large middle, of the two side ears and of the top ear.
const MIDDLE: f64 = 30.0;
const EAR: f64 = 10.0;
const TOP: f64 = 9.0;
/// Half the width of the tab, and where it ends below.
const HALF: f64 = 15.0;
const END: f64 = -48.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, reach) = (values.number("round")?, values.number("ears")?);
    let (small, bore) = (values.number("tab")?, values.number("bore")?);

    stage.step(
        "Draw the gasket",
        format!("Arcs of a circle of {MIDDLE} mm, three ears around the screws and two lines down to a flat end."),
    );
    let mut raw = Drawing::default();
    let deg = |centre: Vec3, r: f64, angle: f64| {
        let turn = angle.to_radians();
        centre + at(r * turn.cos(), r * turn.sin())
    };
    let origin = Vec3::ZERO;
    let ears = [at(reach, 0.0), at(0.0, reach - 2.0), at(-reach, 0.0)];
    let mut middle = [0; 4];
    for (k, piece) in middle.iter_mut().enumerate() {
        let start = 90.0 * k as f64 - 90.0;
        let (from, to) = (deg(origin, MIDDLE, start), deg(origin, MIDDLE, start + 90.0));
        *piece = arc_by_centre(&mut raw, origin, from, to)?;
    }
    let right = arc_by_centre(&mut raw, ears[0], deg(ears[0], EAR, -165.0), deg(ears[0], EAR, 165.0))?;
    let top = arc_by_centre(&mut raw, ears[1], deg(ears[1], TOP, -60.0), deg(ears[1], TOP, 240.0))?;
    let left = arc_by_centre(&mut raw, ears[2], deg(ears[2], EAR, 15.0), deg(ears[2], EAR, 345.0))?;
    let (up_right, up_left) = (at(HALF, -20.0), at(-HALF, -20.0));
    let east = line(&mut raw, up_right, at(HALF, END))?;
    let south = line(&mut raw, at(HALF, END), at(-HALF, END))?;
    let west = line(&mut raw, at(-HALF, END), up_left)?;

    // Where the large circle meets the ears and the tab: the corners of the raw outline.
    let [meet_right, meet_top, meet_tab] =
        [crossing(reach, EAR), crossing(reach - 2.0, TOP), (HALF, -(MIDDLE * MIDDLE - HALF * HALF).sqrt())];
    let notch = |first: u32, first_near: Vec3, second: u32, second_near: Vec3, corner: Vec3| Corner {
        first: (first, first_near),
        second: (second, second_near),
        at: corner,
        radius,
    };
    let mid = |angle: f64| deg(origin, MIDDLE, angle);
    let outer = [deg(ears[0], EAR, 0.0), deg(ears[1], TOP, 90.0), deg(ears[2], EAR, 180.0)];
    let low = [at(HALF, -40.0), at(-HALF, -40.0)];
    let (a, b) = (meet_right, meet_top);
    let mut corners = vec![
        notch(middle[0], mid(-45.0), east, low[0], at(meet_tab.0, meet_tab.1)),
        notch(middle[0], mid(-35.0), right, outer[0], at(a.0, -a.1)),
        notch(middle[1], mid(45.0), right, outer[0], at(a.0, a.1)),
        notch(middle[1], mid(45.0), top, outer[1], at(b.1, b.0)),
        notch(middle[2], mid(135.0), top, outer[1], at(-b.1, b.0)),
        notch(middle[2], mid(135.0), left, outer[2], at(-a.0, a.1)),
        notch(middle[3], mid(225.0), left, outer[2], at(-a.0, -a.1)),
        notch(middle[3], mid(225.0), west, low[1], at(-meet_tab.0, meet_tab.1)),
    ];
    for (first, second, corner) in [(east, south, at(HALF, END)), (south, west, at(-HALF, END))] {
        corners.push(Corner::shared(first, second, corner, small));
    }

    stage.step("Round the corners", format!("Eight notches get {radius} mm, the two ends of the tab {small} mm."));
    let rounded = round(&raw, &corners)?;
    // The screw holes and the opening are circles of their own.
    let mut drawing = rounded.drawing.clone();
    for (centre, hole) in [(ears[0], 4.5), (ears[1], 4.0), (ears[2], 4.5), (at(0.0, -40.0), 3.5), (origin, bore)] {
        whole(&mut drawing, centre, hole)?;
    }
    let found = sketch::areas(&drawing)?;
    let outline = found.iter().find(|area| area.borders.len() == 6);
    let outline = outline.ok_or_else(|| Error::broken("a gasket without its five holes"))?.clone();

    stage.step("Cover", "The pump cover under the gasket has the same rounded outline, 10 mm thick.");
    let plane = Frame::WORLD;
    let cover = raise(&mut stage.shapes, &plane, &outline.borders, 10.0)?;
    let hub = raise(&mut stage.shapes, &level(9.0), &[circle(origin, bore - 0.5)], 5.0)?;
    let inside = raise(&mut stage.shapes, &level(4.0), &[circle(origin, bore - 4.0)], 12.0)?;
    let hub = cut(&stage.shapes, &hub, &[&inside])?;
    let cover = echoes_kernel::join(&stage.shapes, &[&cover, &hub])?;
    stage.show("Cover", Look::Aluminium, cover)?;

    let lift = 26.0;
    stage.step("Gasket", "A sheet of 1.5 mm with the rounded outline, held above the cover to show it.");
    let sheet = raise(&mut stage.shapes, &level(lift), &outline.borders, 1.5)?;
    stage.show("Gasket", Look::Green, sheet)?;
    let on_sheet = level(lift + 1.5);
    let cut_off = on_face(&mut stage.shapes, &on_sheet, 0.05, &rounded.cut_off, 0.8)?;
    stage.mark("Sharp notches cut off", cut_off)?;
    let arcs = on_face(&mut stage.shapes, &on_sheet, 0.05, &arcs_of(&rounded)?, 1.4)?;
    stage.show("New arcs", Look::Yellow, arcs)?;

    stage.step("Screws", "Four screws stand above their holes.");
    for (k, (centre, size)) in
        [(ears[0], 4.0), (ears[1], 3.5), (ears[2], 4.0), (at(0.0, -40.0), 3.0)].iter().enumerate()
    {
        let foot = *centre + Vec3::Z * (lift + 14.0);
        let shaft = rod(&mut stage.shapes, foot, foot + Vec3::Z * 12.0, *size - 0.8)?;
        let head = rod(&mut stage.shapes, foot + Vec3::Z * 11.0, foot + Vec3::Z * 15.0, *size + 2.0)?;
        let screw = echoes_kernel::join(&stage.shapes, &[&shaft, &head])?;
        stage.show(format!("Screw {}", k + 1), Look::Steel, screw)?;
    }

    // The arc of a notch touches the circle of the middle from outside: its centre is both radii away from the origin.
    let found = rounded.arcs.iter().take(8).map(|&arc| match rounded.drawing.curves.get(arc as usize) {
        Some(sketch::Curve { kind: sketch::CurveKind::Arc { centre, .. }, .. }) => {
            rounded.drawing.points[*centre as usize]
        }
        _ => Vec3::ZERO,
    });
    let centres: Vec<Vec3> = found.collect();
    let around: Vec<f64> =
        centres.iter().enumerate().filter(|(k, _)| *k != 0 && *k != 7).map(|(_, c)| c.length()).collect();
    let mean = around.iter().sum::<f64>() / around.len() as f64;
    stage.proof("Centre of an arc from the middle, both radii together", mean, "mm", MIDDLE + radius);
    let tab = centres.first().map_or(0.0, |c| c.x - HALF);
    stage.proof("Centre of an arc beside the tab from its line", tab, "mm", radius);
    Ok(())
}

/// Where the large circle and an ear at this distance cross: along the line to the ear and beside it.
fn crossing(distance: f64, ear: f64) -> (f64, f64) {
    let along = (distance * distance + MIDDLE * MIDDLE - ear * ear) / (2.0 * distance);
    (along, (MIDDLE * MIDDLE - along * along).sqrt())
}
