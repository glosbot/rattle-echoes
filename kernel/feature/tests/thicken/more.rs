// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Copies of surface bodies and of faces at a distance, and what else the notes of faults had.

use crate::inputs::*;
use crate::measured::{from_areas, near, steiner, thick};
use body::{Body, Shapes, measure, topology};
use feature::surface::{Cutter, Keep, trim};
use feature::{offset, offset_face};
use geom::{Curve, CurveEnd, Ends, Fair, Frame, Segment, Spline, SplineSurface, Surface, Way, fairest};
use num::{Fault, Matrix, Vec3};
use std::f64::consts::PI;
use std::time::Instant;

fn copy((shapes, sheet): &Sheet, distance: f64) -> Sheet {
    let mut shapes = shapes.clone();
    let parts = topology(&shapes, sheet).expect("faces");
    let all: Vec<u32> = (0..parts.faces.len() as u32).collect();
    let start = Instant::now();
    let made = offset(&mut shapes, sheet, &parts, &all, distance).expect("a copy");
    println!("  a copy of {} triangles after {:.2?}", made.mesh.triangles.len(), start.elapsed());
    (shapes, made)
}

fn area((shapes, sheet): &Sheet) -> f64 {
    measure(shapes, sheet).expect("an area").area
}

#[test]
fn the_wave_with_few_points() {
    let (shapes, sheet) = wave();
    let Surface::Spline(net) = &shapes.surfaces[sheet.mesh.surfaces[0] as usize] else { panic!("no spline") };
    for t in [1.5, -1.5] {
        let made = thick(&shapes, &sheet, t, false).expect("a thick wave");
        near(made.volume, steiner(net, [t.min(0.0), t.max(0.0)]), 1e-6);
    }
}

#[test]
fn a_loft_of_arches_and_a_hull_move_to_both_sides() {
    let arches = whole(&arches());
    let hull = hull();
    for (sheet, by) in [(&arches, 3.0), (&arches, 6.0), (&hull, 5.0), (&hull, 3.0)] {
        // The area at a distance s is A - 2 M s + K s²; the volumes to s and to -s have M and K, too
        let volume = |t: f64| thick(&sheet.0, &sheet.1, t, false).expect("a thick sheet").volume;
        let (out, back) = (area(&copy(sheet, by)), area(&copy(sheet, -by)));
        let whole = area(sheet);
        let simpson = by / 3.0 * (back + 4.0 * whole + out);
        near(volume(by) + volume(-by), simpson, 1e-6);
    }
}

#[test]
fn a_bent_pipe_moves_outwards() {
    let length = 100.0 * PI / 2.0 + 260.0;
    near(area(&copy(&bend(), 22.0)), 2.0 * PI * 46.0 * length, 1e-6);
}

#[test]
fn a_sector_of_a_cone_moves_to_both_sides() {
    // The parallel cone goes as far along its lines as the old one, moved: from the tip on by t / tan(half angle)
    for t in [1.2, -1.2] {
        let half_angle = PI / 6.0;
        let slant = 36.0 + t / half_angle.tan();
        near(area(&copy(&sector(), t)), PI / 4.0 * half_angle.sin() * slant * slant, 1e-6);
    }
}

#[test]
fn a_bonnet_with_its_nose_cut_anywhere() {
    for nose in [0.05, 0.12, 0.2] {
        let net = bonnet().piece((0.0, 1.0), (nose, 1.0));
        let (shapes, sheet) = whole(&net);
        near(thick(&shapes, &sheet, 2.0, false).expect("a thick bonnet").volume, steiner(&net, [0.0, 2.0]), 1e-6);
    }
}

/// The area between the lines x = 2.5 and x = 272.5 below a curve moved along its normals, the second coordinate up.
fn below(curve: &Spline, by: f64) -> f64 {
    let place = |t: f64| {
        let [p, way, _] = curve.derivatives(t);
        let up = Vec3::new(-way.y, way.x, 0.0).unit().expect("a direction");
        p + up * by
    };
    let mut sum = 0.0;
    let count = 400_000;
    let mut last = place(0.0);
    for i in 1..=count {
        let next = place(4.0 * f64::from(i) / f64::from(count));
        let (from, to) = (last.x.clamp(2.5, 272.5), next.x.clamp(2.5, 272.5));
        if to > from {
            let high = |x: f64| last.y + (next.y - last.y) * (x - last.x) / (next.x - last.x);
            sum += (to - from) * (high(from) + high(to)) / 2.0;
        }
        last = next;
    }
    sum
}

#[test]
fn a_free_face_of_four_pieces_is_pushed() {
    let (shapes, block, curve): (Shapes, Body, Spline) = saddle_block();
    let parts = topology(&shapes, &block).expect("faces");
    let is_free = |face: &body::Face| matches!(shapes.surfaces[face.surface as usize], Surface::Spline(_));
    let top = parts.faces.iter().position(is_free).expect("a free face") as u32;
    let bottom = 270.0 * 30.0;
    near(measure(&shapes, &block).expect("a volume").volume, 144.0 * (below(&curve, 0.0) - bottom), 1e-7);
    for by in [9.0, -3.0] {
        let mut shapes = shapes.clone();
        let start = Instant::now();
        let made = offset_face(&mut shapes, &block, &parts, &[(top, by)]).expect("a pushed face");
        println!("  pushed after {:.2?}", start.elapsed());
        near(measure(&shapes, &made).expect("a volume").volume, 144.0 * (below(&curve, by) - bottom), 1e-6);
    }
}

/// Every whole length: one of 60 mm had once never been filled with triangles.
#[test]
fn smooth_patches_in_oval_holes_of_all_sizes() {
    for length in (42..=66).step_by(3) {
        let start = Instant::now();
        let sheet = mirror(f64::from(length));
        println!("  {length} mm: {} triangles after {:.2?}", sheet.1.mesh.triangles.len(), start.elapsed());
        copy(&sheet, 1.0);
    }
}

#[test]
fn a_hull_that_has_moved_is_cut_across() {
    let (mut shapes, moved) = copy(&hull(), 5.0);
    let plane = Frame { origin: at(90.0, 0.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let cutter = [Cutter::Plane(&plane)];
    let mut parts = [0.0; 2];
    for (part, keep) in parts.iter_mut().zip([Keep::Front, Keep::Back]) {
        let start = Instant::now();
        let half = trim(&mut shapes, &moved, &cutter, &keep).expect("a part of a hull");
        println!("  cut after {:.2?}", start.elapsed());
        *part = measure(&shapes, &half).expect("an area").area;
    }
    near(parts[0] + parts[1], measure(&shapes, &moved).expect("an area").area, 1e-7);
}

/// The shell of a chair with an oval hole for the hand near the top of its back.
#[test]
fn a_back_with_a_hole_for_the_hand() {
    let rows = [
        (0.0, 60.0, 0.3, 0.0),
        (7.0, 68.0, 0.6, 0.0),
        (25.0, 67.0, 1.0, 0.0),
        (50.0, 64.0, 1.0, 0.2),
        (69.0, 70.0, 0.8, 0.5),
        (78.0, 90.0, 0.4, 0.8),
        (85.0, 122.0, 0.1, 1.0),
        (93.0, 152.0, 0.0, 1.0),
    ];
    let place = |(y, z, seat, back): (f64, f64, f64, f64), s: f64| {
        at(46.0 * s, y - 12.0 * back * s * s, z + 9.0 * seat * s * s)
    };
    let points: Vec<Vec3> =
        rows.iter().flat_map(|row| [-1.0, -0.6, 0.0, 0.6, 1.0].map(|share| place(*row, share))).collect();
    let [along, across] = [8, 5].map(|count| Way::even(count, 0.0, 1.0, Ends::Open));
    let net = SplineSurface::through_grid(&points, &along, &across).expect("a chair");
    let (mut shapes, body) = whole(&net);
    let slanted = Frame::new(Vec3::ZERO, at(0.0, -1.0, 1.0), Vec3::X).expect("a plane");
    let frame = Frame { origin: at(0.0, 153.0, 0.0), ..Frame::WORLD };
    let side = Segment { curve: Curve::Ellipse { frame, major: 15.0, minor: 6.0 }, start: 0.0, end: 2.0 * PI };
    let chains = [vec![(0, side)]];
    let start = Instant::now();
    let cutter = Cutter::Sketch { place: &slanted, chains: &chains };
    let holed = trim(&mut shapes, &body, &[cutter], &Keep::Front).expect("a chair with a hole");
    println!("  cut after {:.2?}", start.elapsed());
    // The rims are straight, the borders of copies between them bow aside by a hair
    let volume = thick(&shapes, &holed, 3.5, false).expect("a thick chair").volume;
    near(volume, from_areas(&shapes, &holed, [0.0, 3.5]), 1e-5);
    // On the other side its front lip bends with half a millimetre
    let error = thick(&shapes, &holed, -3.5, false).err().expect("a refusal");
    assert!(error.fault == Fault::Refused && error.text.contains("bends with the radius 0.4861 mm"), "{}", error.text);
}

/// Two smoothest curves of many pieces, each standing in a plane that leans towards the other one, and the sheet of
/// straight lines between them: the cloth of a tent.
#[test]
fn a_sheet_between_two_smoothest_curves() {
    let steep = 68.67_f64.to_radians();
    let ways = [Vec3::new(steep.cos(), steep.sin(), 0.0), Vec3::new(steep.cos(), -steep.sin(), 0.0)];
    let ends = ways.map(|way| CurveEnd { direction: Some(way), bend: None });
    let foot = Vec3::new(700.0, 0.0, 0.0);
    let (hoop, _) = fairest([-foot, foot], ends, Fair::LeastBend, Some(2100.0)).expect("a hoop");
    let (sin, cos) = 14_f64.to_radians().sin_cos();
    let [one, two] = [-1.0, 1.0].map(|side| {
        let up = Vec3::new(0.0, -side * sin, cos);
        let place = Matrix { x: Vec3::X, y: up, z: Vec3::X.cross(up), origin: Vec3::new(0.0, side * 600.0, 0.0) };
        let stood = hoop.moved(&place);
        let (start, end) = stood.domain();
        Segment { curve: Curve::Spline(stood.into()), start, end }
    });
    let mut shapes = Shapes::default();
    let sheet = feature::surface::ruled_between(&mut shapes, &one, &two).expect("a sheet");
    let Surface::Spline(net) = &shapes.surfaces[sheet.mesh.surfaces[0] as usize] else { panic!("no spline") };
    for (t, both) in [(1.2, true), (1.2, false), (-1.2, false)] {
        let made = thick(&shapes, &sheet, t, both).expect("a thick sheet");
        let layer = if both { [-t, t] } else { [t.min(0.0), t.max(0.0)] };
        near(made.volume, steiner(net, layer), 1e-6);
    }
}
