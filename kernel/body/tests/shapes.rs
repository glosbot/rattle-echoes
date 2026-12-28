// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The table of surfaces: one entry for each surface, in whatever order and words they come.

use body::Shapes;
use geom::{Frame, Surface};
use num::Vec3;
use std::collections::BTreeMap;
use std::time::Instant;

struct Random(u64);

impl Random {
    fn between(&mut self, low: f64, high: f64) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        low + (high - low) * ((self.0 >> 11) as f64 / (1u64 << 53) as f64)
    }

    fn vector(&mut self, size: f64) -> Vec3 {
        Vec3::new(self.between(-size, size), self.between(-size, size), self.between(-size, size))
    }

    fn shuffle<T>(&mut self, values: &mut [T]) {
        for i in (1..values.len()).rev() {
            values.swap(i, self.between(0.0, i as f64 + 1.0) as usize);
        }
    }
}

/// Planes, cylinders, cones, spheres and tori on a grid of 0.01 mm, each written in several ways that differ by up to
/// a ten-millionth of a millimetre.
fn copies(random: &mut Random, count: usize) -> Vec<(usize, Surface)> {
    let mut result = Vec::new();
    let axes = [Vec3::X, Vec3::Y, Vec3::Z, Vec3::new(0.6, 0.8, 0.0)];
    for name in 0..count {
        let (axis, at) = (name / 5 % 4, 0.01 * (name / 20) as f64);
        let z = axes[axis];
        // Along the axis and at a right angle to it, so that no plane and no cylinder comes twice.
        let beside = z.cross(if axis == 2 { Vec3::X } else { Vec3::Z });
        let place = (z + beside) * at + Vec3::new(3.0, 4.0, 5.0);
        for _ in 0..4 {
            let side = if random.between(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 };
            let origin = place + random.vector(5e-8);
            let frame = Frame::new(origin, z * side, random.vector(1.0)).unwrap();
            let surface = match name % 5 {
                0 => {
                    let origin = origin + frame.x * random.between(-90.0, 90.0) + frame.y * random.between(-90.0, 90.0);
                    Surface::Plane { frame: Frame { origin, ..frame } }
                }
                1 => Surface::Cylinder {
                    frame: Frame { origin: origin + z * random.between(-90.0, 90.0), ..frame },
                    radius: 3.0,
                },
                2 => Surface::Cone { frame, radius: 3.0, half_angle: 0.5 * side },
                // A sphere has no axis, so its radius tells the four apart.
                3 => Surface::Sphere { frame, radius: 3.0 + axis as f64 },
                _ => Surface::Torus { frame, major: 8.0, minor: 3.0 },
            };
            result.push((name, surface));
        }
    }
    result
}

#[test]
fn the_order_decides_nothing_but_the_numbers() {
    let mut random = Random(1);
    let mut all = copies(&mut random, 500);
    for round in 0..5 {
        random.shuffle(&mut all);
        let mut shapes = Shapes::default();
        let mut numbers = BTreeMap::new();
        for (name, surface) in &all {
            let number = shapes.number(surface.clone());
            assert_eq!(*numbers.entry(*name).or_insert(number), number, "{surface:?}");
        }
        assert_eq!((numbers.len(), shapes.surfaces.len()), (500, 500), "round {round}");
        // Everybody who asks again gets the same answer, and the table does not grow.
        for (name, surface) in &all {
            assert_eq!(shapes.number(surface.clone()), numbers[name]);
        }
        assert_eq!(shapes.surfaces.len(), 500);
    }
}

#[test]
fn the_nearest_entry_counts() {
    let plane = |height: f64| Surface::Plane { frame: Frame { origin: Vec3::Z * height, ..Frame::WORLD } };
    let numbers = |heights: &[f64]| {
        let mut shapes = Shapes::default();
        heights.iter().map(|height| shapes.number(plane(*height))).collect::<Vec<u32>>()
    };
    assert_eq!(numbers(&[0.0, 1.5e-6, 0.9e-6, 0.6e-6]), [0, 1, 1, 0]);
    assert_eq!(numbers(&[1.5e-6, 0.0, 0.6e-6, 0.9e-6]), [0, 1, 1, 0]);
    // The chain of the rule: whether the middle comes first decides whether its neighbours are one.
    assert_eq!(numbers(&[0.0, 0.8e-6, 1.6e-6]), [0, 0, 1]);
    assert_eq!(numbers(&[0.8e-6, 0.0, 1.6e-6]), [0, 0, 0]);
}

#[test]
fn walls_over_lines_in_one_line_are_one_surface() {
    // As `feature::extrude` makes them: the origin where the line begins, the normal beside its direction.
    let wall = |from: Vec3, to: Vec3| {
        let along = (to - from).unit().unwrap();
        Surface::Plane { frame: Frame::new(from, along.cross(Vec3::Z), along).unwrap() }
    };
    let mut random = Random(2);
    for _ in 0..500 {
        let (from, way) = (random.vector(300.0), random.vector(1.0));
        let (from, way) = (Vec3::new(from.x, from.y, 0.0), Vec3::new(way.x, way.y, 0.0));
        // Pieces of 0.05 mm and more, with the rounding of their corners.
        let mut places = [0.0, 0.05, 1.0, 30.0, 31.5, 400.0].map(|t| from + way * t);
        random.shuffle(&mut places);
        let mut shapes = Shapes::default();
        for pair in places.windows(2) {
            assert_eq!(shapes.number(wall(pair[0], pair[1])), 0, "{places:?}");
        }
    }
}

#[test]
fn thousands_of_surfaces_do_not_take_long() {
    let mut random = Random(3);
    let mut all = copies(&mut random, 2500);
    random.shuffle(&mut all);
    let start = Instant::now();
    let mut shapes = Shapes::default();
    for (_, surface) in all {
        shapes.number(surface);
    }
    assert_eq!(shapes.surfaces.len(), 2500);
    println!("10,000 questions, 2,500 surfaces: {:?}", start.elapsed());
}
