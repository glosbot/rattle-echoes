// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What is bought for two boards. The boards themselves are not here: their outlines are made elsewhere.

use super::TwoBoards;
use crate::base::Base;
use crate::contract::Entry;
use crate::flat::{Span, polar};
use crate::mocks::{COPPER, Mock, ORANGE, battery, coil, drawer_filling, lying, screw, sleeve, spring};
use crate::shapes::Shape;
use cad::{Result, Stop};

const WHITE: [i64; 3] = [235, 235, 235];
const SCREW_BRASS: [i64; 3] = [200, 160, 60];
/// Half of a 1.13 mm coaxial cable.
const CABLE_RADIUS: f64 = 0.565;

/// All of them in their order, with the colours of the contract.
pub fn mocks(plan: &TwoBoards, base: &Base) -> Result<Vec<Mock>> {
    let mut mocks = at_battery(plan, base)?;
    mocks.push(spring(base)?);
    mocks.push(drawer_filling(base)?);
    mocks.extend(at_stations(plan)?);
    mocks.extend(antennas(plan)?);
    mocks.push(Mock::new("MOCK_COAX_WIFI", Shape::Wire(plan.wifi.clone(), CABLE_RADIUS), COPPER));
    mocks.push(Mock::new("MOCK_COAX_GNSS", Shape::Wire(plan.gnss.clone(), CABLE_RADIUS), COPPER));
    mocks.extend(lid_screws(plan)?);

    for (beginning, rgb) in plan.contract.all().entries("colours.rgb")? {
        let rgb = whole_numbers(rgb)?;
        for mock in mocks.iter_mut().filter(|mock| mock.name.starts_with(beginning)) {
            mock.rgb = rgb;
        }
    }
    Ok(mocks)
}

fn whole_numbers(rgb: Entry) -> Result<[i64; 3]> {
    let numbers: Vec<i64> = rgb.numbers("")?.into_iter().map(|number| number as i64).collect();
    <[i64; 3]>::try_from(numbers).map_err(|_| Stop::value("a colour has three numbers"))
}

/// The battery on its foam tape, and under it the coil for NFC in a pocket of the Lid.
fn at_battery(plan: &TwoBoards, base: &Base) -> Result<Vec<Mock>> {
    let pack = plan.at("pack")?;
    let pose = pack.at("pose")?;
    let (centre, degrees, z) = (pose.span("center_xy")?, pose.number("rot_deg")?, pose.span("z")?);
    let size = <[f64; 3]>::try_from(pack.numbers("body")?).map_err(|_| Stop::value("a battery has three sizes"))?;
    let tape = lying(centre, size, degrees, [base.lid_face, z[0]])?;

    let pocket = pack.at("platform.coil_pocket")?;
    let ([d0, d1], [t0, t1]) = (pocket.span("d")?, pocket.span("t")?);
    let middle = [0.5 * (d0 + d1), 0.5 * (t0 + t1)];
    let floor = pocket.number("z.0")?;
    Ok(vec![
        battery(centre, size, degrees, z)?,
        Mock::new("MOCK_FOAM_TAPE_0p5", tape, WHITE),
        coil("MOCK_NFC_COIL_146236", middle, [25.0, 15.0], [floor, floor + 0.27])?,
    ])
}

/// The three screws through both boards, M2.5 × 10 with a cheese head, and the inserts in the Lid that hold them.
fn at_stations(plan: &TwoBoards) -> Result<Vec<Mock>> {
    /// The hole of an insert is drawn as wide as the core of the thread, so that one sees the screw in it.
    const CORE: f64 = 1.0;
    let light = plan.at("light.z.1")?.number("")?;
    let head = plan.at("fixings.head")?;
    let head = (head.number("d")? / 2.0, [light, light + head.number("h")?]);
    let shank = (1.25, [light - 10.0, light]);
    let insert = plan.insert()?;
    let (radius, z) = (insert.number("od")? / 2.0, insert.span("z")?);

    let stations = plan.stations()?;
    let mut mocks = Vec::new();
    for (name, station) in &stations {
        let screw = screw(station.span("centre_xy")?, head, shank)?;
        mocks.push(Mock::new(format!("MOCK_SCREW_M25x10_{name}"), screw, ORANGE));
    }
    for (name, station) in &stations {
        let insert = sleeve(station.span("centre_xy")?, radius, z, CORE, [z[0] - 1.0, z[1] + 1.0]);
        mocks.push(Mock::new(format!("MOCK_INSERT_M25_{name}"), insert, ORANGE));
    }
    Ok(mocks)
}

/// The two foil antennas on the wall of the bore.
fn antennas(plan: &TwoBoards) -> Result<Vec<Mock>> {
    [("wifi_flex", "MOCK_ANT_WIFI_FLEX"), ("gnss_flex", "MOCK_ANT_GNSS_FLEX")]
        .into_iter()
        .map(|(key, name)| {
            let foil = plan.at("reservations.rf")?.at(key)?;
            Ok(Mock::new(name, Shape::sector(foil.span("R")?, foil.span("deg")?, foil.span("z")?)?, COPPER))
        })
        .collect()
}

/// The screws that hold the Lid, M2 × 10.
fn lid_screws(plan: &TwoBoards) -> Result<Vec<Mock>> {
    let screws = plan.at("lid_screws")?;
    let size = |across: &str, z: &str| -> Result<(f64, Span)> {
        let screw = screws.at("screw")?;
        Ok((screw.number(across)? / 2.0, screw.span(z)?))
    };
    let (head, shank) = (size("head_d", "z_head")?, size("shank_d", "z_shank")?);
    let away = screws.number("R")?;
    let one = |degrees: f64| {
        let name = format!("MOCK_LID_SCREW_M2x10_{degrees:.1}").replace('.', "p");
        Ok(Mock::new(name, screw(polar(away, degrees), head, shank)?, SCREW_BRASS))
    };
    screws.numbers("angles_deg")?.into_iter().map(one).collect()
}
