// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What is in the pendant besides the board: all of the base that stays, and what is new on the Lid.

use super::board::USB_DEGREES;
use super::catalogue::coil;
use super::mounts::Mount;
use super::switch::Switch;
use super::wires::Bridge;
use crate::base::Base;
use crate::clearance::Prism;
use crate::flat::{DRAWER, Ray, Span, both_sides, circle, polar, rectangle, ring_piece};
use crate::parameters::PlanNumbers;
use cad::Result;

/// The hooks of the drawer's guide on the Lid.
pub const HOOKS: [&str; 5] =
    ["drawer.hook_T-", "drawer.hook_T+", "drawer.hook_X_f", "drawer.hook_M-", "drawer.hook_M+"];

/// Something of the base that stays.
#[derive(Clone, Debug)]
pub struct Obstacle {
    /// Where it is.
    pub body: Prism,
    /// What the posts of the board and the compass have to know of it.
    pub kind: Kind,
}

/// What is special about an obstacle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// It is a piece of the Lid, so a post of the board may grow together with it.
    PartOfLid,
    /// It is of steel, or like the battery not good for a compass either.
    Metal,
    /// Neither.
    Other,
}

/// Everything of the base that stays.
pub fn of_base(numbers: &PlanNumbers, base: &Base) -> Result<Vec<Obstacle>> {
    let mut all = Vec::new();
    of_lid(numbers, base, &mut all)?;
    of_drawer(base, &mut all)?;
    of_battery_and_switch(base, &mut all)?;
    of_sleeve(base, &mut all)?;
    of_bridge(base, &mut all)?;

    let screws = base.at("shell.lid_screws")?;
    let (away, z) = (screws.number("R")?, screws.span("z")?);
    for degrees in screws.numbers("angles_deg")? {
        all.push(obstacle(Kind::Metal, circle(polar(away, degrees), 1.0, 16), z));
    }
    Ok(all)
}

fn obstacle(kind: Kind, outline: Vec<[f64; 2]>, z: Span) -> Obstacle {
    Obstacle { body: Prism::new(outline, z), kind }
}

fn of_lid(numbers: &PlanNumbers, base: &Base, all: &mut Vec<Obstacle>) -> Result<()> {
    let rib = base.at("lid.rib")?;
    all.push(obstacle(Kind::PartOfLid, ring_piece(rib.span("R")?, rib.span("deg")?), rib.span("z")?));
    for post in base.sleeve_posts()? {
        all.push(obstacle(Kind::PartOfLid, circle(post.centre(), post.radius, 36), post.z));
    }

    // The tongue that closes the opening for the USB socket: a wide wing, and on it the block that holds the plug back.
    let tongue = base.at("lid.usb_tongue")?;
    let ray = Ray::at(USB_DEGREES);
    let wing = ray.rectangle([tongue.number("r_in")?, base.outer], both_sides(tongue.number("wing_s")?));
    all.push(obstacle(Kind::Other, wing, [base.lid_face, tongue.number("wing_z_top")?]));
    let r = [numbers.tongue_upper_r_in, tongue.number("upper_r_out")?];
    let block = ray.rectangle(r, both_sides(tongue.number("upper_s")?));
    all.push(obstacle(Kind::Other, block, [base.lid_face, tongue.number("upper_z_top")?]));

    let guide = base.at("latch.shell_guide")?;
    let guide_piece = ring_piece([guide.number("R.0")?, base.bore], guide.span("deg")?);
    all.push(obstacle(Kind::Other, guide_piece, guide.span("z")?));
    Ok(())
}

fn of_drawer(base: &Base, all: &mut Vec<Obstacle>) -> Result<()> {
    /// Beyond this there is no board.
    const MOUTH: f64 = 33.0;
    let cavity = base.at("drawer.cavity")?;
    let band = DRAWER.rectangle([cavity.number("d.0")?, MOUTH], cavity.span("t")?);
    all.push(obstacle(Kind::Other, band, cavity.span("z")?));
    let tail = base.at("drawer.tail_block")?;
    let block = DRAWER.rectangle(tail.span("d")?, tail.span("t")?);
    all.push(obstacle(Kind::Other, block, [base.lid_face, tail.number("z_top")?]));
    for name in HOOKS {
        let hook = base.at(name)?;
        let column = DRAWER.rectangle(hook.span("d")?, hook.span("t")?);
        all.push(obstacle(Kind::PartOfLid, column, [base.lid_face, hook.number("z_top")?]));
    }
    let spring = base.at("drawer.spring")?;
    let (radius, t, z) = (spring.number("od")? / 2.0, spring.number("t")?, spring.number("z")?);
    let coil = DRAWER.rectangle(spring.span("d")?, [t - radius, t + radius]);
    all.push(obstacle(Kind::Metal, coil, [z - radius, z + radius]));
    Ok(())
}

fn of_battery_and_switch(base: &Base, all: &mut Vec<Obstacle>) -> Result<()> {
    let pack = base.at("battery.pack")?;
    let [length, width] = [pack.number("size.0")?, pack.number("size.1")?];
    let outline = rectangle(pack.span("center")?, length, width, pack.number("rot_deg")?);
    all.push(obstacle(Kind::Metal, outline, pack.span("z")?));

    let switch = base.at("power_switch.base_part")?;
    let ray = Ray::at(switch.number("angle_deg")?);
    for piece in ["body", "legs", "cradle"] {
        let piece = switch.at(piece)?;
        let outline = ray.rectangle(piece.span("d")?, both_sides(piece.number("t_half")?));
        all.push(obstacle(Kind::Other, outline, piece.span("z")?));
    }
    Ok(())
}

/// The sleeve carries the lights. It and all that it holds may not be changed.
fn of_sleeve(base: &Base, all: &mut Vec<Obstacle>) -> Result<()> {
    let lobes = base.at("sleeve.lobes")?;
    let (away, radius, outer, z) = (lobes.number("R")?, lobes.number("r")?, lobes.number("R_max")?, lobes.span("z")?);
    for degrees in lobes.numbers("deg")? {
        all.push(obstacle(Kind::Other, circle(polar(away, degrees), radius, 32), z));
        all.push(obstacle(Kind::Other, Ray::at(degrees).rectangle([away, outer], both_sides(radius)), z));
    }
    let sockets = base.at("sleeve.sockets")?;
    let half = sockets.number("w_EST")? / 2.0;
    for degrees in sockets.numbers("deg")? {
        let outline = Ray::at(degrees).rectangle(sockets.span("R")?, both_sides(half));
        all.push(obstacle(Kind::Other, outline, [sockets.number("z.0")?, 8.8]));
    }
    Ok(())
}

/// The bridge carries the lights in the middle.
fn of_bridge(base: &Base, all: &mut Vec<Obstacle>) -> Result<()> {
    let bed = base.number("z_stack.z_bridge_bed")?;
    let plate = base.at("bridge.plate")?;
    all.push(obstacle(Kind::Other, plate_outline(base)?, plate.span("z")?));
    all.push(obstacle(Kind::Other, base.at("bridge.leg4")?.outline("")?, [bed, 9.0]));
    all.push(obstacle(Kind::Other, base.at("bridge.wire_arm")?.outline("")?, [bed, 9.6]));
    let arms = base.at("bridge.arms")?;
    for degrees in arms.numbers("deg")? {
        let outline = Ray::at(degrees).rectangle([17.0, arms.number("R_end")?], both_sides(arms.number("w")? / 2.0));
        all.push(obstacle(Kind::Other, outline, [bed, 9.0]));
    }
    let pins = base.at("bridge.seat3_pins")?;
    for middle in pins.outline("xy")? {
        let outline = circle(middle, pins.number("pad_d")? / 2.0, 32);
        all.push(obstacle(Kind::Other, outline, [pins.number("z_tip")?, 13.35]));
    }
    Ok(())
}

/// The plate of the bridge, seen from the front.
pub fn plate_outline(base: &Base) -> Result<Vec<[f64; 2]>> {
    let plate = base.at("bridge.plate")?;
    let ([left, right], [low, high]) = (plate.span("x")?, plate.span("y")?);
    Ok(vec![[left, low], [right, low], [right, high], [left, high]])
}

/// What is new on the Lid.
#[derive(Clone, Debug)]
pub struct New {
    /// The three posts.
    pub posts: Vec<Prism>,
    /// The rib behind the switch.
    pub rib: Prism,
    /// The bridge for the wires, the wires, and the coil under the battery.
    pub others: [Prism; 3],
}

impl New {
    /// Puts it together.
    pub fn plan(mounts: &[Mount], switch: &Switch, bridge: &Bridge, base: &Base) -> Result<New> {
        Ok(New {
            posts: mounts.iter().map(Mount::post).collect(),
            rib: switch.rib.prism(switch.ray),
            others: [bridge.prism(), bridge.bundle(), coil_under_battery(base)?],
        })
    }
}

/// The coil lies on the Lid under the middle of the battery, in place of a part of its foam.
pub fn coil_under_battery(base: &Base) -> Result<Prism> {
    let pack = base.at("battery.pack")?;
    let [length, width] = coil::SIZE;
    let outline = rectangle(pack.span("center")?, length, width, pack.number("rot_deg")?);
    Ok(Prism::new(outline, [base.lid_face, base.lid_face + coil::THICKNESS]))
}
