// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How faces go on into each other along their edges, and the stripes that show it, against formulas.

mod help;

use body::{Body, Shapes, topology};
use feature::{Radius, Rounding, fillet};
use geom::Surface;
use help::*;
use inspect::{Level, Seam, Smooth, Stripes, Subject};
use num::{Fault, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Whether the edge of a seam runs along z.
fn along_z(subject: &Subject, seam: &Seam) -> bool {
    let curve = &subject.topology().edges[seam.edge as usize].curve;
    (curve.end_point().z - curve.start_point().z).abs() > 1.0
}

fn levels(seams: &[Seam]) -> [usize; 4] {
    let mut counts = [0; 4];
    for seam in seams {
        counts[match seam.level(&Smooth::default()) {
            Level::Apart => 0,
            Level::Meets => 1,
            Level::Tangent => 2,
            Level::Bends => 3,
        }] += 1;
    }
    counts
}

#[test]
fn the_edges_of_a_cube_meet() -> Result<()> {
    let cube = made(|s| block(s, Vec3::ZERO, v(10.0, 20.0, 30.0)))?;
    let subject = cube.subject()?;
    let seams = subject.seams()?;
    assert_eq!(levels(&seams), [0, 12, 0, 0]);
    for seam in &seams {
        assert!((seam.kink.kink - FRAC_PI_2).abs() < 1e-12 && (seam.least_kink.kink - FRAC_PI_2).abs() < 1e-12);
        assert!((seam.kink.fold - FRAC_PI_2).abs() < 1e-12, "convex: {seam:?}");
        assert!(seam.gap.gap < 1e-12);
    }
    Ok(())
}

#[test]
fn folds_tell_hollow_from_convex_with_slopes() -> Result<()> {
    // A V cut of 90 degrees in a plate.
    let groove = made(|s| {
        let plate = block(s, v(-20.0, -10.0, 0.0), v(20.0, 0.0, 30.0))?;
        let cut = prism(s, &[polygon(&[[0.0, -6.0], [8.0, 2.0], [-8.0, 2.0]])], -1.0, 31.0)?;
        without(s, &plate, &[&cut])
    })?;
    let subject = groove.subject()?;
    let seams = subject.seams()?;
    let mut hollow = 0;
    for seam in &seams {
        if !along_z(&subject, seam) {
            continue;
        }
        let at = seam.kink.point;
        if (at.x.abs() < 1e-6) && (at.y + 6.0).abs() < 1e-6 {
            // The bottom of the V: the two sides meet at 90 degrees, hollow.
            assert!((seam.kink.fold + FRAC_PI_2).abs() < 1e-9, "{seam:?}");
            hollow += 1;
        } else if (at.y).abs() < 1e-6 && at.x.abs() > 1.0 && at.x.abs() < 7.0 {
            // Its rims: 135 degrees of material, a fold of 45 degrees.
            assert!((seam.kink.fold - FRAC_PI_4).abs() < 1e-9, "{seam:?}");
        }
    }
    assert_eq!(hollow, 1);
    Ok(())
}

#[test]
fn a_hole_in_a_plate_and_its_closed_edges() -> Result<()> {
    let part = made(|s| {
        let plate = block(s, v(0.0, 0.0, 0.0), v(30.0, 30.0, 5.0))?;
        let drill = prism(s, &[circle([15.0, 15.0], 6.0, false)], -1.0, 6.0)?;
        without(s, &plate, &[&drill])
    })?;
    let subject = part.subject()?;
    let seams = subject.seams()?;
    let rims: Vec<_> =
        seams.iter().filter(|seam| (seam.kink.point - v(15.0, 15.0, seam.kink.point.z)).length() < 6.1).collect();
    assert!(!rims.is_empty());
    for seam in rims {
        // The wall of the hole meets the plate in a right angle that is convex.
        assert!((seam.kink.kink - FRAC_PI_2).abs() < 1e-9, "{seam:?}");
        assert!(seam.kink.fold > 0.0, "{seam:?}");
        assert!((seam.least_kink.kink - FRAC_PI_2).abs() < 1e-9);
    }
    Ok(())
}

/// A block with a step of which the upper edge is rounded with 4 mm.
fn stepped(shapes: &mut Shapes) -> Result<Body> {
    let foot = block(shapes, Vec3::ZERO, v(40.0, 30.0, 10.0))?;
    let step = block(shapes, Vec3::ZERO, v(20.0, 30.0, 25.0))?;
    let sharp = body::join(shapes, &[&foot, &step])?;
    let faces = topology(shapes, &sharp)?;
    let top = |edge: &body::Edge| {
        let (a, b) = (edge.curve.start_point(), edge.curve.end_point());
        a.x == 20.0 && b.x == 20.0 && a.z == 25.0 && b.z == 25.0
    };
    let edge = faces.edges.iter().position(top).expect("the upper edge") as u32;
    let rounding = Rounding { edges: vec![edge], radius: Radius::Constant(4.0), smooth: false };
    fillet(shapes, &sharp, &faces, &[rounding], false)
}

#[test]
fn a_rounding_is_tangent() -> Result<()> {
    let part = made(stepped)?;
    let subject = part.subject()?;
    let joins: Vec<Seam> = subject.seams()?.into_iter().filter(|seam| seam.kink.kink < 0.01).collect();
    assert_eq!(joins.len(), 2);
    for seam in &joins {
        assert!(seam.gap.gap < 1e-6 && seam.kink.kink < 1e-7, "{seam:?}");
        assert_eq!(seam.level(&Smooth::default()), Level::Tangent);
        // The bend jumps from 0 to 1 / 4 mm.
        let jump = seam.jump.expect("bends").jump().expect("bends");
        assert!((jump - 0.25).abs() < 1e-9, "{jump}");
        assert_eq!(seam.level(&Smooth { jump: 0.26, ..Smooth::default() }), Level::Bends);
    }
    Ok(())
}

#[test]
fn a_planted_gap_and_a_planted_kink() -> Result<()> {
    let mut part = made(stepped)?;
    // The number of the surface of the flat face at x = 20.
    let number = part
        .shapes
        .surfaces
        .iter()
        .position(
            |surface| matches!(surface, Surface::Plane { frame } if frame.origin.x == 20.0 && frame.z.x.abs() > 0.5),
        )
        .expect("the wall of the step");
    let shift = |surface: &Surface, by: Vec3| {
        let Surface::Plane { frame } = surface else { panic!("a plane") };
        let mut frame = *frame;
        frame.origin = frame.origin + by;
        Surface::Plane { frame }
    };
    let before = part.shapes.surfaces[number].clone();
    for offset in [0.0005, 0.002, 0.05] {
        part.shapes.surfaces[number] = shift(&before, v(offset, 0.0, 0.0));
        let subject = part.subject()?;
        let gaps: Vec<Seam> = subject
            .seams()?
            .into_iter()
            .filter(|seam| seam.faces.iter().any(|&face| part.faces.faces[face as usize].surface as usize == number))
            .collect();
        assert!(!gaps.is_empty());
        for seam in gaps {
            assert!((seam.gap.gap - offset).abs() < 1e-9, "{offset} {seam:?}");
            let apart = offset > Smooth::default().gap;
            assert_eq!(seam.level(&Smooth::default()) == Level::Apart, apart);
        }
    }
    // Turn the plane by one degree about its line at z = 10: a kink of one degree against the face beside it.
    let Surface::Plane { frame } = &before else { panic!("a plane") };
    let tilt = 1f64.to_radians();
    let normal = v(tilt.cos(), 0.0, tilt.sin()) * frame.z.x.signum();
    let turned = geom::Frame::around(v(20.0, 0.0, 10.0), normal).expect("a frame");
    part.shapes.surfaces[number] = Surface::Plane { frame: turned };
    let subject = part.subject()?;
    let worst = subject.seams()?.into_iter().map(|seam| seam.kink.kink).filter(|kink| *kink < 0.1).fold(0.0, f64::max);
    assert!((worst - tilt).abs() < 1e-9, "{worst}");
    Ok(())
}

#[test]
fn borders_are_refused_where_there_are_none() -> Result<()> {
    let cube = made(|s| block(s, Vec3::ZERO, v(10.0, 10.0, 10.0)))?;
    let subject = cube.subject()?;
    let edge = &subject.topology().edges[0].curve;
    let (start, end) = (edge.start, edge.end);
    subject.border(0, 0.5 * (start + end))?;
    for t in [start - 1.0, end + 1.0, f64::NAN] {
        assert_eq!(subject.border(0, t).unwrap_err().fault, Fault::Argument, "{t}");
    }
    assert_eq!(subject.border(99, 0.0).unwrap_err().fault, Fault::Argument);
    assert_eq!(subject.seam(99).unwrap_err().fault, Fault::Argument);
    // A surface body has free borders.
    let mut shapes = Shapes::default();
    let sheet = feature::extrude(
        &mut shapes,
        &feature::Extrude {
            place: geom::Frame::WORLD,
            borders: &[polygon(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]])],
            start: 0.0,
            end: 5.0,
            taper: [0.0; 2],
            solid: false,
        },
    )?;
    let faces = topology(&shapes, &sheet)?;
    let subject = Subject::new(&shapes, &sheet, &faces)?;
    let free = faces.edges.iter().position(|edge| edge.faces.len() == 1).expect("a free border") as u32;
    assert_eq!(subject.seam(free).unwrap_err().fault, Fault::Refused);
    // The other edges still have their seams.
    assert!(!subject.seams()?.is_empty());
    Ok(())
}

#[test]
fn the_seams_of_round_bodies_and_the_tip_of_a_cone() -> Result<()> {
    let rod = made(|s| prism(s, &[ellipse(10.0, 4.0)], 0.0, 10.0))?;
    let subject = rod.subject()?;
    for seam in subject.seams()? {
        let flat = seam.faces[0] != seam.faces[1];
        assert_eq!(seam.level(&Smooth::default()), if flat { Level::Meets } else { Level::Bends }, "{seam:?}");
        if flat {
            assert!((seam.kink.kink - FRAC_PI_2).abs() < 1e-9 && seam.kink.gap < 1e-6);
        }
    }
    let tip = made(|s| {
        let end = |z: f64, radius: f64| feature::End { centre: v(0.0, 0.0, z), radius };
        feature::cone(s, end(0.0, 6.0), end(8.0, 0.0))
    })?;
    let subject = tip.subject()?;
    for seam in subject.seams()? {
        // The wall leans by atan(6 / 8) against the axis, so the edge with the base folds by 90 degrees and that angle.
        if seam.faces[0] != seam.faces[1] {
            let lean = (6.0f64 / 8.0).atan();
            assert!((seam.kink.kink - (FRAC_PI_2 + lean)).abs() < 1e-9, "{seam:?}");
        }
    }
    Ok(())
}

#[test]
fn a_spline_wall_beside_a_plane() -> Result<()> {
    // A plate whose one side is a half ellipse from (10, 0) to (-10, 0): the flat sides meet it in right angles.
    let half = made(|s| {
        let frame = geom::Frame::WORLD;
        let curve = geom::Curve::Ellipse { frame, major: 10.0, minor: 4.0 };
        let border =
            vec![(0, geom::Segment { curve, start: 0.0, end: PI }), (1, line(v(-10.0, 0.0, 0.0), v(10.0, 0.0, 0.0)))];
        prism(s, &[border], 0.0, 6.0)
    })?;
    let subject = half.subject()?;
    for seam in subject.seams()? {
        assert!(seam.gap.gap < 1e-6);
        assert!((seam.kink.kink - FRAC_PI_2).abs() < 1e-9, "{seam:?}");
    }
    Ok(())
}

#[test]
fn stripes_on_a_plane_and_across_a_kink() -> Result<()> {
    let cube = made(|s| block(s, Vec3::ZERO, v(10.0, 10.0, 10.0)))?;
    let subject = cube.subject()?;
    let top = spot(&subject, v(5.0, 5.0, 10.0), Vec3::Z)?;
    // Looking straight down on a mirror the look comes back up: 90 degrees from a pole along x.
    let stripes = Stripes { eye: Vec3::Z, axis: Vec3::X, count: 12.0 };
    assert!((stripes.at(&top)? - 6.0).abs() < 1e-12);
    // A pole along the eye: the look comes back towards the pole against the axis at count stripes.
    let along = Stripes { axis: Vec3::Z, ..stripes };
    assert!((along.at(&top)? - 12.0).abs() < 1e-12);
    let against = Stripes { axis: -Vec3::Z, ..stripes };
    assert!(against.at(&top)?.abs() < 1e-12);
    // A side face mirrors the look to the opposite direction: 0 stripes against the other pole.
    let side = spot(&subject, v(10.0, 5.0, 5.0), Vec3::X)?;
    assert!((along.at(&side)? - 0.0).abs() < 1e-12);
    for bad in [Stripes { count: f64::INFINITY, ..stripes }, Stripes { eye: Vec3::ZERO, ..stripes }] {
        assert_eq!(bad.at(&top).unwrap_err().fault, Fault::Argument);
    }
    Ok(())
}

#[test]
fn stripes_on_a_cylinder_follow_the_double_angle() -> Result<()> {
    let rod = made(|s| prism(s, &[circle([0.0, 0.0], 5.0, false)], 0.0, 20.0))?;
    let subject = rod.subject()?;
    let stripes = Stripes { eye: Vec3::X, axis: Vec3::Y, count: 10.0 };
    for angle in [-1.2f64, -0.4, 0.0, 0.3, 1.1] {
        let spot = spot(&subject, v(5.0 * angle.cos(), 5.0 * angle.sin(), 10.0), v(angle.cos(), angle.sin(), 0.0))?;
        // The mirrored look points at 2 a from x; the pole against y is at -90 degrees.
        let expected = 10.0 * (FRAC_PI_2 + 2.0 * angle) / PI;
        let expected = if expected < 0.0 {
            -expected
        } else if expected > 10.0 {
            20.0 - expected
        } else {
            expected
        };
        assert!((stripes.at(&spot)? - expected).abs() < 1e-9, "{angle}");
    }
    Ok(())
}

#[test]
fn a_sharp_knife_edge() -> Result<()> {
    // A blade with 10 degrees at its edge: the normals of its faces differ by 170 degrees.
    let angle: f64 = 10f64.to_radians();
    let blade = made(|s| prism(s, &[polygon(&[[0.0, 0.0], [20.0, 0.0], [20.0, 20.0 * angle.tan()]])], 0.0, 5.0))?;
    let subject = blade.subject()?;
    let at_tip = |seam: &Seam| along_z(&subject, seam) && seam.kink.point.x.abs() < 1e-6;
    let edge = subject.seams()?.into_iter().find(at_tip).expect("the edge");
    assert!((edge.kink.kink - (PI - angle)).abs() < 1e-9, "{edge:?}");
    assert!((edge.kink.fold - (PI - angle)).abs() < 1e-9);
    Ok(())
}

#[test]
fn a_rounded_end_of_a_rod_is_a_ring_surface() -> Result<()> {
    let part = made(|s| {
        let rod = prism(s, &[circle([0.0, 0.0], 8.0, false)], 0.0, 20.0)?;
        let faces = topology(s, &rod)?;
        let top = faces.edges.iter().position(|edge| edge.curve.start_point().z > 19.0).expect("the rim");
        let rounding = Rounding { edges: vec![top as u32], radius: Radius::Constant(2.0), smooth: false };
        fillet(s, &rod, &faces, &[rounding], false)
    })?;
    let subject = part.subject()?;
    let joins: Vec<Seam> =
        subject.seams()?.into_iter().filter(|seam| seam.faces[0] != seam.faces[1] && seam.kink.kink < 0.01).collect();
    assert_eq!(joins.len(), 2);
    for seam in joins {
        assert!(seam.gap.gap < 1e-6 && seam.kink.kink < 1e-6, "{seam:?}");
        let jump = seam.jump.expect("bends").jump().expect("bends");
        assert!((jump - 0.5).abs() < 1e-6, "{seam:?}");
        assert_eq!(seam.level(&Smooth::default()), Level::Tangent);
    }
    Ok(())
}
