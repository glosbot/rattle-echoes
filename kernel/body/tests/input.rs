// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What comes from outside and is no body, no point and no plane, or belongs to another design.

use body::measure::{Thing, Tree, apart, bounds, exact_place};
use body::{Body, Mesh, Sections, Shapes, contact, cut, cut_each, intersect, join, pieces, section, solid, topology};
use feature::{End, cone, cuboid};
use geom::{Frame, Surface};
use num::{Fault, Matrix, Vec3};

const NONE: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

fn cube(shapes: &mut Shapes, x: f64) -> Body {
    cuboid(shapes, &Frame { origin: Vec3::X * x, ..Frame::WORLD }, Vec3::new(10.0, 10.0, 10.0)).unwrap()
}

fn rod(shapes: &mut Shapes) -> Body {
    let end = |z: f64| End { centre: Vec3::Z * z, radius: 2.0 };
    cone(shapes, end(-20.0), end(20.0)).unwrap()
}

#[test]
fn a_body_with_the_table_of_another_design_is_refused() {
    let (mut one, mut other) = (Shapes::default(), Shapes::default());
    let (cube, rod) = (cube(&mut one, 0.0), rod(&mut other));
    let results = [
        cut(&one, &cube, &[&rod]),
        cut(&other, &rod, &[&cube]),
        join(&one, &[&cube, &rod]),
        intersect(&one, &cube, &rod),
        contact(&one, &cube, &rod),
        cut_each(&one, &[&cube], &[&rod]).map(|all| all[0].clone()),
        cut(&Shapes::default(), &cube, &[&cube]),
    ];
    for result in results {
        let error = result.unwrap_err();
        assert_eq!(error.fault, Fault::Argument, "{error:?}");
        assert!(error.text.contains("surface"), "{error:?}");
    }
}

/// A body may lie some hundredths of a millimetre beside its surfaces, as one from a file, on every kind of them.
#[test]
fn a_body_beside_its_surfaces_counts_from_a_tenth_of_a_millimetre_on() {
    let place = Frame { origin: Vec3::new(1.0, 2.0, 3.0), ..Frame::WORLD };
    let thick = Surface::Torus { frame: place, major: 2.0, minor: 5.0 };
    let kinds = [
        (Surface::Plane { frame: place }, 0.0),
        (Surface::Cylinder { frame: place, radius: 5.0 }, 0.0),
        (Surface::Cone { frame: place, radius: 5.0, half_angle: 0.5 }, 0.0),
        (Surface::Sphere { frame: place, radius: 5.0 }, 0.0),
        (Surface::Torus { frame: place, major: 5.0, minor: 2.0 }, 0.0),
        (thick.clone(), 0.0),
        // Its inner side, across the axis
        (thick, 2.6),
    ];
    for (surface, from) in kinds {
        let shapes = Shapes { surfaces: vec![surface.clone()], ..Shapes::default() };
        for (beside, is_right) in [(0.0, true), (0.09, true), (-0.09, true), (0.11, false), (-0.11, false)] {
            let corner = |u: f64, v: f64| surface.point(u, from + v) + surface.normal(u, from + v).unwrap() * beside;
            let points = vec![corner(0.1, 0.2), corner(1.0, 0.2), corner(0.5, 0.9)];
            let body = Body { mesh: Mesh { points, triangles: vec![[0, 1, 2]], surfaces: vec![0] }, solid: true };
            // The body is open: a fault of another kind.
            let fault = join(&shapes, &[&body, &body]).unwrap_err().fault;
            assert_eq!(fault == Fault::Argument, !is_right, "{surface:?} {beside}: {fault:?}");
        }
    }
}

/// Tools have sides that name a surface on which they do not lie, so it is enough to lie on one of a few surfaces, and on
/// one in ten of many.
#[test]
fn a_body_lies_on_some_of_its_surfaces() {
    let mut shapes = Shapes::default();
    let one = cube(&mut shapes, 0.0);
    let place = Frame { origin: Vec3::new(5.0, 1.0, 2.0), ..Frame::WORLD };
    let tool = cuboid(&mut shapes, &place, Vec3::new(10.0, 10.0, 10.0)).unwrap();
    assert_eq!(shapes.surfaces.len(), 12);
    let away = Surface::Plane { frame: Frame::around(Vec3::Z * 50.0, Vec3::new(1.0, 2.0, 3.0)).unwrap() };
    let fault = |shapes: &Shapes, tool: &Body| cut(shapes, &one, &[tool]).err().map(|error| error.fault);
    for count in 0..=6 {
        let mut shapes = shapes.clone();
        shapes.surfaces[6..6 + count].fill(away.clone());
        assert_eq!(fault(&shapes, &tool), (count == 6).then_some(Fault::Argument), "{count}");
        // The plane of the world stands for no surface of the design and does not count.
        shapes.surfaces[11] = Surface::Plane { frame: Frame::WORLD };
        assert_eq!(fault(&shapes, &tool), (count >= 5).then_some(Fault::Argument), "{count}");
    }
    // One surface of its own beside others that all lie away
    shapes.surfaces.resize(12 + 10, away);
    for (others, is_right) in [(9, true), (10, false)] {
        let mut tool = tool.clone();
        let own = tool.mesh.surfaces[0];
        for (i, surface) in tool.mesh.surfaces.iter_mut().enumerate().filter(|one| *one.1 != own) {
            *surface = 12 + (i as u32 % others);
        }
        assert_eq!(fault(&shapes, &tool), (!is_right).then_some(Fault::Argument), "one and {others}");
    }
}

#[test]
fn a_mesh_that_names_what_is_not_there_has_no_pieces() {
    let mut shapes = Shapes::default();
    let whole = cube(&mut shapes, 0.0);
    let broken = |change: &dyn Fn(&mut Mesh)| {
        let mut body = whole.clone();
        change(&mut body.mesh);
        body
    };
    let bodies = [
        broken(&|mesh| mesh.triangles[4][1] = 999),
        broken(&|mesh| mesh.points[7].y = f64::NAN),
        broken(&|mesh| mesh.surfaces.truncate(3)),
    ];
    for body in bodies {
        let open = Body { solid: false, ..body.clone() };
        assert_eq!(pieces(&body).unwrap_err().fault, Fault::Argument);
        assert_eq!(pieces(&open).unwrap_err().fault, Fault::Argument);
        assert_eq!(solid::pieces(&body.mesh).unwrap_err().fault, Fault::Argument);
        assert_eq!(solid::sheets(&body.mesh).unwrap_err().fault, Fault::Argument);
    }
    assert_eq!(pieces(&whole).unwrap(), [whole]);
}

#[test]
fn points_that_are_none_have_no_place_and_no_distance() {
    let mut shapes = Shapes::default();
    let body = cube(&mut shapes, 0.0);
    let (tree, topology) = (Tree::new(&body.mesh).unwrap(), topology(&shapes, &body).unwrap());
    let whole = Thing::Body { shapes: &shapes, mesh: &body.mesh, topology: &topology, tree: &tree };
    let middle = Vec3::new(5.0, 5.0, 5.0);
    for number in NONE {
        for point in [Vec3::X * number, Vec3::Y * number, Vec3 { z: number, ..middle }] {
            assert_eq!((tree.place(point, 1e-6), tree.place_apart(point)), (None, None));
            assert_eq!(exact_place(&whole, point, 1e-6).unwrap_err().fault, Fault::Argument);
            assert!(Tree::line(&[middle, point]).is_none());
            assert_eq!(apart(&whole, &Thing::Point(point), &Matrix::IDENTITY).unwrap_err().fault, Fault::Argument);
        }
        assert_eq!(tree.place(middle, number), None);
    }
}

#[test]
fn a_plane_that_is_none_cuts_nothing() {
    let mut shapes = Shapes::default();
    let body = cube(&mut shapes, 0.0);
    let far = |number: f64| Frame { origin: Vec3::Z * number, ..Frame::WORLD };
    let planes = [
        far(NONE[0]),
        far(NONE[1]),
        Frame { x: Vec3::X * 2.0, ..Frame::WORLD },
        Frame { z: Vec3::ZERO, ..Frame::WORLD },
        Frame { y: Vec3::X, ..Frame::WORLD },
    ];
    for plane in planes {
        assert_eq!(section(&shapes, &body, &plane).unwrap_err().fault, Fault::Argument, "{plane:?}");
        assert_eq!(bounds(&body.mesh, &plane).unwrap_err().fault, Fault::Argument, "{plane:?}");
    }
    let cuts = Sections::new(&shapes, &body, &Frame::WORLD).unwrap();
    for number in NONE {
        assert_eq!(cuts.at(number).unwrap_err().fault, Fault::Argument);
    }
    assert_eq!(cuts.at(1e9).unwrap(), []);
}
