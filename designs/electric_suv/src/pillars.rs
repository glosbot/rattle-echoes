// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The upper frame of the body: the pillars, the two rails under the edges of the roof, its bows, the frame around the
//! tailgate, and the dark covers over all that is seen from inside or through the glass.

use crate::drawing::{Axis, Drawing, Flat, at};
use crate::form::{cabin, cap, eaves, glazing, pillar, whole};
use crate::kit::{Car, Stage, Tag, tag};
use crate::looks::Look;
use crate::panels::{cut_of, tail_seam};
use crate::plan::{DOORS, GAP, RAIL_ENDS, REAR, SHELF, WHEEL};
use crate::shell::{HOUSE, HOUSE_SHEET, SIDE_SHELF, SILL, TAIL_FOOT, TAIL_SIDE, TAIL_SILL};
use crate::skin::{Ray, meet, panel, ray, roof, square_to};
use crate::solids::{bar, cube, flat, less, push, without_crumbs};
use crate::windows::glass_start;
use echoes_kernel::{Body, Result, Shapes, Vec3};

/// The inner and the outer side of the feet of the door pillars; the doors begin outside of them.
pub const PILLAR: (f64, f64) = (772.0, 826.0);
/// Here the lower pieces of the pillars end and the upper ones begin, behind the lower edges of the windows.
const JOINT: f64 = 1_141.0;
/// The hinge pillar ends below the cover before the windscreen.
const HINGES: f64 = 1_124.0;
/// The sheet of the hollow boxes, and that of the covers.
const SHEET: f64 = 3.0;
const COVER: f64 = 2.5;
/// From one part to the next one that lies on it.
const NEAR: f64 = 0.25;
/// Half of the width and of the depth of the rail along the roof.
const RAIL: (f64, f64) = (30.0, 22.5);

fn part(name: &'static str) -> Tag {
    tag(name, Look::Bare, Stage::Shell, 0)
}

/// A part of the body that can be seen through the glass is dark.
fn behind_glass(name: &'static str) -> Tag {
    tag(name, Look::Frame, Stage::Shell, 0)
}

fn cover(name: &'static str) -> Tag {
    tag(name, Look::Trim, Stage::Cabin, 0)
}

/// A cut across a box or a cover: its middle, the way to the outside of the car, the way across, and half of its width
/// and depth.
#[derive(Clone, Copy, Debug)]
struct Section {
    middle: Vec3,
    out: Vec3,
    across: Vec3,
    half: (f64, f64),
    /// Its broad sides are divided into so many strips, for a box that turns on its way.
    strips: usize,
}

/// The corners of a box are cut off by so much.
const CORNER: f64 = 8.0;
/// So many strips keep the sides of a box soft where it turns.
const TURNING: usize = 6;

impl Section {
    /// A level cut with sides along the car and across it.
    fn level(middle: Vec3, half: (f64, f64)) -> Self {
        Self { middle, out: Vec3::Y, across: -Vec3::X, half, strips: 1 }
    }

    fn spot(&self, (across, out): Flat) -> Vec3 {
        self.middle + self.across * across + self.out * out
    }

    /// Its eight corners, larger by `more` on all sides.
    fn ring(&self, more: f64) -> Vec<Vec3> {
        let (w, d, c) = (self.half.0 + more, self.half.1 + more, CORNER + 0.586 * more);
        let corners =
            [(w, c - d), (w, d - c), (w - c, d), (c - w, d), (-w, d - c), (-w, c - d), (c - w, -d), (w - c, -d)];
        let corners = corners.map(|corner| self.spot(corner));
        // Every second side is one of the cut corners
        (0..8)
            .flat_map(|i| divided(corners[i], corners[(i + 1) % 8], if i % 2 == 0 { self.strips } else { 1 }))
            .collect()
    }

    /// A cover around its inner side, as two rows of corners: it reaches so far to the outside along both flanks, and
    /// stands `off` the box.
    fn cover(&self, (one, two): Flat, off: f64) -> [Vec<Vec3>; 2] {
        [off, off + COVER].map(|more| {
            let (w, d) = (self.half.0 + more, self.half.1 + more);
            let corners = [(w, one), (w, -d), (-w, -d), (-w, two)].map(|corner| self.spot(corner));
            let mut found: Vec<Vec3> =
                corners.windows(2).flat_map(|pair| divided(pair[0], pair[1], self.strips)).collect();
            found.push(corners[3]);
            found
        })
    }

    /// The section between two others.
    fn between(&self, other: &Self, share: f64) -> Self {
        let mix = |a: f64, b: f64| a + (b - a) * share;
        let way = |a: Vec3, b: Vec3| (a + (b - a) * share).unit().unwrap_or(a);
        Self {
            middle: self.middle + (other.middle - self.middle) * share,
            out: way(self.out, other.out),
            across: way(self.across, other.across),
            half: (mix(self.half.0, other.half.0), mix(self.half.1, other.half.1)),
            strips: self.strips,
        }
    }
}

/// The places that divide a line into parts, without its end.
fn divided(from: Vec3, to: Vec3, parts: usize) -> impl Iterator<Item = Vec3> {
    (0..parts).map(move |i| from + (to - from) * (i as f64 / parts as f64))
}

/// The solid of a sheet along a path: at each place of the path two rows of corners, one on each face of the sheet. If
/// it is `closed` the sheet goes all around, and the solid is a hollow box, open at both ends.
fn along(shapes: &mut Shapes, places: &[[Vec<Vec3>; 2]], closed: bool) -> Result<Body> {
    let count = places.first().map_or(0, |place| place[0].len());
    let points: Vec<Vec3> = places.iter().flat_map(|place| place.iter().flatten().copied()).collect();
    let number = |place: usize, face: usize, i: usize| (place * 2 + face) * count + i % count;
    let mut faces = Vec::new();
    let last = places.len() - 1;
    for i in 0..if closed { count } else { count - 1 } {
        for k in 0..last {
            faces.push([number(k, 0, i), number(k, 0, i + 1), number(k + 1, 0, i + 1), number(k + 1, 0, i)]);
            faces.push([number(k, 1, i + 1), number(k, 1, i), number(k + 1, 1, i), number(k + 1, 1, i + 1)]);
        }
        faces.push([number(0, 0, i + 1), number(0, 0, i), number(0, 1, i), number(0, 1, i + 1)]);
        faces.push([number(last, 0, i), number(last, 0, i + 1), number(last, 1, i + 1), number(last, 1, i)]);
    }
    if !closed {
        let end = count - 1;
        for k in 0..last {
            faces.push([number(k, 0, 0), number(k + 1, 0, 0), number(k + 1, 1, 0), number(k, 1, 0)]);
            faces.push([number(k + 1, 0, end), number(k, 0, end), number(k, 1, end), number(k + 1, 1, end)]);
        }
    }
    flat(shapes, &points, &halved(&points, &faces))
}

/// Faces with four corners; one that is not flat becomes two triangles.
fn halved(points: &[Vec3], faces: &[[usize; 4]]) -> Vec<Vec<usize>> {
    let mut found = Vec::new();
    for &[a, b, c, d] in faces {
        let square = (points[b] - points[a]).cross(points[c] - points[a]).unit().unwrap_or(Vec3::Z);
        if square.dot(points[d] - points[a]).abs() < 1e-9 {
            found.push(vec![a, b, c, d]);
        } else {
            found.extend([vec![a, b, c], vec![a, c, d]]);
        }
    }
    found
}

/// A hollow box through sections.
fn hollow(shapes: &mut Shapes, sections: &[Section]) -> Result<Body> {
    let places: Vec<_> = sections.iter().map(|section| [section.ring(0.0), section.ring(-SHEET)]).collect();
    along(shapes, &places, true)
}

/// The whole space of a box, larger by `more`, for what has to end at it.
fn space(shapes: &mut Shapes, sections: &[Section], more: f64) -> Result<Body> {
    let points: Vec<Vec3> = sections.iter().flat_map(|section| section.ring(more)).collect();
    let last = sections.len() - 1;
    let count = points.len() / sections.len();
    let sides = (0..last).flat_map(|k| {
        (0..count).map(move |i| {
            let j = (i + 1) % count;
            [k * count + i, k * count + j, (k + 1) * count + j, (k + 1) * count + i]
        })
    });
    let mut faces = halved(&points, &sides.collect::<Vec<_>>());
    faces.push((0..count).rev().collect());
    faces.push((last * count..(last + 1) * count).collect());
    flat(shapes, &points, &faces)
}

/// The space of a box on the right side and on the left side.
fn both(shapes: &mut Shapes, right: &[Section], more: f64) -> Result<[Body; 2]> {
    let left: Vec<Section> = right.iter().rev().map(|section| mirror(*section)).collect();
    Ok([space(shapes, right, more)?, space(shapes, &left, more)?])
}

/// The middle of the front pillar at a height: between the windscreen and the front edge of the first window.
pub fn front(z: f64) -> Result<Vec3> {
    meet(pillar, &ray(at(glass_start(z) - 20.0, 500.0, z), Vec3::Y), -48.0)
}

/// The middle of the end pillar at a height, beside the opening of the tailgate.
fn rear(z: f64) -> Result<Vec3> {
    meet(whole, &ray(at(3_700.0, 560.0, z), at(0.6, 0.8, 0.0)), -58.0)
}

/// The rail at a place along the roof. Its lower outer corner lies on the seal of the windows.
fn over(x: f64) -> Result<Section> {
    let seal = meet(glazing, &ray(at(x, 500.0, eaves(x) + 3.0), Vec3::Y), -20.3)?;
    let (out, across) = (at(0.0, 1.0, 1.0) / 2.0_f64.sqrt(), at(0.0, -1.0, 1.0) / 2.0_f64.sqrt());
    let middle = seal - out * (RAIL.1 - CORNER / 2.0) + across * (RAIL.0 - CORNER / 2.0);
    Ok(Section { middle, out, across, half: RAIL, strips: 1 })
}

/// Half of the box of the front pillar and of the end pillar.
const FRONT: (f64, f64) = (28.0, 23.0);
const END: (f64, f64) = (36.0, 25.0);

/// The upper frame of one side: one box from the hinge pillar along the windscreen, over the doors and down to the foot
/// of the end pillar.
struct Side {
    sections: Vec<Section>,
    /// From there the box goes on to the foot of the end pillar and turns until it stands square to the car.
    knee: Vec<Section>,
    /// The numbers of its sections where the run along the roof begins and ends.
    roof: (usize, usize),
}

impl Side {
    /// The sections of the front pillar and of the rail before and behind a place along the car.
    fn near(&self, x: f64) -> &[Section] {
        let ahead = |section: &&Section| section.middle.x < x - 60.0;
        let before = |section: &&Section| section.middle.x < x + 60.0;
        let last = self.roof.1 + 8;
        let from = self.sections[..last].iter().take_while(ahead).count().saturating_sub(2);
        let to = self.sections[..last].iter().take_while(before).count() + 2;
        &self.sections[from.max(1)..to.min(last)]
    }

    /// The space that the box takes near a place along the car, on both sides.
    fn spaces(&self, shapes: &mut Shapes, x: f64) -> Result<[Body; 2]> {
        both(shapes, self.near(x), NEAR)
    }

    fn new() -> Result<Self> {
        let (first, last) = (1_330.0, 3_560.0);
        // The corners to the run along the roof lie on the lines of the pillars
        let corner = |one: Vec3, two: Vec3, z: f64| one + (two - one) * ((z - one.z) / (two.z - one.z));
        let ahead = corner(front(1_300.0)?, front(1_560.0)?, over(first)?.middle.z - 4.0);
        let behind = corner(rear(1_300.0)?, rear(1_520.0)?, over(last)?.middle.z - 12.0);
        let mut path = vec![(front(1_152.0)?, 0.0), (front(1_300.0)?, 0.0)];
        path.extend(bend(front(1_300.0)?, ahead, over(first)?.middle));
        let begin = path.len();
        let count = 23;
        for i in 0..=count {
            path.push((over(first + (last - first) * f64::from(i) / f64::from(count))?.middle, 1.0));
        }
        let end = path.len() - 1;
        path.extend(bend(over(last)?.middle, behind, rear(1_300.0)?).map(|(place, share)| (place, 1.0 + share)));
        path.push((rear(1_300.0)?, 2.0));
        // The box turns its broad side to the skin everywhere, and goes softly from one part of its way to the next
        let turns = [square_to(pillar, front(1_400.0)?), over(2_400.0)?.out, square_to(whole, rear(1_400.0)?)];
        let halves = [FRONT, RAIL, END];
        let mut sections = Vec::new();
        for (i, &(middle, stage)) in path.iter().enumerate() {
            let way = (path[(i + 1).min(path.len() - 1)].0 - path[i.saturating_sub(1)].0).unit().unwrap_or(Vec3::X);
            let (from, share) = if stage < 1.0 { (0, stage) } else { (1, stage - 1.0) };
            let out = turns[from] + (turns[from + 1] - turns[from]) * share;
            let out = (out - way * out.dot(way)).unit().unwrap_or(Vec3::Y);
            let (a, b) = (halves[from], halves[from + 1]);
            let half = (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share);
            sections.push(Section { middle, out, across: way.cross(out), half, strips: 1 });
        }
        sections.insert(0, Section::level(at(585.0, 834.0, HINGES), (29.0, 42.0)));
        let turned = Section { strips: TURNING, ..sections[sections.len() - 1] };
        let level = Section::level(at(3_846.0, 777.0, 1_140.0), (34.0, 35.0));
        let level = Section { across: Vec3::X, strips: TURNING, ..level };
        let mut knee: Vec<Section> = (0..8).map(|i| turned.between(&level, f64::from(i) / 8.0)).collect();
        knee.extend([level, Section { middle: at(3_846.0, 777.0, TAIL_FOOT.1), ..level }]);
        Ok(Self { sections, knee, roof: (begin + 1, end + 1) })
    }
}

/// A round corner of a path, as places with their share of the turn.
fn bend(from: Vec3, corner: Vec3, to: Vec3) -> impl Iterator<Item = (Vec3, f64)> {
    let (a, b) = ((from - corner).unit().unwrap_or(Vec3::X), (to - corner).unit().unwrap_or(Vec3::X));
    let (steps, reach) = (8, 62.0);
    (0..=steps).map(move |i| {
        let t = f64::from(i) / f64::from(steps);
        // A parabola between two places on both legs
        (corner + a * (reach * (1.0 - t) * (1.0 - t)) + b * (reach * t * t), t)
    })
}

/// The space of the right front pillar up to the roof, larger by `more`.
pub fn front_post(shapes: &mut Shapes, more: f64) -> Result<Body> {
    let side = Side::new()?;
    space(shapes, &side.sections[..=side.roof.0 + 1], more)
}

/// The space of the right rail along the roof, for the seals that lie on it.
pub fn rail_space(shapes: &mut Shapes) -> Result<Body> {
    let side = Side::new()?;
    space(shapes, &side.sections[side.roof.0 - 1..=side.roof.1 + 1], NEAR)
}

/// The space of the beam over the tailgate, for what ends at it.
pub fn header_space(shapes: &mut Shapes) -> Result<Body> {
    space(shapes, &header()?, NEAR)
}

/// The space of the beam over the windscreen, larger by `more`.
pub fn windscreen_header(shapes: &mut Shapes, more: f64) -> Result<Body> {
    space(shapes, &bow(1_170.0, (30.0, 14.0), 32.0, 694.0), more)
}

/// The space of both front pillars from the hinge pillars up to the windscreen, larger by `more`, for what lies there.
pub fn front_spaces(shapes: &mut Shapes, more: f64) -> Result<[Body; 2]> {
    both(shapes, &Side::new()?.sections[..3], more)
}

/// Pillars, rails, bows, and the frame of the tailgate.
pub fn build(car: &mut Car) -> Result<()> {
    let side = Side::new()?;
    car.both(|car| {
        car.shape(behind_glass("roof rail beam"), |shapes| hollow(shapes, &side.sections))?;
        car.shape(behind_glass("end pillar"), |shapes| hollow(shapes, &side.knee))?;
        feet(car)?;
        for (name, middle, half) in [("middle pillar", DOORS.1, 48.0), ("rear pillar", DOORS.2 + 8.0, 44.0)] {
            let post = post(middle, half)?;
            car.shape(behind_glass(name), |shapes| {
                let body = hollow(shapes, &post)?;
                let [rail, _] = side.spaces(shapes, middle)?;
                less(shapes, &body, &[rail])
            })?;
        }
        Ok(())
    })?;
    bows(car, &side)?;
    tail(car, &side)
}

/// The upper piece of a door pillar: it becomes wider again where it takes hold of the rail.
fn post(middle: f64, half: f64) -> Result<[Section; 4]> {
    let rail = over(middle)?.middle;
    let foot = Section::level(at(middle, (PILLAR.0 + PILLAR.1) / 2.0, JOINT), (half, 27.0));
    let head = Section::level(at(middle, rail.y - 10.0, rail.z - 10.0), (74.0, 22.0));
    let slim = |share: f64, wide: f64| {
        let between = foot.between(&head, share);
        Section { half: (wide, between.half.1), ..between }
    };
    Ok([foot, slim(0.18, 36.0), slim(0.82, 34.0), head])
}

/// How far to the side the inner face of the cover on the middle pillar lies at a height.
pub fn middle_cover(z: f64) -> Result<f64> {
    let [_, low, high, _] = post(DOORS.1, 48.0)?;
    let inner = |section: Section| section.spot((0.0, -section.half.1 - NEAR - COVER));
    let (low, high) = (inner(low), inner(high));
    Ok(low.y + (high.y - low.y) * ((z - low.z) / (high.z - low.z)))
}

/// The lower pieces of the pillars, on the sill, on the wheel house and on the end of the frame.
fn feet(car: &mut Car) -> Result<()> {
    let depth = (PILLAR.1 - PILLAR.0) / 2.0;
    let level = |x: f64, z: f64, half: f64| Section::level(at(x, PILLAR.0 + depth, z), (half, depth));
    car.shape(part("hinge pillar"), |shapes| {
        let place = |z: f64| Section::level(at(585.0, 834.0, z), (29.0, 42.0));
        hollow(shapes, &[place(SILL.1), place(HINGES)])
    })?;
    car.shape(behind_glass("middle pillar foot"), |shapes| {
        let places = [(SILL.1, 92.0), (630.0, 66.0), (720.0, 50.0), (JOINT, 48.0)];
        hollow(shapes, &places.map(|(z, half)| level(DOORS.1, z, half)))
    })?;
    // The rear one stands on the wheel house
    car.shape(behind_glass("rear pillar foot"), |shapes| {
        let body = hollow(shapes, &[level(DOORS.2 + 8.0, 690.0, 44.0), level(DOORS.2 + 8.0, JOINT, 44.0)])?;
        let house = bar(shapes, at(REAR, 700.0, WHEEL), at(REAR, 900.0, WHEEL), HOUSE.0 + HOUSE_SHEET + NEAR)?;
        less(shapes, &body, &[house])
    })
}

/// One bow across the car: its middle along the car, half of its width and height, how far its middle lies below the
/// skin of the roof, and how far it reaches to the sides.
fn bow(x: f64, half: Flat, below: f64, reach: f64) -> Vec<Section> {
    let steps = 9;
    let place = |y: f64| at(x, y, roof(x, y) - below - 8.0 * (y / 690.0).powi(4));
    (-steps..=steps)
        .map(|i| {
            let y = reach * f64::from(i) / f64::from(steps);
            let out = (place(y + 1.0) - place(y - 1.0)).unit().unwrap_or(Vec3::Y);
            let up = Vec3::X.cross(out);
            Section { middle: place(y), out: up, across: Vec3::X, half, strips: 1 }
        })
        .collect()
}

/// The bows sit on the inner faces of both rails.
fn bows(car: &mut Car, side: &Side) -> Result<()> {
    let glass = |x: f64| (1_262.0..3_400.0).contains(&x);
    for (name, x, half, below, reach) in [
        ("windscreen header", 1_170.0, (30.0, 14.0), 32.0, 681.0),
        ("roof bow", 1_301.0, (23.0, 10.5), 23.5, 694.0),
        ("roof bow", 1_783.0, (23.0, 10.5), 23.5, 694.0),
        ("roof bow", 2_283.0, (23.0, 10.5), 23.5, 694.0),
        ("roof bow", 3_201.0, (23.0, 10.5), 23.5, 694.0),
        ("roof bow", 3_520.0, (23.0, 10.5), 23.5, 694.0),
    ] {
        car.shape(behind_glass(name), |shapes| {
            let body = hollow(shapes, &bow(x, half, below, reach))?;
            let rails = side.spaces(shapes, x)?;
            let body = less(shapes, &body, &rails)?;
            without_crumbs(shapes, &body)
        })?;
        // Beads of glue carry the panes, and at the sides the panel of the roof
        let top = below - half.1;
        for (from, to) in [(-520.0, 520.0), (584.0, 640.0), (-640.0, -584.0)] {
            let under = if from < 0.0 && to > 0.0 { if glass(x) { 6.2 } else { 2.2 } } else { 2.2 };
            car.shape(tag("roof bead", Look::Rubber, Stage::Glass, 0), |shapes| {
                let steps = 12;
                let places: Vec<_> = (0..=steps)
                    .map(|i| from + (to - from) * f64::from(i) / f64::from(steps))
                    .map(|y: f64| {
                        // Above it follows the pane, below the bow, which is level along the car
                        let upper = |x: f64| meet(cap, &ray(at(x, y, 1_500.0), Vec3::Z), -under);
                        let level = roof(x, y) - top - 8.0 * (y / 690.0).powi(4) + 0.35;
                        let lower = |x: f64| at(x, y, level);
                        Ok([vec![upper(x + 6.0)?, upper(x - 6.0)?], vec![lower(x + 6.0), lower(x - 6.0)]])
                    })
                    .collect::<Result<_>>()?;
                along(shapes, &places, false)
            })?;
        }
    }
    Ok(())
}

/// The same section on the other side of the car.
fn mirror(section: Section) -> Section {
    let other = |p: Vec3| at(p.x, -p.y, p.z);
    Section { middle: other(section.middle), out: other(section.out), across: -other(section.across), ..section }
}

/// A ray to the rear from a place across the car, from far enough inside for the deepest part.
pub fn behind(y: f64, z: f64) -> Ray {
    ray(at(3_600.0, y, z), Vec3::X)
}

/// The frame of the tailgate is a sheet so far inside of the skin; the seal of the tailgate lies on it.
pub const FLANGE: (f64, f64) = (-52.3, -55.3);
/// The heights between which it is open.
pub fn opening() -> (f64, f64) {
    (SHELF.1 + GAP + 6.0, eaves(3_890.0) - GAP - 18.0)
}

/// The beam over the tailgate. At its sides it lies further ahead, before the seal of the tailgate.
fn header() -> Result<Vec<Section>> {
    let (x, half) = (3_797.0, (28.0, 22.0));
    let mut sections = bow(x, half, 66.0, 668.0);
    for section in &mut sections {
        let seal = meet(whole, &behind(section.middle.y, opening().1), FLANGE.0 - NEAR)?.x;
        section.middle.x = x.min(seal + CORNER / 2.0 - half.0);
    }
    Ok(sections)
}

/// All that lies outside of the frame of the tailgate, for what has to end before it.
pub fn beyond_tail(shapes: &mut Shapes, more: f64) -> Result<Body> {
    let rays = |u: f64, v: f64| behind(1_640.0 * (u - 0.5), 740.0 + 460.0 * v);
    panel(shapes, whole, (90.0, FLANGE.1 - more), &[], &rays)
}

/// The end of the body: the beam over the tailgate, and the frame around its opening from pillar to pillar.
fn tail(car: &mut Car, side: &Side) -> Result<()> {
    let beam = header()?;
    // The spaces of both pieces of a pillar reach into each other
    let mut lower = vec![Section { strips: TURNING, ..side.sections[side.sections.len() - 2] }];
    lower.extend(&side.knee);
    let pillars = |shapes: &mut Shapes| -> Result<Vec<Body>> {
        let upper = both(shapes, &side.sections[side.roof.1..], NEAR)?;
        Ok(upper.into_iter().chain(both(shapes, &lower, NEAR)?).collect())
    };
    car.shape(behind_glass("tailgate header"), |shapes| {
        let body = hollow(shapes, &beam)?;
        let ends = pillars(shapes)?;
        less(shapes, &body, &ends)
    })?;
    let (low, high) = opening();
    let half = |z: f64, more: f64| tail_seam(z) - 10.0 + more;
    let closed = |right: &[(f64, f64, f64)]| {
        let left = right.iter().rev().map(|(y, z, r)| (-y, *z, *r));
        Drawing::Corners(left.chain(right.iter().copied()).collect())
    };
    // Beside the sill it ends before the feet of the pillars, above it goes on to the pillars
    let outer = closed(&[
        (TAIL_SIDE - NEAR, low - 50.0, 0.0),
        (TAIL_SIDE - NEAR, TAIL_FOOT.1 + NEAR, 0.0),
        (half(1_140.0, 80.0), TAIL_FOOT.1 + NEAR, 0.0),
        (half(1_140.0, 80.0), 1_140.0, 0.0),
        (half(high + 22.0, 34.0), high + 22.0, 30.0),
    ]);
    let (from, to) = (low + 15.0, high - 15.0);
    let inner =
        closed(&[(half(from, -15.0), from, 28.0), (half(1_140.0, -15.0), 1_140.0, 0.0), (half(to, -15.0), to, 28.0)]);
    car.shape(behind_glass("tailgate opening"), |shapes| {
        let rays = |u: f64, v: f64| {
            let z = low - 60.0 + (high - low + 88.0) * v;
            let (y, up) = (half(z, 86.0 - 42.0 * v) * (2.0 * u - 1.0), 70.0 * v * v);
            // From inside of the roof's edge to the sides and up
            ray(at(3_500.0, 0.84 * y, z - up), at(330.0, 0.16 * y, up))
        };
        let sheet = cut_of(shapes, whole, FLANGE, &rays, Axis::X, &[outer, inner], (3_500.0, 4_200.0))?;
        let mut knives = pillars(shapes)?;
        knives.push(space(shapes, &beam, NEAR)?);
        less(shapes, &sheet, &knives)
    })?;
    // Under it lies the sill, open below; it ends at the sheet of the frame
    car.shape(behind_glass("tailgate sill"), |shapes| {
        let (low, high) = TAIL_SILL;
        let ring = |less: f64| {
            let side = TAIL_SIDE - less;
            let from = RAIL_ENDS.1 + SHEET + less;
            Drawing::sharp(&[(from, -side), (4_060.0, -side), (4_060.0, side), (from, side)])
        };
        let bodies = [
            (push(shapes, Axis::Z, &[ring(0.0)], low, high)?, NEAR),
            (push(shapes, Axis::Z, &[ring(SHEET)], low - 9.0, high - SHEET)?, NEAR + SHEET),
        ];
        let mut cut = Vec::new();
        for (body, more) in &bodies {
            let beyond = beyond_tail(shapes, *more)?;
            cut.push(less(shapes, body, &[beyond])?);
        }
        less(shapes, &cut[0], &cut[1..])
    })?;
    car.both(|car| {
        car.shape(behind_glass("opening bracket"), |shapes| {
            let plate = Drawing::rectangle((3_880.0, TAIL_FOOT.1), (3_960.0, 1_136.0), 0.0);
            let plate = push(shapes, Axis::Y, &[plate], TAIL_SIDE, TAIL_SIDE + SHEET)?;
            let beyond = beyond_tail(shapes, NEAR)?;
            less(shapes, &plate, &[beyond])
        })
    })
}

/// The dark covers inside over the pillars and along the roof.
pub fn covers(car: &mut Car) -> Result<()> {
    let side = Side::new()?;
    let (begin, end) = side.roof;
    car.both(|car| {
        let flank = |section: &Section| section.half.1 - CORNER - 4.0;
        // The frame of the tailgate is joined to the end pillar behind the edge of its cover
        let mut behind_roof: Vec<Section> = side.sections[end..side.sections.len() - 1].to_vec();
        behind_roof.iter_mut().for_each(|section| section.strips = TURNING);
        behind_roof.extend(&side.knee[..8]);
        for (name, sections, edge) in [
            ("front pillar cover", &side.sections[2..=begin], None),
            ("end pillar cover", &behind_roof[..], Some(-27.0)),
        ] {
            let sides = |section: &Section| (edge.unwrap_or(flank(section)), flank(section));
            // In its bends it stands off a little more, and it ends just before the cover of the roof
            let count = sections.len();
            let mut sections = sections.to_vec();
            if edge.is_none() {
                sections[count - 1] = sections[count - 1].between(&sections[count - 2], 0.06);
            } else {
                sections[0] = sections[0].between(&sections[1], 0.06);
            }
            let off = |i: usize| if i < 2 || i + 2 > count { NEAR } else { 2.4 };
            let places: Vec<_> =
                sections.iter().enumerate().map(|(i, section)| section.cover(sides(section), off(i))).collect();
            car.shape(cover(name), |shapes| {
                let body = along(shapes, &places, false)?;
                let bows = if edge.is_none() {
                    vec![bow(1_170.0, (30.0, 14.0), 32.0, 694.0), bow(1_301.0, (23.0, 10.5), 23.5, 694.0)]
                } else {
                    vec![header()?]
                };
                let mut knives = Vec::new();
                for bow in &bows {
                    knives.push(space(shapes, bow, NEAR)?);
                }
                if edge.is_some() {
                    let rays = |u: f64, v: f64| behind(540.0 + 108.0 * u, 1_540.0 + 132.0 * v);
                    knives.push(panel(shapes, whole, (90.0, FLANGE.1 - NEAR), &[], &rays)?);
                }
                let body = less(shapes, &body, &knives)?;
                without_crumbs(shapes, &body)
            })?;
        }
        // Along the roof the cover goes on to the headliner
        let posts = [(DOORS.1, 48.0), (DOORS.2 + 8.0, 44.0)];
        car.shape(cover("roof cover"), |shapes| {
            let places = side.sections[begin..=end]
                .iter()
                .map(|section| {
                    let liner = |level: f64| meet(cabin, &ray(at(section.middle.x, 580.2, 1_500.0), Vec3::Z), level);
                    let faces: [Result<Vec<Vec3>>; 2] = [(NEAR, -52.4), (NEAR + COVER, -55.6)].map(|(more, level)| {
                        let (w, d) = (section.half.0 + more, section.half.1 + more);
                        Ok(vec![section.spot((-w, 0.0)), section.spot((-w, -d)), liner(level)?])
                    });
                    let [one, two] = faces;
                    Ok([one?, two?])
                })
                .collect::<Result<Vec<_>>>()?;
            let body = along(shapes, &places, false)?;
            let knives = posts.map(|(middle, half)| space(shapes, &post(middle, half)?, NEAR));
            let [one, two] = knives;
            less(shapes, &body, &[one?, two?])
        })?;
        // Those of the door pillars go down behind the front seats, and to the shelf beside the bench
        for (name, (middle, half), feet) in [
            ("middle pillar cover", posts[0], [(655.0, 61.6), (720.0, 50.0)]),
            ("rear pillar cover", posts[1], [(SIDE_SHELF.1 + 0.3, 44.0), (1_100.0, 44.0)]),
        ] {
            let [foot, low, high, head] = post(middle, half)?;
            let [lowest, lower] =
                feet.map(|(z, half)| Section::level(at(middle, foot.middle.y, z), (half, foot.half.1)));
            let top = high.between(&head, 0.62);
            let places = [lowest, lower, foot, low, high, top]
                .map(|section| section.cover((flank(&section), flank(&section)), NEAR));
            car.shape(cover(name), |shapes| along(shapes, &places, false))?;
        }
        // Below the shelf the rear one goes on to the wheel house
        car.shape(cover("rear pillar cover"), |shapes| {
            let middle = at(posts[1].0, (PILLAR.0 + PILLAR.1) / 2.0, 0.0);
            let places = [690.0, SIDE_SHELF.0 - 0.3].map(|z| {
                let section = Section::level(middle + Vec3::Z * z, (posts[1].1, (PILLAR.1 - PILLAR.0) / 2.0));
                section.cover((flank(&section), flank(&section)), NEAR)
            });
            let body = along(shapes, &places, false)?;
            let around = HOUSE.0 + HOUSE_SHEET + NEAR;
            let house = bar(shapes, at(REAR, 700.0, WHEEL), at(REAR, 900.0, WHEEL), around)?;
            less(shapes, &body, &[house])
        })?;
        lower_cover(car)
    })
}

/// A box over the wide foot of the middle pillar and the reel of the belt. The belt comes out of it at the top.
fn lower_cover(car: &mut Car) -> Result<()> {
    let top = 654.6;
    let wall = |less: f64| {
        let (inner, outer, low) = (711.0 + less, 822.0 + 20.0 * less, 579.0 - 20.0 * less);
        Drawing::Corners(vec![
            (outer, low, 0.0),
            (outer, top - less, 0.0),
            (inner, top - less, 7.0 - less),
            (inner, low, 0.0),
        ])
    };
    car.shape(cover("middle pillar lower cover"), |shapes| {
        let block = push(shapes, Axis::X, &[wall(0.0)], DOORS.1 - 95.0, DOORS.1 + 95.0)?;
        let hollow = push(shapes, Axis::X, &[wall(COVER)], DOORS.1 - 95.0 + COVER, DOORS.1 + 95.0 - COVER)?;
        let foot = cube(shapes, (DOORS.1 - 63.0, 768.0, 640.0), (DOORS.1 + 63.0, 830.0, 660.0))?;
        let belt = cube(shapes, (DOORS.1 - 27.0, 755.0, 640.0), (DOORS.1 + 27.0, 775.0, 660.0))?;
        less(shapes, &block, &[hollow, foot, belt])
    })
}
