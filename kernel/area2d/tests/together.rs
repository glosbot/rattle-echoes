// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Areas of a drawing put together: against the areas themselves and what `join` makes of their borders, and where curves
//! nearly meet, which `join` cannot see any more.

mod common;

use area2d::{Area, Border, enclosed, join, together};
use common::{Random, some_ellipse, some_spline};
use geom::{Curve, Frame, Segment};
use num::{Fault, Result, Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn line(a: Vec2, b: Vec2) -> Segment {
    let (origin, way) = (Vec3::new(a.x, a.y, 0.0), Vec3::new(b.x - a.x, b.y - a.y, 0.0));
    Segment { curve: Curve::Line { origin, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

fn arc(centre: Vec2, radius: f64, start: f64, end: f64) -> Segment {
    let frame = Frame { origin: Vec3::new(centre.x, centre.y, 0.0), ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start, end }
}

fn numbered(curves: impl IntoIterator<Item = Segment>) -> Border {
    (0..).zip(curves).collect()
}

/// Lines from x = 0 to `width` and from y = 0 to `height` at every whole number: the first `height + 1` lie along x.
fn grid(width: u32, height: u32) -> Border {
    let at = |x: u32, y: u32| Vec2::new(x as f64, y as f64);
    let along_x = (0..=height).map(|y| line(at(0, y), at(width, y)));
    numbered(along_x.chain((0..=width).map(|x| line(at(x, 0), at(x, height)))))
}

/// The number of the area with this centre.
fn at(areas: &[Area], x: f64, y: f64) -> usize {
    let is_there = |area: &Area| (area.centre - Vec2::new(x, y)).length() < 1e-9;
    areas.iter().position(is_there).unwrap()
}

fn numbers(border: &Border) -> Vec<u32> {
    border.iter().map(|(number, _)| *number).collect()
}

#[test]
fn squares_beside_each_other() -> Result<()> {
    let curves = grid(3, 3);
    let areas = enclosed(&curves)?;
    let [low, right, middle, high] = [(0.5, 0.5), (1.5, 0.5), (1.5, 1.5), (2.5, 2.5)].map(|(x, y)| at(&areas, x, y));
    // Three squares in the shape of an L, and one that touches them in a corner. The order is that of the numbers.
    let found = together(&curves, &[middle, high, low, right, middle])?;
    let [(first, corner), (second, single)] = &found[..] else { panic!("{} areas", found.len()) };
    assert_eq!((*first, *second), (middle, high));
    assert_eq!(corner.size, 3.0);
    // A side goes on past the lines that end on it: two sides of two squares are one piece.
    assert_eq!(numbers(&corner.borders[0]), [0, 6, 2, 5, 1, 4]);
    assert_eq!(*single, areas[high]);
    // Nothing, everything, and everything but the middle.
    assert_eq!(together(&curves, &[])?, []);
    let all: Vec<usize> = (0..areas.len()).collect();
    let whole = together(&curves, &all)?;
    assert_eq!((whole.len(), whole[0].0, whole[0].1.size), (1, 0, 9.0));
    assert_eq!(numbers(&whole[0].1.borders[0]), [0, 7, 3, 4]);
    let ring: Vec<usize> = all.into_iter().filter(|&number| number != middle).collect();
    let ring = together(&curves, &ring)?;
    assert_eq!((ring.len(), ring[0].1.borders.len(), ring[0].1.size), (1, 2, 8.0));
    // The list has nine.
    assert_eq!(together(&curves, &[low, 9]).unwrap_err().fault, Fault::Refused);
    Ok(())
}

#[test]
fn an_area_in_the_hole_of_another() -> Result<()> {
    let round = |x: f64, radius: f64| arc(Vec2::new(x, 0.0), radius, 0.0, TAU);
    let curves = numbered([round(0.0, 5.0), round(0.0, 3.0), round(0.0, 1.0), round(20.0, 2.0)]);
    let areas = enclosed(&curves)?;
    let place = |size: f64| areas.iter().position(|area| (area.size - size * PI).abs() < 1e-9).unwrap();
    let [disc, inner, outer, beside] = [1.0, 8.0, 16.0, 4.0].map(place);
    // Two rings are one, a disc in its hole and one beside it stay.
    let found = together(&curves, &[beside, outer, disc, inner])?;
    assert_eq!(found.iter().map(|(number, _)| *number).collect::<Vec<_>>(), [beside, outer]);
    assert_eq!((&found[0].1, found[1].1.borders.len()), (&areas[beside], 1));
    let found = together(&curves, &[outer, disc])?;
    assert_eq!(found, [(outer, areas[outer].clone()), (disc, areas[disc].clone())]);
    let [(_, ring)] = &together(&curves, &[outer, inner])?[..] else { panic!("not one ring") };
    assert_eq!(ring.borders, [vec![curves[0].clone()], vec![(2, curves[2].1.reversed())]]);
    Ok(())
}

/// Where curves lie on each other, the first one counts. Here it is the one that ends first.
#[test]
fn a_side_that_goes_on_behind_another_line() -> Result<()> {
    let p = Vec2::new;
    let square =
        |a: Vec2, b: Vec2| [line(a, p(b.x, a.y)), line(p(b.x, a.y), b), line(b, p(a.x, b.y)), line(p(a.x, b.y), a)];
    let small = square(p(1.0, 0.0), p(2.0, 1.0));
    let large = square(p(0.0, 0.0), p(3.0, 2.0));
    let curves = numbered(small.into_iter().chain(large));
    let areas = enclosed(&curves)?;
    assert_eq!(areas.len(), 2);
    assert_eq!(numbers(&areas[0].borders[0]), [0, 1, 2, 3]);
    let [(_, whole)] = &together(&curves, &[0, 1])?[..] else { panic!("not one area") };
    assert_eq!(whole.borders, [curves[4..].to_vec()]);
    assert_eq!(whole.size, 6.0);
    Ok(())
}

/// Half the width of a slot, in millimetres.
const HALF: f64 = 0.2;

/// Two lines and two half circles around a line, given in centimetres.
fn slot([a, b]: [[f64; 2]; 2]) -> [Segment; 4] {
    let [a, b] = [a, b].map(|[x, y]| Vec2::new(x * 10.0, y * 10.0));
    let along = (b - a).unit().unwrap();
    let left = Vec2::new(-along.y, along.x) * HALF;
    let angle = along.y.atan2(along.x).rem_euclid(TAU);
    let end = |centre: Vec2, start: f64| arc(centre, HALF, start, start + PI);
    [line(a + left, b + left), end(b, angle - FRAC_PI_2), line(b - left, a - left), end(a, angle + FRAC_PI_2)]
}

/// How many pieces the border around all areas of these slots has, whichever is drawn first. All are as they were drawn.
#[track_caller]
fn pieces(slots: &[[[f64; 2]; 2]], wanted: usize) {
    for first in 0..slots.len() {
        let order = slots.iter().cycle().skip(first).take(slots.len());
        let curves = numbered(order.flat_map(|&middle| slot(middle)));
        let all: Vec<usize> = (0..enclosed(&curves).unwrap().len()).collect();
        let whole = together(&curves, &all).unwrap();
        let [(0, Area { borders, .. })] = &whole[..] else { panic!("{} areas", whole.len()) };
        let [border] = &borders[..] else { panic!("{} borders", borders.len()) };
        let mut is_fine = true;
        for (number, piece) in border {
            let is_drawn = piece.curve == curves[*number as usize].1.curve;
            println!("curve {number:2}, {:.6} mm long{}", piece.length(), if is_drawn { "" } else { ", CHANGED" });
            is_fine &= is_drawn;
        }
        assert!(is_fine && border.len() == wanted, "slot {first} first: {} pieces", border.len());
    }
}

const STAR: [f64; 2] = [0.2342247619047621, 0.5448677248677248];

/// The second slot ends 0.000004 mm before the middle line of the first one.
#[test]
fn an_end_that_nearly_touches_the_far_wall() {
    let slots = [
        [[0.08034285714285722, -0.05621185185185203], [0.28850645502645506, -1.2546031746031745]],
        [[-0.3327633862433862, -0.9726190476190476], [0.2060846560846561, -0.7801058201058202]],
    ];
    // The far wall, the other wall in two, two walls of the second slot, three round ends.
    pieces(&slots, 8);
}

/// The second slot ends 0.0000015 mm behind it, so its round end crosses the far wall twice within 0.0016 mm.
#[test]
fn an_end_that_nearly_stays_within_the_far_wall() {
    let slots = [
        [STAR, [-0.45339026455026443, 1.646666666666667]],
        [[-0.12968656084656077, 1.7210582010582012], [-0.27270328042328024, 1.3571428571428572]],
    ];
    pieces(&slots, 8);
}

/// Two of three slots that begin in one point go on into each other but for half a degree. Between them their walls
/// cross 0.0000023 mm outside of the round ends.
#[test]
fn walls_that_cross_just_outside_of_the_round_ends() {
    let slots = [
        [STAR, [-0.45339026455026443, 1.646666666666667]],
        [STAR, [0.6162353439153441, -0.05420931216931215]],
        [STAR, [-0.36508148148148134, 0.3076190476190476]],
    ];
    // Two walls and an end of each.
    pieces(&slots, 9);
}

/// Some of the areas between random curves: as large together as one by one, and the same as `join` makes of their
/// borders.
fn check(seed: u64, rounds: usize, some: impl Fn(&mut Random, f64) -> Segment) {
    let mut random = Random::new(seed);
    let (mut areas, mut joined) = (0, 0);
    for round in 0..rounds {
        let size = 3.0 + (round % 5) as f64;
        let curves = numbered((0..4 + random.below(9)).map(|_| some(&mut random, size)));
        let all = enclosed(&curves).unwrap();
        let share = random.unit();
        let mut wanted: Vec<usize> = (0..all.len()).filter(|_| random.unit() < share).collect();
        for i in (1..wanted.len()).rev() {
            wanted.swap(i, random.below(i + 1));
        }
        let found = together(&curves, &wanted).unwrap();
        let place = |number: usize| wanted.iter().position(|&other| other == number).unwrap();
        assert!(found.windows(2).all(|pair| place(pair[0].0) < place(pair[1].0)), "round {round}");
        let borders: Vec<Border> = wanted.iter().flat_map(|&number| all[number].borders.clone()).collect();
        let mut sizes = [join(&borders).unwrap(), found.into_iter().map(|(_, area)| area).collect::<Vec<_>>()]
            .map(|areas| areas.into_iter().map(|area| area.size).collect::<Vec<_>>());
        sizes.iter_mut().for_each(|sizes| sizes.sort_by(f64::total_cmp));
        let near = |a: f64, b: f64| (a - b).abs() < 1e-5 * size;
        let [one, other] = &sizes;
        let is_same = one.len() == other.len() && one.iter().zip(other).all(|(&a, &b)| near(a, b));
        assert!(is_same, "round {round}: {other:?} instead of {one:?}");
        let sum: f64 = wanted.iter().map(|&number| all[number].size).sum();
        assert!(near(other.iter().sum(), sum), "round {round}: {other:?} instead of {sum}");
        areas += wanted.len();
        joined += other.len();
    }
    println!("{areas} areas, {joined} together");
}

fn way(random: &mut Random, point: impl Fn(&mut Random) -> Vec2) -> Segment {
    let a = point(random);
    let b = loop {
        let b = point(random);
        if b != a {
            break b;
        }
    };
    line(a, b)
}

/// Lines and circles on a grid, so that many lie on each other, touch and meet in one point.
#[test]
fn some_areas_on_a_grid() {
    check(5, 600, |random, size| {
        let on_grid =
            |random: &mut Random| Vec2::new(random.below(size as usize) as f64, random.below(size as usize) as f64);
        match random.below(3) {
            0 => arc(on_grid(random), 1.0 + random.below(3) as f64, 0.0, TAU),
            _ => way(random, on_grid),
        }
    });
}

#[test]
fn some_areas_between_any_curves() {
    check(6, 300, |random, size| match random.below(4) {
        0 => some_ellipse(random, size),
        1 => some_spline(random, size),
        2 => arc(random.point(size), size * (0.1 + 0.4 * random.unit()), 0.0, TAU),
        _ => way(random, |random| random.point(size)),
    });
}
