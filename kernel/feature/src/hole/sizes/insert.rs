// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Heat-set threaded inserts, in millimetres: hole, length of the insert and least wall.
//!
//! There is no standard. The rows follow what CNC Kitchen publishes in "Heat-Set Insert Dimensions and Design
//! Guidelines" and what charts of the ruthex RX series give; where the two differ by a tenth, one of them stands here.
//! The sheet of the maker whose insert is used goes first.

use super::{InchInsert, MetricInsert};

/// Metric inserts in the standard length.
pub(super) static METRIC: [MetricInsert; 8] = [
    MetricInsert { size: 2.0, hole: 3.2, length: 4.0, wall: 1.3 },
    MetricInsert { size: 2.5, hole: 4.0, length: 5.7, wall: 1.6 },
    MetricInsert { size: 3.0, hole: 4.0, length: 5.7, wall: 1.6 },
    MetricInsert { size: 4.0, hole: 5.6, length: 8.1, wall: 2.1 },
    MetricInsert { size: 5.0, hole: 6.4, length: 9.5, wall: 2.6 },
    MetricInsert { size: 6.0, hole: 8.1, length: 12.7, wall: 3.3 },
    MetricInsert { size: 8.0, hole: 9.7, length: 12.7, wall: 4.5 },
    MetricInsert { size: 10.0, hole: 12.0, length: 12.7, wall: 6.0 },
];

/// Inserts with inch threads.
pub(super) static INCH: [InchInsert; 4] = [
    InchInsert { size: "#4-40", hole: 4.0, length: 5.7, wall: 1.6 },
    InchInsert { size: "#6-32", hole: 4.8, length: 7.1, wall: 1.8 },
    InchInsert { size: "#8-32", hole: 5.6, length: 8.1, wall: 2.1 },
    InchInsert { size: "1/4-20", hole: 8.0, length: 12.7, wall: 3.3 },
];
