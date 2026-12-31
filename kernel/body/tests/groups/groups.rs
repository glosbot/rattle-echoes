// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Groups like the faces of a part.

use crate::tools::{area, ball, beside, block, faces, is_whole, prism, turned, volume};
use body::Mesh;
use body::groups::{by_angle, by_surface, grow, grow_flat, large_only, only, pieces};
use num::{Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn counted(mesh: &Mesh, angle: f64) -> usize {
    let groups = by_angle(mesh, angle).unwrap();
    is_whole(mesh, &groups);
    // From any triangle of a group one gets this group, and the areas add up
    let mut sum = 0.0;
    for group in &groups {
        assert_eq!(grow(mesh, group[group.len() / 2], angle).unwrap(), *group);
        sum += area(&only(mesh, group).unwrap());
    }
    assert!((sum - area(mesh)).abs() < 1e-9 * sum);
    groups.len()
}

#[test]
fn prisms_with_angles_just_below_and_above() {
    for n in 5..=64 {
        let (mesh, step) = (prism(n, 20.0, 7.0), TAU / f64::from(n));
        assert_eq!(counted(&mesh, step - 1e-6), n as usize + 2, "{n} sides");
        // The angle itself divides: only less than it hangs together
        assert_eq!(counted(&mesh, step), n as usize + 2, "{n} sides");
        assert_eq!(counted(&mesh, step + 1e-6), 3, "{n} sides");
        assert_eq!(counted(&mesh, FRAC_PI_2 - 1e-6), 3, "{n} sides");
        // At 90 degrees the ends still stand apart from the sides
        assert_eq!(counted(&mesh, FRAC_PI_2), 3, "{n} sides");
        assert_eq!(counted(&mesh, FRAC_PI_2 + 1e-6), 1, "{n} sides");
        assert_eq!(by_surface(&mesh).unwrap(), by_angle(&mesh, step - 1e-6).unwrap());
    }
}

#[test]
fn a_prism_of_any_size_at_any_place() {
    for (size, far) in [(1e-3, 0.0), (1e4, 0.0), (1.0, 1e5)] {
        let mut mesh = prism(12, 20.0 * size, 7.0 * size);
        mesh.points.iter_mut().for_each(|p| *p = *p + Vec3::new(far, -far, far));
        assert_eq!(counted(&mesh, TAU / 12.0 - 1e-6), 14);
        assert_eq!(counted(&mesh, TAU / 12.0 + 1e-6), 3);
    }
}

#[test]
fn a_ball_is_one_group_or_one_for_each_patch() {
    let mesh = ball(Vec3::new(3.0, 4.0, 5.0), 10.0, 18);
    // The normals of neighbours are 10 degrees apart at most
    assert_eq!(counted(&mesh, 10.1_f64.to_radians()), 1);
    // Each patch but those at the poles has two triangles in one plane
    assert_eq!(counted(&mesh, 1e-6), 18 * 36);
}

#[test]
fn a_cap_ends_at_its_angle() {
    // The triangles around the pole and the patches down to 40 degrees: the normal of the patch from 30 to 40 degrees
    // leans by 35 along its middle, a little less than 5 either way from corner to corner
    let mesh = ball(Vec3::ZERO, 10.0, 18);
    let lean = |t: usize| {
        let [a, b, c] = mesh.triangles[t].map(|i| mesh.points[i as usize]);
        let normal = (b - a).cross(c - a);
        (normal.x.hypot(normal.y)).atan2(normal.z)
    };
    // From the pole: the seed itself leans by 5 degrees, so the cap is taken around a flat top
    let mut flat = mesh.clone();
    let top = flat.points.len() as u32;
    let ring: Vec<u32> = (1..37).collect();
    flat.points.push(Vec3::Z * flat.points[1].z);
    let kept: Vec<usize> = (0..flat.triangles.len()).filter(|&t| !flat.triangles[t].contains(&0)).collect();
    flat.triangles = kept.iter().map(|&t| mesh.triangles[t]).collect();
    let seed = flat.triangles.len() as u32;
    flat.triangles.extend((0..36).map(|j| [top, ring[j], ring[(j + 1) % 36]]));
    flat.surfaces = vec![0; flat.triangles.len()];
    let limit = 47.0_f64.to_radians();
    let cap = grow_flat(&flat, seed, limit).unwrap();
    let wanted = kept.iter().filter(|&&t| lean(t) < limit).count() + 36;
    assert_eq!(cap.len(), wanted);
    assert_eq!(cap.len(), 36 + 4 * 72, "four rows of patches, to 50 degrees, and the top");
    // By the angle between neighbours it goes all the way round
    assert_eq!(grow(&flat, seed, limit).unwrap().len(), flat.triangles.len());
}

#[test]
fn a_bent_plate() {
    // Two flat legs of 30 mm and a quarter turn of 9 steps between them, 1 mm thick and 20 wide
    let steps = 9;
    let outline = |radius: f64| {
        let mut points = vec![Vec3::new(-30.0, 0.0, radius)];
        points.extend((0..=steps).map(|i| {
            let (sin, cos) = (FRAC_PI_2 * f64::from(i) / f64::from(steps)).sin_cos();
            Vec3::new(radius * sin, 0.0, radius * cos)
        }));
        points.push(Vec3::new(radius, 0.0, -30.0));
        points
    };
    let ring: Vec<Vec3> = outline(4.0).into_iter().chain(outline(3.0).into_iter().rev()).collect();
    let n = ring.len() as u32;
    let points = ring.iter().copied().chain(ring.iter().map(|&p| p + Vec3::Y * 20.0)).collect();
    let half = n / 2;
    let mut sides: Vec<Vec<u32>> = Vec::new();
    for i in 0..half - 1 {
        sides.push(vec![i, i + 1, n - 2 - i, n - 1 - i]);
        sides.push(vec![i + 1, i, n - 1 - i, n - 2 - i].iter().map(|i| i + n).collect());
    }
    sides.extend((0..n).map(|i| vec![(i + 1) % n, i, i + n, (i + 1) % n + n]));
    let mesh = turned(&faces(points, &sides));
    mesh.check().unwrap();
    assert!(
        (volume(&mesh) - 20.0 * (60.0 + 9.0 * (4.0 * 4.0 - 3.0 * 3.0) / 2.0 * 10f64.to_radians().sin())).abs() < 1e-9
    );
    // Outside, inside, the two edges, the two ends; each step turns by 10 degrees, the first and the last by 5
    assert_eq!(counted(&mesh, 10.5_f64.to_radians()), 6);
    assert_eq!(counted(&mesh, 9.5_f64.to_radians()), 2 * 9 + 4);
    assert_eq!(counted(&mesh, 4.5_f64.to_radians()), 2 * 11 + 4);
}

#[test]
fn a_triangle_without_an_area_joins_nothing() {
    // A block with a point in the middle of one edge that only one of the two sides beside it knows as a corner, so that
    // an empty triangle lies between them
    let mut mesh = block(Vec3::ZERO, Vec3::new(4.0, 4.0, 4.0));
    // The edge from 0 to 1: under it triangle [0, 3, 1], before it [0, 1, 5]
    assert_eq!((mesh.triangles[1], mesh.triangles[4]), ([0, 3, 1], [0, 1, 5]));
    mesh.points.push(Vec3::new(2.0, 0.0, 0.0));
    mesh.triangles[1] = [0, 3, 8];
    mesh.triangles.extend([[3, 1, 8], [0, 8, 1]]);
    mesh.surfaces.extend([0, 0]);
    mesh.check().unwrap();
    assert_eq!(counted(&mesh, 0.5), 6);
    // It goes with the side in front, on its long side
    assert_eq!(grow(&mesh, 13, 0.5).unwrap(), [4, 5, 13]);
}

#[test]
fn small_groups_go_to_a_neighbour() {
    // A plate of 40 x 30 x 1 mm: its four narrow sides go to the upper or lower side, whichever has the lower number
    let mesh = block(Vec3::ZERO, Vec3::new(40.0, 30.0, 1.0));
    let groups = by_angle(&mesh, 0.5).unwrap();
    let large = large_only(&mesh, &groups, 50.0).unwrap();
    is_whole(&mesh, &large);
    assert_eq!(large.iter().map(Vec::len).collect::<Vec<_>>(), [10, 2]);
    assert_eq!(large_only(&mesh, &groups, 0.0).unwrap(), groups);
    assert_eq!(large_only(&mesh, &groups, 1e9).unwrap(), pieces(&mesh).unwrap());
    // A crumb beside the plate has no neighbour and stays
    let two = beside(&[&mesh, &block(Vec3::new(50.0, 0.0, 0.0), Vec3::new(51.0, 1.0, 1.0))]);
    assert_eq!(large_only(&two, &by_angle(&two, 0.5).unwrap(), 50.0).unwrap().len(), 3);
}

#[test]
fn wrong_input() {
    let mesh = block(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0));
    for angle in [0.0, -1.0, 1e-10, 3.2, f64::NAN, f64::INFINITY] {
        assert_eq!(by_angle(&mesh, angle).unwrap_err().fault, Fault::Refused);
        assert_eq!(grow(&mesh, 0, angle).unwrap_err().fault, Fault::Refused);
    }
    assert_eq!(by_angle(&mesh, PI).unwrap().len(), 1);
    assert_eq!(grow(&mesh, 12, 1.0).unwrap_err().fault, Fault::Argument);
    let groups = by_angle(&mesh, 0.5).unwrap();
    assert_eq!(large_only(&mesh, &groups[1..], 1.0).unwrap_err().fault, Fault::Argument);
    assert_eq!(large_only(&mesh, &groups, f64::NAN).unwrap_err().fault, Fault::Argument);
    assert!(by_angle(&Mesh::default(), 1.0).unwrap().is_empty());
}

#[test]
fn half_a_million_triangles() {
    let mesh = ball(Vec3::ZERO, 50.0, 354);
    let start = std::time::Instant::now();
    assert_eq!(by_angle(&mesh, 0.05).unwrap().len(), 1);
    println!("{} triangles in groups: {:?}", mesh.triangles.len(), start.elapsed());
}
