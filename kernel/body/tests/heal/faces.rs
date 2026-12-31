// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces that look the wrong way, are there twice, or are missing.

use crate::good::*;
use crate::harm::{apart, lose, turn_face};
use body::exact::Body;
use body::heal::{Kind, heal, look};
use body::{Shapes, measure};
use num::Vec3;

#[test]
fn one_face_looks_the_wrong_way() {
    for (name, good) in all() {
        for face in 0..good.faces.len() {
            let mut broken = good.clone();
            turn_face(&mut broken, face);
            let found = look(&broken, &limits(0.01)).unwrap();
            assert!(found.iter().any(|fault| fault.kind == Kind::Turned), "{name}: {found:?}");
            let healed = back(&format!("{name}, face {face}"), &broken, &good, 0.01);
            let turned: Vec<_> = healed.changes.iter().filter(|c| c.finding.kind == Kind::Turned).collect();
            assert_eq!(turned.len(), 1, "{name}, face {face}: {:?}", healed.changes);
            assert_eq!(turned[0].finding.face, Some(face as u32));
        }
    }
}

/// Every third face is seen from behind and nothing is shared, so only the sewn borders tell which ones.
#[test]
fn some_faces_of_loose_ones() {
    for (name, good) in all() {
        let mut broken = apart(&good);
        for face in (0..good.faces.len()).step_by(3) {
            turn_face(&mut broken, face);
        }
        let healed = back(name, &broken, &good, 0.01);
        assert_eq!(count(&healed, Kind::Turned), good.faces.len().div_ceil(3), "{name}");
    }
}

/// Only the mark that says where outside is differs, and the outlines run as before.
#[test]
fn a_wrong_mark() {
    for (name, good) in [("block", block()), ("bracket", bracket()), ("wave", wave())] {
        for face in 0..good.faces.len() {
            let mut broken = good.clone();
            broken.faces[face].flipped = !broken.faces[face].flipped;
            let healed = back(&format!("{name}, face {face}"), &broken, &good, 0.01);
            assert_eq!(healed.changes.len(), 1, "{:?}", healed.changes);
        }
    }
}

#[test]
fn a_body_inside_out() {
    for (name, good) in all() {
        let mut broken = good.clone();
        (0..good.faces.len()).for_each(|face| turn_face(&mut broken, face));
        let healed = back(name, &broken, &good, 0.01);
        assert_eq!(count(&healed, Kind::Inwards), 1, "{name}: {:?}", healed.changes);
    }
}

/// Puts the faces of a second body into the first one.
fn with(mut one: Body, two: Body, by: Vec3) -> Body {
    let mut two = apart(&two);
    let moved = num::Matrix { origin: by, ..num::Matrix::IDENTITY };
    let (edges, corners) = (one.edges.len() as u32, one.corners.len() as u32);
    for face in &mut two.faces {
        face.surface = face.surface.moved(&moved).unwrap();
        for border in &mut face.loops {
            if let body::exact::Loop::Edges(sides) = border {
                sides.iter_mut().for_each(|side| side.edge += edges);
            }
        }
    }
    for edge in &mut two.edges {
        edge.curve = edge.curve.moved(&moved).unwrap();
        (edge.start, edge.end) = (edge.start + corners, edge.end + corners);
    }
    one.corners.extend(two.corners.iter().map(|p| *p + by));
    one.edges.extend(two.edges);
    one.faces.extend(two.faces);
    one
}

/// The pin, 40 long and 20 wide at its ball, is a hollow in a block, whichever way its faces look in the file. Outside of
/// the block it is a body of its own.
#[test]
fn a_hollow_and_a_second_body() {
    let points = [v(-30.0, -30.0, 0.0), v(30.0, -30.0, 0.0), v(30.0, 30.0, 0.0), v(-30.0, 30.0, 0.0)];
    let outer = prism(&points, 80.0);
    let ([inner, skin], _) = size(&pin());
    for turned in [false, true] {
        let mut hollow = pin();
        if turned {
            (0..hollow.faces.len()).for_each(|face| turn_face(&mut hollow, face));
        }
        for (up, inside) in [(10.0, true), (100.0, false)] {
            let broken = with(outer.clone(), hollow.clone(), v(0.0, 0.0, up));
            let mut shapes = Shapes::default();
            let healed = heal(&mut shapes, &broken, &limits(0.01)).unwrap();
            assert!(healed.left.is_empty(), "{:?}", healed.left);
            assert_eq!(healed.parts.len(), if inside { 1 } else { 2 });
            let sizes: Vec<_> = healed.parts.iter().map(|part| measure(&shapes, &part.body).unwrap()).collect();
            let volume = if inside { 288_000.0 - inner } else { 288_000.0 + inner };
            assert!((sizes.iter().map(|s| s.volume).sum::<f64>() / volume - 1.0).abs() < 1e-9);
            let area = 2.0 * 3600.0 + 240.0 * 80.0 + skin;
            assert!((sizes.iter().map(|s| s.area).sum::<f64>() / area - 1.0).abs() < 1e-9);
            assert_eq!(healed.parts[0].faces.shells.len(), if inside { 2 } else { 1 });
        }
    }
}

#[test]
fn a_face_that_is_there_twice() {
    for (name, good) in all() {
        for face in 0..good.faces.len() {
            let mut broken = good.clone();
            broken.faces.push(good.faces[face].clone());
            let found = look(&broken, &limits(0.01)).unwrap();
            assert!(found.iter().any(|fault| fault.kind == Kind::Doubled), "{name}, face {face}: {found:?}");
            let healed = back(&format!("{name}, face {face}"), &apart(&broken), &good, 0.01);
            assert_eq!(count(&healed, Kind::Doubled), 1, "{name}");
        }
    }
}

/// Without a face the body is open, and each of its free edges is named. With `fill` a flat one comes back.
#[test]
fn a_face_that_is_missing() {
    for (name, good) in all() {
        for face in 0..good.faces.len() {
            let mut broken = good.clone();
            lose(&mut broken, face);
            let mut shapes = Shapes::default();
            let healed = heal(&mut shapes, &broken, &limits(0.01)).unwrap();
            assert!(healed.parts.iter().all(|part| !part.faces.solid), "{name}, face {face}");
            assert!(healed.left.iter().filter(|fault| fault.kind == Kind::Free).count() > 0);
            assert!(healed.solids().is_err());
            if matches!(good.faces[face].surface, geom::Surface::Plane { .. }) {
                let filled = body::heal::Limits { fill: true, ..limits(0.01) };
                let mut healed = heal(&mut shapes, &broken, &filled).unwrap();
                assert_eq!(count(&healed, Kind::MissingFace), 1, "{name}, face {face}: {:?}", healed.changes);
                assert!(healed.left.is_empty() && healed.parts.len() == 1, "{name}, face {face}: {:?}", healed.left);
                let own = size(&healed.parts.remove(0).faces);
                let (sizes, counts) = size(&good);
                assert_eq!(own.1, counts);
                assert!((own.0[0] / sizes[0] - 1.0).abs() < 1e-9 && (own.0[1] / sizes[1] - 1.0).abs() < 1e-9);
            }
        }
    }
}
