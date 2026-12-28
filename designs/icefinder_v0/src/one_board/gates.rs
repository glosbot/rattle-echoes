// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The checks of the plan. Every design is refused that breaks one of them, also the one for two boards, which does not
//! use this plan.

use super::OneBoard;
use super::board::{AIR, THICKNESS, tongue};
use super::catalogue::{controller, mode, screw, usb};
use super::obstacles::{self, New, Obstacle};
use super::parts::{Kind, PIN_LEFT, Part, Side, module, usb_pegs};
use super::switch::CONTACTS;
use crate::base::Base;
use crate::clearance::{Prism, gap, is_simple, margin};
use crate::flat::{DRAWER, area, circle, radius_of};
use crate::parameters::PlanNumbers;
use cad::python::sum;
use cad::{Result, Stop};

/// One check with what was measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate {
    /// Its name in the original.
    pub name: &'static str,
    /// What was measured. Where there are several numbers, the one that is nearest to its limit.
    pub value: f64,
    /// Whether it is good enough.
    pub holds: bool,
}

/// Stops when one of them does not hold.
pub fn refuse_failed(gates: &[Gate]) -> Result<()> {
    let failed: Vec<String> = gates.iter().filter(|gate| !gate.holds).map(|gate| format!("'{}'", gate.name)).collect();
    if failed.is_empty() {
        return Ok(());
    }
    Err(Stop::new("AssertionError", format!("IceFinder_v0 plan gates failed: [{}]", failed.join(", "))))
}

/// A plan with everything around it.
pub struct Checks<'a> {
    pub(super) numbers: &'a PlanNumbers,
    pub(super) base: &'a Base,
    pub(super) plan: &'a OneBoard,
    /// What stays of the base.
    pub(super) around: &'a [Obstacle],
    /// What is new on the Lid.
    pub(super) new: &'a New,
}

fn gate(name: &'static str, value: f64, holds: bool) -> Gate {
    Gate { name, value, holds }
}

fn at_least(name: &'static str, value: f64, least: f64) -> Gate {
    gate(name, value, value >= least)
}

fn at_most(name: &'static str, value: f64, most: f64) -> Gate {
    gate(name, value, value <= most)
}

fn none_of(name: &'static str, count: usize) -> Gate {
    gate(name, count as f64, count == 0)
}

fn least(values: impl IntoIterator<Item = f64>) -> f64 {
    values.into_iter().fold(f64::INFINITY, f64::min)
}

impl Checks<'_> {
    /// All of them in their order. The original has one more, `parts.courtyards inside the board`, which can never fail:
    /// it leaves out every part that there is.
    pub fn all(&self) -> Result<Vec<Gate>> {
        let mut gates = self.outline()?;
        gates.extend(self.parts());
        gates.extend(self.usb()?);
        gates.push(self.heights());
        gates.extend(self.mode_button());
        gates.extend(self.supports()?);
        gates.extend(self.wires()?);
        gates.extend(self.packing());
        gates.push(self.clearance());
        Ok(gates)
    }

    fn outline(&self) -> Result<Vec<Gate>> {
        let (board, pocket) = (&self.plan.board, &self.plan.switch.pocket);
        let edge = &board.outline;
        let radii = edge.iter().map(|point| radius_of(*point)).filter(|radius| *radius < tongue::END - 1e-6);
        let widest = radii.fold(0.0, f64::max);
        let nearest = least(edge.iter().map(|point| DRAWER.read(*point)[1]));
        let in_pocket = tongue::END <= pocket.r[1] - AIR + 1e-9 && tongue::HALF <= pocket.half - AIR + 1e-9;
        let band = self.base.at("drawer.cavity")?.number("t.1")?;
        Ok(vec![
            gate("outline.closed_simple_ccw", edge.len() as f64, is_simple(edge) && area(edge) > 0.0),
            at_least("outline.area_mm2", area(edge), 600.0),
            at_most("outline.R_max (excl. MODE tab)", widest, self.base.bore - self.numbers.edge_clear + 1e-6),
            gate("outline.MODE tab inside the shell pocket", tongue::END, in_pocket),
            at_least("outline.clear of the drawer band (t_min)", nearest, band + AIR - 1e-6),
        ])
    }

    fn parts(&self) -> Vec<Gate> {
        let OneBoard { board, parts, .. } = self.plan;
        let edge = &board.outline;
        let pins = self.plan.switch.pins.iter().map(|pin| margin(&circle(pin.at, pin.pad, 24), edge));
        let antenna = module::antenna(board);
        let [[beside, _], [_, notch_end]] = board.notch;
        let half = controller::WIDTH / 2.0;
        let strip = DRAWER.rectangle([-half, half], antenna);
        let [beside, before_pads] = [-half - beside, notch_end - antenna[1]];
        let is_free = gap(&strip, edge) >= 0.0;
        vec![
            none_of(
                "parts.big courtyards: no double booking (same side, incl. boss keep-outs)",
                self.overlapping(parts),
            ),
            at_least("controller.module pad field to board edge / notch", margin(&module::pads(board), edge), 0.30),
            at_least("mode.THT pad copper to board edge (179 scallop / tab)", least(pins), 0.25),
            gate(
                "controller.antenna strip over the board notch (side margin / pad-side margin)",
                before_pads,
                beside >= 0.45 && before_pads >= 0.20 && is_free,
            ),
            at_least("usb.GCT peg holes to MINI-1 land pattern", self.pegs_to_pads(), 0.30),
        ]
    }

    /// How many pairs of large parts, screws and posts want the same place on the same side.
    fn overlapping(&self, parts: &[Part]) -> usize {
        let mut pairs = 0;
        for (i, part) in parts.iter().enumerate() {
            let others = parts.iter().skip(i + 1).filter(|other| other.side == part.side && !other.is_with(part));
            pairs += others.filter(|other| gap(&part.courtyard, &other.courtyard) < 0.0).count();
            for (i, mount) in self.plan.mounts.iter().enumerate() {
                // The first post belongs to the switch.
                let is_its_own = part.kind == Kind::Switch && i == 0;
                let room = if part.side == Side::Top { mount.head().outline } else { mount.room_below() };
                pairs += usize::from(!is_its_own && gap(&part.courtyard, &room) < 0.0);
            }
        }
        pairs
    }

    /// The pegs of the USB socket come through the board under the controller, between its pads.
    fn pegs_to_pads(&self) -> f64 {
        let board = &self.plan.board;
        let holes = usb_pegs(board).map(|peg| circle(peg, usb::PEG_HOLE, 24));
        let pads = module::each_pad(board);
        least(holes.iter().flat_map(|hole| pads.iter().map(|pad| gap(hole, pad))))
    }

    fn usb(&self) -> Result<Vec<Gate>> {
        let board = &self.plan.board;
        let window = self.base.at("usb.opening")?;
        let window_top = window.number("window_z.1")?;
        let ring = self.base.number("z_stack.z_sleeve_ring_rear")?;
        let off_axis = (board.z[1] + usb::AXIS - window.number("axis_z")?).abs();
        let top = board.z[1] + usb::HEIGHT;
        let nose = self.base.number("usb.nose_R")?;
        let block = self.numbers.tongue_upper_r_in - board.usb_edge;
        Ok(vec![
            at_most("usb.axis vs base window axis", off_axis, 0.20),
            at_least("usb.top vs window top", window_top - top, 0.30),
            at_least("usb.top vs sleeve ring rear face", ring - top, 0.30),
            gate("usb.front R = base nose R", board.usb_edge, (board.usb_edge - nose).abs() < 1e-6),
            at_least("usb.board edge to trimmed tongue upper block", block, 0.30 - 1e-9),
        ])
    }

    /// The switch and the USB socket have checks of their own.
    fn heights(&self) -> Gate {
        let is_too_high = |part: &&Part| {
            let most = self.plan.heights[part.side as usize].above(&part.body.outline);
            !matches!(part.kind, Kind::Switch | Kind::Usb) && part.height() > most + 1e-6
        };
        none_of("parts.heights within the side height map", self.plan.parts.iter().filter(is_too_high).count())
    }

    fn mode_button(&self) -> Vec<Gate> {
        let switch = &self.plan.switch;
        let (pocket, housing, rib) = (&switch.pocket, &switch.housing, &switch.rib);
        let proud = switch.proud();
        let pressed = switch.plunger[1] - mode::TRAVEL - switch.field;
        let (aside, _, [_, pad]) = mode::PINS[0];
        let pad = pad / 2.0;
        let copper = f64::min(tongue::END - (CONTACTS + pad), tongue::HALF - (aside + pad));
        let covers = rib.z[0] + 1.0 <= switch.axis && switch.axis <= rib.z[1] - 1.0;
        let behind = self.numbers.mode_backstop_gap;
        let comes_in = housing.r[1] + AIR <= pocket.r[1] + 1e-9
            && housing.half + AIR <= pocket.half + 1e-9
            && mode::PLUNGER + AIR <= switch.slot + 1e-9;
        vec![
            gate("mode.tip proud of the boss", proud, (proud - 1.5).abs() <= 0.40),
            at_least("mode.tip proud when pressed (0.25 travel)", pressed, 1.0),
            at_least("mode.shell wall left behind the pocket", self.base.outer - pocket.r[1], 2.0),
            at_least("mode.Lid skin under the recess", switch.recess.z[0] - self.base.lid_rear, 0.50),
            at_least("mode.stem to U-slot crown", switch.slot - mode::PLUNGER, 0.25),
            at_least("mode.copper to tab edge (radial / side)", copper, 0.30 - 1e-9),
            gate("mode.backstop gap to housing rear", behind, (0.0..=0.10).contains(&behind)),
            gate("mode.backstop covers the plunger axis (Z span)", rib.z[1], covers),
            gate("mode.assembly sweep (+Z): housing in pocket, stem in rear-open U-slot", 1.0, comes_in),
            at_least("mode.trimmed THT pins clear above the board", self.pins_above(), 0.30),
        ]
    }

    /// From the pins of the switch to what is above the board.
    fn pins_above(&self) -> f64 {
        let [_, top] = self.plan.board.z;
        let above: Vec<&Obstacle> = self.around.iter().filter(|obstacle| obstacle.body.z[1] > top).collect();
        let pins = self.plan.switch.pins.iter();
        let pins = pins.map(|pin| Prism::new(circle(pin.at, pin.hole, 12), [top, top + PIN_LEFT]));
        least(pins.flat_map(|pin| above.iter().map(move |obstacle| pin.air_to(&obstacle.body)).collect::<Vec<_>>()))
    }

    fn supports(&self) -> Result<Vec<Gate>> {
        let (mounts, edge) = (&self.plan.mounts, &self.plan.board.outline);
        let on_board = least(mounts.iter().map(|mount| margin(&mount.head().outline, edge)));
        let [between, height] = super::mounts::stance(mounts);
        let [first, ..] = mounts;
        let head_top = first.head().z[1];
        let ceiling = self.base.at("sleeve.sockets")?.number("z.0")?;
        let to_rib = gap(&first.post().outline, &self.new.rib.outline);
        Ok(vec![
            at_least("supports.screw heads sit fully on the board", on_board, 0.0),
            at_least("supports.triangle area", between, 150.0),
            at_least("supports.not collinear (min triangle height)", height, 8.0),
            at_least("supports.thread engagement (1.6 board)", screw::LENGTH - THICKNESS, 2.0),
            at_least("supports.screw tip above insert bottom", first.screw_tip() - first.insert()[0], 0.30),
            at_least("supports.screw tip above hole bottom", first.screw_tip() - first.hole()[0], 1.0),
            at_least(
                "supports.head top under the lowest ceiling (socket 6.0 / pins 6.5 / bridge 7.0)",
                ceiling - head_top,
                0.30,
            ),
            at_most("supports.B2 on the MODE spine (touches the backstop rib)", to_rib, 0.05),
        ])
    }

    fn wires(&self) -> Result<Vec<Gate>> {
        let bridge = &self.plan.bridge;
        // The drawer goes in a bit farther than its place.
        let back = self.base.at("drawer.body")?.number("d.0")? - self.base.number("drawer.overtravel_in")?;
        let spring = self.base.at("drawer.spring")?;
        let spring_top = spring.number("z")? + spring.number("od")? / 2.0;
        let below = self.base.at("drawer.tail_tabs")?.number("z_top")?.max(spring_top);
        let pins = self.base.at("bridge.seat3_pins")?.number("z_tip")?;
        Ok(vec![
            at_least("wires.deck behind the drawer back plate at max push-in", back - bridge.along[1], 0.30),
            at_least("wires.deck above tail tabs / spring", bridge.z[0] - below, 0.30),
            at_least("wires.bundle top under the SEAT_3 pin tips", pins - bridge.wires_top, 0.30 - 1e-9),
            at_least("wires.bundle fits the deck width", bridge.spare_width(), 0.20),
        ])
    }

    fn packing(&self) -> Vec<Gate> {
        let OneBoard { packed, parts, mounts, switch, .. } = self.plan;
        let used = |side: Side| {
            let courtyards = parts.iter().filter(|part| part.side == side).map(|part| area(&part.courtyard));
            let around_mounts = mounts.iter().map(|mount| match side {
                Side::Top => area(&mount.head().outline),
                Side::Bottom => area(&mount.room_below()),
            });
            let rib = if side == Side::Bottom { area(&switch.rib.prism(switch.ray).outline) } else { 0.0 };
            let large = sum(courtyards) + sum(around_mounts) + rib;
            (large + packed.area_on(side)) / packed.area
        };
        let [top, bottom] = [Side::Top, Side::Bottom].map(used);
        let mut gates = vec![
            none_of("area.all medium/small parts packed (indicative)", packed.left_over.len()),
            at_most("area.courtyard utilisation top", top, 0.75),
            at_most("area.courtyard utilisation bottom", bottom, 0.75),
            at_most("area.courtyard utilisation mean of both sides", (top + bottom) / 2.0, 0.72),
        ];
        if let Some(away) = packed.compass {
            gates.push(at_least("compass.min distance to steel parts / power-path parts", away, 5.0));
        }
        gates
    }

    /// The air between everything on the board and everything around it.
    fn clearance(&self) -> Gate {
        /// The circles have corners, so they may come this much nearer.
        const CORNERS: f64 = 0.005;
        let OneBoard { board, parts, mounts, .. } = self.plan;
        let New { posts, rib, others } = self.new;
        let to_base = |body: &Prism| least(self.around.iter().map(|obstacle| body.air_to(&obstacle.body)));
        let to_new = |body: &Prism| least(others.iter().map(|other| body.air_to(other)));

        // The board lies on the posts.
        let whole = Prism::new(board.outline.clone(), board.z);
        let mut air = vec![to_base(&whole), to_new(&whole), whole.air_to(rib)];
        for part in parts {
            air.extend([to_base(&part.body), to_new(&part.body)]);
            air.extend(posts.iter().map(|post| part.body.air_to(post)));
            // The rib holds the housing, and has a check of its own.
            if part.kind != Kind::Switch {
                air.push(part.body.air_to(rib));
            }
        }
        for mount in mounts {
            let others = self.around.iter().filter(|obstacle| obstacle.kind != obstacles::Kind::PartOfLid);
            let post = mount.post();
            air.push(least(others.map(|obstacle| post.air_to(&obstacle.body))));
            air.push(to_base(&mount.head()));
        }
        at_least("clearance.min 3-D part/board/Lid-feature to plastic, metal, wires", least(air), 0.30 - CORNERS)
    }
}
