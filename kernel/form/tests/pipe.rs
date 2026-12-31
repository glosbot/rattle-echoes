// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Skins around networks of links: closed, with the Euler number of the network, and symmetric where the network is.

use body::{Shapes, measure};
use form::{Cage, Faces, Limits, Node, PipeOptions, pipe, smooth_body};
use num::{Fault, Vec3};
use std::f64::consts::TAU;

fn nodes(places: &[(f64, f64, f64)], radius: f64) -> Vec<Node> {
    places.iter().map(|p| Node { place: Vec3::new(p.0, p.1, p.2), radius }).collect()
}

fn skin(n: &[Node], links: &[[u32; 2]], along: u32) -> Cage {
    let c = pipe(n, links, &PipeOptions { along }).unwrap();
    c.check().unwrap();
    assert!(c.is_closed());
    c
}

fn euler(c: &Cage) -> i64 {
    c.points.len() as i64 - c.edges().len() as i64 + c.faces.len() as i64
}

fn volume(c: &Cage) -> f64 {
    (0..c.faces.len())
        .map(|f| {
            let face = &c.faces[f];
            let m = c.middle(f as u32);
            (0..face.len())
                .map(|i| m.dot(c.points[face[i] as usize].cross(c.points[face[(i + 1) % face.len()] as usize])))
                .sum::<f64>()
        })
        .sum::<f64>()
        / 6.0
}

fn smooth_volume(c: &Cage) -> f64 {
    let mut shapes = Shapes::default();
    let limits = Limits { distance: 1e-3, ..Limits::default() };
    let (body, _) = smooth_body(&mut shapes, c, Faces::Large, &limits).unwrap();
    measure(&shapes, &body).unwrap().volume
}

fn near(a: f64, b: f64, part: f64) {
    assert!((a - b).abs() <= part * b.abs(), "{a} is not near {b}");
}

fn symmetric(c: &Cage, map: impl Fn(Vec3) -> Vec3) {
    for p in &c.points {
        let q = map(*p);
        assert!(c.points.iter().any(|r| (*r - q).length() < 1e-9), "{q:?} is missing");
    }
}

/// No face of four is folded: the two triangles of either diagonal look roughly the same way.
fn no_bow_ties(c: &Cage) {
    for f in c.faces.iter().filter(|f| f.len() == 4) {
        let p: Vec<Vec3> = f.iter().map(|i| c.points[*i as usize]).collect();
        let n = |a: usize, b: usize, d: usize| (p[b] - p[a]).cross(p[d] - p[a]);
        assert!(n(0, 1, 2).dot(n(0, 2, 3)) > 0.0 || n(1, 2, 3).dot(n(1, 3, 0)) > 0.0, "a folded face {p:?}");
    }
}

#[test]
fn one_link_is_a_block() {
    let c = skin(&nodes(&[(0.0, 0.0, 0.0), (0.0, 0.0, 10.0)], 1.0), &[[0, 1]], 1);
    assert_eq!((c.points.len(), c.faces.len()), (8, 6));
    near(volume(&c), 40.0, 1e-12);
    let c = skin(&nodes(&[(0.0, 0.0, 0.0), (0.0, 0.0, 10.0)], 1.0), &[[1, 0]], 5);
    assert_eq!((c.points.len(), c.faces.len()), (24, 22));
    near(volume(&c), 40.0, 1e-12);
    // The smooth tube is nearly round: between the circles of radius 0.8 and 1
    let v = smooth_volume(&c);
    println!("smooth volume of a link {v}");
    assert!(v > TAU / 2.0 * 0.64 * 9.0 && v < TAU / 2.0 * 10.0);
}

#[test]
fn a_tapered_link() {
    let mut n = nodes(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0)], 1.0);
    n[1].radius = 2.0;
    // A frustum of squares of sides 2 and 4: h (4 + 16 + 8) / 3
    near(volume(&skin(&n, &[[0, 1]], 3)), 10.0 * 28.0 / 3.0, 1e-12);
}

#[test]
fn bends_are_mitred() {
    let n = nodes(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (10.0, 10.0, 0.0)], 1.0);
    let c = skin(&n, &[[0, 1], [1, 2]], 1);
    assert_eq!((c.points.len(), c.faces.len()), (12, 10));
    assert_eq!(euler(&c), 2);
    // A mitred square tube holds its cross-section times the length of its middle line
    near(volume(&c), 4.0 * 20.0, 1e-12);
    symmetric(&c, |p| Vec3::new(10.0 - p.y, 10.0 - p.x, p.z));
    no_bow_ties(&c);
}

#[test]
fn a_skew_chain_keeps_its_section() {
    let n = nodes(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (10.0, 10.0, 0.0), (10.0, 10.0, 10.0), (20.0, 15.0, 14.0)], 1.0);
    let links = [[0, 1], [1, 2], [2, 3], [3, 4]];
    let c = skin(&n, &links, 1);
    assert_eq!(euler(&c), 2);
    let length: f64 = links.iter().map(|l| (n[l[1] as usize].place - n[l[0] as usize].place).length()).sum();
    near(volume(&c), 4.0 * length, 1e-12);
    no_bow_ties(&c);
}

#[test]
fn closed_loops_have_no_bow_ties() {
    let square = nodes(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (10.0, 10.0, 0.0), (0.0, 10.0, 0.0)], 1.0);
    let c = skin(&square, &[[0, 1], [1, 2], [2, 3], [3, 0]], 1);
    assert_eq!((c.points.len(), c.faces.len(), euler(&c)), (16, 16, 0));
    near(volume(&c), 4.0 * 40.0, 1e-12);
    symmetric(&c, |p| Vec3::new(p.y, 10.0 - p.x, -p.z));
    // Out of one plane, where a round leaves a twist
    let skew: Vec<Node> = (0..10)
        .map(|i| {
            let a = TAU * f64::from(i) / 10.0;
            Node { place: Vec3::new(20.0 * a.cos(), 20.0 * a.sin(), 8.0 * (2.0 * a).sin()), radius: 1.0 }
        })
        .collect();
    let links: Vec<[u32; 2]> = (0..10).map(|i| [i, (i + 1) % 10]).collect();
    for along in [1, 3] {
        let c = skin(&skew, &links, along);
        assert_eq!(euler(&c), 0);
        no_bow_ties(&c);
        assert!(volume(&c) > 0.0);
    }
    assert!(smooth_volume(&skin(&skew, &links, 1)) > 0.0);
}

#[test]
fn three_links_in_a_plane() {
    let mut places = vec![(0.0, 0.0, 0.0)];
    places.extend((0..3).map(|i| {
        let a = TAU * f64::from(i) / 3.0;
        (10.0 * a.cos(), 10.0 * a.sin(), 0.0)
    }));
    let c = skin(&nodes(&places, 1.0), &[[0, 1], [0, 2], [0, 3]], 1);
    assert_eq!(euler(&c), 2);
    let a = TAU / 3.0;
    symmetric(&c, |p| Vec3::new(p.x * a.cos() - p.y * a.sin(), p.x * a.sin() + p.y * a.cos(), p.z));
    symmetric(&c, |p| Vec3::new(p.x, p.y, -p.z));
    symmetric(&c, |p| Vec3::new(p.x, -p.y, p.z));
    near(volume(&c), 4.0 * 30.0, 0.1);
    no_bow_ties(&c);
    assert!(smooth_volume(&c) > 0.5 * volume(&c));
}

#[test]
fn a_tee_and_a_cross() {
    let n = nodes(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (-10.0, 0.0, 0.0), (0.0, 10.0, 0.0)], 1.0);
    let c = skin(&n, &[[0, 1], [0, 2], [0, 3]], 1);
    assert_eq!(euler(&c), 2);
    symmetric(&c, |p| Vec3::new(-p.x, p.y, p.z));
    symmetric(&c, |p| Vec3::new(p.x, p.y, -p.z));
    let six = nodes(
        &[
            (0.0, 0.0, 0.0),
            (8.0, 0.0, 0.0),
            (-8.0, 0.0, 0.0),
            (0.0, 8.0, 0.0),
            (0.0, -8.0, 0.0),
            (0.0, 0.0, 8.0),
            (0.0, 0.0, -8.0),
        ],
        1.0,
    );
    let links: Vec<[u32; 2]> = (1..7).map(|i| [0, i]).collect();
    let c = skin(&six, &links, 2);
    assert_eq!(euler(&c), 2);
    symmetric(&c, |p| Vec3::new(p.y, p.z, p.x));
    symmetric(&c, |p| Vec3::new(-p.x, -p.y, -p.z));
    no_bow_ties(&c);
}

#[test]
fn frames_have_the_euler_number_of_their_loops() {
    // A tetrahedron: 6 links, 4 nodes, 3 loops
    let n = nodes(&[(10.0, 10.0, 10.0), (10.0, -10.0, -10.0), (-10.0, 10.0, -10.0), (-10.0, -10.0, 10.0)], 1.0);
    let c = skin(&n, &[[0, 1], [0, 2], [0, 3], [1, 2], [1, 3], [2, 3]], 2);
    assert_eq!(euler(&c), 2 - 2 * 3);
    no_bow_ties(&c);
    assert!(smooth_volume(&c) > 0.0);
    // The edges of a cube: 12 links, 8 nodes, 5 loops
    let places: Vec<(f64, f64, f64)> =
        (0..8).map(|i| (10.0 * f64::from(i & 1), 10.0 * f64::from(i >> 1 & 1), 10.0 * f64::from(i >> 2 & 1))).collect();
    let links = [[0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7]];
    let c = skin(&nodes(&places, 1.0), &links, 1);
    assert_eq!(euler(&c), 2 - 2 * 5);
    symmetric(&c, |p| Vec3::new(10.0 - p.x, p.y, p.z));
    symmetric(&c, |p| Vec3::new(p.y, p.z, p.x));
    no_bow_ties(&c);
}

#[test]
fn a_loop_on_a_stalk_and_two_parts() {
    let n = nodes(
        &[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (15.0, 8.0, 0.0), (15.0, -8.0, 0.0), (50.0, 0.0, 0.0), (60.0, 0.0, 0.0)],
        1.0,
    );
    let c = skin(&n, &[[0, 1], [1, 2], [2, 3], [3, 1], [4, 5]], 1);
    assert_eq!(euler(&c), 0 + 2);
    no_bow_ties(&c);
}

#[test]
fn many_links_and_random_directions() {
    let mut places = vec![(0.0, 0.0, 0.0)];
    let golden = TAU * 0.381_966_011;
    for i in 0..12 {
        let z = 1.0 - (f64::from(i) + 0.5) / 6.0;
        let s = (1.0 - z * z).sqrt();
        let a = golden * f64::from(i);
        places.push((40.0 * s * a.cos(), 40.0 * s * a.sin(), 40.0 * z));
    }
    let links: Vec<[u32; 2]> = (1..13).map(|i| [0, i]).collect();
    let c = skin(&nodes(&places, 1.0), &links, 1);
    assert_eq!(euler(&c), 2);
    assert!(volume(&c) > 0.0);
    assert!(smooth_volume(&c) > 0.0);
}

#[test]
fn far_from_the_origin_and_small() {
    let base = Vec3::new(1e5, -1e5, 1e5);
    let n: Vec<Node> = [Vec3::ZERO, Vec3::X * 0.1, Vec3::Y * 0.1, Vec3::Z * 0.1]
        .iter()
        .map(|p| Node { place: base + *p, radius: 0.005 })
        .collect();
    assert_eq!(euler(&skin(&n, &[[0, 1], [0, 2], [0, 3]], 1)), 2);
}

#[test]
fn what_is_refused() {
    let n = nodes(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (10.0, 1.0, 0.0), (0.0, 10.0, 0.0)], 1.0);
    let o = PipeOptions::default();
    let bad = |n: &[Node], links: &[[u32; 2]]| {
        let error = pipe(n, links, &o).unwrap_err();
        assert_eq!(error.fault, Fault::Refused, "{error:?}");
    };
    bad(&n[..2], &[]);
    bad(&n[..2], &[[0, 0]]);
    bad(&n[..2], &[[0, 5]]);
    bad(&n[..2], &[[0, 1], [1, 0]]);
    bad(&n[..3], &[[0, 1]]);
    // Two links at one node, nearly in the same direction: a fold, and at a junction too close
    bad(&n[..3], &[[0, 1], [0, 2]]);
    bad(&n, &[[0, 1], [0, 2], [0, 3]]);
    let mut thin = nodes(&[(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)], 1.0);
    bad(&thin, &[[0, 1], [0, 2], [0, 3]]);
    bad(&nodes(&[(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (1.0, 1.0, 0.0)], 3.0), &[[0, 1], [1, 2]]);
    thin[0].radius = 0.0;
    bad(&thin, &[[0, 1], [0, 2], [0, 3]]);
    bad(&nodes(&[(0.0, 0.0, 0.0), (0.0, 0.0, 0.0)], 1.0), &[[0, 1]]);
    assert_eq!(pipe(&n[..2], &[[0, 1]], &PipeOptions { along: 0 }).unwrap_err().fault, Fault::Refused);
}
