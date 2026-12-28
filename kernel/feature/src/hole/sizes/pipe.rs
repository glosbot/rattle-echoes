// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pipe thread tables: threads per inch, a diameter and a drill. `size` is the name of the nominal size.
//!
//! The standards themselves were not at hand: each row is one that published charts of the named standard agree on.
//! A size that could not be confirmed so is left out.

use super::PipeRow;

/// Parallel pipe threads G, ISO 228-1:2000: major diameter and the usual tapping drill, in millimetres.
pub(super) static PARALLEL: [PipeRow; 12] = [
    PipeRow { size: "1/16", count: 28.0, diameter: 7.723, drill: 6.8 },
    PipeRow { size: "1/8", count: 28.0, diameter: 9.728, drill: 8.8 },
    PipeRow { size: "1/4", count: 19.0, diameter: 13.157, drill: 11.8 },
    PipeRow { size: "3/8", count: 19.0, diameter: 16.662, drill: 15.25 },
    PipeRow { size: "1/2", count: 14.0, diameter: 20.955, drill: 19.0 },
    PipeRow { size: "5/8", count: 14.0, diameter: 22.911, drill: 21.0 },
    PipeRow { size: "3/4", count: 14.0, diameter: 26.441, drill: 24.5 },
    PipeRow { size: "1", count: 11.0, diameter: 33.249, drill: 30.75 },
    PipeRow { size: "1 1/8", count: 11.0, diameter: 37.897, drill: 35.3 },
    PipeRow { size: "1 1/4", count: 11.0, diameter: 41.91, drill: 39.5 },
    PipeRow { size: "1 1/2", count: 11.0, diameter: 47.803, drill: 45.0 },
    PipeRow { size: "2", count: 11.0, diameter: 59.614, drill: 57.0 },
];

/// Taper pipe threads Rc, ISO 7-1:1994: major diameter at the gauge plane and the usual drill without reamer,
/// in millimetres.
pub(super) static TAPER: [PipeRow; 10] = [
    PipeRow { size: "1/16", count: 28.0, diameter: 7.723, drill: 6.3 },
    PipeRow { size: "1/8", count: 28.0, diameter: 9.728, drill: 8.4 },
    PipeRow { size: "1/4", count: 19.0, diameter: 13.157, drill: 11.2 },
    PipeRow { size: "3/8", count: 19.0, diameter: 16.662, drill: 14.75 },
    PipeRow { size: "1/2", count: 14.0, diameter: 20.955, drill: 18.25 },
    PipeRow { size: "3/4", count: 14.0, diameter: 26.441, drill: 23.75 },
    PipeRow { size: "1", count: 11.0, diameter: 33.249, drill: 30.0 },
    PipeRow { size: "1 1/4", count: 11.0, diameter: 41.91, drill: 38.5 },
    PipeRow { size: "1 1/2", count: 11.0, diameter: 47.803, drill: 44.5 },
    PipeRow { size: "2", count: 11.0, diameter: 59.614, drill: 56.0 },
];

/// Taper pipe threads NPT, ASME B1.20.1: pitch diameter `E1` at the plane of hand-tight engagement and the usual
/// drill without reamer, in inches.
pub(super) static NATIONAL: [PipeRow; 12] = [
    PipeRow { size: "1/16", count: 27.0, diameter: 0.28118, drill: 0.242 },
    PipeRow { size: "1/8", count: 27.0, diameter: 0.3736, drill: 0.339 },
    PipeRow { size: "1/4", count: 18.0, diameter: 0.49163, drill: 0.4375 },
    PipeRow { size: "3/8", count: 18.0, diameter: 0.62701, drill: 0.578125 },
    PipeRow { size: "1/2", count: 14.0, diameter: 0.77843, drill: 0.71875 },
    PipeRow { size: "3/4", count: 14.0, diameter: 0.98887, drill: 0.921875 },
    PipeRow { size: "1", count: 11.5, diameter: 1.23863, drill: 1.15625 },
    PipeRow { size: "1 1/4", count: 11.5, diameter: 1.58338, drill: 1.5 },
    PipeRow { size: "1 1/2", count: 11.5, diameter: 1.82234, drill: 1.734375 },
    PipeRow { size: "2", count: 11.5, diameter: 2.29627, drill: 2.21875 },
    PipeRow { size: "2 1/2", count: 8.0, diameter: 2.76216, drill: 2.625 },
    PipeRow { size: "3", count: 8.0, diameter: 3.3885, drill: 3.25 },
];
