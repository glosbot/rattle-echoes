// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The scales of ISO 5455.

use num::{Error, Result};

/// The scales that are chosen from, largest first: enlargement, full size and reduction of ISO 5455.
pub const STANDARD: [f64; 18] =
    [50.0, 20.0, 10.0, 5.0, 2.0, 1.0, 0.5, 0.2, 0.1, 0.05, 0.02, 0.01, 0.005, 0.002, 0.001, 0.0005, 0.0002, 0.0001];

/// The words of a scale: "2:1", "1:1", "1:2.5". An argument when it is not above 0.
pub fn scale_text(scale: f64) -> Result<String> {
    if !(scale > 0.0 && scale.is_finite()) {
        return Err(Error::argument("a scale is above 0"));
    }
    Ok(if scale >= 1.0 {
        format!("{}:1", crate::sheet::number(scale))
    } else {
        format!("1:{}", crate::sheet::number(1.0 / scale))
    })
}
