// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Inch tables, in inches as published; the functions turn them into millimetres. `size` is the name of the nominal size.
//!
//! The standards themselves were not at hand: each row is one that published charts of the named standard agree on.
//! A size that could not be confirmed so is left out.

use super::{InchClearance, InchSize, InchSocketSeat, InchTap};

/// The nominal diameter of each size, ASME B1.1.
pub(super) static DIAMETERS: [InchSize; 24] = [
    InchSize { size: "#0", diameter: 0.06 },
    InchSize { size: "#1", diameter: 0.073 },
    InchSize { size: "#2", diameter: 0.086 },
    InchSize { size: "#3", diameter: 0.099 },
    InchSize { size: "#4", diameter: 0.112 },
    InchSize { size: "#5", diameter: 0.125 },
    InchSize { size: "#6", diameter: 0.138 },
    InchSize { size: "#8", diameter: 0.164 },
    InchSize { size: "#10", diameter: 0.19 },
    InchSize { size: "#12", diameter: 0.216 },
    InchSize { size: "1/4", diameter: 0.25 },
    InchSize { size: "5/16", diameter: 0.3125 },
    InchSize { size: "3/8", diameter: 0.375 },
    InchSize { size: "7/16", diameter: 0.4375 },
    InchSize { size: "1/2", diameter: 0.5 },
    InchSize { size: "9/16", diameter: 0.5625 },
    InchSize { size: "5/8", diameter: 0.625 },
    InchSize { size: "3/4", diameter: 0.75 },
    InchSize { size: "7/8", diameter: 0.875 },
    InchSize { size: "1", diameter: 1.0 },
    InchSize { size: "1 1/8", diameter: 1.125 },
    InchSize { size: "1 1/4", diameter: 1.25 },
    InchSize { size: "1 3/8", diameter: 1.375 },
    InchSize { size: "1 1/2", diameter: 1.5 },
];

/// Clearance holes, ASME B18.2.8-1999: close, normal and loose fit.
pub(super) static CLEARANCE: [InchClearance; 19] = [
    InchClearance { size: "#0", close: 0.067, normal: 0.076, loose: 0.094 },
    InchClearance { size: "#1", close: 0.081, normal: 0.089, loose: 0.104 },
    InchClearance { size: "#2", close: 0.094, normal: 0.102, loose: 0.116 },
    InchClearance { size: "#3", close: 0.106, normal: 0.116, loose: 0.128 },
    InchClearance { size: "#4", close: 0.12, normal: 0.128, loose: 0.144 },
    InchClearance { size: "#5", close: 0.141, normal: 0.156, loose: 0.172 },
    InchClearance { size: "#6", close: 0.154, normal: 0.17, loose: 0.185 },
    InchClearance { size: "#8", close: 0.18, normal: 0.196, loose: 0.213 },
    InchClearance { size: "#10", close: 0.206, normal: 0.221, loose: 0.238 },
    InchClearance { size: "1/4", close: 0.266, normal: 0.281, loose: 0.297 },
    InchClearance { size: "5/16", close: 0.328, normal: 0.344, loose: 0.359 },
    InchClearance { size: "3/8", close: 0.391, normal: 0.406, loose: 0.422 },
    InchClearance { size: "7/16", close: 0.453, normal: 0.469, loose: 0.484 },
    InchClearance { size: "1/2", close: 0.531, normal: 0.562, loose: 0.609 },
    InchClearance { size: "5/8", close: 0.656, normal: 0.688, loose: 0.734 },
    InchClearance { size: "3/4", close: 0.781, normal: 0.812, loose: 0.906 },
    InchClearance { size: "7/8", close: 0.906, normal: 0.938, loose: 1.031 },
    InchClearance { size: "1", close: 1.031, normal: 1.094, loose: 1.156 },
    InchClearance { size: "1 1/8", close: 1.156, normal: 1.219, loose: 1.312 },
];

/// Unified coarse threads, ASME B1.1, with the usual tap drills: threads per inch and drill.
pub(super) static COARSE: [InchTap; 23] = [
    InchTap { size: "#1", count: 64.0, drill: 0.0595 },
    InchTap { size: "#2", count: 56.0, drill: 0.07 },
    InchTap { size: "#3", count: 48.0, drill: 0.0785 },
    InchTap { size: "#4", count: 40.0, drill: 0.089 },
    InchTap { size: "#5", count: 40.0, drill: 0.1015 },
    InchTap { size: "#6", count: 32.0, drill: 0.1065 },
    InchTap { size: "#8", count: 32.0, drill: 0.136 },
    InchTap { size: "#10", count: 24.0, drill: 0.1495 },
    InchTap { size: "#12", count: 24.0, drill: 0.177 },
    InchTap { size: "1/4", count: 20.0, drill: 0.201 },
    InchTap { size: "5/16", count: 18.0, drill: 0.257 },
    InchTap { size: "3/8", count: 16.0, drill: 0.3125 },
    InchTap { size: "7/16", count: 14.0, drill: 0.368 },
    InchTap { size: "1/2", count: 13.0, drill: 0.421875 },
    InchTap { size: "9/16", count: 12.0, drill: 0.484375 },
    InchTap { size: "5/8", count: 11.0, drill: 0.53125 },
    InchTap { size: "3/4", count: 10.0, drill: 0.65625 },
    InchTap { size: "7/8", count: 9.0, drill: 0.765625 },
    InchTap { size: "1", count: 8.0, drill: 0.875 },
    InchTap { size: "1 1/8", count: 7.0, drill: 0.984375 },
    InchTap { size: "1 1/4", count: 7.0, drill: 1.109375 },
    InchTap { size: "1 3/8", count: 6.0, drill: 1.21875 },
    InchTap { size: "1 1/2", count: 6.0, drill: 1.34375 },
];

/// Unified fine threads, ASME B1.1, with the usual tap drills: threads per inch and drill.
pub(super) static FINE: [InchTap; 23] = [
    InchTap { size: "#0", count: 80.0, drill: 0.046875 },
    InchTap { size: "#1", count: 72.0, drill: 0.0595 },
    InchTap { size: "#2", count: 64.0, drill: 0.07 },
    InchTap { size: "#3", count: 56.0, drill: 0.082 },
    InchTap { size: "#4", count: 48.0, drill: 0.0935 },
    InchTap { size: "#5", count: 44.0, drill: 0.104 },
    InchTap { size: "#6", count: 40.0, drill: 0.113 },
    InchTap { size: "#8", count: 36.0, drill: 0.136 },
    InchTap { size: "#10", count: 32.0, drill: 0.159 },
    InchTap { size: "1/4", count: 28.0, drill: 0.213 },
    InchTap { size: "5/16", count: 24.0, drill: 0.272 },
    InchTap { size: "3/8", count: 24.0, drill: 0.332 },
    InchTap { size: "7/16", count: 20.0, drill: 0.390625 },
    InchTap { size: "1/2", count: 20.0, drill: 0.453125 },
    InchTap { size: "9/16", count: 18.0, drill: 0.515625 },
    InchTap { size: "5/8", count: 18.0, drill: 0.578125 },
    InchTap { size: "3/4", count: 16.0, drill: 0.6875 },
    InchTap { size: "7/8", count: 14.0, drill: 0.8125 },
    InchTap { size: "1", count: 12.0, drill: 0.921875 },
    InchTap { size: "1 1/8", count: 12.0, drill: 1.046875 },
    InchTap { size: "1 1/4", count: 12.0, drill: 1.171875 },
    InchTap { size: "1 3/8", count: 12.0, drill: 1.296875 },
    InchTap { size: "1 1/2", count: 12.0, drill: 1.421875 },
];

/// Socket head cap screws, ASME B18.3: head height (the nominal diameter) and the usual counterbore diameter.
pub(super) static SOCKET: [InchSocketSeat; 12] = [
    InchSocketSeat { size: "#2", head: 0.086, bore: 0.1875 },
    InchSocketSeat { size: "#3", head: 0.099, bore: 0.21875 },
    InchSocketSeat { size: "#4", head: 0.112, bore: 0.21875 },
    InchSocketSeat { size: "#5", head: 0.125, bore: 0.25 },
    InchSocketSeat { size: "#6", head: 0.138, bore: 0.28125 },
    InchSocketSeat { size: "#8", head: 0.164, bore: 0.3125 },
    InchSocketSeat { size: "#10", head: 0.19, bore: 0.375 },
    InchSocketSeat { size: "1/4", head: 0.25, bore: 0.4375 },
    InchSocketSeat { size: "5/16", head: 0.3125, bore: 0.53125 },
    InchSocketSeat { size: "3/8", head: 0.375, bore: 0.625 },
    InchSocketSeat { size: "7/16", head: 0.4375, bore: 0.71875 },
    InchSocketSeat { size: "1/2", head: 0.5, bore: 0.8125 },
];

/// Countersinks of 82 degrees: the largest sharp head diameter of flat heads, ASME B18.6.3.
pub(super) static COUNTERSINK: [InchSize; 13] = [
    InchSize { size: "#0", diameter: 0.119 },
    InchSize { size: "#1", diameter: 0.146 },
    InchSize { size: "#2", diameter: 0.172 },
    InchSize { size: "#3", diameter: 0.199 },
    InchSize { size: "#4", diameter: 0.225 },
    InchSize { size: "#5", diameter: 0.252 },
    InchSize { size: "#6", diameter: 0.279 },
    InchSize { size: "#8", diameter: 0.332 },
    InchSize { size: "#10", diameter: 0.385 },
    InchSize { size: "1/4", diameter: 0.507 },
    InchSize { size: "5/16", diameter: 0.635 },
    InchSize { size: "3/8", diameter: 0.762 },
    InchSize { size: "1/2", diameter: 0.875 },
];
