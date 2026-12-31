// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The check against limits: a fault of each kind is planted in a sound body, just above and just below its limit, and
//! has to be found with the right kind, value and place. A sound body gives an empty list.

use body::exact::{Body as Exact, Edge, Face, Loop, Shell, Side};
use body::{Body, Mesh, Shapes, cut, faces, join, topology};
use feature::{Across, Axis, Coil, CoilSize, Radius, Rounding, coil, cone, cuboid, fillet, sphere, torus, wire};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use inspect::{
    Checked, Flaw, Limits, Subject, Turn, free_borders_exact, free_borders_of_mesh, weak_spots, weak_spots_exact,
};
use num::{Result, Vec3};
use std::sync::Arc;

#[path = "shared/prism.rs"]
mod shared;
use shared::{line, prism};

fn block(shapes: &mut Shapes, at: Vec3, size: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: at + size / 2.0, ..Frame::WORLD }, size)
}

fn check(shapes: &Shapes, body: &Body) -> Result<Checked> {
    weak_spots(shapes, body, &Limits::CARS)
}

fn square(x: f64, y: f64) -> Exact {
    prism(&[[0.0, 0.0], [x, 0.0], [x, y], [0.0, y]], 5.0)
}

fn mesh_of(exact: &Exact) -> Result<(Shapes, Body)> {
    let mut shapes = Shapes::default();
    let body = faces::body(&mut shapes, exact)?;
    Ok((shapes, body))
}

fn found(checked: &Checked, flaw: Flaw) -> Vec<(f64, Vec3)> {
    checked.weak.iter().filter(|weak| weak.flaw == flaw).map(|weak| (weak.value, weak.point)).collect()
}

#[test]
fn sound_bodies_give_an_empty_list() -> Result<()> {
    let mut shapes = Shapes::default();
    let cube = block(&mut shapes, Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0))?;
    let far = block(&mut shapes, Vec3::new(1e5, -2e5, 3e5), Vec3::new(10.0, 10.0, 10.0))?;
    let ball = sphere(&mut shapes, Vec3::new(1.0, 2.0, 3.0), 4.0)?;
    let ring = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 10.0, 3.0)?;
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(40.0, 30.0, 10.0))?;
    let end = |z| feature::End { centre: Vec3::new(20.0, 15.0, z), radius: 5.0 };
    let bar = cone(&mut shapes, end(-1.0), end(11.0))?;
    let drilled = cut(&shapes, &plate, &[&bar])?;
    let parts = topology(&shapes, &drilled)?;
    let edges = chosen_upright(&parts);
    let round = Rounding { edges, radius: Radius::Constant(3.0), smooth: false };
    let rounded = fillet(&mut shapes, &drilled, &parts, &[round], false)?;
    let round_wire = [wire(feature::Wire::Round(2.0), feature::Beside::On)?];
    let spring = coil(
        &mut shapes,
        &Coil {
            axis: Frame::WORLD,
            borders: &round_wire,
            radius: 8.0,
            size: CoilSize::TurnsPitch { turns: 3.0, pitch: 4.0 },
            taper: 0.0,
            across: Across::Axis,
            left: false,
        },
    )?;
    for body in [&cube, &far, &ball, &ring, &drilled, &rounded, &spring] {
        for limits in [Limits::CARS, Limits::OWN] {
            let checked = weak_spots(&shapes, body, &limits)?;
            assert!(checked.is_sound(), "{checked:?}");
        }
    }
    Ok(())
}

/// The four upright edges of a block.
fn chosen_upright(parts: &body::Topology) -> Vec<u32> {
    let is_upright = |edge: &body::Edge| {
        let way = edge.curve.end_point() - edge.curve.start_point();
        way.x.abs() < 1e-9 && way.y.abs() < 1e-9 && (way.z.abs() - 10.0).abs() < 1e-6 && edge.faces.len() == 2
    };
    (0..parts.edges.len() as u32).filter(|&e| is_upright(&parts.edges[e as usize])).collect()
}

#[test]
fn a_short_edge_above_and_below_the_limit() -> Result<()> {
    for (d, expected) in [(0.009, 3), (0.011, 0)] {
        let mut shapes = Shapes::default();
        let cube = block(&mut shapes, Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0))?;
        let corner = block(&mut shapes, Vec3::new(10.0 - d, 10.0 - d, 10.0 - d), Vec3::new(1.0, 1.0, 1.0))?;
        let body = cut(&shapes, &cube, &[&corner])?;
        let checked = check(&shapes, &body)?;
        // The notch has 9 edges of length d.
        assert_eq!(checked.count(Flaw::ShortEdge), expected * 3, "{d} {checked:?}");
        for (value, point) in found(&checked, Flaw::ShortEdge) {
            assert!((value - d).abs() < 1e-9, "{value}");
            assert!((point - Vec3::new(10.0, 10.0, 10.0)).length() < 0.02, "{point:?}");
        }
    }
    Ok(())
}

#[test]
fn a_narrow_face_above_and_below_the_limit() -> Result<()> {
    for d in [0.009, 0.011] {
        let mut shapes = Shapes::default();
        let cube = block(&mut shapes, Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0))?;
        let step = block(&mut shapes, Vec3::new(-1.0, 10.0 - d, 5.0), Vec3::new(12.0, 1.0, 6.0))?;
        let body = cut(&shapes, &cube, &[&step])?;
        let checked = check(&shapes, &body)?;
        let narrow = found(&checked, Flaw::NarrowFace);
        if d < 0.01 {
            assert_eq!(narrow.len(), 1, "{checked:?}");
            assert!((narrow[0].0 - d).abs() < 1e-8, "{narrow:?}");
            assert!(
                (narrow[0].1.z - 5.0).abs() < 1e-8 && narrow[0].1.y > 10.0 - d && narrow[0].1.y < 10.0,
                "{narrow:?}"
            );
        } else {
            assert!(narrow.is_empty(), "{checked:?}");
        }
    }
    Ok(())
}

#[test]
fn a_hole_that_nearly_reaches_the_side() -> Result<()> {
    for d in [0.009, 0.011] {
        let mut shapes = Shapes::default();
        let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(20.0, 20.0, 5.0))?;
        let end = |z| feature::End { centre: Vec3::new(10.0, 3.0 + d, z), radius: 3.0 };
        let bar = cone(&mut shapes, end(-1.0), end(6.0))?;
        let body = cut(&shapes, &plate, &[&bar])?;
        let checked = check(&shapes, &body)?;
        let near = found(&checked, Flaw::NearItself);
        let together = found(&checked, Flaw::FacesTogether);
        if d < 0.01 {
            // Top and bottom face, and the wall between hole and side.
            assert_eq!((near.len(), together.len()), (2, 1), "{checked:?}");
            for (value, point) in near.iter().chain(&together) {
                assert!((value - d).abs() < 1e-7, "{value}");
                assert!((point.x - 10.0).abs() < 0.05 && point.y < 0.01, "{point:?}");
            }
        } else {
            assert!(checked.is_sound(), "{checked:?}");
        }
    }
    Ok(())
}

#[test]
fn faces_on_each_other_above_and_below_the_limit() -> Result<()> {
    for d in [0.009, 0.011] {
        let mut shapes = Shapes::default();
        let one = block(&mut shapes, Vec3::ZERO, Vec3::new(10.0, 10.0, 5.0))?;
        let two = block(&mut shapes, Vec3::new(2.0, 2.0, 5.0 + d), Vec3::new(5.0, 5.0, 5.0))?;
        let body = join(&shapes, &[&one, &two])?;
        let checked = check(&shapes, &body)?;
        let together = found(&checked, Flaw::FacesTogether);
        if d < 0.01 {
            assert_eq!(together.len(), 1, "{checked:?}");
            assert!((together[0].0 - d).abs() < 1e-9, "{together:?}");
            assert!((together[0].1.z - 5.0).abs() < 0.01 + d, "{together:?}");
        } else {
            assert!(checked.is_sound(), "{checked:?}");
        }
    }
    Ok(())
}

#[test]
fn a_sliver_above_and_below_the_limit() -> Result<()> {
    // Length over width of a face a by b is (a + b)^2 / (a b).
    for (b, is_sliver) in [(0.0995, true), (0.1005, false)] {
        let (shapes, body) = mesh_of(&square(100.0, b))?;
        let checked = check(&shapes, &body)?;
        let slivers = found(&checked, Flaw::Sliver);
        // Only the two faces of 100 by b, the others are 100 by 5 or b by 5.
        assert_eq!(slivers.len(), if is_sliver { 2 } else { 0 }, "{checked:?}");
        for (value, _) in slivers {
            assert!((value - (100.0 + b) * (100.0 + b) / (100.0 * b)).abs() < 1e-6, "{value}");
        }
    }
    Ok(())
}

/// A prism with a corner of this angle at the origin, in radians.
fn wedge(angle: f64) -> Exact {
    let (sin, cos) = angle.sin_cos();
    prism(&[[0.0, 0.0], [10.0, 0.0], [10.0 * cos, 10.0 * sin]], 5.0)
}

#[test]
fn a_knife_edge_above_and_below_the_limit() -> Result<()> {
    for (degrees, is_knife) in [(1.9f64, true), (2.1, false)] {
        let (shapes, body) = mesh_of(&wedge(degrees.to_radians()))?;
        let checked = check(&shapes, &body)?;
        let knives = found(&checked, Flaw::Knife);
        assert_eq!(knives.len(), usize::from(is_knife), "{checked:?}");
        for (value, point) in knives {
            assert!((value - degrees.to_radians()).abs() < 1e-9, "{value}");
            assert!(point.x.abs() < 1e-9 && point.y.abs() < 1e-9, "{point:?}");
        }
    }
    Ok(())
}

/// A prism whose side turns by this angle, in degrees, in one upright edge.
fn turned_side(degrees: f64) -> Exact {
    let (sin, cos) = degrees.to_radians().sin_cos();
    prism(&[[0.0, 0.0], [10.0, 0.0], [10.0 + 10.0 * cos, 10.0 * sin], [0.0, 10.0]], 5.0)
}

#[test]
fn almost_smooth_edges_are_a_list_and_no_fault() -> Result<()> {
    for (degrees, expected) in [(0.05, 0), (1.0, 1), (3.0, 0)] {
        let (shapes, body) = mesh_of(&turned_side(degrees))?;
        let parts = topology(&shapes, &body)?;
        let subject = Subject::new(&shapes, &body, &parts)?;
        let smooth = subject.almost_smooth(&Limits::CARS)?;
        assert_eq!(smooth.len(), expected, "{degrees} {smooth:?}");
        for seam in smooth {
            assert!((seam.kink.kink - degrees.to_radians()).abs() < 1e-9 && seam.gap.gap < 1e-9, "{seam:?}");
            assert!((seam.gap.point.x - 10.0).abs() < 1e-9, "{seam:?}");
        }
        assert!(subject.weak_places(&Limits::CARS)?.is_empty());
    }
    Ok(())
}

#[test]
fn the_angles_of_a_hollow_corner() -> Result<()> {
    let (shapes, body) =
        mesh_of(&prism(&[[0.0, 0.0], [10.0, 0.0], [10.0, 4.0], [4.0, 4.0], [4.0, 10.0], [0.0, 10.0]], 3.0))?;
    let parts = topology(&shapes, &body)?;
    let angles = Subject::new(&shapes, &body, &parts)?.edge_angles(&Limits::CARS)?;
    assert_eq!(angles.len(), 18);
    let hollow: Vec<_> = angles.iter().filter(|a| a.turn == Turn::Hollow).collect();
    assert_eq!(hollow.len(), 1);
    assert!((hollow[0].most - std::f64::consts::FRAC_PI_2).abs() < 1e-9 && (hollow[0].length - 3.0).abs() < 1e-9);
    assert_eq!(angles.iter().filter(|a| a.turn == Turn::Convex).count(), 17);
    Ok(())
}

#[test]
fn the_smallest_and_the_narrowest_as_lists() -> Result<()> {
    let (shapes, body) = mesh_of(&square(20.0, 2.0))?;
    let parts = topology(&shapes, &body)?;
    let subject = Subject::new(&shapes, &body, &parts)?;
    let areas: Vec<f64> = subject.smallest_faces(3).iter().map(|f| f.size).collect();
    assert_eq!(areas.len(), 3);
    for (found, expected) in areas.iter().zip([10.0, 10.0, 40.0]) {
        assert!((found - expected).abs() < 1e-9, "{areas:?}");
    }
    let edges = subject.shortest_edges(5);
    assert!(edges[..4].iter().all(|e| (e.size - 2.0).abs() < 1e-9) && (edges[4].size - 5.0).abs() < 1e-9);
    assert_eq!(subject.shortest_edges(100).len(), 12);
    // A long face counts its widest place; 2 x 5 is no long face: 2 * 10 / 14.
    let narrow = subject.narrowest_faces(2)?;
    assert!((narrow[0].size - 10.0 / 7.0).abs() < 1e-9, "{narrow:?}");
    let top = subject.face_width(1)?;
    assert!((top.width - 2.0).abs() < 1e-9 && (top.mean - 80.0 / 44.0).abs() < 1e-9, "{top:?}");
    assert!(subject.face_width(17).is_err());
    Ok(())
}

#[test]
fn an_open_border_is_one_chain() -> Result<()> {
    let mut shapes = Shapes::default();
    let cube = block(&mut shapes, Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0))?;
    let parts = topology(&shapes, &cube)?;
    let top = parts.faces.iter().position(|f| f.centre.z > 9.0).unwrap();
    let mut open = cube.clone();
    let gone = &parts.faces[top].triangles;
    for &t in gone.iter().rev() {
        open.mesh.triangles.remove(t as usize);
        open.mesh.surfaces.remove(t as usize);
    }
    let checked = check(&shapes, &open)?;
    assert_eq!(checked.count(Flaw::OpenBorder), 1, "{checked:?}");
    let border = &checked.weak[0];
    assert!((border.value - 40.0).abs() < 1e-9 && border.way.first() == border.way.last(), "{border:?}");
    assert!((border.point.z - 10.0).abs() < 1e-9 && checked.unmeasured.is_none(), "{checked:?}");
    // As a surface body it is no fault, and the list has the chain.
    open.solid = false;
    assert!(check(&shapes, &open)?.is_sound());
    let chains = free_borders_of_mesh(&open.mesh);
    assert!(chains.len() == 1 && chains[0].closed && (chains[0].length - 40.0).abs() < 1e-9);
    let parts = topology(&shapes, &open)?;
    let exact = Subject::new(&shapes, &open, &parts)?.free_borders();
    assert!(exact.len() == 1 && exact[0].closed && (exact[0].length - 40.0).abs() < 1e-9, "{exact:?}");
    Ok(())
}

#[test]
fn one_missing_triangle_and_two_holes() -> Result<()> {
    let mut shapes = Shapes::default();
    let cube = block(&mut shapes, Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0))?;
    let mut open = cube.clone();
    open.mesh.triangles.remove(0);
    open.mesh.surfaces.remove(0);
    let checked = check(&shapes, &open)?;
    assert_eq!(checked.count(Flaw::OpenBorder), 1);
    assert!((found(&checked, Flaw::OpenBorder)[0].0 - (20.0 + 200f64.sqrt())).abs() < 1e-9);
    let last = open.mesh.triangles.len() - 1;
    open.mesh.triangles.remove(last);
    open.mesh.surfaces.remove(last);
    assert_eq!(check(&shapes, &open)?.count(Flaw::OpenBorder), 2);
    Ok(())
}

#[test]
fn an_edge_with_three_triangles() -> Result<()> {
    let mut shapes = Shapes::default();
    let cube = block(&mut shapes, Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0))?;
    let mut fin = cube.clone();
    let [a, b, _] = fin.mesh.triangles[0];
    fin.mesh.points.push(Vec3::new(30.0, 30.0, 30.0));
    let tip = fin.mesh.points.len() as u32 - 1;
    fin.mesh.triangles.push([a, b, tip]);
    fin.mesh.surfaces.push(fin.mesh.surfaces[0]);
    let checked = check(&shapes, &fin)?;
    let crowded = found(&checked, Flaw::CrowdedEdge);
    assert_eq!(crowded.len(), 1, "{checked:?}");
    assert_eq!(crowded[0].0, 3.0);
    let middle = (fin.mesh.points[a as usize] + fin.mesh.points[b as usize]) * 0.5;
    assert!((crowded[0].1 - middle).length() < 1e-9);
    assert!(checked.count(Flaw::OpenBorder) == 1);
    Ok(())
}

#[test]
fn turned_triangles_and_a_body_inside_out() -> Result<()> {
    let mut shapes = Shapes::default();
    let cube = block(&mut shapes, Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0))?;
    let mut one = cube.clone();
    one.mesh.triangles[3].swap(1, 2);
    let checked = check(&shapes, &one)?;
    assert_eq!(found(&checked, Flaw::TurnedTriangles).len(), 1, "{checked:?}");
    assert_eq!(found(&checked, Flaw::TurnedTriangles)[0].0, 1.0);
    let mut inside = cube.clone();
    inside.mesh.triangles.iter_mut().for_each(|t| t.swap(1, 2));
    let checked = check(&shapes, &inside)?;
    assert_eq!(found(&checked, Flaw::TurnedFace).len(), 1, "{checked:?}");
    assert!((found(&checked, Flaw::TurnedFace)[0].0 - 1000.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn a_flat_triangle_and_a_number_that_is_not_finite() -> Result<()> {
    let shapes = {
        let mut shapes = Shapes::default();
        shapes.number(Surface::Plane { frame: Frame::WORLD });
        shapes
    };
    for (height, is_flat) in [(1e-10, true), (1e-8, false)] {
        let points = vec![Vec3::ZERO, Vec3::X * 10.0, Vec3::new(5.0, height, 0.0)];
        let body = Body { mesh: Mesh { points, triangles: vec![[0, 1, 2]], surfaces: vec![0] }, solid: false };
        let checked = check(&shapes, &body)?;
        assert_eq!(checked.count(Flaw::FlatTriangle), usize::from(is_flat), "{checked:?}");
    }
    let points = vec![Vec3::ZERO, Vec3::X * 10.0, Vec3::new(f64::NAN, 0.0, 0.0), Vec3::Y * 10.0];
    let body = Body { mesh: Mesh { points, triangles: vec![[0, 1, 2], [0, 1, 3]], surfaces: vec![0, 0] }, solid: true };
    let checked = check(&shapes, &body)?;
    assert_eq!(found(&checked, Flaw::NotFinite)[0].0, 1.0);
    assert!(found(&checked, Flaw::NotFinite)[0].1.is_finite());
    Ok(())
}

#[test]
fn wrong_input_is_refused() -> Result<()> {
    let mut shapes = Shapes::default();
    let empty = Body { mesh: Mesh::default(), solid: true };
    assert!(check(&shapes, &empty).is_err());
    let cube = block(&mut shapes, Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0))?;
    for limits in [Limits { gap: -1.0, ..Limits::CARS }, Limits { kink: f64::NAN, ..Limits::CARS }] {
        assert!(weak_spots(&shapes, &cube, &limits).is_err());
        assert!(weak_spots_exact(&square(1.0, 1.0), &limits).is_err());
    }
    let mut bad = cube.clone();
    bad.mesh.triangles[0][0] = 999;
    assert!(check(&shapes, &bad).is_err());
    // Without the surfaces nothing is measured but the triangles are looked at.
    let checked = check(&Shapes::default(), &cube)?;
    assert!(checked.unmeasured.is_some() && checked.weak.is_empty() && !checked.is_sound());
    let mut broken = square(1.0, 1.0);
    broken.edges[0].start = 99;
    assert!(weak_spots_exact(&broken, &Limits::CARS).is_err());
    assert!(free_borders_exact(&broken).is_err());
    Ok(())
}

#[test]
fn the_exact_faces_of_a_sound_prism() -> Result<()> {
    for body in [square(10.0, 10.0), wedge(0.3), turned_side(30.0)] {
        for limits in [Limits::CARS, Limits::OWN] {
            let checked = weak_spots_exact(&body, &limits)?;
            assert!(checked.is_sound(), "{checked:?}");
        }
        assert!(free_borders_exact(&body)?.is_empty());
    }
    Ok(())
}

#[test]
fn a_corner_beside_the_end_of_its_edges() -> Result<()> {
    for (d, expected) in [(0.009, 0), (0.011, 3)] {
        let mut body = square(10.0, 10.0);
        body.corners[0].x -= d;
        let checked = weak_spots_exact(&body, &Limits::CARS)?;
        assert_eq!(checked.count(Flaw::CornerGap), expected, "{d} {checked:?}");
        for (value, point) in found(&checked, Flaw::CornerGap) {
            assert!((value - d).abs() < 1e-12 && point.length() < 1e-12);
        }
        // Ten times as strict, both are found.
        assert_eq!(weak_spots_exact(&body, &Limits::OWN)?.count(Flaw::CornerGap), 3);
    }
    Ok(())
}

#[test]
fn an_edge_off_its_face() -> Result<()> {
    for d in [0.009, 0.011] {
        let mut body = square(10.0, 10.0);
        // The bottom edge along x sinks below the bottom face and leaves the front face in place.
        body.edges[0].curve = line(Vec3::new(0.0, 0.0, -d), Vec3::new(10.0, 0.0, -d));
        let checked = weak_spots_exact(&body, &Limits::CARS)?;
        let gaps = found(&checked, Flaw::Gap);
        if d < 0.01 {
            assert!(gaps.is_empty(), "{checked:?}");
        } else {
            assert_eq!(gaps.len(), 1, "{checked:?}");
            assert!((gaps[0].0 - d).abs() < 1e-12 && (gaps[0].1.z + d).abs() < 1e-12);
        }
    }
    Ok(())
}

#[test]
fn open_crowded_turned_and_unclosed_exact_faces() -> Result<()> {
    let mut open = square(10.0, 20.0);
    open.faces.remove(1);
    let checked = weak_spots_exact(&open, &Limits::CARS)?;
    assert_eq!(checked.count(Flaw::OpenBorder), 4, "{checked:?}");
    let chains = free_borders_exact(&open)?;
    assert!(chains.len() == 1 && chains[0].closed && (chains[0].length - 60.0).abs() < 1e-12, "{chains:?}");
    open.solid = false;
    assert!(weak_spots_exact(&open, &Limits::CARS)?.is_sound());

    let mut twice = square(10.0, 10.0);
    let extra = twice.faces[1].clone();
    twice.faces.push(extra);
    let checked = weak_spots_exact(&twice, &Limits::CARS)?;
    assert_eq!(checked.count(Flaw::CrowdedEdge), 4, "{checked:?}");
    assert_eq!(found(&checked, Flaw::CrowdedEdge)[0].0, 3.0);

    let mut turned = square(10.0, 10.0);
    turned.faces[1].flipped = true;
    // Its loop goes clockwise seen from the outside that it now claims: 100 mm2.
    let checked = weak_spots_exact(&turned, &Limits::CARS)?;
    assert_eq!(checked.count(Flaw::TurnedFace), 1, "{checked:?}");
    assert!((found(&checked, Flaw::TurnedFace)[0].0 - 100.0).abs() < 1e-9);
    // Walked the other way round, its four edges are walked twice the same way, too.
    if let Loop::Edges(sides) = &mut turned.faces[1].loops[0] {
        sides.reverse();
        sides.iter_mut().for_each(|side| side.forward = !side.forward);
    }
    assert_eq!(weak_spots_exact(&turned, &Limits::CARS)?.count(Flaw::TurnedFace), 4);

    let mut unclosed = square(10.0, 10.0);
    if let Loop::Edges(sides) = &mut unclosed.faces[1].loops[0] {
        sides.swap(1, 2);
    }
    let checked = weak_spots_exact(&unclosed, &Limits::CARS)?;
    assert!(checked.count(Flaw::OpenLoop) > 0, "{checked:?}");
    // A side of the top face, then its diagonal.
    let jumps = found(&checked, Flaw::OpenLoop);
    assert!(
        jumps.iter().all(|(value, _)| (value - 10.0).abs() < 1e-9 || (value - 200f64.sqrt()).abs() < 1e-9),
        "{jumps:?}"
    );
    Ok(())
}

#[test]
fn short_and_narrow_exact_faces() -> Result<()> {
    for (d, is_small) in [(0.009, true), (0.011, false)] {
        let checked = weak_spots_exact(&square(10.0, d), &Limits::CARS)?;
        assert_eq!(checked.count(Flaw::ShortEdge), if is_small { 4 } else { 0 }, "{checked:?}");
        // Bottom, top and the two ends are d wide.
        assert_eq!(checked.count(Flaw::NarrowFace), if is_small { 4 } else { 0 }, "{checked:?}");
        for (value, _) in found(&checked, Flaw::NarrowFace) {
            assert!((value - d).abs() < 1e-9, "{value}");
        }
    }
    Ok(())
}

/// A surface body: one face on a spline surface of two flat pieces that fold by `angle` radians at x = 10.
fn folded(angle: f64) -> Exact {
    let (sin, cos) = angle.sin_cos();
    let far = Vec3::new(10.0 + 10.0 * cos, 0.0, 10.0 * sin);
    let points = vec![Vec3::ZERO, Vec3::Y * 5.0, Vec3::X * 10.0, Vec3::new(10.0, 5.0, 0.0), far, far + Vec3::Y * 5.0];
    let surface = SplineSurface {
        degree_u: 1,
        degree_v: 1,
        knots_u: vec![0.0, 0.0, 1.0, 2.0, 2.0],
        knots_v: vec![0.0, 0.0, 1.0, 1.0],
        points: points.clone(),
        weights: Vec::new(),
    };
    let polyline = |through: [usize; 3]| Segment {
        curve: Curve::Spline(Arc::new(Spline {
            degree: 1,
            knots: vec![0.0, 0.0, 1.0, 2.0, 2.0],
            points: through.iter().map(|&i| points[i]).collect(),
            weights: Vec::new(),
        })),
        start: 0.0,
        end: 2.0,
    };
    let mut body = Exact { corners: vec![points[0], points[4], points[5], points[1]], ..Exact::default() };
    body.edges = vec![
        Edge { curve: polyline([0, 2, 4]), start: 0, end: 1 },
        Edge { curve: line(points[4], points[5]), start: 1, end: 2 },
        Edge { curve: polyline([1, 3, 5]), start: 3, end: 2 },
        Edge { curve: line(points[0], points[1]), start: 0, end: 3 },
    ];
    let walk = [(0, true), (1, true), (2, false), (3, false)];
    body.faces = vec![Face {
        name: String::new(),
        color: None,
        surface: Surface::Spline(Arc::new(surface)),
        flipped: false,
        loops: vec![Loop::Edges(walk.iter().map(|&(edge, forward)| Side { edge, forward }).collect())],
    }];
    body.shells = vec![Shell { closed: false, faces: vec![0] }];
    body
}

#[test]
fn a_kink_inside_a_curve_and_a_surface() -> Result<()> {
    for (degrees, expected) in [(1.9f64, 0), (2.1, 1)] {
        let exact = folded(degrees.to_radians());
        let checked = weak_spots_exact(&exact, &Limits::CARS)?;
        // Two border curves and the surface have the kink.
        assert_eq!(checked.count(Flaw::Kink), 3 * expected, "{checked:?}");
        for (value, point) in found(&checked, Flaw::Kink) {
            assert!((value - degrees.to_radians()).abs() < 1e-6 && (point.x - 10.0).abs() < 1e-6, "{point:?}");
        }
        assert_eq!(weak_spots_exact(&exact, &Limits::OWN)?.count(Flaw::Kink), 3);
        let (shapes, body) = mesh_of(&exact)?;
        let checked = check(&shapes, &body)?;
        assert!(checked.count(Flaw::Kink) >= expected, "{checked:?}");
        assert_eq!(checked.count(Flaw::Kink) > 0, expected > 0, "{checked:?}");
    }
    Ok(())
}

#[test]
fn a_curve_that_comes_back_to_itself() -> Result<()> {
    for (d, is_near) in [(0.009, true), (0.011, false)] {
        // A hairpin: out along x, a bend, back d beside the way out.
        let points = vec![Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0), Vec3::new(10.0, d, 0.0), Vec3::new(0.0, d, 0.0)];
        let spline = Spline { degree: 1, knots: vec![0.0, 0.0, 1.0, 2.0, 3.0, 3.0], points, weights: Vec::new() };
        let curve = Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 3.0 };
        let body = Exact {
            corners: vec![Vec3::ZERO, Vec3::new(0.0, d, 0.0)],
            edges: vec![Edge { curve, start: 0, end: 1 }],
            ..Exact::default()
        };
        let checked = weak_spots_exact(&body, &Limits::CARS)?;
        assert_eq!(checked.count(Flaw::NearItself), usize::from(is_near), "{checked:?}");
        for (value, _) in found(&checked, Flaw::NearItself) {
            assert!((value - d).abs() < 1e-9, "{value}");
        }
    }
    Ok(())
}

#[test]
fn an_edge_off_its_face_in_a_rounded_body() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(20.0, 20.0, 10.0))?;
    let parts = topology(&shapes, &plate)?;
    let round = Rounding { edges: chosen_upright(&parts), radius: Radius::Constant(3.0), smooth: false };
    let rounded = fillet(&mut shapes, &plate, &parts, &[round], false)?;
    assert!(check(&shapes, &rounded)?.is_sound());
    let stored = shapes.borders.len();
    assert!(stored > 0, "a rounding stores where it touches");
    let mut moved_one = shapes.clone();
    for border in &mut moved_one.borders {
        if let Curve::Line { origin, .. } = &mut border.curve.curve {
            *origin = *origin + Vec3::new(0.003, 0.003, 0.0);
        }
    }
    // The stored lines where face and rounding touch now lie 0.003 to 0.0043 beside them.
    let checked = weak_spots(&moved_one, &rounded, &Limits::OWN)?;
    assert!(checked.count(Flaw::Gap) > 0, "{checked:?}");
    assert!(found(&checked, Flaw::Gap).iter().all(|(value, _)| *value >= 0.001 && *value < 0.0045), "{checked:?}");
    assert_eq!(weak_spots(&moved_one, &rounded, &Limits::CARS)?.count(Flaw::Gap), 0);
    Ok(())
}

#[test]
fn a_thin_wall_far_from_the_origin() -> Result<()> {
    let mut shapes = Shapes::default();
    let at = Vec3::new(1e5, 1e5, -1e5);
    let one = block(&mut shapes, at, Vec3::new(10.0, 10.0, 5.0))?;
    let two = block(&mut shapes, at + Vec3::new(2.0, 2.0, 5.008), Vec3::new(5.0, 5.0, 5.0))?;
    let body = join(&shapes, &[&one, &two])?;
    let checked = check(&shapes, &body)?;
    let together = found(&checked, Flaw::FacesTogether);
    assert!(together.len() == 1 && (together[0].0 - 0.008).abs() < 1e-7, "{checked:?}");
    Ok(())
}

#[test]
fn a_tiny_cube_is_all_short_edges_and_no_area_is_lost() -> Result<()> {
    let checked =
        weak_spots_exact(&prism(&[[0.0, 0.0], [0.005, 0.0], [0.005, 0.005], [0.0, 0.005]], 0.005), &Limits::CARS)?;
    assert_eq!(checked.count(Flaw::ShortEdge), 12, "{checked:?}");
    assert_eq!(checked.count(Flaw::NarrowFace), 6);
    Ok(())
}
