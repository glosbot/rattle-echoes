// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A plate with holes and round corners, alone and with other bodies.

use crate::outlines::*;
use body::{Shapes, measure};
use geom::{Frame, Surface};
use num::{Fault, Vec3};
use sketch::Border;
use std::f64::consts::PI;

/// 80 x 50 mm with corners of 6 mm, a round window, a square one, and four holes for screws.
fn borders() -> Vec<Border> {
    let mut borders = vec![rounded(v(0.0, 0.0), v(80.0, 50.0), 6.0)];
    borders.push(reversed(&circle(v(28.0, 25.0), 12.0)));
    borders.push(reversed(&rectangle(v(50.0, 15.0), v(68.0, 33.0))));
    for (x, y) in [(6.0, 6.0), (74.0, 6.0), (74.0, 44.0), (6.0, 44.0)] {
        borders.push(reversed(&circle(v(x, y), 1.7)));
    }
    borders
}

fn exact_area() -> f64 {
    80.0 * 50.0 - (4.0 - PI) * 36.0 - PI * 144.0 - 18.0 * 18.0 - 4.0 * PI * 1.7 * 1.7
}

#[test]
fn a_plate_has_the_volume_of_its_facets() {
    let borders = borders();
    let mut random = Random(1);
    for place in [Frame::WORLD, random.frame(), random.frame()] {
        let (exact, facets) = areas_in(&place, &borders);
        near(exact, exact_area(), 1e-9);
        let mut shapes = Shapes::default();
        let body = push(&mut shapes, place, &borders, 0.0, 5.0).unwrap();
        assert!(body.solid);
        assert_eq!(body.mesh.check(), Ok(()));
        let size = size(&body.mesh);
        near(size.volume, 5.0 * facets, 1e-8);
        // Facets may change the volume by 0.05 %.
        near(size.volume, 5.0 * exact, 0.0005 * 5.0 * exact);
        let edge = 2.0 * (68.0 + 38.0) + 12.0 * PI + 24.0 * PI + 4.0 * 18.0 + 4.0 * 3.4 * PI;
        near(size.area, 2.0 * exact + 5.0 * edge, 0.0005 * size.area);
        // Two ends, four sides, four round corners, two windows with 1 + 4 faces, four holes.
        let faces = body::topology(&shapes, &body).unwrap();
        assert_eq!((faces.faces.len(), shapes.surfaces.len()), (19, 19));
        for point in 0..body.mesh.points.len() {
            let local = place.local(body.mesh.points[point]);
            assert!(local.z.abs() < 1e-12 || (local.z - 5.0).abs() < 1e-12, "{local:?}");
        }
        // Every corner lies on the surface that its triangle names.
        for (t, surface) in body.mesh.triangles.iter().zip(&body.mesh.surfaces) {
            for corner in t {
                let foot = shapes.surfaces[*surface as usize].nearest(body.mesh.points[*corner as usize]);
                assert!(foot.distance.abs() < 1e-12, "{foot:?}");
            }
        }
        // Where a round corner goes over into a side, its border is stored.
        assert_eq!(shapes.borders.len(), 8);
        for border in &shapes.borders {
            for t in [border.curve.start, border.curve.end] {
                let p = border.curve.curve.point(t);
                assert!(body.mesh.points.iter().any(|q| (*q - p).length() < 1e-12));
                for surface in border.surfaces {
                    assert!(shapes.surfaces[surface as usize].nearest(p).distance.abs() < 1e-12);
                }
            }
        }
    }
}

#[test]
fn the_box_is_exact() {
    let body = push(&mut Shapes::default(), Frame::WORLD, &borders(), -1.5, 3.25).unwrap();
    let bounds = measure::bounds(&body.mesh, &Frame::WORLD).unwrap();
    assert_eq!((bounds.min, bounds.max), (Vec3::new(0.0, 0.0, -1.5), Vec3::new(80.0, 50.0, 3.25)));
}

#[test]
fn both_ends_may_come_in_any_order() {
    let borders = borders();
    let bodies = [(0.0, -4.0), (-4.0, 0.0)].map(|(start, end)| {
        let mut shapes = Shapes::default();
        (push(&mut shapes, Frame::WORLD, &borders, start, end).unwrap(), shapes.surfaces)
    });
    assert_eq!(bodies[0], bodies[1]);
    assert_eq!(measure::bounds(&bodies[0].0.mesh, &Frame::WORLD).unwrap().max.z, 0.0);
}

/// Symmetric, two-sided, and from a distance: that is given by the range alone or by moving the frame, and both ways
/// give one body.
#[test]
fn every_range_along_the_normal() {
    let mut random = Random(9);
    let borders = borders();
    for (start, end) in [(-2.0, 2.0), (-1.5, 4.0), (3.0, 8.0), (-8.0, -3.0), (0.0, 1.35)] {
        let (place, mut shapes) = (random.frame(), Shapes::default());
        let body = push(&mut shapes, place, &borders, start, end).unwrap();
        let bounds = measure::bounds(&body.mesh, &place).unwrap();
        near(bounds.min.z, start, 1e-12);
        near(bounds.max.z, end, 1e-12);
        let sizes = body::measure(&shapes, &body).unwrap();
        let volume = areas_in(&place, &borders).0 * (end - start);
        near(sizes.volume, volume, 1e-6 * volume);
        near(place.local(sizes.centre).z, (start + end) / 2.0, 1e-9);
        let from = Frame { origin: place.point(Vec3::Z * start), ..place };
        let moved = push(&mut shapes, from, &borders, 0.0, end - start).unwrap();
        assert_eq!(moved.mesh.triangles, body.mesh.triangles);
        for (a, b) in moved.mesh.points.iter().zip(&body.mesh.points) {
            assert!((*a - *b).length() < 1e-12, "{a:?} {b:?}");
        }
    }
}

/// A surface that is there already keeps its number, whoever comes first.
#[test]
fn neighbours_share_their_surfaces() {
    let mut shapes = Shapes::default();
    let borders = borders();
    let plate = push(&mut shapes, Frame::WORLD, &borders, 0.0, 5.0).unwrap();
    let count = shapes.surfaces.len();
    // A pin in the round window and a second plate on the first.
    let pin = push(&mut shapes, Frame::WORLD, &[circle(v(28.0, 25.0), 12.0)], 0.0, 5.0).unwrap();
    assert_eq!(shapes.surfaces.len(), count);
    let round =
        |number: u32| matches!(shapes.surfaces[number as usize], Surface::Cylinder { radius, .. } if radius == 12.0);
    let of = |body: &body::Body| body.mesh.surfaces.iter().copied().find(|number| round(*number)).unwrap();
    assert_eq!(of(&plate), of(&pin));
    // Bit for bit the same points.
    for p in level(&pin, 5.0) {
        assert!(level(&plate, 5.0).contains(&p), "{p:?}");
    }
    let second = push(&mut shapes, Frame { origin: Vec3::Z * 5.0, ..Frame::WORLD }, &borders, 0.0, 2.0).unwrap();
    let shared = second.mesh.surfaces.iter().filter(|number| plate.mesh.surfaces.contains(number)).count();
    assert!(shared > 0);
    assert!(plate.mesh.points.iter().filter(|p| p.z == 5.0).all(|p| second.mesh.points.contains(p)));

    let filled = body::join(&shapes, &[&plate, &pin]).unwrap();
    let (_, whole) = areas(&[&borders[..1], &borders[2..]].concat());
    near(volume(&filled), 5.0 * whole, 1e-6);
    let higher = body::join(&shapes, &[&plate, &second]).unwrap();
    near(volume(&higher), volume(&plate) + volume(&second), 1e-6);
    assert_eq!(body::pieces(&higher).unwrap().len(), 1);
    let nothing = body::intersect(&shapes, &plate, &pin).unwrap();
    assert!(nothing.mesh.triangles.is_empty(), "{} triangles", nothing.mesh.triangles.len());
}

/// Holes that are cut afterwards or are in the outline from the start: the same body.
#[test]
fn a_cut_hole_equals_a_drawn_one() {
    for place in [Frame::WORLD, Random(7).frame()] {
        let mut shapes = Shapes::default();
        let borders = borders();
        let drawn = push(&mut shapes, place, &borders, 0.0, 5.0).unwrap();
        let blank = push(&mut shapes, place, &borders[..1], 0.0, 5.0).unwrap();
        let tools: Vec<_> = borders[1..]
            .iter()
            .enumerate()
            // One ends in the faces, the next goes through them.
            .map(|(i, hole)| {
                let more = if i % 2 == 0 { 0.0 } else { 1.0 };
                push(&mut shapes, place, &[reversed(hole)], -more, 5.0 + more).unwrap()
            })
            .collect();
        let cut = body::cut(&shapes, &blank, &tools.iter().collect::<Vec<_>>()).unwrap();
        assert_eq!(cut.mesh.check(), Ok(()));
        near(volume(&cut), volume(&drawn), 1e-6);
        near(volume(&cut), 5.0 * exact_area(), 0.0005 * 5.0 * exact_area());
        let faces = body::topology(&shapes, &cut).unwrap();
        assert_eq!(faces.faces.len(), 19);
        let mut numbers = [cut.mesh.surfaces.clone(), drawn.mesh.surfaces.clone()];
        for list in &mut numbers {
            list.sort_unstable();
            list.dedup();
        }
        assert_eq!(numbers[0], numbers[1]);
    }
}

/// Curves that miss each other by a few 0.00001 mm, as in outlines that were trimmed elsewhere.
#[test]
fn small_gaps_are_closed() {
    let whole = [rounded(v(0.0, 0.0), v(30.0, 20.0), 4.0), reversed(&rectangle(v(8.0, 8.0), v(12.0, 11.0)))];
    let gaps = whole.clone().map(|border| apart(&border, 1e-5));
    let mut shapes = Shapes::default();
    let expected = push(&mut shapes, Frame::WORLD, &whole, 0.0, 5.0).unwrap();
    let body = push(&mut shapes, Frame::WORLD, &gaps, 0.0, 5.0).unwrap();
    body.mesh.check().unwrap();
    assert_eq!(body::topology(&shapes, &body).unwrap().faces.len(), 14);
    assert_eq!(body.mesh.points.len(), expected.mesh.points.len());
    // At most the borders' length of 107 mm times 0.00002 mm, 5 mm high.
    near(volume(&body), volume(&expected), 107.0 * 2e-5 * 5.0);
    let open = push(&mut shapes, Frame::WORLD, &[apart(&whole[0], 5e-5)], 0.0, 5.0).unwrap_err();
    assert_eq!(open.fault, Fault::Refused);
    assert!(open.to_string().contains("open"), "{open}");
}

#[test]
fn what_cannot_be_done_is_refused() {
    let fault = |borders: &[Border], start: f64, end: f64| {
        push(&mut Shapes::default(), Frame::WORLD, borders, start, end).expect_err("an error").fault
    };
    let square = rectangle(v(0.0, 0.0), v(10.0, 10.0));
    let refused = |borders: &[Border]| assert_eq!(fault(borders, 0.0, 1.0), Fault::Refused);
    assert_eq!(fault(&[square.clone()], 2.0, 2.0), Fault::Refused);
    assert_eq!(fault(&[square.clone()], 0.0, f64::NAN), Fault::Refused);
    refused(&[]);
    refused(&[square[..3].to_vec()]);
    // The wrong way round, crossing itself, a hole outside, a hole through the border.
    refused(&[reversed(&square)]);
    refused(&[polygon(&[v(0.0, 0.0), v(10.0, 10.0), v(10.0, 0.0), v(0.0, 9.0)])]);
    refused(&[square.clone(), reversed(&circle(v(20.0, 5.0), 2.0))]);
    refused(&[square.clone(), reversed(&circle(v(10.0, 5.0), 2.0))]);
    let mut tilted = circle(v(5.0, 5.0), 2.0);
    if let geom::Curve::Circle { frame, .. } = &mut tilted[0].1.curve {
        *frame = Frame::new(frame.origin, Vec3::new(0.0, 0.01, 1.0), Vec3::X).unwrap();
    }
    refused(&[tilted]);
}

/// Two sketches in the same plane whose x axes point somewhere else, and one that looks at it from behind: a pin from
/// one of them fills the hole from the other without slivers.
#[test]
fn a_cylinder_has_the_same_points_from_every_sketch() {
    let mut random = Random(8);
    for _ in 0..20 {
        let place = random.frame();
        let mut shapes = Shapes::default();
        let hole = [rectangle(v(-20.0, -20.0), v(20.0, 20.0)), reversed(&circle(v(3.0, 0.0), 9.0))];
        let block = push(&mut shapes, place, &hole, 0.0, 5.0).unwrap();
        for z in [place.z, -place.z] {
            let x = place.x * random.between(-1.0, 1.0) + place.y;
            let other = Frame::new(place.point(v(3.0, 0.0)), z, x).unwrap();
            let height = z.dot(place.z) * 5.0;
            let pin = push(&mut shapes, other, &[circle(v(0.0, 0.0), 9.0)], 0.0, height).unwrap();
            for p in &pin.mesh.points {
                let nearest = block.mesh.points.iter().map(|q| (*q - *p).length()).fold(f64::INFINITY, f64::min);
                assert!(nearest < 1e-12, "{nearest}");
            }
            let filled = body::join(&shapes, &[&block, &pin]).unwrap();
            near(volume(&filled), 1600.0 * 5.0, 1e-6);
        }
    }
}
