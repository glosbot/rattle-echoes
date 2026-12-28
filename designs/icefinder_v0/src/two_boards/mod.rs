// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The enclosure for two boards, version 0.3 of the agreement between boards and enclosure: a lower board with the
//! controller and an upper one with the lights, held by three screws through both.
//!
//! All sizes come from `cad_plan_v03.json`, which was computed from that agreement.

mod coax;
mod diffuser;
mod front_screws;
mod lid;
mod mask;
mod mocks;
mod shell;

pub use diffuser::diffuser;
pub use front_screws::front_screws;
pub use mask::mask;
pub use mocks::mocks;

use crate::base::Base;
use crate::changes::{Change, Overlap};
use crate::contract::{Contract, Entry};
use crate::flat::{Ray, Xyz};
use cad::{Outside, Result, Stop};

/// The plan with the ways of the two antenna cables.
#[derive(Clone, Debug)]
pub struct TwoBoards {
    contract: Contract,
    wifi: Vec<Xyz>,
    gnss: Vec<Xyz>,
}

impl TwoBoards {
    /// Reads the plan.
    pub fn read(outside: &dyn Outside) -> Result<TwoBoards> {
        let contract = Contract::two_boards(outside)?;
        let radio = contract.all().at("reservations.rf")?;
        let (wifi, gnss) = (coax::wifi(radio)?, coax::gnss(radio)?);
        Ok(TwoBoards { contract, wifi, gnss })
    }

    /// What is done to the Lid.
    pub fn lid_changes(&self, base: &Base, overlap: Overlap) -> Result<Vec<Change>> {
        lid::changes(base, self, overlap)
    }

    /// What is done to the shell.
    pub fn shell_changes(&self, base: &Base, overlap: Overlap) -> Result<Vec<Change>> {
        shell::changes(base, self, overlap)
    }

    #[track_caller]
    fn at(&self, path: &str) -> Result<Entry<'_>> {
        self.contract.all().at(path)
    }

    /// The brass insert in each of the three posts.
    fn insert(&self) -> Result<Entry<'_>> {
        self.at("fixings.insert")
    }

    /// The three places of the screws, by their names.
    fn stations(&self) -> Result<Vec<(&str, Entry<'_>)>> {
        let mut stations = self.contract.all().entries("supports.stations")?;
        stations.sort_by_key(|(name, _)| *name);
        Ok(stations)
    }

    /// The direction of the USB socket.
    fn usb_ray() -> Ray {
        Ray::at(150.0)
    }

    /// The direction of the MODE button or of the power switch.
    fn switch_ray(switch: &str) -> Result<Ray> {
        match switch {
            "mode" => Ok(Ray::at(194.5)),
            "slide" => Ok(Ray::at(265.6)),
            _ => Err(Stop::key(switch)),
        }
    }

    fn usb_pocket(&self) -> Result<UsbPocket> {
        let pocket = self.at("usb.pocket")?;
        Ok(UsbPocket {
            half_wide: pocket.number("half_wide")?,
            wide_to: pocket.number("wide_to_t")?,
            half_narrow: pocket.number("half_narrow")?,
            narrow_to: pocket.number("narrow_to_t")?,
            top: pocket.number("z.1")?,
        })
    }
}

/// The room for the USB socket in the wall of the shell. It is narrower where the socket itself is.
#[derive(Clone, Copy, Debug)]
struct UsbPocket {
    half_wide: f64,
    /// Up to this radius it is wide.
    wide_to: f64,
    half_narrow: f64,
    /// Here it ends. What is left of the wall is a thin skin with an opening for the plug.
    narrow_to: f64,
    top: f64,
}
