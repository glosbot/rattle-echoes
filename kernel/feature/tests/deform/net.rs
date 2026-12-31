// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::*;
use feature::deform::{ControlNet, reshape};
use feature::sphere;

#[test]
fn a_net_at_rest_or_moved_alike_changes_nothing_else() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, v(5.0, 6.0, 7.0), 4.0).unwrap();
    let mut net = ControlNet::around(&ball, &Frame::WORLD, [3, 4, 5]).unwrap();
    assert_eq!(net.counts(), [3, 4, 5]);
    let p = v(4.0, 7.0, 8.0);
    assert!((net.place(p) - p).length() < 1e-13);
    let same = reshape(&mut shapes, &ball, &net, WITHIN).unwrap();
    assert_eq!((same.gap, kinds(&shapes, &same.body)), (0.0, [0, 0, 0, 1, 0, 0]));
    net.change(|_, p| v(2.0 * p.x + p.y, p.y, p.z + 1.0)).unwrap();
    let skewed = reshape(&mut shapes, &ball, &net, WITHIN).unwrap();
    assert_eq!(skewed.gap, 0.0);
    sound(&shapes, &skewed.body, 2.0 * 4.0 / 3.0 * std::f64::consts::PI * 64.0, FACETS);
}

#[test]
fn a_pulled_block_has_the_volume_of_its_polynomial() {
    let mut shapes = Shapes::default();
    let cube = block(&mut shapes, Vec3::ZERO, v(10.0, 20.0, 30.0));
    let mut net = ControlNet::around(&cube, &Frame::WORLD, [2, 2, 3]).unwrap();
    // The middle row along z moves outwards along x at x = 10: x grows by 6 · 2 t (1 - t) there, and evenly less to 0
    for j in 0..2 {
        net.pull([1, j, 1], v(6.0, 0.0, 0.0)).unwrap();
    }
    let new = reshape(&mut shapes, &cube, &net, WITHIN).unwrap();
    // The mean of 2 t (1 - t) is 1/3, so the wall moves by 2 mm in the mean
    sound(&shapes, &new.body, 20.0 * 30.0 * 12.0, FACETS);
    assert!(new.gap <= WITHIN);
    assert!((net.place(v(10.0, 5.0, 15.0)) - v(13.0, 5.0, 15.0)).length() < 1e-12);
}

#[test]
fn a_net_that_folds_or_does_not_fit_is_refused() {
    let mut shapes = Shapes::default();
    let cube = block(&mut shapes, Vec3::ZERO, v(10.0, 10.0, 10.0));
    let net = ControlNet::around(&cube, &Frame::WORLD, [3, 2, 2]).unwrap();
    let mut folded = net.clone();
    folded.pull([0, 0, 0], v(40.0, 0.0, 0.0)).unwrap();
    refused(reshape(&mut shapes, &cube, &folded, WITHIN), "folds");
    let mut inside_out = net.clone();
    inside_out.change(|_, p| -p).unwrap();
    refused(reshape(&mut shapes, &cube, &inside_out, WITHIN), "inside out");
    let small = ControlNet::new(&Frame::WORLD, v(5.0, 10.0, 10.0), [2, 2, 2]).unwrap();
    refused(reshape(&mut shapes, &cube, &small, WITHIN), "sticks out");
    refused(ControlNet::around(&cube, &Frame::WORLD, [1, 2, 2]), "in a row");
    refused(ControlNet::new(&Frame::WORLD, v(0.0, 1.0, 1.0), [2, 2, 2]), "above 0");
    refused(net.clone().pull([3, 0, 0], Vec3::X), "no point");
    refused(net.clone().pull([0, 0, 0], v(f64::NAN, 0.0, 0.0)), "no point");
    assert_eq!(net.point([0, 2, 0]), None);
}

/// A ball whose one side is pulled out is one whole surface with two tips. All its triangles lie along it: none stands on
/// its edge near a tip, and the area is that of the surface.
#[test]
fn a_pulled_ball_has_no_upright_triangles() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::new(10.0, 10.0, 10.0), 6.0).unwrap();
    let mut net = ControlNet::new(&Frame::WORLD, Vec3::new(20.0, 20.0, 20.0), [3, 2, 2]).unwrap();
    for at in [[2, 0, 0], [2, 0, 1], [2, 1, 0], [2, 1, 1]] {
        net.pull(at, Vec3::new(8.0, 0.0, 0.0)).unwrap();
    }
    let new = reshape(&mut shapes, &ball, &net, 1e-4).unwrap().body;
    // x goes to x + 8 (x / 20)²: a surface of revolution, integrated with Simpson's rule on 20,000 rings
    let area = measure(&shapes, &new).unwrap().area;
    assert!((area - 577.412_664_5).abs() < 1e-4, "{area}");
    for (triangle, surface) in new.mesh.triangles.iter().zip(&new.mesh.surfaces) {
        let [a, b, c] = triangle.map(|corner| new.mesh.points[corner as usize]);
        let surface = &shapes.surfaces[*surface as usize];
        let foot = surface.nearest((a + b + c) / 3.0);
        let lean = (b - a).cross(c - a).unit().unwrap().dot(surface.normal(foot.u, foot.v).unwrap());
        assert!(lean > 0.9, "{lean} at {a:?} {b:?} {c:?}");
    }
}
