// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The ways of the wires. They are to see, not to build: some ends are estimates.

use super::OneBoard;
use super::board::AIR;
use super::catalogue::{coil, wires};
use super::packing::Placed;
use crate::base::Base;
use crate::flat::{DRAWER, Ray, Xy, Xyz, polar};
use crate::mocks::{COPPER, Mock};
use crate::shapes::Shape;
use cad::python::round;
use cad::{Result, Stop};

/// Between a wire and what it lies on.
const ABOVE: f64 = 0.01;

impl OneBoard {
    /// All wires as mocks.
    pub(super) fn wire_mocks(&self, base: &Base) -> Result<Vec<Mock>> {
        let mut mocks = Vec::new();
        let lanes = Lanes::plan(self, base)?;
        for (i, (name, pad)) in [("POS", "PAD_VBAT+"), ("NEG", "PAD_VBAT-")].into_iter().enumerate() {
            mocks.push(wire(format!("PACK_{name}"), lanes.of_battery(i, self.pad(pad)?), wires::BATTERY));
        }
        let switch = lanes.over_battery([wires::SWITCH, wires::SWITCH, wires::COIL, wires::COIL]);
        let [first, second, to_coil, from_coil] = switch;
        for (i, (lane, pad)) in [(first, "PAD_SW1"), (second, "PAD_SW2")].into_iter().enumerate() {
            let way = lanes.of_switch(i, lane, self.pad(pad)?, base)?;
            mocks.push(wire(format!("SWITCH_WIRE_{}", i + 1), way, wires::SWITCH));
        }
        for (name, side, lane) in [("A", 1.0, to_coil), ("B", -1.0, from_coil)] {
            let way = lanes.of_coil(side, lane, self.pad("J5 NFC")?, base);
            mocks.push(wire(format!("NFC_LEAD_{name}"), way, wires::COIL));
        }
        mocks.push(self.wire_of_lights(base)?);
        Ok(mocks)
    }

    fn pad(&self, beginning: &str) -> Result<&Placed> {
        self.packed.find(beginning).ok_or_else(|| Stop::key(beginning))
    }

    /// Three wires as one: up beside the plate of the bridge that carries the lights, over it, and along its arm to the
    /// seam of the ring.
    fn wire_of_lights(&self, base: &Base) -> Result<Mock> {
        /// Of three wires of 0.6 together.
        const RADIUS: f64 = 0.65;
        let [x, y] = self.pad("J4 LED feed")?.at.map(|at| round(at, 3));
        let over = base.at("bridge.plate")?.number("z.1")? + RADIUS + ABOVE;
        let arm = base.at("bridge.wire_arm")?.outline("")?;
        let [inner, outer] = base.at("sleeve.ring")?.span("R")?;
        let seam = polar((inner + outer) / 2.0 - 1.5, base.number("bridge.led_seam_deg")?);
        let [first, second, ..] = arm.as_slice() else {
            return Err(Stop::new("IndexError", "list index out of range"));
        };
        let mut way = vec![[x, y, self.board.z[1] + RADIUS + ABOVE]];
        way.extend([[x, y], *first, *second, seam].map(|[x, y]| [x, y, over]));
        Ok(wire("LED_FEED".to_string(), way, 2.0 * RADIUS))
    }
}

fn wire(name: String, way: Vec<Xyz>, across: f64) -> Mock {
    Mock::new(format!("MOCK_WIRE_{name}"), Shape::Wire(way, across / 2.0), COPPER)
}

/// Where the wires lie on the bridge over the drawer. Along the drawer each has a lane of its own; across it they all
/// end at the same place, just before the end of the bridge.
struct Lanes {
    /// The middle of the battery, along the drawer and across.
    battery: Xy,
    /// Its rear end, along the drawer. There the wires come up.
    battery_end: f64,
    /// Its side toward the drawer.
    battery_side: f64,
    /// Its top.
    battery_top: f64,
    /// The end of the bridge along the drawer.
    bridge_end: f64,
    /// Where they leave the bridge, across the drawer.
    leave: f64,
    /// The top of the bridge.
    bridge_top: f64,
    /// The top of the board.
    board_top: f64,
}

impl Lanes {
    fn plan(plan: &OneBoard, base: &Base) -> Result<Lanes> {
        let pack = base.at("battery.pack")?;
        let battery = DRAWER.read(pack.span("center")?);
        Ok(Lanes {
            battery,
            battery_end: battery[0] - pack.number("size.0")? / 2.0,
            battery_side: battery[1] + pack.number("size.1")? / 2.0,
            battery_top: pack.number("z.1")?,
            bridge_end: round(plan.bridge.along[1], 3) - 0.1,
            leave: base.at("drawer.hook_T+")?.number("t.1")? - 0.4,
            bridge_top: plan.bridge.z[1],
            board_top: plan.board.z[1],
        })
    }

    /// The two leads of the battery lie on the bridge itself.
    fn of_battery(&self, i: usize, pad: &Placed) -> Vec<Xyz> {
        let radius = wires::BATTERY / 2.0;
        let i = i as f64;
        let lane = self.bridge_end - radius - i * (2.0 * radius + wires::BETWEEN);
        let (side, up) = (self.battery_side - 3.0 - i * 1.4, self.battery_top - 1.0);
        let on_bridge = self.bridge_top + radius + ABOVE;
        let mut way = vec![
            DRAWER.lift(self.battery_end - radius - 0.05, side, up),
            DRAWER.lift(lane, side, up),
            DRAWER.lift(lane, side, on_bridge),
            DRAWER.lift(lane, self.leave, on_bridge),
        ];
        way.push(self.end_at(pad, 0.0, radius));
        way
    }

    /// The lanes of the thinner wires, which lie on those of the battery.
    fn over_battery(&self, across: [f64; 4]) -> [f64; 4] {
        let mut from = self.bridge_end;
        across.map(|across| {
            let lane = from - across / 2.0;
            from -= across + wires::BETWEEN;
            lane
        })
    }

    fn height_over_battery(&self, radius: f64) -> f64 {
        self.bridge_top + wires::BATTERY + radius + ABOVE
    }

    /// From a leg of the power switch straight up, and over the bridge. Which legs it are is an estimate, 1.5 apart.
    fn of_switch(&self, i: usize, lane: f64, pad: &Placed, base: &Base) -> Result<Vec<Xyz>> {
        let radius = wires::SWITCH / 2.0;
        let switch = base.at("power_switch.base_part")?;
        let ray = Ray::at(switch.number("angle_deg")?);
        let legs = switch.span("legs.z")?;
        let (leg, height) = (-1.5 + 1.5 * i as f64, 0.5 * (legs[0] + legs[1]));
        // Clear of the cradle in which the switch lies.
        let out = switch.number("cradle.d.0")? - 0.5;
        let over = self.height_over_battery(radius);
        let [_, side] = DRAWER.read(ray.place(out, leg));
        Ok(vec![
            ray.lift(switch.number("legs.d.0")?, leg, height),
            ray.lift(out, leg, height),
            ray.lift(out, leg, over),
            DRAWER.lift(lane, side, over),
            DRAWER.lift(lane, self.leave, over),
            self.end_at(pad, 0.0, radius),
        ])
    }

    /// From the coil under the battery through the foam, up at the end of the battery, and over the bridge.
    fn of_coil(&self, side: f64, lane: f64, pad: &Placed, base: &Base) -> Vec<Xyz> {
        let radius = wires::COIL / 2.0;
        let [middle, across] = self.battery;
        let across = across + side * 1.0;
        let foam = base.lid_face + coil::THICKNESS + radius + ABOVE;
        let over = self.height_over_battery(radius);
        let end = self.battery_end - AIR;
        vec![
            DRAWER.lift(middle - coil::SIZE[0] / 2.0 + 0.5, across, foam),
            DRAWER.lift(end, across, foam),
            DRAWER.lift(end, across, over),
            DRAWER.lift(lane, across, over),
            DRAWER.lift(lane, self.leave, over),
            self.end_at(pad, side * 0.6, radius),
        ]
    }

    /// The end of a wire on its pad.
    fn end_at(&self, pad: &Placed, aside: f64, radius: f64) -> Xyz {
        let [d, t] = pad.dt().map(|at| round(at, 3));
        DRAWER.lift(d, t + aside, self.board_top + radius + ABOVE)
    }
}
