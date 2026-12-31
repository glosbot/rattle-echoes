// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Full rounds against formulas.

use crate::parts::{Part, circle, close, hole, polygon, rectangle, rounded, v};
use crate::rules::face;
use body::{Body, Topology};
use feature::full_round;
use geom::Surface;
use num::Result;
use std::f64::consts::PI;

pub fn round(part: &mut Part, side: &[u32], middle: &[u32], other: &[u32]) -> Result<Part> {
    let body: Body = full_round(&mut part.shapes, &part.body, &part.topology, side, middle, other)?;
    let made = Part::new(part.shapes.clone(), body);
    lies_on_its_surfaces(&made);
    Ok(made)
}

/// As in `parts`, but the faces are made from their borders. On a torus a line on the map is bent sideways then, and a few
/// facets lie up to 0.0023 mm away: `body/tests/faces.rs` measures the same and has the same limit.
pub fn lies_on_its_surfaces(part: &Part) {
    let mesh = &part.body.mesh;
    for (triangle, surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        let [a, b, c] = triangle.map(|i| mesh.points[i as usize]);
        for p in [a, b, c, (a + b) * 0.5, (b + c) * 0.5, (c + a) * 0.5, (a + b + c) * (1.0 / 3.0)] {
            let off = part.shapes.surfaces[*surface as usize].nearest(p).distance;
            assert!(off.abs() <= 0.0025, "{off} mm beside surface {surface} at {p:?}");
        }
    }
}

/// The faces that pass a test of their surface and centre.
fn faces(part: &Part, test: impl Fn(&Surface, num::Vec3) -> bool) -> Vec<u32> {
    let own = |topology: &Topology| topology.faces.clone();
    let all = own(&part.topology).into_iter().zip(0..);
    all.filter(|(face, _)| test(&part.shapes.surfaces[face.surface as usize], face.centre)).map(|(_, i)| i).collect()
}

#[test]
fn the_top_of_a_bar() {
    let mut part = Part::prism(&[rectangle(60.0, 8.0)], 0.0, 20.0);
    let [front, top, back] = [face(&part, 0.0, -4.0, 10.0), face(&part, 0.0, 0.0, 20.0), face(&part, 0.0, 4.0, 10.0)];
    let made = round(&mut part, &[front], &[top], &[back]).expect("a full round");
    close(made.volume(), 60.0 * 8.0 * 20.0 - (2.0 - PI / 2.0) * 16.0 * 60.0);
    assert_eq!(made.faces(), [5, 1, 0]);
}

/// The floor of a groove gets material in both corners.
#[test]
fn the_floor_of_a_groove() {
    let outline =
        [(-15.0, 0.0), (15.0, 0.0), (15.0, 20.0), (5.0, 20.0), (5.0, 8.0), (-5.0, 8.0), (-5.0, 20.0), (-15.0, 20.0)];
    let mut part = Part::prism(&[polygon(&outline)], 0.0, 40.0);
    let [left, floor, right] =
        [face(&part, -5.0, 14.0, 20.0), face(&part, 0.0, 8.0, 20.0), face(&part, 5.0, 14.0, 20.0)];
    let before = part.volume();
    let made = round(&mut part, &[left], &[floor], &[right]).expect("a full round");
    close(made.volume(), before + (2.0 - PI / 2.0) * 25.0 * 40.0);
}

/// Sides that lean: r = w / (cot(a/2) + cot(b/2)), and each corner loses r² (cot(a/2) - (π - a)/2).
#[test]
fn slanted_sides() {
    for (a, b) in [(80.0f64, 80.0f64), (100.0, 100.0), (70.0, 105.0), (60.0, 90.0)] {
        let (a, b) = (a.to_radians(), b.to_radians());
        let (w, h) = (10.0, 15.0);
        // The top from 0 to w, sides down with these angles in the material
        let outline = [(w - h * (b.cos() / b.sin()), -h), (w, 0.0), (0.0, 0.0), (h * (a.cos() / a.sin()), -h)];
        let mut part = Part::prism(&[polygon(&outline)], 0.0, 30.0);
        let before = part.volume();
        let top = face(&part, w / 2.0, 0.0, 15.0);
        let find = |part: &Part, left: bool| {
            let found =
                faces(part, |_, p| p.z > 1.0 && p.z < 29.0 && p.y < -1.0 && p.y > -h + 1.0 && (p.x < w / 2.0) == left);
            assert_eq!(found.len(), 1);
            found
        };
        let (left, right) = (find(&part, true), find(&part, false));
        let made = round(&mut part, &left, &[top], &right).expect("a full round");
        let cot = |angle: f64| 1.0 / (angle / 2.0).tan();
        let r = w / (cot(a) + cot(b));
        let lost = |angle: f64| r * r * (cot(angle) - (PI - angle) / 2.0);
        close(made.volume(), before - 30.0 * (lost(a) + lost(b)));
    }
}

/// The rim of a round wall becomes half a ring: area w² (1 - π/4) / 2 less on each side.
#[test]
fn the_rim_of_a_tube() {
    let mut part = Part::prism(&[circle(0.0, 0.0, 20.0), hole(circle(0.0, 0.0, 14.0))], 0.0, 25.0);
    let top = faces(&part, |s, p| matches!(s, Surface::Plane { .. }) && p.z > 20.0);
    let round_walls =
        |part: &Part, r: f64| faces(part, |s, _| matches!(s, Surface::Cylinder { radius, .. } if *radius == r));
    let (outer, inner) = (round_walls(&part, 20.0), round_walls(&part, 14.0));
    let made = round(&mut part, &outer, &top, &inner).expect("a full round");
    // Below the round the tube is 22 high; half a ring lies on it
    close(made.volume(), PI * (400.0 - 196.0) * 22.0 + 2.0 * PI * 17.0 * PI * 9.0 / 2.0);
    assert_eq!(made.round_faces(), [1, 2, 0, 1]);
    // The same from the other side
    let again = round(&mut part, &inner, &top, &outer).expect("a full round");
    close(again.volume(), made.volume());
}

/// A frame whose walls go around four corners.
#[test]
fn the_rim_of_a_box() {
    let mut part = Part::prism(&[rounded(60.0, 40.0, 10.0), hole(rounded(52.0, 32.0, 6.0))], 0.0, 20.0);
    let top = faces(&part, |s, p| matches!(s, Surface::Plane { .. }) && p.z > 19.0);
    let bottom = faces(&part, |s, p| matches!(s, Surface::Plane { .. }) && p.z < 1.0);
    let inside = |p: num::Vec3| p.x.abs() < 27.0 && p.y.abs() < 17.0;
    let walls = |part: &Part, inner: bool| {
        faces(part, |_, p| p.z > 5.0 && p.z < 15.0)
            .into_iter()
            .filter(|number| inside(part.topology.faces[*number as usize].centre) == inner)
            .collect::<Vec<u32>>()
    };
    let _ = bottom;
    // The centre of a round corner lies between: tell the walls by their surfaces
    let round_corner =
        |part: &Part, r: f64| faces(part, |s, _| matches!(s, Surface::Cylinder { radius, .. } if *radius == r));
    let flat = |part: &Part, inner: bool| {
        walls(part, inner)
            .into_iter()
            .filter(|f| {
                matches!(part.shapes.surfaces[part.topology.faces[*f as usize].surface as usize], Surface::Plane { .. })
            })
            .collect::<Vec<u32>>()
    };
    let outer = [flat(&part, false), round_corner(&part, 10.0)].concat();
    let inner = [flat(&part, true), round_corner(&part, 6.0)].concat();
    assert_eq!((outer.len(), inner.len()), (8, 8));
    let made = round(&mut part, &outer, &top, &inner).expect("a full round");
    // Along the middle of the wall: 2 (40 + 20) + 2 π 8
    let length = 120.0 + 2.0 * PI * 8.0;
    close(made.volume(), length * (4.0 * 18.0 + PI * 4.0 / 2.0));
    assert_eq!(made.round_faces(), [9, 12, 0, 4]);
}

/// A frame with sharp corners inside and outside: the round faces meet in mitres.
#[test]
fn the_rim_of_a_sharp_box() {
    let mut part = Part::prism(&[rectangle(60.0, 40.0), hole(rectangle(52.0, 32.0))], 0.0, 20.0);
    let top = faces(&part, |_, p| p.z > 19.0);
    let outer = faces(&part, |_, p| p.x.abs() > 29.0 || p.y.abs() > 19.0);
    let inner = faces(&part, |_, p| p.z > 1.0 && p.z < 19.0 && p.x.abs() < 27.0 && p.y.abs() < 17.0);
    assert_eq!((outer.len(), inner.len()), (4, 4));
    let made = round(&mut part, &outer, &top, &inner).expect("a full round");
    // Along the middle of the wall, with mitres
    close(made.volume(), 2.0 * (56.0 + 36.0) * (4.0 * 18.0 + PI * 4.0 / 2.0));
    assert_eq!(made.faces(), [9, 4, 0]);
}

/// Three planes that are parallel to no line: the ball grows and leaves a cone.
#[test]
fn a_wedge_that_gets_wider() {
    // The top is a trapezoid, 6 wide at one end and 14 at the other, with upright sides
    let mut part = Part::prism(&[polygon(&[(0.0, -3.0), (40.0, -7.0), (40.0, 7.0), (0.0, 3.0)])], 0.0, 30.0);
    let top = faces(&part, |_, p| p.z > 29.0);
    let left = faces(&part, |_, p| p.y > 3.0);
    let right = faces(&part, |_, p| p.y < -3.0);
    let made = round(&mut part, &left, &top, &right).expect("a full round");
    // The cone and the three planes share the tip at x = -30. What is cut away grows with the cube of the distance from it,
    // and at the distance 1 from the tip it is a pyramid with a kite as its base, less a sector of a cone. By symmetry the
    // planes y = kx and z = 30 enclose an angle of 90 degrees at the edge, and the axis leans at the same angle to both.
    let k: f64 = 0.1;
    // Directions from the tip: the edge, the axis, and where the cone touches the top and the side
    let g = k / (1.0 + k * k).sqrt();
    let axis = v(1.0, 0.0, -g).unit().unwrap();
    let edge = v(1.0, k, 0.0);
    let top_line = v(1.0, 0.0, 0.0);
    let foot = v(1.0, 0.0, -g) - v(-k, 1.0, 0.0) * (-k / (1.0 + k * k));
    // The part between edge, both lines of touch and the plane x = 1, less the sector of the cone there, by numbers
    let (alpha, start) = (axis.dot(top_line).acos(), top_line - axis * axis.dot(top_line));
    let turned = foot.unit().unwrap() - axis * axis.dot(foot.unit().unwrap());
    let angle = start.cross(turned).length().atan2(start.dot(turned));
    let (e, f) = (start.unit().unwrap(), axis.cross(start.unit().unwrap()));
    let f = if f.dot(turned) > 0.0 { f } else { -f };
    // The flat parts of the border as triangles from the tip, and the cone: volume by the area on x = 1
    let on = |t: f64| {
        let way = axis * alpha.cos() + (e * t.cos() + f * t.sin()) * alpha.sin();
        way / way.x
    };
    let steps = 4000;
    let mut area = 0.0;
    let cross = |a: num::Vec3, b: num::Vec3| (a - edge).cross(b - edge).x / 2.0;
    for i in 0..steps {
        area += cross(on(angle * f64::from(i) / f64::from(steps)), on(angle * f64::from(i + 1) / f64::from(steps)));
    }
    let whole = |x: f64| area.abs() * x.powi(3) / 3.0;
    let volume = part.volume() - 2.0 * (whole(70.0) - whole(30.0));
    close(made.volume(), volume);
    assert_eq!(made.faces(), [5, 0, 1]);
}

#[test]
fn refused() {
    let mut part = Part::prism(&[rectangle(60.0, 30.0)], 0.0, 10.0);
    let [front, top, back] = [face(&part, 0.0, -15.0, 5.0), face(&part, 0.0, 0.0, 10.0), face(&part, 0.0, 15.0, 5.0)];
    let mut why = |side: &[u32], middle: &[u32], other: &[u32]| match round(&mut part, side, middle, other) {
        Ok(_) => panic!("made"),
        Err(error) => format!("{:?} {}", error.fault, error.text),
    };
    println!("{}", why(&[front], &[top], &[back]));
    println!("{}", why(&[front], &[top], &[front]));
    println!("{}", why(&[front], &[back], &[top]));
    println!("{}", why(&[], &[back], &[top]));
    println!("{}", why(&[front, back], &[top], &[77]));
    let _ = v(0.0, 0.0, 0.0);
}
