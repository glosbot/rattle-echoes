// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The bridge that carries the wires of battery, power switch and coil over the drawer, and the bundle on it.

use super::catalogue::wires::{BATTERY, BETWEEN, COIL, SWITCH};
use crate::base::Base;
use crate::clearance::Prism;
use crate::flat::{DRAWER, Span, Xy};
use crate::parameters::PlanNumbers;
use cad::Result;

/// Thickness of the bridge [D].
const THICKNESS: f64 = 0.7;

/// The bridge. It lies on two hooks of the drawer's guide, one on each side of the drawer.
#[derive(Clone, Copy, Debug)]
pub struct Bridge {
    /// Along the drawer.
    pub along: Span,
    /// Across the drawer.
    pub across: Span,
    /// In height.
    pub z: Span,
    /// The top of the wires on it.
    pub wires_top: f64,
}

impl Bridge {
    /// Finds its place.
    pub fn plan(numbers: &PlanNumbers, base: &Base) -> Result<Bridge> {
        let (near, far) = (base.at("drawer.hook_T-")?, base.at("drawer.hook_T+")?);
        let bottom = near.number("z_top")?;
        let top = bottom + THICKNESS;
        Ok(Bridge {
            along: [numbers.deck_d0, numbers.deck_d1],
            across: [near.number("t.0")?, far.number("t.1")?],
            z: [bottom, top],
            wires_top: top + BATTERY + SWITCH,
        })
    }

    /// The bridge itself.
    pub fn prism(&self) -> Prism {
        Prism::new(self.outline(0.0), self.z)
    }

    /// All wires together.
    pub fn bundle(&self) -> Prism {
        Prism::new(self.outline(0.1), [self.z[1], self.wires_top])
    }

    /// What is left of its width beside the wider one of both layers.
    pub fn spare_width(&self) -> f64 {
        let below = BATTERY + BATTERY + BETWEEN;
        let above = SWITCH + SWITCH + COIL + COIL + BETWEEN * 3.0;
        self.along[1] - self.along[0] - f64::max(below, above)
    }

    fn outline(&self, inside: f64) -> Vec<Xy> {
        DRAWER.rectangle([self.along[0] + inside, self.along[1] - inside], self.across)
    }
}
