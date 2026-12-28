// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The plan: all sizes of the house, its walls with their openings, and its rooms. Everything else is built from this.
//!
//! Millimetres. x runs to the east, y to the north, z upward from the top of the floor slab. The front looks south.

/// Outer length of the main part, along the framing.
pub const LENGTH: f64 = 14_000.0;
/// Outer depth of the main part.
pub const DEPTH: f64 = 8_000.0;
/// Outer width of the wing with the second bedroom.
pub const WING: f64 = 4_600.0;
/// How far the wing stands out to the front.
pub const OUT: f64 = 1_600.0;
/// From the slab to the top of the walls.
pub const HEIGHT: f64 = 2_900.0;
/// Depth of the studs in outer walls and in inner ones.
pub const OUTER: f64 = 140.0;
/// The same for inner walls.
pub const INNER: f64 = 89.0;
/// Thickness of a stud or a plate.
pub const STUD: f64 = 38.0;
/// From one stud to the next.
pub const STEP: f64 = 406.0;
/// Thickness of a plasterboard.
pub const BOARD: f64 = 12.5;
/// The top of the ground outside.
pub const GROUND: f64 = -150.0;
/// The top of the porch.
pub const PORCH: f64 = -20.0;

/// How much a roof rises for each millimetre inward: 8 in 12.
pub const PITCH: f64 = 2.0 / 3.0;
/// The top of the rafters above the outer face of the walls.
pub const EAVE: f64 = HEIGHT + 107.0;
/// How far the roofs reach over at the eaves, level.
pub const EAVES: f64 = 450.0;
/// How far they reach over at the gables.
pub const GABLE: f64 = 300.0;

/// The outer line of the framing, counter-clockwise from the front corner in the west.
pub const OUTLINE: [(f64, f64); 6] =
    [(0.0, -OUT), (WING, -OUT), (WING, 0.0), (LENGTH, 0.0), (LENGTH, DEPTH), (0.0, DEPTH)];

/// The chimney: west, south, east, north.
pub const CHIMNEY: [f64; 4] = [8_813.0, 1_750.0, 9_513.0, 2_650.0];

/// What is in an opening.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A window with so many lights beside each other.
    Window(u32),
    /// A window that one cannot look through.
    Frosted,
    /// The front door.
    Front,
    /// A door to the garden.
    Back,
    /// Two glass doors, one of which slides.
    Slider,
    /// A door between two rooms. True when its hinge is at the end with the larger coordinate, and then whether it opens
    /// towards larger coordinates.
    Door(bool, bool),
    /// Two sliding doors of a closet.
    Closet,
    /// A passage without a door.
    Passage,
}

/// A hole in a wall.
#[derive(Clone, Copy, Debug)]
pub struct Opening {
    /// What fills it.
    pub kind: Kind,
    /// From here along the wall, as x or y of the plan.
    pub from: f64,
    /// To here.
    pub to: f64,
    /// Its lower edge.
    pub sill: f64,
    /// Its upper edge.
    pub head: f64,
}

/// A straight wall.
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    /// Its name.
    pub name: &'static str,
    /// Where its line begins. An outer wall has the line on its outer face; the wall lies to the left of the line.
    pub start: (f64, f64),
    /// Where it ends.
    pub end: (f64, f64),
    /// The depth of its studs.
    pub depth: f64,
    /// Its openings.
    pub openings: &'static [Opening],
}

const fn window(lights: u32, from: f64, to: f64, sill: f64) -> Opening {
    Opening { kind: Kind::Window(lights), from, to, sill, head: 2_200.0 }
}

const fn frosted(from: f64, to: f64, sill: f64) -> Opening {
    Opening { kind: Kind::Frosted, from, to, sill, head: 2_200.0 }
}

const fn way(kind: Kind, from: f64, to: f64, head: f64) -> Opening {
    Opening { kind, from, to, sill: 0.0, head }
}

/// All walls. The first six go around the house.
pub const WALLS: [Wall; 14] = [
    Wall {
        name: "Front wall of the wing",
        start: (0.0, -OUT),
        end: (WING, -OUT),
        depth: OUTER,
        openings: &[window(2, 1_300.0, 3_300.0, 800.0)],
    },
    Wall { name: "Porch wall of the wing", start: (WING, -OUT + OUTER), end: (WING, 0.0), depth: OUTER, openings: &[] },
    Wall {
        name: "Front wall",
        start: (WING - OUTER, 0.0),
        end: (LENGTH, 0.0),
        depth: OUTER,
        openings: &[
            way(Kind::Front, 5_900.0, 6_850.0, 2_200.0),
            window(2, 7_300.0, 9_100.0, 700.0),
            window(1, 10_200.0, 11_000.0, 1_000.0),
            frosted(12_350.0, 13_150.0, 1_000.0),
        ],
    },
    Wall {
        name: "East wall",
        start: (LENGTH, OUTER),
        end: (LENGTH, DEPTH - OUTER),
        depth: OUTER,
        openings: &[frosted(1_500.0, 2_300.0, 1_500.0), window(2, 5_000.0, 6_800.0, 700.0)],
    },
    Wall {
        name: "Back wall",
        start: (LENGTH, DEPTH),
        end: (0.0, DEPTH),
        depth: OUTER,
        openings: &[
            window(2, 10_900.0, 12_700.0, 700.0),
            way(Kind::Slider, 7_700.0, 9_300.0, 2_200.0),
            window(2, 5_600.0, 6_900.0, 1_150.0),
            way(Kind::Back, 3_200.0, 4_050.0, 2_200.0),
            window(1, 1_000.0, 2_000.0, 1_150.0),
        ],
    },
    Wall {
        name: "West wall",
        start: (0.0, DEPTH - OUTER),
        end: (0.0, -OUT + OUTER),
        depth: OUTER,
        openings: &[frosted(3_300.0, 4_100.0, 1_500.0), window(1, -700.0, 700.0, 800.0)],
    },
    Wall {
        name: "Wall of the great room, west",
        start: (4_549.0, OUTER),
        end: (4_549.0, DEPTH - OUTER),
        depth: INNER,
        openings: &[way(Kind::Passage, 3_000.0, 4_200.0, 2_200.0)],
    },
    Wall {
        name: "Wall of the great room, east",
        start: (9_614.5, OUTER),
        end: (9_614.5, DEPTH - OUTER),
        depth: INNER,
        openings: &[way(Kind::Door(false, true), 4_250.0, 5_050.0, 2_100.0)],
    },
    Wall {
        name: "Wall behind bedroom 2",
        start: (140.0, 2_410.5),
        end: (4_460.0, 2_410.5),
        depth: INNER,
        openings: &[way(Kind::Door(true, false), 3_250.0, 4_050.0, 2_100.0)],
    },
    Wall {
        name: "Wall in front of the laundry",
        start: (140.0, 4_905.5),
        end: (4_460.0, 4_905.5),
        depth: INNER,
        openings: &[way(Kind::Door(false, true), 3_250.0, 4_050.0, 2_100.0)],
    },
    Wall {
        name: "Wall of bath 2",
        start: (2_989.0, 2_499.5),
        end: (2_989.0, 4_905.5),
        depth: INNER,
        openings: &[way(Kind::Door(true, false), 3_350.0, 4_100.0, 2_100.0)],
    },
    Wall {
        name: "Wall of the closet",
        start: (140.0, 1_700.0),
        end: (2_989.0, 1_700.0),
        depth: INNER,
        openings: &[way(Kind::Closet, 500.0, 2_500.0, 2_100.0)],
    },
    Wall {
        name: "Wall in front of the primary bath",
        start: (9_614.5, 3_800.5),
        end: (13_860.0, 3_800.5),
        depth: INNER,
        openings: &[
            way(Kind::Door(false, false), 10_200.0, 11_000.0, 2_100.0),
            way(Kind::Door(false, false), 12_000.0, 12_800.0, 2_100.0),
        ],
    },
    Wall {
        name: "Wall of the primary closet",
        start: (11_644.5, 140.0),
        end: (11_644.5, 3_800.5),
        depth: INNER,
        openings: &[],
    },
];

/// The short wall beside the closet of bedroom 2.
pub const NIB: Wall = Wall {
    name: "Side of the closet",
    start: (2_989.0, 1_789.0),
    end: (2_989.0, 2_410.5),
    depth: INNER,
    openings: &[],
};

/// What lies on a floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Floor {
    /// Boards.
    Oak,
    /// Tiles, dark ones when true.
    Tile(bool),
}

/// A room between the studs.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    /// What it is called on the plan.
    pub name: &'static str,
    /// Its corners, counter-clockwise.
    pub corners: &'static [(f64, f64)],
    /// The same as rectangles: west, south, east, north.
    pub parts: &'static [[f64; 4]],
    /// Its floor.
    pub floor: Floor,
    /// Where its name stands.
    pub label: (f64, f64),
}

/// All rooms.
pub const ROOMS: [Room; 9] = [
    Room {
        name: "GREAT ROOM",
        corners: &[(4_549.0, 140.0), (9_525.5, 140.0), (9_525.5, 7_860.0), (4_549.0, 7_860.0)],
        parts: &[[4_549.0, 140.0, 9_525.5, 7_860.0]],
        floor: Floor::Oak,
        label: (5_560.0, 2_350.0),
    },
    Room {
        name: "BEDROOM 2",
        corners: &[
            (140.0, -1_460.0),
            (4_460.0, -1_460.0),
            (4_460.0, 2_410.5),
            (2_989.0, 2_410.5),
            (2_989.0, 1_700.0),
            (140.0, 1_700.0),
        ],
        parts: &[[140.0, -1_460.0, 4_460.0, 1_700.0], [2_989.0, 1_700.0, 4_460.0, 2_410.5]],
        floor: Floor::Oak,
        label: (3_260.0, 900.0),
    },
    Room {
        name: "CLOSET",
        corners: &[(140.0, 1_789.0), (2_900.0, 1_789.0), (2_900.0, 2_410.5), (140.0, 2_410.5)],
        parts: &[[140.0, 1_789.0, 2_900.0, 2_410.5]],
        floor: Floor::Oak,
        label: (1_520.0, 2_100.0),
    },
    Room {
        name: "BATH 2",
        corners: &[(140.0, 2_499.5), (2_900.0, 2_499.5), (2_900.0, 4_905.5), (140.0, 4_905.5)],
        parts: &[[140.0, 2_499.5, 2_900.0, 4_905.5]],
        floor: Floor::Tile(false),
        label: (1_830.0, 3_700.0),
    },
    Room {
        name: "HALL",
        corners: &[(2_989.0, 2_499.5), (4_460.0, 2_499.5), (4_460.0, 4_905.5), (2_989.0, 4_905.5)],
        parts: &[[2_989.0, 2_499.5, 4_460.0, 4_905.5]],
        floor: Floor::Oak,
        label: (3_730.0, 4_300.0),
    },
    Room {
        name: "LAUNDRY",
        corners: &[(140.0, 4_994.5), (4_460.0, 4_994.5), (4_460.0, 7_860.0), (140.0, 7_860.0)],
        parts: &[[140.0, 4_994.5, 4_460.0, 7_860.0]],
        floor: Floor::Tile(true),
        label: (2_350.0, 6_350.0),
    },
    Room {
        name: "W.I.C.",
        corners: &[(9_614.5, 140.0), (11_555.5, 140.0), (11_555.5, 3_800.5), (9_614.5, 3_800.5)],
        parts: &[[9_614.5, 140.0, 11_555.5, 3_800.5]],
        floor: Floor::Oak,
        label: (10_590.0, 2_000.0),
    },
    Room {
        name: "PRIMARY BATH",
        corners: &[(11_644.5, 140.0), (13_860.0, 140.0), (13_860.0, 3_800.5), (11_644.5, 3_800.5)],
        parts: &[[11_644.5, 140.0, 13_860.0, 3_800.5]],
        floor: Floor::Tile(false),
        label: (12_640.0, 2_050.0),
    },
    Room {
        name: "PRIMARY BEDROOM",
        corners: &[(9_614.5, 3_889.5), (13_860.0, 3_889.5), (13_860.0, 7_860.0), (9_614.5, 7_860.0)],
        parts: &[[9_614.5, 3_889.5, 13_860.0, 7_860.0]],
        floor: Floor::Oak,
        label: (10_950.0, 7_350.0),
    },
];

impl Wall {
    /// The direction of its line, and the one to its left: into the house, for an outer wall.
    pub fn axes(&self) -> ((f64, f64), (f64, f64)) {
        let (x, y) = (self.end.0 - self.start.0, self.end.1 - self.start.1);
        let along = (sign(x), sign(y));
        (along, (-along.1, along.0))
    }

    /// Its length.
    pub fn length(&self) -> f64 {
        (self.end.0 - self.start.0).abs() + (self.end.1 - self.start.1).abs()
    }

    /// The part of the plan between two places along the line and two distances to its left: the low corner and the high one.
    pub fn area(&self, along: (f64, f64), left: (f64, f64)) -> ((f64, f64), (f64, f64)) {
        let (d, n) = self.axes();
        let at = |s: f64, t: f64| (self.start.0 + d.0 * s + n.0 * t, self.start.1 + d.1 * s + n.1 * t);
        let (a, b) = (at(along.0, left.0), at(along.1, left.1));
        ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)))
    }

    /// Where an opening begins and ends along the line.
    pub fn place(&self, opening: &Opening) -> (f64, f64) {
        let (d, _) = self.axes();
        let from = if d.0 == 0.0 { self.start.1 } else { self.start.0 };
        let (a, b) = ((opening.from - from).abs(), (opening.to - from).abs());
        (a.min(b), a.max(b))
    }
}

/// All walls with the short one.
pub fn walls() -> Vec<Wall> {
    WALLS.iter().copied().chain([NIB]).collect()
}

fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}
