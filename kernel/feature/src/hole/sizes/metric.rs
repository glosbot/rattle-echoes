// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Metric tables, in millimetres. `size` is the nominal thread diameter.
//!
//! The standards themselves were not at hand: each row is one that published charts of the named standard agree on.
//! A size that could not be confirmed so is left out.

use super::{Clearance, Countersink, SocketSeat, Tap};

/// Clearance holes, ISO 273:1979: fine, medium and coarse series.
pub(super) static CLEARANCE: [Clearance; 32] = [
    Clearance { size: 1.0, close: 1.1, normal: 1.2, loose: 1.3 },
    Clearance { size: 1.2, close: 1.3, normal: 1.4, loose: 1.5 },
    Clearance { size: 1.4, close: 1.5, normal: 1.6, loose: 1.8 },
    Clearance { size: 1.6, close: 1.7, normal: 1.8, loose: 2.0 },
    Clearance { size: 2.0, close: 2.2, normal: 2.4, loose: 2.6 },
    Clearance { size: 2.5, close: 2.7, normal: 2.9, loose: 3.1 },
    Clearance { size: 3.0, close: 3.2, normal: 3.4, loose: 3.6 },
    Clearance { size: 3.5, close: 3.7, normal: 3.9, loose: 4.2 },
    Clearance { size: 4.0, close: 4.3, normal: 4.5, loose: 4.8 },
    Clearance { size: 5.0, close: 5.3, normal: 5.5, loose: 5.8 },
    Clearance { size: 6.0, close: 6.4, normal: 6.6, loose: 7.0 },
    Clearance { size: 7.0, close: 7.4, normal: 7.6, loose: 8.0 },
    Clearance { size: 8.0, close: 8.4, normal: 9.0, loose: 10.0 },
    Clearance { size: 10.0, close: 10.5, normal: 11.0, loose: 12.0 },
    Clearance { size: 12.0, close: 13.0, normal: 13.5, loose: 14.5 },
    Clearance { size: 14.0, close: 15.0, normal: 15.5, loose: 16.5 },
    Clearance { size: 16.0, close: 17.0, normal: 17.5, loose: 18.5 },
    Clearance { size: 18.0, close: 19.0, normal: 20.0, loose: 21.0 },
    Clearance { size: 20.0, close: 21.0, normal: 22.0, loose: 24.0 },
    Clearance { size: 22.0, close: 23.0, normal: 24.0, loose: 26.0 },
    Clearance { size: 24.0, close: 25.0, normal: 26.0, loose: 28.0 },
    Clearance { size: 27.0, close: 28.0, normal: 30.0, loose: 32.0 },
    Clearance { size: 30.0, close: 31.0, normal: 33.0, loose: 35.0 },
    Clearance { size: 33.0, close: 34.0, normal: 36.0, loose: 38.0 },
    Clearance { size: 36.0, close: 37.0, normal: 39.0, loose: 42.0 },
    Clearance { size: 39.0, close: 40.0, normal: 42.0, loose: 45.0 },
    Clearance { size: 42.0, close: 43.0, normal: 45.0, loose: 48.0 },
    Clearance { size: 45.0, close: 46.0, normal: 48.0, loose: 52.0 },
    Clearance { size: 48.0, close: 50.0, normal: 52.0, loose: 56.0 },
    Clearance { size: 52.0, close: 54.0, normal: 56.0, loose: 62.0 },
    Clearance { size: 56.0, close: 58.0, normal: 62.0, loose: 66.0 },
    Clearance { size: 64.0, close: 66.0, normal: 70.0, loose: 74.0 },
];

/// Coarse threads of ISO 261 with the tapping drills of ISO 2306:1972.
pub(super) static COARSE: [Tap; 35] = [
    Tap { size: 1.0, pitch: 0.25, drill: 0.75 },
    Tap { size: 1.2, pitch: 0.25, drill: 0.95 },
    Tap { size: 1.4, pitch: 0.3, drill: 1.1 },
    Tap { size: 1.6, pitch: 0.35, drill: 1.25 },
    Tap { size: 1.8, pitch: 0.35, drill: 1.45 },
    Tap { size: 2.0, pitch: 0.4, drill: 1.6 },
    Tap { size: 2.5, pitch: 0.45, drill: 2.05 },
    Tap { size: 3.0, pitch: 0.5, drill: 2.5 },
    Tap { size: 3.5, pitch: 0.6, drill: 2.9 },
    Tap { size: 4.0, pitch: 0.7, drill: 3.3 },
    Tap { size: 5.0, pitch: 0.8, drill: 4.2 },
    Tap { size: 6.0, pitch: 1.0, drill: 5.0 },
    Tap { size: 7.0, pitch: 1.0, drill: 6.0 },
    Tap { size: 8.0, pitch: 1.25, drill: 6.8 },
    Tap { size: 10.0, pitch: 1.5, drill: 8.5 },
    Tap { size: 12.0, pitch: 1.75, drill: 10.2 },
    Tap { size: 14.0, pitch: 2.0, drill: 12.0 },
    Tap { size: 16.0, pitch: 2.0, drill: 14.0 },
    Tap { size: 18.0, pitch: 2.5, drill: 15.5 },
    Tap { size: 20.0, pitch: 2.5, drill: 17.5 },
    Tap { size: 22.0, pitch: 2.5, drill: 19.5 },
    Tap { size: 24.0, pitch: 3.0, drill: 21.0 },
    Tap { size: 27.0, pitch: 3.0, drill: 24.0 },
    Tap { size: 30.0, pitch: 3.5, drill: 26.5 },
    Tap { size: 33.0, pitch: 3.5, drill: 29.5 },
    Tap { size: 36.0, pitch: 4.0, drill: 32.0 },
    Tap { size: 39.0, pitch: 4.0, drill: 35.0 },
    Tap { size: 42.0, pitch: 4.5, drill: 37.5 },
    Tap { size: 45.0, pitch: 4.5, drill: 40.5 },
    Tap { size: 48.0, pitch: 5.0, drill: 43.0 },
    Tap { size: 52.0, pitch: 5.0, drill: 47.0 },
    Tap { size: 56.0, pitch: 5.5, drill: 50.5 },
    Tap { size: 60.0, pitch: 5.5, drill: 54.5 },
    Tap { size: 64.0, pitch: 6.0, drill: 58.0 },
    Tap { size: 68.0, pitch: 6.0, drill: 62.0 },
];

/// The usual fine pitches of ISO 261 and ISO 262 with the tapping drills of ISO 2306:1972.
pub(super) static FINE: [Tap; 11] = [
    Tap { size: 8.0, pitch: 1.0, drill: 7.0 },
    Tap { size: 10.0, pitch: 1.25, drill: 8.8 },
    Tap { size: 12.0, pitch: 1.25, drill: 10.8 },
    Tap { size: 12.0, pitch: 1.5, drill: 10.5 },
    Tap { size: 14.0, pitch: 1.5, drill: 12.5 },
    Tap { size: 16.0, pitch: 1.5, drill: 14.5 },
    Tap { size: 18.0, pitch: 1.5, drill: 16.5 },
    Tap { size: 20.0, pitch: 1.5, drill: 18.5 },
    Tap { size: 24.0, pitch: 2.0, drill: 22.0 },
    Tap { size: 30.0, pitch: 2.0, drill: 28.0 },
    Tap { size: 36.0, pitch: 3.0, drill: 33.0 },
];

/// Socket head cap screws: head height `k` of ISO 4762:2004 and counterbore diameter of DIN 974-1:2008, series 1.
pub(super) static SOCKET: [SocketSeat; 10] = [
    SocketSeat { size: 3.0, head: 3.0, bore: 6.5 },
    SocketSeat { size: 4.0, head: 4.0, bore: 8.0 },
    SocketSeat { size: 5.0, head: 5.0, bore: 10.0 },
    SocketSeat { size: 6.0, head: 6.0, bore: 11.0 },
    SocketSeat { size: 8.0, head: 8.0, bore: 15.0 },
    SocketSeat { size: 10.0, head: 10.0, bore: 18.0 },
    SocketSeat { size: 12.0, head: 12.0, bore: 20.0 },
    SocketSeat { size: 16.0, head: 16.0, bore: 26.0 },
    SocketSeat { size: 20.0, head: 20.0, bore: 33.0 },
    SocketSeat { size: 24.0, head: 24.0, bore: 40.0 },
];

/// Countersinks of 90 degrees, ISO 15065:2005: the least diameter, which is the sharp head diameter of ISO 7046-1:2011.
pub(super) static COUNTERSINK: [Countersink; 10] = [
    Countersink { size: 1.6, diameter: 3.6 },
    Countersink { size: 2.0, diameter: 4.4 },
    Countersink { size: 2.5, diameter: 5.5 },
    Countersink { size: 3.0, diameter: 6.3 },
    Countersink { size: 3.5, diameter: 8.2 },
    Countersink { size: 4.0, diameter: 9.4 },
    Countersink { size: 5.0, diameter: 10.4 },
    Countersink { size: 6.0, diameter: 12.6 },
    Countersink { size: 8.0, diameter: 17.3 },
    Countersink { size: 10.0, diameter: 20.0 },
];
