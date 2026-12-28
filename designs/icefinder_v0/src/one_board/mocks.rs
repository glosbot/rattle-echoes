// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What is bought for this arrangement, and its board.

use super::OneBoard;
use super::board::USB_DEGREES;
use super::catalogue::{controller, insert, mode, satellite_antenna, screw, usb};
use super::mounts::{self, Mount};
use super::obstacles::coil_under_battery;
use super::parts::{Kind, module, satellite_ray};
use crate::base::Base;
use crate::flat::{DRAWER, Ray, Span, Xy, Xyz, both_sides};
use crate::mocks::{self as shared, COPPER, Form, Mock, ORANGE, drawer_filling, lying, spring};
use crate::shapes::Shape;
use cad::python::round;
use cad::{Result, Stop};

const GREEN: [i64; 3] = [40, 140, 60];

impl OneBoard {
    /// All mocks in their order.
    pub fn mocks(&self, base: &Base) -> Result<Vec<Mock>> {
        let mut mocks = vec![self.board_mock(), self.controller_mock()?, self.usb_mock()?, self.switch_mock()?];
        mocks.push(self.satellite_antenna_mock()?);
        for mount in &self.mounts {
            mocks.extend(fixings(mount)?);
        }
        mocks.extend(at_battery(base)?);
        mocks.push(power_switch(base)?);
        mocks.push(spring(base)?);
        mocks.push(drawer_filling(base)?);
        let ring = base.extra("led_ring_strip")?;
        let ring = Shape::ring(ring.span("R")?, ring.span("z")?);
        mocks.push(Mock::new("MOCK_LED_RING_STRIP", ring, GREEN));
        mocks.extend(self.wire_mocks(base)?);
        Ok(mocks)
    }

    /// The board without parts. It takes the place of a board with everything on it.
    fn board_mock(&self) -> Mock {
        let [bottom, top] = self.board.z;
        let through = [bottom - 1.0, top + 1.0];
        let form = Form::Board {
            outline: self.board.outline.iter().map(|point| point.map(|at| round(at, 3))).collect(),
            z: self.board.z,
            holes: self.mounts.iter().map(|mount| Shape::post(mount.at, mounts::HOLE, through)).collect(),
        };
        Mock { name: "MOCK_DBOARD_PLACEHOLDER".to_string(), form, rgb: ORANGE }
    }

    /// The height of a large part, as the original rounds it in its plan.
    fn height_of(&self, kind: Kind) -> Result<Span> {
        let part = self.parts.iter().find(|part| part.kind == kind);
        part.map(|part| part.body.z.map(|z| round(z, 3))).ok_or_else(|| Stop::new("StopIteration", ""))
    }

    fn controller_mock(&self) -> Result<Mock> {
        let (across, along) = (both_sides(controller::WIDTH / 2.0), module::along(&self.board));
        let block = Shape::block(DRAWER, across, along, self.height_of(Kind::Controller)?)?;
        Ok(Mock::new("MOCK_U1_ESP32_S3_MINI1", block, ORANGE))
    }

    fn usb_mock(&self) -> Result<Mock> {
        let front = self.board.usb_edge;
        let (r, s) = ([front - usb::LENGTH, front], both_sides(usb::WIDTH / 2.0));
        let block = Shape::block(Ray::at(USB_DEGREES), r, s, self.height_of(Kind::Usb)?)?;
        Ok(Mock::new("MOCK_J1_USBC_GCT_USB4110", block, ORANGE))
    }

    fn switch_mock(&self) -> Result<Mock> {
        let switch = &self.switch;
        let housing = Shape::on_corners(&switch.housing.prism(switch.ray).outline, switch.housing.z)?;
        let plunger = Shape::Bore { ray: switch.ray, r: switch.plunger, s: 0.0, z: switch.axis, radius: mode::PLUNGER };
        Ok(Mock::new("MOCK_SW_MODE_SKHHL", Shape::joined(vec![housing, plunger])?, ORANGE))
    }

    fn satellite_antenna_mock(&self) -> Result<Mock> {
        let [length, width] = satellite_antenna::SIZE;
        let outer = self.board.radius - 1.0;
        let body = satellite_ray().rectangle([outer - width, outer], both_sides(length / 2.0));
        let top = self.board.z[1];
        let body = Shape::on_corners(&body, [top, top + satellite_antenna::HEIGHT])?;
        Ok(Mock::new("MOCK_ANT1_GNSS_W3011", body, ORANGE))
    }
}

/// The screw of a post and its insert.
fn fixings(mount: &Mount) -> Result<[Mock; 2]> {
    let name = mount.short_name();
    let head = mount.head().z;
    let screw = shared::screw(mount.at, (screw::HEAD, head), (screw::THREAD, [mount.screw_tip(), head[0]]))?;
    let z = mount.insert();
    let insert = shared::sleeve(mount.at, insert::RADIUS, z, screw::THREAD, [z[0] - 1.0, head[0]]);
    Ok([
        Mock::new(format!("MOCK_SCREW_M2x4_{name}"), screw, ORANGE),
        Mock::new(format!("MOCK_INSERT_M2x3_{name}"), insert, ORANGE),
    ])
}

/// What was already in the base: battery, spring and what lies in the drawer.
pub fn mocks_of_base(base: &Base) -> Result<Vec<Mock>> {
    let pack = Pack::read(base)?;
    Ok(vec![shared::battery(pack.centre, pack.size, pack.degrees, pack.z)?, spring(base)?, drawer_filling(base)?])
}

/// The battery.
struct Pack {
    centre: Xy,
    size: Xyz,
    degrees: f64,
    z: Span,
}

impl Pack {
    fn read(base: &Base) -> Result<Pack> {
        let pack = base.at("battery.pack")?;
        Ok(Pack {
            centre: pack.span("center")?,
            size: [pack.number("size.0")?, pack.number("size.1")?, pack.number("size.2")?],
            degrees: pack.number("rot_deg")?,
            z: pack.span("z")?,
        })
    }
}

/// The battery on its foam, and in the foam the coil for NFC.
fn at_battery(base: &Base) -> Result<[Mock; 3]> {
    let coil = coil_under_battery(base)?;
    let Pack { centre, size, degrees, z } = Pack::read(base)?;
    let foam = lying(centre, size, degrees, [coil.z[1], z[0]])?;
    Ok([
        shared::battery(centre, size, degrees, z)?,
        Mock::new("MOCK_PACK_FOAM", foam, ORANGE),
        Mock::new("MOCK_NFC_COIL_ANFCA2515", Shape::on_corners(&coil.outline, coil.z)?, COPPER),
    ])
}

/// The slide switch of the base, 8.5 × 4.0 × 7.4 with its legs.
fn power_switch(base: &Base) -> Result<Mock> {
    let switch = base.at("power_switch.base_part")?;
    let ray = Ray::at(switch.number("angle_deg")?);
    let piece = |name: &str| {
        let piece = switch.at(name)?;
        Shape::block(ray, piece.span("d")?, both_sides(piece.number("t_half")?), piece.span("z")?)
    };
    let whole = Shape::joined(vec![piece("body")?, piece("legs")?])?;
    Ok(Mock::new("MOCK_POWER_SWITCH_SS12D00", whole, ORANGE))
}
