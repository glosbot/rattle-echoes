// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Finds places for the small parts, to show that the board is large enough. The layout in KiCad came later and is a
//! different one; here the places only say where the wires of the mocks end.

use super::board::Board;
use super::heights::{Heights, Under};
use super::mounts::Mount;
use super::parts::{Part, Side};
use super::raster::{Cells, Turned};
use super::switch::Switch;
use crate::clearance::{contains, gap, to_edge};
use crate::flat::{DRAWER, Span, Xy, distance, rectangle};
use Side::{Bottom, Top};
use cad::python::sum;

/// Along the drawer and across it, from the axis.
type Dt = Xy;

/// Between a part and the next one.
const BETWEEN: f64 = 0.1;
/// Around the notch for the antenna there is no copper, on any layer [EST].
const NO_COPPER: f64 = 2.0;

/// A small part.
#[derive(Clone, Debug)]
struct Small {
    name: String,
    /// The place that it needs.
    size: Xy,
    height: f64,
    /// On which side it has to be. Without one, it goes where more is free.
    side: Option<Side>,
    /// Where it should be. Without one, near the middle of its side.
    wish: Option<Dt>,
}

/// The larger ones, which are placed first and in this order: name, place, height, and wish [EST].
const FIRST: [(&str, Xy, f64, Dt); 11] = [
    ("U4 GNSS MIA-M10Q [EST]", [5.5, 5.5], 1.0, [15.0, 19.0]),
    ("J4 LED feed 7 SMD pads @1.27", [9.7, 2.3], 0.0, [-9.0, 23.0]),
    ("SW_BOOT B3U-1000P", [4.8, 3.3], 1.6, [-12.5, 13.0]),
    ("SW_RESET B3U-1000P", [4.8, 3.3], 1.6, [-12.5, 16.5]),
    ("PAD_VBAT+ 1.5x2.5", [2.0, 3.0], 0.0, [-19.5, 15.0]),
    ("PAD_VBAT- 1.5x2.5", [2.0, 3.0], 0.0, [-19.5, 18.0]),
    ("PAD_SW1 1.2x2.0", [1.7, 2.5], 0.0, [-17.0, 12.5]),
    ("PAD_SW2 1.2x2.0", [1.7, 2.5], 0.0, [-17.0, 15.0]),
    ("D1 charge LED 0805", [3.35, 1.88], 1.10, [-7.5, 23.0]),
    ("J5 NFC coil pads 2 x 1.0x1.8", [3.6, 2.4], 0.0, [-19.0, 20.5]),
    // The original has it in both lists, so it is placed twice.
    ("U8 NT3H2111", [2.38, 2.38], 0.50, [-16.0, 21.0]),
];

/// A part of the board before this one: name, place, height, side and wish.
type Other = (&'static str, Xy, f64, Option<Side>, Option<Dt>);

/// The others, as large as on the board before this one.
const OTHERS: [Other; 13] = [
    ("U2 TP4056 ESOP-8", [7.39, 5.39], 1.55, None, Some([-11.0, 21.0])),
    ("U3 AP2112K", [4.10, 3.39], 1.55, None, Some([-9.0, 13.5])),
    ("U9 USBLC6", [4.09, 3.38], 1.55, Some(Top), Some([-7.5, 21.5])),
    ("Q1 AO3401A", [3.84, 3.39], 1.20, None, None),
    ("Q2 AO3401A", [3.84, 3.39], 1.20, None, None),
    ("Q3 2N7002", [3.85, 3.39], 1.20, None, None),
    ("Q4 2N7002", [3.84, 3.39], 1.20, None, None),
    ("U5 LSM6DSV16X", [3.49, 2.99], 0.78, Some(Top), Some([2.0, 21.0])),
    ("U8 NT3H2111", [2.38, 2.38], 0.50, None, None),
    ("C4 0805", [3.39, 1.95], 1.25, None, None),
    ("C5 0805", [3.39, 1.95], 1.25, None, None),
    ("C7 0805", [3.39, 1.95], 1.25, None, None),
    ("C2 0603", [2.95, 1.45], 0.80, None, None),
];

/// The rows of equal parts after them: name, how many, place, height and side.
const ROWS: [(&str, usize, Xy, f64, Option<Side>); 3] = [
    ("C0402", 13, [1.82, 0.90], 0.50, None),
    ("R0402", 20, [1.85, 0.94], 0.35, None),
    ("TP", 8, [2.0, 2.0], 0.0, Some(Bottom)),
];

/// The compass, which comes last: as far from steel and from currents as it can.
const COMPASS: (&str, Xy) = ("U6 LIS2MDL compass", [2.5, 2.5]);
/// Next to these a current flows.
const CURRENTS: [&str; 5] = ["U2", "U3", "Q1", "Q2", "PAD_VBAT"];

/// A small part in its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// Its name.
    pub name: String,
    /// Its side of the board.
    pub side: Side,
    /// Its middle.
    pub at: Xy,
    /// Its size.
    pub size: Xy,
    /// The angle of its first side.
    pub degrees: f64,
}

impl Placed {
    /// Its middle, along the drawer and across.
    pub fn dt(&self) -> Dt {
        DRAWER.read(self.at)
    }

    fn outline(&self) -> Vec<Xy> {
        rectangle(self.at, self.size[0], self.size[1], self.degrees)
    }
}

/// All small parts in their places, and what is left of the board.
#[derive(Clone, Debug)]
pub struct Packing {
    /// In the order in which they were placed.
    pub placed: Vec<Placed>,
    /// Those that found none.
    pub left_over: Vec<String>,
    /// How far the compass is from the nearest steel or current.
    pub compass: Option<f64>,
    /// How much of the board can carry parts, on each side.
    pub area: f64,
}

impl Packing {
    /// Places them one after the other, each as near to its wish as it can be.
    ///
    /// `metal` are the outlines of steel and battery.
    pub fn plan(mut free: Free, metal: &[Vec<Xy>]) -> Packing {
        let mut packing =
            Packing { placed: Vec::new(), left_over: Vec::new(), compass: None, area: free.usable.area() };
        for part in first().chain(others()) {
            let side = part.side.unwrap_or_else(|| free.emptier_side());
            let wish = part.wish.unwrap_or(match side {
                Top => [-2.0, 21.0],
                Bottom => [-12.0, 20.0],
            });
            let wish = DRAWER.place(wish[0], wish[1]);
            match free.place(&part, side, wish).or_else(|| free.place(&part, side.other(), wish)) {
                Some(placed) => packing.placed.push(placed),
                None => packing.left_over.push(part.name),
            }
        }

        let is_current = |part: &&Placed| CURRENTS.iter().any(|name| part.name.starts_with(name));
        let mut sources = metal.to_vec();
        sources.extend(packing.placed.iter().filter(is_current).map(Placed::outline));
        match free.place_compass(&sources) {
            Some((placed, away)) => {
                packing.placed.push(placed);
                packing.compass = Some(away);
            }
            None => packing.left_over.push("U6 LIS2MDL".to_string()),
        }
        packing
    }

    /// The first one whose name begins so.
    pub fn find(&self, beginning: &str) -> Option<&Placed> {
        self.placed.iter().find(|part| part.name.starts_with(beginning))
    }

    /// The area of all small parts on one side.
    pub fn area_on(&self, side: Side) -> f64 {
        sum(self.placed.iter().filter(|part| part.side == side).map(|part| part.size[0] * part.size[1]))
    }
}

fn first() -> impl Iterator<Item = Small> {
    FIRST.into_iter().map(|(name, size, height, wish)| Small {
        name: name.to_string(),
        size,
        height,
        side: Some(Top),
        wish: Some(wish),
    })
}

/// The others by their size, the largest first. Equal ones stay in their order.
fn others() -> impl Iterator<Item = Small> {
    let named = OTHERS.into_iter().map(|(name, size, height, side, wish)| Small {
        name: name.to_string(),
        size,
        height,
        side,
        wish,
    });
    let rows = ROWS.into_iter().flat_map(|(name, count, size, height, side)| {
        (1..=count).map(move |i| {
            let name = if name == "TP" { format!("TP{i} probe pad d1.0") } else { format!("{name}_{i:02}") };
            Small { name, size, height, side, wish: None }
        })
    });
    let mut all: Vec<Small> = named.chain(rows).collect();
    all.sort_by(|one, other| (other.size[0] * other.size[1]).total_cmp(&(one.size[0] * one.size[1])));
    all.into_iter()
}

/// What of the board is still free.
#[derive(Clone, Debug)]
pub struct Free {
    /// The board without the surroundings of the antenna. The original also wants 0.05 to its edge, which is nothing in
    /// cells of 0.1.
    usable: Cells,
    /// The upper and the lower side.
    sides: [Layer; 2],
    /// Parts lie along the drawer or across it.
    turned: [Turned; 2],
}

/// One side of the board.
#[derive(Clone, Debug)]
struct Layer {
    taken: Cells,
    /// How high a part may be on each cell.
    heights: Vec<f64>,
}

impl Free {
    /// The board with its large parts, its screws and its posts.
    pub fn new(board: &Board, switch: &Switch, mounts: &[Mount], parts: &[Part], heights: [&Heights; 2]) -> Free {
        let [[d0, d1], [t0, t1]] = board.notch;
        // The notch is open to the drawer, so there it is enough to go a bit past the edge.
        let around: [Span; 2] = [[d0 - NO_COPPER, d1 + NO_COPPER], [t0 - 5.0, t1 + NO_COPPER]];
        let keep_out = Cells::inside(&DRAWER.rectangle(around[0], around[1]));

        let [mut top, mut bottom] = heights.map(|heights| Layer { taken: Cells::none(), heights: height_map(heights) });
        for part in parts {
            let layer = if part.side == Top { &mut top } else { &mut bottom };
            layer.taken.add(&Cells::inside(&part.courtyard));
        }
        // The original wants 0.25 around the housing. In cells of 0.1 that is 0.2.
        bottom.taken.add(&Cells::inside(&switch.housing.prism(switch.ray).outline).grown(0.25));
        bottom.taken.add(&Cells::inside(&switch.rib.prism(switch.ray).outline).grown(0.3));
        for mount in mounts {
            top.taken.add(&Cells::inside(&mount.head().outline));
            bottom.taken.add(&Cells::inside(&mount.room_below()));
        }
        Free {
            usable: Cells::inside(&board.outline).without(&keep_out),
            sides: [top, bottom],
            turned: [60.0, 150.0].map(Turned::at),
        }
    }

    fn layer(&self, side: Side) -> &Layer {
        &self.sides[side as usize]
    }

    /// The side with more free area, the upper one when both have the same.
    fn emptier_side(&self) -> Side {
        let free = |side| self.usable.without(&self.layer(side).taken).count();
        if free(Top) >= free(Bottom) { Top } else { Bottom }
    }

    /// Puts a part as near to a point as it can be. Across the drawer only when that is nearer.
    fn place(&mut self, part: &Small, side: Side, wish: Xy) -> Option<Placed> {
        let layer = self.layer(side);
        let low_enough = |i: usize| layer.heights[i] >= part.height - 1e-9;
        let free = self.usable.without(&layer.taken).only(low_enough);
        let room = part.size.map(|size| size + BETWEEN);
        let mut best: Option<(f64, Xy, f64)> = None;
        for turned in &self.turned {
            let places = turned.places(&free, room).into_iter().map(|place| (distance(wish, place), place));
            let nearest = places.min_by(|(one, _), (other, _)| one.total_cmp(other));
            if let Some((away, place)) = nearest
                && best.is_none_or(|(least, ..)| away < least - 1e-9)
            {
                best = Some((away, place, turned.degrees));
            }
        }
        let (_, at, degrees) = best?;
        let placed = Placed { name: part.name.clone(), side, at, size: part.size, degrees };
        self.sides[side as usize].taken.add(&Cells::inside(&placed.outline()));
        Some(placed)
    }

    /// Puts the compass on the upper side, where the nearest of the `sources` is as far away as possible.
    fn place_compass(&self, sources: &[Vec<Xy>]) -> Option<(Placed, f64)> {
        let (name, size) = COMPASS;
        let free = self.usable.without(&self.layer(Top).taken);
        let along = &self.turned[0];
        // One place in three is close enough.
        let places = along.places(&free, size.map(|size| size + BETWEEN)).into_iter().step_by(3);
        let mut best: Option<(f64, Xy)> = None;
        for place in places {
            let from = |outline: &Vec<Xy>| if contains(outline, place) { 0.0 } else { to_edge(place, outline) };
            let nearest = sources.iter().map(from).fold(f64::INFINITY, f64::min);
            if best.is_none_or(|(farthest, _)| nearest > farthest) {
                best = Some((nearest, place));
            }
        }
        let (_, at) = best?;
        // For the check, the original measures from a triangle of a thousandth.
        let point = [at, [at[0] + 1e-3, at[1]], [at[0], at[1] + 1e-3]];
        let away = sources.iter().map(|outline| gap(&point, outline).max(0.0)).fold(f64::INFINITY, f64::min);
        Some((Placed { name: name.to_string(), side: Top, at, size, degrees: along.degrees }, away))
    }
}

/// The greatest height on each cell.
fn height_map(heights: &Heights) -> Vec<f64> {
    let mut map: Vec<f64> = Cells::none().iter().map(|_| heights.usual).collect();
    for (under, height) in &heights.lower {
        let cells = match under {
            Under::Beyond(radius) => Cells::beyond(*radius),
            Under::Outline(outline, around) => Cells::inside(outline).grown(*around),
        };
        for (greatest, _) in map.iter_mut().zip(cells.iter()).filter(|(_, is_under)| *is_under) {
            *greatest = height.min(*greatest);
        }
    }
    map
}
