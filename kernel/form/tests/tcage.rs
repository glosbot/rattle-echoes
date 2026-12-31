// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cages with T-junctions against the formula of T-splines, written out here from the knots of each point.

use form::{Cage, Cut, Meets, TCage, edge, quad_ball, unsharp_points};
use num::{Fault, Vec3};

/// An open net of n by m squares of 10 mm, with four sharp corners.
fn sheet(n: u32, m: u32) -> Cage {
    let height = |i: u32, j: u32| 4.0 * (i as f64 * 1.1).sin() + 3.0 * (j as f64 * 0.8).cos();
    let points = (0..=n).flat_map(|i| (0..=m).map(move |j| (i, j)));
    let points = points.map(|(i, j)| Vec3::new(10.0 * i as f64, 10.0 * j as f64, height(i, j))).collect();
    let at = |i: u32, j: u32| i * (m + 1) + j;
    let faces = (0..n).flat_map(|i| (0..m).map(move |j| (i, j)));
    let faces = faces.map(|(i, j)| vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]).collect();
    let mut cage = Cage::new(points, faces).unwrap();
    for corner in [at(0, 0), at(n, 0), at(0, m), at(n, m)] {
        cage.corners.insert(corner, f64::INFINITY);
    }
    cage
}

/// The largest distance between the places of two cages with the same numbers of points.
fn apart(a: &Cage, b: &Cage) -> f64 {
    assert_eq!(a.points.len(), b.points.len());
    // Both nets divide the same squares, but number them differently: compare by the place in the plane
    let mut most: f64 = 0.0;
    for p in &a.points {
        let near = b.points.iter().map(|q| (*p - *q).length()).fold(f64::INFINITY, f64::min);
        most = most.max(near);
    }
    most
}

trait Places {
    /// The faces with the places of their corners in the parameters: each point where its step says.
    fn outline_places(&self) -> Vec<Vec<Vec3>>;
}

impl Places for TCage {
    fn outline_places(&self) -> Vec<Vec<Vec3>> {
        // Points that were there lie on whole tens; the new ones moved a little, and lie on the nearest half
        let round = |t: f64| (t / 5.0).round() * 0.5;
        let place = |p: &u32| self.points[*p as usize];
        let flat = |p: Vec3| Vec3::new(round(p.x), round(p.y), 0.0);
        self.faces.iter().map(|f| f.sides.concat().iter().map(|p| flat(place(p))).collect()).collect()
    }
}

/// The cubic spline with five knots, after de Boor and Cox.
fn basis(knots: &[f64], t: f64) -> f64 {
    if knots.len() == 2 {
        return f64::from(u8::from(knots[0] <= t && t < knots[1]));
    }
    let last = knots.len() - 1;
    let part = |x: f64, width: f64, value: f64| if width > 0.0 { x / width * value } else { 0.0 };
    part(t - knots[0], knots[last - 1] - knots[0], basis(&knots[..last], t))
        + part(knots[last] - t, knots[last] - knots[1], basis(&knots[1..], t))
}

#[test]
fn without_junctions_it_is_the_cage() {
    let cage = sheet(5, 4);
    let same = TCage::of(&cage).unwrap().to_cage().unwrap();
    assert_eq!(same, cage);
}

#[test]
fn dividing_leaves_the_surface_alone() {
    let cage = sheet(8, 8);
    let fine = cage.refined(1).unwrap();
    for (faces, cut) in [
        (vec![27], Cut::Both),
        (vec![27, 28, 35, 36], Cut::Both),
        (vec![27], Cut::First),
        (vec![20, 21, 22, 23, 24, 25], Cut::Second),
        (vec![0], Cut::Both),
        (vec![7, 63], Cut::Both),
        ((0..64).collect(), Cut::Both),
    ] {
        let divided = TCage::of(&cage).unwrap().divided(&faces, cut).unwrap();
        let off = apart(&divided.to_cage().unwrap(), &fine);
        assert!(off < 1e-9, "{faces:?} {cut:?}: {off}");
    }
}

#[test]
fn a_moved_point_moves_its_part_alone() {
    // One square divided in four: the middle has the knots -1/2, 0 and 1/2 and then the lines of the net
    let cage = sheet(9, 9);
    let divided = TCage::of(&cage).unwrap().divided(&[40], Cut::Both).unwrap();
    let middle = Vec3::new(45.0, 45.0, 0.0);
    let near = |p: &Vec3| (p.x - middle.x).abs() < 1e-6 && (p.y - middle.y).abs() < 1e-6;
    let point = divided.points.iter().position(near).unwrap();
    let mut pulled = divided.clone();
    pulled.points[point] = pulled.points[point] + Vec3::Z * 7.0;
    // Lines that run on give more knots: read them off the net, in the parameters of the sheet
    let crosses = |along_x: bool| {
        let mut found: Vec<f64> = Vec::new();
        for face in &divided.outline_places() {
            for pair in 0..face.len() {
                let (a, b) = (face[pair], face[(pair + 1) % face.len()]);
                let (a, b) = if along_x { ([a.x, a.y], [b.x, b.y]) } else { ([a.y, a.x], [b.y, b.x]) };
                if (a[0] - b[0]).abs() < 1e-9 && a[1].min(b[1]) <= 4.5 && a[1].max(b[1]) >= 4.5 {
                    found.push(a[0]);
                }
            }
        }
        found.sort_by(f64::total_cmp);
        found.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        let at = found.iter().position(|t| (*t - 4.5).abs() < 1e-9).unwrap();
        found[at - 2..=at + 2].to_vec()
    };
    let (knots_x, knots_y) = (crosses(true), crosses(false));
    let (old, new) = (divided.to_cage().unwrap().refined(1).unwrap(), pulled.to_cage().unwrap().refined(1).unwrap());
    let (a, b) = (old.on_surface().unwrap(), new.on_surface().unwrap());
    let mut most: f64 = 0.0;
    for (p, q) in a.iter().zip(&b) {
        // The sheet has its parameters in its plane but for the row beside the rim
        let lift = 7.0 * basis(&knots_x, p.x / 10.0) * basis(&knots_y, p.y / 10.0);
        assert!((*q - *p - Vec3::Z * lift).length() < 1e-9, "{p:?} {q:?} {lift}");
        most = most.max(lift);
    }
    assert!(most > 1.0);
}

/// How far a direction points up, 1 for straight.
fn up(v: Vec3) -> f64 {
    v.z / v.length()
}

#[test]
fn a_ball_is_divided_away_from_its_special_points() {
    // Each side of the block has 7 by 7 faces; the special points are its corners
    let ball = quad_ball(Vec3::ZERO, 20.0, 7, Meets::Cage).unwrap();
    let top = (0..ball.faces.len() as u32).filter(|f| up(ball.middle(*f)) > 0.999).collect::<Vec<_>>();
    assert_eq!(top.len(), 1);
    let cage = TCage::of(&ball).unwrap();
    let divided = cage.divided(&top, Cut::Both).unwrap();
    assert!(!divided.junctions().is_empty());
    assert!(apart(&divided.to_cage().unwrap(), &ball.refined(1).unwrap()) < 1e-9 * 40.0);
    // Beside a special point it is said that it cannot be done
    let corner = (0..ball.faces.len() as u32).filter(|f| up(ball.middle(*f)) > 0.0);
    let far = |f: &u32| {
        let m = ball.middle(*f);
        m.x.abs().min(m.y.abs()).min(m.z.abs())
    };
    let corner = corner.max_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
    assert_eq!(cage.divided(&[corner], Cut::Both).unwrap_err().fault, Fault::Limit);
}

#[test]
fn a_sharp_edge_stays_where_it_is() {
    let mut cage = sheet(8, 8);
    // The line in the middle, from rim to rim
    cage.creases.extend((0..8).map(|j| (edge(4 * 9 + j, 4 * 9 + j + 1), f64::INFINITY)));
    let fine = cage.refined(1).unwrap();
    for faces in [vec![27], vec![27, 35], vec![20, 21, 22]] {
        let divided = TCage::of(&cage).unwrap().divided(&faces, Cut::Both).unwrap();
        assert!(apart(&divided.to_cage().unwrap(), &fine) < 1e-9, "{faces:?}");
    }
}

#[test]
fn dividing_again_gives_smaller_steps() {
    let cage = TCage::of(&sheet(9, 9)).unwrap();
    let once = cage.divided(&[40], Cut::Both).unwrap();
    let twice = once.divided(&[40], Cut::Both).unwrap();
    assert!(twice.steps.values().any(|step| (*step - 0.25).abs() < 1e-12));
    let there = sheet(9, 9).refined(2).unwrap();
    assert!(apart(&twice.to_cage().unwrap(), &there) < 1e-9);
}

#[test]
fn what_cannot_be_divided_is_refused() {
    let cage = TCage::of(&sheet(6, 6)).unwrap();
    for faces in [vec![], vec![3, 3], vec![36]] {
        assert_eq!(cage.divided(&faces, Cut::Both).unwrap_err().fault, Fault::Refused);
    }
    // A cage with a triangle, and one that is sharp for two steps only
    let points = vec![Vec3::ZERO, Vec3::X, Vec3::Y];
    let triangle = Cage::new(points, vec![vec![0, 1, 2]]).unwrap();
    assert_eq!(TCage::of(&triangle).unwrap_err().fault, Fault::Refused);
    let mut soft = sheet(3, 3);
    soft.creases.insert(edge(5, 6), 2.0);
    assert_eq!(TCage::of(&soft).unwrap_err().fault, Fault::Limit);
    // Steps that do not agree on two sides of a face
    let mut wrong = cage.clone();
    wrong.steps.insert(edge(16, 17), 0.5);
    assert_eq!(wrong.check().unwrap_err().fault, Fault::Refused);
    // A round corner of the rim is a special point
    let round = sheet(6, 6);
    let round = unsharp_points(&round, &[0, 6, 42, 48]).unwrap();
    assert_eq!(TCage::of(&round).unwrap().divided(&[0], Cut::Both).unwrap_err().fault, Fault::Limit);
}
