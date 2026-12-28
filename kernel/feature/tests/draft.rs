// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What slanted walls and moulds refuse, and what they say is missing.

use body::{Body, Shapes, Topology, cut, topology};
use feature::{
    Around, Axis, Draft, End, Slant, allow_shrinkage, cone, cuboid, draft, parting, parting_surface, slopes, sphere,
    split_mould, split_silhouette, torus, undercuts,
};
use geom::Frame;
use num::{Fault, Result, Vec3};

const PULL: Vec3 = Vec3::Z;

fn block(shapes: &mut Shapes, at: [f64; 3], size: [f64; 3]) -> Body {
    let [at, size] = [at, size].map(|[x, y, z]| Vec3::new(x, y, z));
    cuboid(shapes, &Frame { origin: at + size / 2.0, ..Frame::WORLD }, size).unwrap()
}

fn face(topology: &Topology, at: [f64; 3]) -> u32 {
    let at = Vec3::new(at[0], at[1], at[2]);
    topology.faces.iter().position(|face| (face.centre - at).length() < 1e-6).expect("a face") as u32
}

fn fault<T>(result: Result<T>, text: &str) -> Fault {
    let Err(error) = result else { panic!("this was expected to fail: {text}") };
    assert!(error.text.contains(text), "{} and {text}", error.text);
    error.fault
}

#[test]
fn a_slant_that_cannot_be() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [0.0; 3], [40.0, 30.0, 20.0]);
    let faces = topology(&shapes, &body).unwrap();
    let (wall, top) = (face(&faces, [40.0, 15.0, 10.0]), face(&faces, [20.0, 15.0, 20.0]));
    let floor = Frame::WORLD;
    let whole = |angle: f64| Slant::Whole(angle.to_radians());
    let mut lean = |walls: &[u32], around: Around, pull: Vec3, slant: Slant| {
        draft(&mut shapes, &body, &faces, &Draft { faces: walls, around, pull, slant, tangent: false })
    };
    for (walls, pull, angle) in [
        (&[wall][..], PULL, 90.0),
        (&[wall], PULL, f64::NAN),
        (&[wall], Vec3::ZERO, 5.0),
        (&[], PULL, 5.0),
        (&[99], PULL, 5.0),
    ] {
        let error = lean(walls, Around::Plane(&floor), pull, whole(angle)).map(|_| ()).unwrap_err();
        assert!(error.fault != Fault::Missing && error.fault != Fault::Broken, "{}", error.text);
    }
    // The top lies across the pull and has no line in the plane that stays
    assert!(lean(&[top], Around::Plane(&floor), PULL, whole(5.0)).is_err());
    // An edge on the other side of the block does not lie on this wall
    let other = face(&faces, [0.0, 15.0, 10.0]);
    let away = faces.edges.iter().position(|edge| edge.faces.contains(&other) && !edge.faces.contains(&wall)).unwrap();
    assert!(lean(&[wall], Around::Edges(&[away as u32]), PULL, whole(5.0)).is_err());
}

#[test]
fn a_mould_that_cannot_be() {
    let mut shapes = Shapes::default();
    let steel = block(&mut shapes, [-20.0; 3], [80.0, 70.0, 60.0]);
    let part = block(&mut shapes, [0.0; 3], [40.0, 30.0, 10.0]);
    let faces = topology(&shapes, &part).unwrap();
    assert!(fault(slopes(&shapes, &part, &faces, Vec3::ZERO), "pull") == Fault::Refused);
    assert!(fault(undercuts(&shapes, &part, &faces, Vec3::ZERO), "pull") == Fault::Refused);
    assert!(fault(split_silhouette(&mut shapes, &part, &faces, &[0], PULL), "silhouette") == Fault::Refused);
    assert!(
        fault(allow_shrinkage(&mut shapes, &part, &faces, &Frame::WORLD, [0.0, 1.0, 0.0]), "share") == Fault::Refused
    );
    // With a groove in its side it does not come out
    let slot = block(&mut shapes, [30.0, -1.0, 3.0], [20.0, 40.0, 4.0]);
    let grooved = cut(&shapes, &part, &[&slot]).unwrap();
    let grooves = topology(&shapes, &grooved).unwrap();
    assert!(fault(parting(&mut shapes, &grooved, &grooves, PULL, false), "undercut of 4.000") == Fault::Refused);
    // A block that ends below the part leaves nothing for the front half
    let found = parting(&mut shapes, &part, &faces, PULL, false).unwrap();
    let low = block(&mut shapes, [-20.0; 3], [80.0, 70.0, 10.0]);
    assert!(split_mould(&mut shapes, &found, &low, None).is_err());
    // A surface that ends inside the block
    let sheet = parting_surface(&mut shapes, &found, &part).unwrap();
    assert!(split_mould(&mut shapes, &found, &steel, Some(&sheet)).is_err());
}

#[test]
fn what_is_missing_says_so() {
    let mut shapes = Shapes::default();
    // A ring seen aslant has lines that lie in no plane
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let ring = torus(&mut shapes, &axis, 20.0, 5.0).unwrap();
    let faces = topology(&shapes, &ring).unwrap();
    let steel = block(&mut shapes, [-40.0; 3], [80.0; 3]);
    let found = parting(&mut shapes, &ring, &faces, Vec3::new(0.1, 0.0, 1.0), false).unwrap();
    assert!(fault(split_mould(&mut shapes, &found, &steel, None), "not written yet") == Fault::Missing);
    // Two balls at different heights on one bar
    let bar = cone(
        &mut shapes,
        End { centre: Vec3::new(0.0, 0.0, 0.0), radius: 3.0 },
        End { centre: Vec3::new(30.0, 0.0, 4.0), radius: 3.0 },
    );
    let bar = bar.unwrap();
    let faces = topology(&shapes, &bar).unwrap();
    let found = parting(&mut shapes, &bar, &faces, PULL, false);
    if let Ok(found) = found {
        assert!(split_mould(&mut shapes, &found, &steel, None).is_err_and(|error| error.fault == Fault::Missing));
    }
}

#[test]
fn the_parting_surface_reaches_beyond_the_block() {
    let mut shapes = Shapes::default();
    let steel = block(&mut shapes, [-20.0; 3], [80.0, 70.0, 60.0]);
    let ball = sphere(&mut shapes, Vec3::new(20.0, 15.0, 8.0), 12.0).unwrap();
    let faces = topology(&shapes, &ball).unwrap();
    let found = parting(&mut shapes, &ball, &faces, PULL, false).unwrap();
    let sheet = parting_surface(&mut shapes, &found, &steel).unwrap();
    let edges = topology(&shapes, &sheet).unwrap();
    // A level face with a round hole of the radius 12
    assert_eq!((edges.faces.len(), edges.faces[0].loops.len()), (1, 2));
    let hole = edges.edges.iter().map(|edge| edge.length).fold(f64::INFINITY, f64::min);
    let around: f64 = edges.edges.iter().map(|edge| edge.length).sum::<f64>() - hole;
    assert!((edges.edges.len() == 5) && (hole - 24.0 * std::f64::consts::PI).abs() < 1e-6 && around > 300.0);
    assert!(sheet.mesh.points.iter().all(|p| (p.z - 8.0).abs() < 1e-9));
    assert!(edges.faces[0].area > 5600.0 - 144.0 * std::f64::consts::PI);
}
