// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::models::*;
use crate::shapes::*;
use body::measure::{Tree, bounds, inertia};
use body::{Body, Measure, Mesh, Shapes};
use geom::Frame;
use num::{Error, Matrix, Vec2, Vec3};
use std::f64::consts::PI;

/// Checks volume, area and centre within `part` of the size of the body.
fn expect(m: &Measure, volume: f64, area: f64, centre: Vec3, part: f64) {
    assert!((m.volume - volume).abs() <= part * volume, "volume {} instead of {volume}", m.volume);
    assert!((m.area - area).abs() <= part * area, "area {} instead of {area}", m.area);
    let size = (m.high - m.low).length();
    assert!((m.centre - centre).length() <= part * size, "centre {:?} instead of {centre:?}", m.centre);
}

/// Turned, and moved by about 100 mm.
fn away() -> Matrix {
    Matrix { origin: v(100.0, -50.0, 20.0), ..turn(v(1.0, 2.0, -0.5), 1.1) }
}

#[test]
fn boxes_near_and_far_tiny_and_huge() {
    for (factor, far) in [(1.0, 0.0), (1.0, 1e6), (1e-3, 0.0), (1e5, 0.0), (1e-2, 100.0)] {
        // 2 x 3 x 4 with the lower corner at (1, 2, 3).
        let base = v(far, -far, 2.0 * far);
        let by = scale(factor).then(&shift(base.x, base.y, base.z));
        let model = box_model(v(1.0, 2.0, 3.0), v(3.0, 5.0, 7.0)).at(&by);
        let f = factor;
        // Far away, the corners themselves are rounded to 1e-16 of their distance.
        let same = 1e-12 + 10.0 * far * f64::EPSILON / f;
        let m = model.measure();
        expect(&m, 24.0 * f * f * f, 52.0 * f * f, base + v(2.0, 3.5, 5.0) * f, same);
        assert_eq!([m.low, m.high], [v(1.0, 2.0, 3.0), v(3.0, 5.0, 7.0)].map(|p| by.point(p)));
        // Volume / 12 times the sum of the squares of the other two sides.
        let i = inertia(&model.body).unwrap();
        for (have, want) in [(i.xx, 50.0), (i.yy, 40.0), (i.zz, 26.0), (i.xy, 0.0), (i.yz, 0.0), (i.zx, 0.0)] {
            assert!((have / f.powi(5) - want).abs() < 100.0 * same, "{factor} {far} {i:?}");
        }
    }
}

#[test]
fn round_bodies_have_their_exact_size() {
    // The facets alone would miss up to a thousandth.
    let by = away();
    let centre = |height: f64| by.point(v(0.0, 0.0, height));
    let (round, hollow) = (round_bar(2.0, 0.0, 5.0), drilled_block(5.0, 2.0, 0.0, 4.0));
    expect(&round.at(&by).measure(), 20.0 * PI, 28.0 * PI, centre(2.5), 1e-6);
    let hole = 4.0 * PI;
    let area = 2.0 * (100.0 - hole) + 160.0 + 16.0 * PI;
    expect(&hollow.at(&by).measure(), 400.0 - 4.0 * hole, area, centre(2.0), 1e-6);
    let ball = zones(6.0, &[]).at(&by).measure();
    expect(&ball, 288.0 * PI, 144.0 * PI, centre(0.0), 1e-6);
    let ring = ring(5.0, 2.0).at(&by).measure();
    expect(&ring, 40.0 * PI * PI, 40.0 * PI * PI, centre(0.0), 2e-6);
    // Close to a tip, three places on a facet say less than elsewhere.
    let tip = cone(3.0, 0.0, 4.0).at(&by).measure();
    expect(&tip, 12.0 * PI, 24.0 * PI, centre(1.0), 1e-5);
    // Radii 3 and 6, height 4: the centre lies at h / 4 (a² + 2ab + 3b²) / (a² + ab + b²).
    let wide = cone(3.0, 6.0, 4.0).at(&by).measure();
    expect(&wide, 84.0 * PI, (45.0 + 45.0) * PI, centre(153.0 / 63.0), 1e-6);
    // What two equal bars have in common: 16 r³ / 3 and 16 r².
    let common = crossing(3.0).at(&by).measure();
    expect(&common, 144.0, 144.0, centre(0.0), 1e-6);
}

#[test]
fn a_slanted_bar() {
    let (r, h, s) = (2.0f64, 5.0f64, 0.75f64);
    let by = away();
    let m = slanted_bar(r, h, s).at(&by).measure();
    let centre = by.point(v(s * r * r / (4.0 * h), 0.0, h / 2.0 + s * s * r * r / (8.0 * h)));
    expect(&m, PI * r * r * h, PI * r * (2.0 * h + r + r * s.hypot(1.0)), centre, 1e-6);
}

#[test]
fn a_post_under_a_larger_bar() {
    let (r, large) = (2.0f64, 5.0f64);
    let height = |angle: f64| (large * large - (r * angle.sin()).powi(2)).sqrt();
    let strip = |angle: f64| 2.0 * (r * angle.cos()).powi(2);
    // Over half a turn, from one side of the post to the other.
    let volume = around(|a| strip(a) * height(a)) / 2.0;
    let area = around(|a| strip(a) * large / height(a)) / 2.0 + around(|a| r * height(a)) + PI * r * r;
    let first = around(|a| strip(a) * height(a).powi(2)) / 4.0;
    let by = away();
    let m = post(r, large).at(&by).measure();
    expect(&m, volume, area, by.point(v(0.0, 0.0, first / volume)), 1e-6);
}

#[test]
fn a_rounded_bar() {
    // Radius 5, height 8, the rim rounded with 1. The volume is 2π times the first moment of the profile: that of the
    // rectangle, without the square in its corner, with the quarter circle around (4, 7).
    let volume = 2.0 * PI * (100.0 - 4.5 + (PI + 1.0 / 3.0));
    let rounding = 2.0 * PI * (2.0 * PI + 1.0);
    let area = 25.0 * PI + 70.0 * PI + 16.0 * PI + rounding;
    let m = rounded_bar(5.0, 8.0, 1.0, 0.0).at(&away()).measure();
    assert!((m.volume / volume - 1.0).abs() < 1e-6, "{} instead of {volume}", m.volume);
    assert!((m.area / area - 1.0).abs() < 1e-6, "{} instead of {area}", m.area);
}

#[test]
fn a_thin_tube_far_away() {
    // Two thousandths of its size are at stake where the facets of both sides are 0.002 mm off. A tenth of a
    // millimetre of wall, a kilometre from the origin.
    let (outer, inner) = (2.0, 1.9);
    let count = sides(outer);
    let mesh = tube(&circle(outer, count, 0.0), &circle(inner, count, 0.0), 0.0, 30.0, |_| 0, |_| 1);
    let ends = [plane(Vec3::ZERO, Vec3::Z), plane(v(0.0, 0.0, 30.0), Vec3::Z)];
    let mut surfaces = [outer, inner].map(|radius| cylinder(Vec3::ZERO, Vec3::Z, radius)).to_vec();
    // The mesh names the ends 5 and 6.
    surfaces.extend([ends[0].clone(), ends[0].clone(), ends[0].clone()]);
    surfaces.extend(ends);
    let by = away().then(&shift(1e6, 0.0, 0.0));
    let m = Model::new(surfaces, mesh).at(&by).measure();
    let area = 2.0 * PI * (30.0 * (outer + inner) + outer * outer - inner * inner);
    let volume = 30.0 * PI * (outer * outer - inner * inner);
    expect(&m, volume, area, by.point(v(0.0, 0.0, 15.0)), 2e-6);
}

#[test]
fn tetrahedron_at_the_origin() {
    let corners = [Vec3::ZERO, v(2.0, 0.0, 0.0), v(0.0, 2.0, 0.0), v(0.0, 0.0, 2.0)];
    // In the order of the triangles of `tetrahedron`.
    let surfaces = [-Vec3::Z, -Vec3::Y, v(1.0, 1.0, 1.0), -Vec3::X];
    let through = [Vec3::ZERO, Vec3::ZERO, corners[1], Vec3::ZERO];
    let surfaces = through.into_iter().zip(surfaces).map(|(p, normal)| plane(p, normal)).collect();
    let model = Model::new(surfaces, tetrahedron(corners));
    assert_eq!(model.topology().edges.len(), 6);
    expect(&model.measure(), 8.0 / 6.0, 6.0 + 2.0 * 3f64.sqrt(), v(0.5, 0.5, 0.5), 1e-14);
    // The integral of x² is a^5 / 60, that of x y is a^5 / 120; about the centre that leaves a^5 / 160 and -a^5 / 480.
    let i = inertia(&model.body).unwrap();
    let mixed = 32.0 / 480.0;
    for (have, want) in [(i.xx, 0.4), (i.yy, 0.4), (i.zz, 0.4), (i.xy, mixed), (i.yz, mixed), (i.zx, mixed)] {
        assert!(near(have, want, 1.0), "{i:?}");
    }
}

#[test]
fn a_prism_on_a_triangle() {
    let outline = [Vec2::new(0.0, 0.0), Vec2::new(3.0, 0.0), Vec2::new(0.0, 4.0)];
    let mut surfaces = vec![plane(Vec3::ZERO, -Vec3::Y), plane(v(3.0, 0.0, 0.0), v(4.0, 3.0, 0.0))];
    surfaces.extend([plane(Vec3::ZERO, -Vec3::X), plane(v(0.0, 0.0, -1.0), Vec3::Z), plane(v(0.0, 0.0, 9.0), Vec3::Z)]);
    let model = Model::new(surfaces, prism(&outline, -1.0, 9.0));
    expect(&model.measure(), 60.0, 2.0 * 6.0 + 12.0 * 10.0, v(1.0, 4.0 / 3.0, 4.0), 1e-14);
    model.topology();
}

#[test]
fn a_turned_box_turns_its_main_axes() {
    let by = Matrix { origin: v(1000.0, -500.0, 20.0), ..turn(v(1.0, 2.0, -0.5), 1.1) };
    let axes = inertia(&box_model(Vec3::ZERO, v(2.0, 3.0, 4.0)).at(&by).body).unwrap().main_axes();
    for (have, (moment, axis)) in axes.iter().zip([(26.0, by.z), (40.0, by.y), (50.0, by.x)]) {
        assert!((have.0 - moment).abs() < 1e-9, "{axes:?}");
        assert!((have.1.dot(axis).abs() - 1.0).abs() < 1e-12, "{axes:?}");
    }
}

#[test]
fn hollow_and_several_pieces() {
    let mut hollow = inside_out(block(v(1.0, 1.0, 1.0), v(3.0, 3.0, 3.0)));
    hollow.surfaces.iter_mut().for_each(|surface| *surface += 6);
    let mut surfaces = planes(Vec3::ZERO, v(10.0, 10.0, 10.0));
    surfaces.extend(planes(v(1.0, 1.0, 1.0), v(3.0, 3.0, 3.0)));
    let model = Model::new(surfaces, together(&[block(Vec3::ZERO, v(10.0, 10.0, 10.0)), hollow]));
    let centre = (5000.0 - 8.0 * 2.0) / 992.0;
    expect(&model.measure(), 992.0, 624.0, v(centre, centre, centre), 1e-13);
    let (one, two) = (v(1.0, 1.0, 1.0), [v(5.0, 0.0, 0.0), v(8.0, 1.0, 1.0)]);
    let mut second = block(two[0], two[1]);
    second.surfaces.iter_mut().for_each(|surface| *surface += 6);
    let mut surfaces = planes(Vec3::ZERO, one);
    surfaces.extend(planes(two[0], two[1]));
    let model = Model::new(surfaces, together(&[block(Vec3::ZERO, one), second]));
    expect(&model.measure(), 4.0, 20.0, v((0.5 + 3.0 * 6.5) / 4.0, 0.5, 0.5), 1e-13);
}

#[test]
fn a_surface_body_has_an_area_but_no_volume() {
    // A box without its top.
    let Model { shapes, body: Body { mut mesh, .. } } = box_model(Vec3::ZERO, v(2.0, 2.0, 1.0));
    let keep: Vec<usize> = (0..12).filter(|&t| mesh.surfaces[t] != 5).collect();
    mesh.triangles = keep.iter().map(|&t| mesh.triangles[t]).collect();
    mesh.surfaces = keep.iter().map(|&t| mesh.surfaces[t]).collect();
    let open = Body { mesh, solid: false };
    let m = body::measure(&shapes, &open).unwrap();
    assert_eq!(m.volume, 0.0);
    expect(&m, 0.0, 12.0, v(1.0, 1.0, 8.0 * 0.5 / 12.0), 1e-14);
    assert_eq!(inertia(&open), Err(Error::refused("a surface body has no mass")));
    let closed = Body { solid: true, ..open };
    let Err(Error { text, .. }) = body::measure(&shapes, &closed) else { panic!() };
    assert!(text.starts_with("the solid is open at the edge from point"), "{text}");
}

#[test]
fn boxes_along_the_world_and_along_a_frame() {
    let by = Matrix { origin: v(7.0, 8.0, 9.0), ..turn(Vec3::Z, PI / 6.0) };
    let mesh = moved(block(v(0.0, 0.0, 0.0), v(2.0, 1.0, 5.0)), &by);
    let (sin, cos) = (PI / 6.0).sin_cos();
    let world = bounds(&mesh, &Frame::WORLD).unwrap();
    assert!(near_point(world.min, v(7.0 - sin, 8.0, 9.0), 10.0), "{world:?}");
    assert!(near_point(world.max, v(7.0 + 2.0 * cos, 8.0 + 2.0 * sin + cos, 14.0), 10.0), "{world:?}");
    let frame = Frame::new(v(7.0, 8.0, 10.0), Vec3::Z, v(cos, sin, 0.0)).unwrap();
    let along = bounds(&mesh, &frame).unwrap();
    assert!(near_point(along.size(), v(2.0, 1.0, 5.0), 10.0), "{along:?}");
    assert!(near_point(frame.point(along.middle()), by.point(v(1.0, 0.5, 2.5)), 10.0), "{along:?}");
}

#[test]
fn broken_meshes_are_refused() {
    let good = box_model(Vec3::ZERO, v(1.0, 1.0, 1.0));
    let change = |edit: fn(&mut Mesh)| {
        let mut body = good.body.clone();
        edit(&mut body.mesh);
        let error = body::measure(&good.shapes, &body).unwrap_err();
        // The other questions see the same mistake.
        assert_eq!(inertia(&body), Err(error.clone()));
        if !body.mesh.triangles.is_empty() && !error.text.contains("inwards") {
            assert_eq!(body::topology(&good.shapes, &body), Err(error.clone()));
        }
        error
    };
    assert_eq!(change(|m| *m = Mesh::default()), Error::refused("the body is empty"));
    let numbers = Error::broken("the body does not have one surface number per triangle");
    assert_eq!(change(|m| m.surfaces.truncate(11)), numbers);
    assert_eq!(change(|m| m.triangles[3][1] = 8), Error::broken("triangle 3 names a point that does not exist"));
    let nowhere: [fn(&mut Mesh); 3] =
        [|m| m.points[5].x = f64::INFINITY, |m| m.points[5].y = f64::NAN, |m| m.points[5].z = f64::NEG_INFINITY];
    for edit in nowhere {
        assert_eq!(change(edit), Error::broken("a coordinate of point 5 is not a finite number"));
    }
    // One triangle turned round, one there twice, and one that has the same corner twice.
    let misfits: [fn(&mut Mesh); 3] = [
        |m| m.triangles[0].swap(0, 1),
        |m| {
            m.triangles.push(m.triangles[4]);
            m.surfaces.push(0);
        },
        |m| m.triangles[2][1] = m.triangles[2][0],
    ];
    for edit in misfits {
        let text = change(edit).text;
        assert!(text.starts_with("the triangles at the edge") && text.ends_with("do not fit together"), "{text}");
    }
    let open = change(|m| {
        m.triangles.pop();
        m.surfaces.pop();
    });
    assert!(open.text.starts_with("the solid is open at the edge from point"), "{open:?}");
    let inwards = change(|m| m.triangles.iter_mut().for_each(|t| t.swap(1, 2)));
    assert_eq!(inwards, Error::broken("the solid encloses no volume, or its triangles face inwards"));
    // A tree sees what makes a mesh unusable, open or not.
    let no_numbers = Mesh { surfaces: Vec::new(), ..good.body.mesh.clone() };
    assert_eq!(Tree::new(&no_numbers).err(), Some(numbers));
    assert_eq!(
        body::measure(&Shapes::default(), &good.body).unwrap_err().text.split(',').next(),
        Some("the body names surface 0")
    );
}
