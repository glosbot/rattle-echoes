// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Packing of boxes into containers and of rectangles on plates, with a gap between the pieces and to the walls.
//!
//! The method is a greedy placement into maximal empty spaces (Lai and Chan 1997; Parreño, Alvarez-Valdés, Tamarit
//! and Oliveira, "A maximal-space algorithm for the container loading problem", INFORMS Journal on Computing 20, 2008),
//! which for flat rectangles is the maximal rectangles method (Jylänki, "A thousand ways to pack the bin", 2010). Several
//! orders of the pieces and several rules for the place are tried, then the best order is changed a little many times
//! (hill climbing with a fixed seed). For up to six pieces every order is tried. No result is claimed to be the best one.
//! A check that does not look at how the search went ends it: no two pieces overlap or come closer than the gap, none
//! leaves its container, and each stands on enough of its base.

mod check;
mod pack;
mod search;

use num::{Error, Matrix, Result, Vec3};

/// The largest size of a box or a container, in millimetres.
const LARGEST: f64 = 1e7;
/// The most placed pieces and containers in one call.
const MOST_PIECES: u64 = 2000;
const MOST_BINS: u64 = 500;
/// The most kinds of pieces and of containers.
const MOST_KINDS: usize = 500;

/// Which of the six axis-parallel orientations a box may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Poses {
    /// Any of the six.
    All,
    /// The height stays upright: the box only turns about z, by 90 degrees.
    Upright,
    /// Only as it is given: length along x, width along y, height along z.
    Fixed,
}

/// How a placed box stands: which of its sizes lies along x, y and z. The sizes are 0 = length, 1 = width, 2 = height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pose(pub [usize; 3]);

/// A kind of box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box3 {
    /// Length, width and height, each above 0 and at most 10 km, in millimetres.
    pub size: Vec3,
    /// How many of it, 1 or more.
    pub count: u32,
    /// The orientations it may take.
    pub poses: Poses,
    /// Nothing may stand on it.
    pub fragile: bool,
}

/// A kind of container.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Container {
    /// Inner length, width and height, in millimetres.
    pub size: Vec3,
    /// How many of them there are, 1 or more.
    pub count: u32,
    /// One axis (0 = x, 1 = y, 2 = z) along which the size is only the largest one allowed: the search keeps the used
    /// extent along it small. A plate that may be any length, or the free height of a printer.
    pub open: Option<usize>,
}

/// What holds for all pieces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Packing {
    /// The smallest distance between two pieces, in millimetres. With support, boxes that stand on one another touch,
    /// and the gap holds between those that share a height.
    pub gap: f64,
    /// The distance to the walls of a container, in millimetres. With support the floor is no wall.
    pub wall: f64,
    /// The share of its base, 0 to 1, that a box must rest on: the floor counts whole, else the tops of the boxes it
    /// touches from below. 0 switches the rule off, and then the gap holds in all directions, as in the build space of a
    /// 3D printer.
    pub support: f64,
}

impl Default for Packing {
    /// No gap, no distance to the walls, and three quarters of each base supported.
    fn default() -> Packing {
        Packing { gap: 0.0, wall: 0.0, support: 0.75 }
    }
}

/// A kind of rectangle for a plate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// Size along x, in millimetres.
    pub width: f64,
    /// Size along y, in millimetres.
    pub height: f64,
    /// How many of it, 1 or more.
    pub count: u32,
    /// Whether it may be turned by 90 degrees.
    pub turn: bool,
}

/// A kind of plate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Board {
    /// Size along x, in millimetres.
    pub width: f64,
    /// Size along y, in millimetres.
    pub height: f64,
    /// How many of them there are, 1 or more.
    pub count: u32,
    /// 0 or 1: along this axis the size is only the largest one allowed, and the used extent is kept small.
    pub open: Option<usize>,
}

/// One placed piece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedBox {
    /// Which of the kinds of pieces, counted from 0 in the order given.
    pub item: usize,
    /// Which copy of that kind, from 0.
    pub copy: u32,
    /// Which of `Arrangement::containers`.
    pub container: usize,
    /// Its lowest corner, in millimetres from the lowest inner corner of the container.
    pub at: Vec3,
    /// The size as it stands, along x, y and z.
    pub size: Vec3,
    /// Which size lies along which axis.
    pub pose: Pose,
    /// Takes the box from (0, 0, 0) to (length, width, height) to its place. It only moves and turns it.
    pub place: Matrix,
}

/// A container that got pieces, or was passed over because nothing more fitted it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filled {
    /// Which of the kinds of containers.
    pub kind: usize,
    /// The share of its inner volume that the pieces fill, 0 to 1. Of a plate, of its area. With an open axis the used
    /// extent stands for the size on that axis.
    pub share: f64,
    /// The farthest corner that the pieces reach, from the lowest inner corner.
    pub used: Vec3,
}

/// Where the pieces went.
#[derive(Clone, Debug, PartialEq)]
pub struct Arrangement {
    /// Every placed copy, by kind and copy.
    pub placed: Vec<PlacedBox>,
    /// The containers that hold something, in the order given.
    pub containers: Vec<Filled>,
    /// What found no room, as (kind, copy). A piece that is larger than every container is here too.
    pub left: Vec<(usize, u32)>,
}

/// Packs boxes into containers. The containers are used in the order given, each next one only when a piece finds no room
/// in the ones before. What does not fit is in `left`; that is no error.
///
/// Refused for sizes that are not above 0 or not finite, a count of 0, a gap or wall below 0, a support outside 0 to 1,
/// no boxes or no container, or walls that leave no room. More than 2000 pieces or 500 containers are a limit.
pub fn arrange_boxes(boxes: &[Box3], containers: &[Container], options: &Packing) -> Result<Arrangement> {
    checked_options(options)?;
    for (number, item) in boxes.iter().enumerate() {
        checked_size(&format!("box {number}"), &[item.size.x, item.size.y, item.size.z])?;
        checked_count(&format!("box {number}"), item.count)?;
    }
    for (number, container) in containers.iter().enumerate() {
        let name = format!("container {number}");
        checked_size(&name, &[container.size.x, container.size.y, container.size.z])?;
        checked_count(&name, container.count)?;
        if container.open.is_some_and(|axis| axis > 2) {
            return Err(Error::argument(format!("{name}: an open axis is 0, 1 or 2")));
        }
    }
    checked_numbers(boxes.iter().map(|b| b.count).collect(), containers.iter().map(|c| c.count).collect())?;
    run(&pack::Problem::new(boxes, containers, options, false)?)
}

/// Packs rectangles on plates, in the plane z = 0: the same as `arrange_boxes` without heights and without support.
/// The pose and the `place` of a turned rectangle turn it about z; the box from (0, 0, 0) to (width, height, 1) goes to
/// its place.
pub fn arrange_rectangles(rects: &[Rect], plates: &[Board], gap: f64, wall: f64) -> Result<Arrangement> {
    let options = Packing { gap, wall, support: 0.0 };
    checked_options(&options)?;
    for (number, rect) in rects.iter().enumerate() {
        checked_size(&format!("rectangle {number}"), &[rect.width, rect.height])?;
        checked_count(&format!("rectangle {number}"), rect.count)?;
    }
    for (number, plate) in plates.iter().enumerate() {
        let name = format!("plate {number}");
        checked_size(&name, &[plate.width, plate.height])?;
        checked_count(&name, plate.count)?;
        if plate.open.is_some_and(|axis| axis > 1) {
            return Err(Error::argument(format!("{name}: an open axis of a plate is 0 or 1")));
        }
    }
    checked_numbers(rects.iter().map(|r| r.count).collect(), plates.iter().map(|p| p.count).collect())?;
    let boxes: Vec<Box3> = rects
        .iter()
        .map(|r| Box3 {
            size: Vec3::new(r.width, r.height, 1.0),
            count: r.count,
            poses: if r.turn { Poses::Upright } else { Poses::Fixed },
            fragile: false,
        })
        .collect();
    let containers: Vec<Container> = plates
        .iter()
        .map(|p| Container { size: Vec3::new(p.width, p.height, 1.0), count: p.count, open: p.open })
        .collect();
    run(&pack::Problem::new(&boxes, &containers, &options, true)?)
}

fn run(problem: &pack::Problem) -> Result<Arrangement> {
    let layout = search::best(problem);
    let result = problem.arrangement(&layout);
    check::check(problem, &result)?;
    Ok(result)
}

fn checked_options(options: &Packing) -> Result<()> {
    let length = |x: f64| x.is_finite() && (0.0..=LARGEST).contains(&x);
    if !length(options.gap) || !length(options.wall) {
        return Err(Error::refused("a gap and a distance to the walls are 0 or more and at most 10 km"));
    }
    if !(options.support.is_finite() && (0.0..=1.0).contains(&options.support)) {
        return Err(Error::refused("the share of the base that is supported lies between 0 and 1"));
    }
    Ok(())
}

fn checked_size(name: &str, size: &[f64]) -> Result<()> {
    if size.iter().all(|&x| x.is_finite() && x > 1e-3 && x <= LARGEST) {
        Ok(())
    } else {
        Err(Error::refused(format!("{name}: every size is above 0.001 mm and at most 10 km")))
    }
}

fn checked_count(name: &str, count: u32) -> Result<()> {
    if count == 0 { Err(Error::refused(format!("{name}: a count of 0"))) } else { Ok(()) }
}

fn checked_numbers(pieces: Vec<u32>, bins: Vec<u32>) -> Result<()> {
    if pieces.is_empty() || bins.is_empty() {
        return Err(Error::refused("packing needs something to pack and a container"));
    }
    let sum = |counts: &[u32]| counts.iter().map(|&c| u64::from(c)).sum::<u64>();
    if pieces.len() > MOST_KINDS || bins.len() > MOST_KINDS || sum(&pieces) > MOST_PIECES || sum(&bins) > MOST_BINS {
        return Err(Error::limit(format!("more than {MOST_PIECES} pieces or {MOST_BINS} containers")));
    }
    Ok(())
}
