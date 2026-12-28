// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::outlines::*;
use crate::sound::sound;
use body::{Body, Shapes};
use feature::{Axis, End, Extrude, Knife, cone, cuboid, extrude, sphere, split, torus};
use geom::{Frame, Segment};
use num::{Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};

fn volumes(shapes: &Shapes, parts: &[Body]) -> Vec<f64> {
    parts.iter().map(|part| body::measure(shapes, part).unwrap().volume).collect()
}

fn middle(shapes: &Shapes, part: &Body) -> Vec3 {
    body::measure(shapes, part).unwrap().centre
}

#[test]
fn a_plane_splits_a_box() {
    let mut random = Random(41);
    for _ in 0..30 {
        let (place, mut shapes) = (random.frame(), Shapes::default());
        let block = cuboid(&mut shapes, &place, Vec3::new(10.0, 20.0, 30.0)).unwrap();
        // Any plane through the box: the parts add up, the cut is a face, and they lie on their sides of it.
        let mut knife = random.frame();
        knife.origin = place.point(Vec3::new(random.between(-4.0, 4.0), random.between(-9.0, 9.0), 3.0));
        let parts = split(&mut shapes, &block, Knife::Plane(&knife)).unwrap();
        assert_eq!(parts.len(), 2);
        near(volumes(&shapes, &parts).iter().sum::<f64>(), 6000.0, 1e-7);
        for (part, side) in parts.iter().zip([-1.0, 1.0]) {
            assert_eq!(part.mesh.check(), Ok(()));
            for p in &part.mesh.points {
                assert!(knife.local(*p).z * side > -1e-9, "{p:?}");
            }
            let on_the_cut = |s: &u32| *s as usize == 6;
            assert!(part.mesh.surfaces.iter().any(on_the_cut));
        }
        // Only the plane is new in the table.
        assert_eq!(shapes.surfaces.len(), 7);
        // Across the middle, exactly.
        let halves = split(&mut shapes, &block, Knife::Plane(&place)).unwrap();
        for (half, side) in halves.iter().zip([-1.0, 1.0]) {
            let measure = sound(&shapes, half);
            near(measure.volume, 3000.0, 1e-9);
            assert!((measure.centre - place.point(Vec3::Z * 7.5 * side)).length() < 1e-9);
            assert_eq!((half.mesh.points.len(), body::topology(&shapes, half).unwrap().faces.len()), (8, 6));
        }
    }
}

#[test]
fn parts_come_from_back_to_front() {
    let mut shapes = Shapes::default();
    // A comb with three teeth that point up, split below their roots and through them.
    let comb = polygon(&[
        v(0.0, 0.0),
        v(50.0, 0.0),
        v(50.0, 20.0),
        v(40.0, 20.0),
        v(40.0, 5.0),
        v(35.0, 5.0),
        v(35.0, 20.0),
        v(20.0, 20.0),
        v(20.0, 5.0),
        v(15.0, 5.0),
        v(15.0, 20.0),
        v(0.0, 20.0),
    ]);
    let body = push(&mut shapes, Frame::WORLD, &[comb], 0.0, 3.0).unwrap();
    let up = |y: f64, side: f64| Frame { origin: Vec3::Y * y, x: Vec3::X, y: Vec3::Z * -side, z: Vec3::Y * side };
    let parts = split(&mut shapes, &body, Knife::Plane(&up(10.0, 1.0))).unwrap();
    let expected = [3.0 * (250.0 + 40.0 * 5.0), 450.0, 450.0, 300.0];
    for (volume, expected) in volumes(&shapes, &parts).into_iter().zip(expected) {
        near(volume, expected, 1e-9);
    }
    assert_eq!(parts.len(), 4);
    // The knife turned around: the teeth come first.
    let parts = split(&mut shapes, &body, Knife::Plane(&up(10.0, -1.0))).unwrap();
    near(middle(&shapes, &parts[3]).y, (250.0 * 2.5 + 200.0 * 7.5) / 450.0, 1e-9);
    // In the plane of a face, on the edge of the body, and beside it: nothing to split.
    for y in [0.0, 20.0, 20.0 + 1e-9, 21.0, -300.0] {
        assert_eq!(split(&mut shapes, &body, Knife::Plane(&up(y, 1.0))).unwrap(), [body.clone()]);
    }
    // In the plane of the roots of the teeth.
    let parts = split(&mut shapes, &body, Knife::Plane(&up(5.0, 1.0))).unwrap();
    assert_eq!(parts.len(), 4);
    near(volumes(&shapes, &parts)[0], 750.0, 1e-9);
}

#[test]
fn round_bodies_split() {
    let mut random = Random(42);
    let place = random.frame();
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, place.origin, 6.0).unwrap();
    let mut knife = random.frame();
    knife.origin = place.origin + knife.z * 2.0;
    let parts = split(&mut shapes, &ball, Knife::Plane(&knife)).unwrap();
    let cap = PI * 16.0 * (6.0 - 4.0 / 3.0);
    let exact = [4.0 / 3.0 * PI * 216.0 - cap, cap];
    assert_eq!(parts.len(), 2);
    for (volume, exact) in volumes(&shapes, &parts).into_iter().zip(exact) {
        near(volume, exact, 2e-4 * exact);
    }
    // Along the axis, through the seam or not; then across.
    let end = |h: f64| End { centre: place.point(Vec3::Z * h), radius: 5.0 };
    let bar = cone(&mut shapes, end(0.0), end(12.0)).unwrap();
    for angle in [0.0, 0.3, PI / 2.0, 2.0, PI] {
        let z = place.x * f64::cos(angle) + place.y * f64::sin(angle);
        let along = Frame { origin: place.origin, x: place.z, y: z.cross(place.z), z };
        let parts = split(&mut shapes, &bar, Knife::Plane(&along)).unwrap();
        assert_eq!(parts.len(), 2);
        for (part, volume) in parts.iter().zip(volumes(&shapes, &parts)) {
            near(volume, 150.0 * PI, 1e-3);
            assert_eq!(body::topology(&shapes, part).unwrap().faces.len(), 4);
        }
    }
    let across = Frame { origin: place.point(Vec3::Z * 4.0), ..place };
    let parts = split(&mut shapes, &bar, Knife::Plane(&across)).unwrap();
    near(volumes(&shapes, &parts)[0], 100.0 * PI, 1e-4);
    near(volumes(&shapes, &parts)[1], 200.0 * PI, 1e-4);
    // A ring falls into two halves on one side, or into two separate ones.
    let axis = Axis { origin: place.origin, direction: place.z };
    let ring = torus(&mut shapes, &axis, 20.0, 4.0).unwrap();
    let through = Frame { origin: place.origin, x: place.y, y: place.z, z: place.x };
    let parts = split(&mut shapes, &ring, Knife::Plane(&through)).unwrap();
    assert_eq!(parts.len(), 2);
    let aside = Frame { origin: place.point(Vec3::X * 18.0), ..through };
    let parts = split(&mut shapes, &ring, Knife::Plane(&aside)).unwrap();
    assert_eq!(parts.len(), 2);
    let inner = Frame { origin: place.point(Vec3::X * -3.0), ..through };
    let parts = split(&mut shapes, &ring, Knife::Plane(&inner)).unwrap();
    near(volumes(&shapes, &parts).iter().sum::<f64>(), 2.0 * PI * PI * 20.0 * 16.0, 0.1);
}

#[test]
fn a_solid_splits_with_its_skin() {
    let mut shapes = Shapes::default();
    let block = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(20.0, 20.0, 4.0)).unwrap();
    let end = |x: f64, z: f64| End { centre: Vec3::new(x, 0.0, z), radius: 3.0 };
    let pin = cone(&mut shapes, end(0.0, -9.0), end(0.0, 9.0)).unwrap();
    let parts = split(&mut shapes, &block, Knife::Body { body: &pin, extend: false }).unwrap();
    let found = volumes(&shapes, &parts);
    assert_eq!(found.len(), 2);
    near(found[0], 36.0 * PI, 1e-4);
    near(found[1], 1600.0 - 36.0 * PI, 1e-4);
    // One that ends inside leaves a core and a hollow; one that is away, or around everything, splits nothing.
    let core = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(2.0, 2.0, 2.0)).unwrap();
    let parts = split(&mut shapes, &block, Knife::Body { body: &core, extend: false }).unwrap();
    assert_eq!(volumes(&shapes, &parts).iter().map(|v| v.round()).collect::<Vec<_>>(), [8.0, 1592.0]);
    let away = cone(&mut shapes, end(50.0, -9.0), end(50.0, 9.0)).unwrap();
    let around = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(99.0, 99.0, 99.0)).unwrap();
    for knife in [&away, &around, &block] {
        let parts = split(&mut shapes, &block, Knife::Body { body: knife, extend: false }).unwrap();
        assert_eq!(parts, [block.clone()]);
    }
}

/// A surface body along these curves, upright from one height to another. Its front is to the right of the way.
fn upright(shapes: &mut Shapes, way: Vec<Segment>, [start, end]: [f64; 2]) -> Body {
    let borders = [border(way)];
    extrude(shapes, &Extrude { place: Frame::WORLD, borders: &borders, start, end, taper: [0.0; 2], solid: false })
        .unwrap()
}

fn wall(shapes: &mut Shapes, way: &[(f64, f64)], heights: [f64; 2]) -> Body {
    let lines = way.windows(2).map(|ends| line(v(ends[0].0, ends[0].1), v(ends[1].0, ends[1].1)));
    upright(shapes, lines.collect(), heights)
}

/// A plate from (-10, -10) to (10, 10) with a seam: in from the left, up, and out to the right.
#[test]
fn a_seam_splits_a_plate() {
    let mut shapes = Shapes::default();
    let plate = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(20.0, 20.0, 4.0)).unwrap();
    // As high as the plate, and it may end in the plate's sides too.
    for (from, to, heights) in [(-12.0, 13.0, [-2.0, 2.0]), (-10.0, 10.0, [-2.0, 2.0]), (-12.0, 10.0, [-3.0, 7.0])] {
        let way = [(from, -4.0), (1.0, -4.0), (3.0, 5.0), (to, 5.0)];
        for extend in [true, false] {
            let seam = wall(&mut shapes, &way, heights);
            let parts = split(&mut shapes, &plate, Knife::Body { body: &seam, extend }).unwrap();
            // Left of the way, behind the seam: 11 x 14, 7 x 5 and a strip between them that is 9.5 long on average.
            let found = volumes(&shapes, &parts);
            assert_eq!(found.len(), 2);
            near(found[0], 4.0 * (154.0 + 35.0 + 19.0), 1e-9);
            near(found[1], 4.0 * (400.0 - 208.0), 1e-9);
            for part in &parts {
                sound(&shapes, part);
                assert_eq!(body::topology(&shapes, part).unwrap().faces.len(), 8);
            }
        }
    }
}

/// A seam of lines and arcs that touch: up, in a half circle to the right and one to the left, and on.
#[test]
fn a_round_seam_splits_a_plate() {
    let mut shapes = Shapes::default();
    let plate = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(20.0, 20.0, 4.0)).unwrap();
    let way = vec![
        line(v(0.0, -10.0), v(0.0, -4.0)),
        arc(v(0.0, -2.0), 2.0, -FRAC_PI_2, FRAC_PI_2),
        arc(v(0.0, 3.0), 3.0, -FRAC_PI_2, -3.0 * FRAC_PI_2),
        line(v(0.0, 6.0), v(0.0, 10.0)),
    ];
    let seam = upright(&mut shapes, way, [-2.0, 2.0]);
    let parts = split(&mut shapes, &plate, Knife::Body { body: &seam, extend: true }).unwrap();
    let found = volumes(&shapes, &parts);
    assert_eq!(found.len(), 2);
    // Behind the seam, to its left, the one half disc is added and the other one is missing.
    let left = 4.0 * (200.0 + PI * (4.0 - 9.0) / 2.0);
    near(found[0], left, 1e-6 * left);
    near(found[1], 1600.0 - left, 1e-6 * left);
    for part in &parts {
        sound(&shapes, part);
        assert_eq!(body::topology(&shapes, part).unwrap().faces.len(), 9);
    }
}

/// The parts behind the seam come first, on each side the largest first.
#[test]
fn a_seam_leaves_several_parts() {
    let mut shapes = Shapes::default();
    let plate = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(20.0, 20.0, 4.0)).unwrap();
    // It leaves the plate in between: behind it lie two corners with the sides 3 and 3, and 1 and 2.
    let mut way = [(-12.0, 4.0), (-8.0, 12.0), (5.0, 12.0), (12.0, 5.0)];
    for expected in [[18.0, 4.0, 1578.0], [1578.0, 18.0, 4.0]] {
        let seam = wall(&mut shapes, &way, [-2.0, 2.0]);
        let parts = split(&mut shapes, &plate, Knife::Body { body: &seam, extend: true }).unwrap();
        let found = volumes(&shapes, &parts);
        assert_eq!(found.len(), 3);
        found.iter().zip(expected).for_each(|(got, wanted)| near(*got, wanted, 1e-9));
        way.reverse();
    }
}

#[test]
fn a_seam_that_ends_inside() {
    let mut shapes = Shapes::default();
    let plate = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(20.0, 20.0, 4.0)).unwrap();
    let short = wall(&mut shapes, &[(-12.0, 0.0), (3.0, 0.0)], [-2.0, 2.0]);
    let low = wall(&mut shapes, &[(-12.0, 0.0), (12.0, 0.0)], [-2.0, 1.0]);
    for knife in [&short, &low] {
        let error = split(&mut shapes, &plate, Knife::Body { body: knife, extend: false }).unwrap_err();
        assert_eq!(error.fault, Fault::Refused);
        // Made longer, both divide the plate in two halves
        let parts = split(&mut shapes, &plate, Knife::Body { body: knife, extend: true }).unwrap();
        let sizes: Vec<f64> = parts.iter().map(|part| body::measure(&shapes, part).unwrap().volume).collect();
        assert!(sizes.len() == 2 && sizes.iter().all(|size| (size - 800.0).abs() < 1e-9), "{sizes:?}");
    }
    // One that stays outside, or lies in the skin, changes nothing.
    for way in [[(-12.0, 11.0), (12.0, 11.0)], [(-10.0, 10.0), (10.0, 10.0)]] {
        let away = wall(&mut shapes, &way, [-2.0, 2.0]);
        assert_eq!(split(&mut shapes, &plate, Knife::Body { body: &away, extend: true }).unwrap(), [plate.clone()]);
    }
    // A surface body is split, too: 24 long, 2 high below the plane and 1 above it.
    let parts = split(&mut shapes, &low, Knife::Plane(&Frame::WORLD)).unwrap();
    let areas: Vec<f64> = parts.iter().map(|part| body::measure(&shapes, part).unwrap().area).collect();
    assert_eq!(areas.len(), 2);
    areas.iter().zip([48.0, 24.0]).for_each(|(got, wanted)| near(*got, wanted, 1e-9));
}
