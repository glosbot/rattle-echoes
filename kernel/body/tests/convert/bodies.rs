// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies for the tests of `body::convert`, and what every result has to keep.

use body::exact::{self, Loop};
use body::{Body, Shapes, Topology, convert, cut, join, measure, topology};
use feature::{Axis, End, cone, cuboid, sphere, torus};
use geom::Frame;
use num::Vec3;

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn end(centre: Vec3, radius: f64) -> End {
    End { centre, radius }
}

pub fn block(shapes: &mut Shapes, low: Vec3, size: Vec3) -> Body {
    // `cuboid` stands around its place
    cuboid(shapes, &Frame { origin: low + size * 0.5, ..Frame::WORLD }, size).unwrap()
}

pub fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Body {
    cone(shapes, end(from, radius), end(to, radius)).unwrap()
}

/// Many kinds of faces, each with its name.
pub fn all() -> Vec<(&'static str, Shapes, Body)> {
    type Maker = fn(&mut Shapes) -> Body;
    let makers: Vec<(&'static str, Maker)> = vec![
        ("block", |s| block(s, Vec3::ZERO, v(10.0, 20.0, 5.0))),
        ("rod", |s| rod(s, Vec3::ZERO, v(0.0, 0.0, 12.0), 5.0)),
        ("cone", |s| cone(s, end(Vec3::ZERO, 6.0), end(v(0.0, 0.0, 9.0), 0.0)).unwrap()),
        ("stump", |s| cone(s, end(Vec3::ZERO, 6.0), end(v(0.0, 0.0, 9.0), 3.0)).unwrap()),
        ("ball", |s| sphere(s, v(1.0, 2.0, 3.0), 7.0).unwrap()),
        ("ring", |s| torus(s, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 10.0, 3.0).unwrap()),
        ("drilled rod", |s| {
            let (one, two) =
                (rod(s, Vec3::ZERO, v(0.0, 0.0, 20.0), 6.0), rod(s, v(-9.0, 0.0, 9.0), v(9.0, 1.0, 11.0), 2.0));
            cut(s, &one, &[&two]).unwrap()
        }),
        ("half drilled rod", |s| {
            let (one, two) =
                (rod(s, Vec3::ZERO, v(0.0, 0.0, 20.0), 6.0), rod(s, v(0.0, 0.0, 9.0), v(9.0, 1.0, 11.0), 2.0));
            cut(s, &one, &[&two]).unwrap()
        }),
        ("plate with holes", |s| {
            let mut plate = block(s, Vec3::ZERO, v(40.0, 30.0, 4.0));
            for (x, y, r) in [(8.0, 8.0, 3.0), (20.0, 15.0, 5.0), (33.0, 21.0, 4.0)] {
                let tool = rod(s, v(x, y, -1.0), v(x, y, 5.0), r);
                plate = cut(s, &plate, &[&tool]).unwrap();
            }
            plate
        }),
        ("ball with bore", |s| {
            let ball = sphere(s, Vec3::ZERO, 8.0).unwrap();
            let tool = rod(s, v(-9.0, 0.3, 0.2), v(9.0, 0.3, 0.2), 3.0);
            cut(s, &ball, &[&tool]).unwrap()
        }),
        ("ball with bore at the pole", |s| {
            let ball = sphere(s, Vec3::ZERO, 8.0).unwrap();
            let tool = rod(s, v(0.0, 0.0, -9.0), v(0.0, 0.0, 9.0), 3.0);
            cut(s, &ball, &[&tool]).unwrap()
        }),
        ("quarter of a ball", |s| {
            let ball = sphere(s, Vec3::ZERO, 8.0).unwrap();
            let one = block(s, v(-10.0, -10.0, -10.0), v(20.0, 10.0, 20.0));
            let two = block(s, v(-10.0, -11.0, -10.0), v(10.0, 22.0, 20.0));
            let ball = cut(s, &ball, &[&one]).unwrap();
            cut(s, &ball, &[&two]).unwrap()
        }),
        ("bobbin", |s| {
            // Faces around one axis: a disc, a cone, a hollow ring, a cone, a disc
            let one = cone(s, end(Vec3::ZERO, 12.0), end(v(0.0, 0.0, 3.0), 9.0)).unwrap();
            let two = rod(s, v(0.0, 0.0, 2.9), v(0.0, 0.0, 11.1), 9.0);
            let three = cone(s, end(v(0.0, 0.0, 11.0), 9.0), end(v(0.0, 0.0, 14.0), 12.0)).unwrap();
            let whole = join(s, &[&one, &two, &three]).unwrap();
            let tool = torus(s, &Axis { origin: v(0.0, 0.0, 7.0), direction: Vec3::Z }, 10.0, 3.0).unwrap();
            cut(s, &whole, &[&tool]).unwrap()
        }),
        ("ring with a flat side", |s| {
            let ring = torus(s, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 10.0, 3.0).unwrap();
            let tool = block(s, v(-20.0, 11.0, -20.0), v(40.0, 40.0, 40.0));
            cut(s, &ring, &[&tool]).unwrap()
        }),
        ("half a ring", |s| {
            let ring = torus(s, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 10.0, 3.0).unwrap();
            let tool = block(s, v(-20.0, 0.5, -20.0), v(40.0, 40.0, 40.0));
            cut(s, &ring, &[&tool]).unwrap()
        }),
        ("cone cut aslant", |s| {
            let cone = cone(s, end(Vec3::ZERO, 6.0), end(v(0.0, 0.0, 9.0), 0.0)).unwrap();
            let tool = rod(s, v(-9.0, 0.0, 3.0), v(9.0, 0.0, 3.5), 1.0);
            cut(s, &cone, &[&tool]).unwrap()
        }),
        ("post on a block", |s| {
            let base = block(s, v(-10.0, -10.0, 0.0), v(20.0, 20.0, 5.0));
            let post = rod(s, v(0.0, 0.0, 4.0), v(0.0, 0.0, 15.0), 4.0);
            join(s, &[&base, &post]).unwrap()
        }),
    ];
    let make = |(name, make): (&'static str, Maker)| {
        let mut shapes = Shapes::default();
        let body = make(&mut shapes);
        (name, shapes, body)
    };
    makers.into_iter().map(make).collect()
}

/// One of them.
pub fn one(name: &str) -> (Shapes, Body) {
    let found = all().into_iter().find(|own| own.0 == name).unwrap();
    (found.1, found.2)
}

/// Checks that a new body has the shape of the old one, face by face, and gives its faces and edges.
pub fn same(name: &str, old: (&Shapes, &Body), new: &exact::Body, from: &[u32]) -> Topology {
    let mut shapes = Shapes::default();
    let body = convert::body(&mut shapes, new).unwrap_or_else(|error| panic!("{name}: {error}"));
    let (was, is) = (measure(old.0, old.1).unwrap(), measure(&shapes, &body).unwrap());
    let close = |what: &str, a: f64, b: f64| {
        assert!((a - b).abs() <= 1e-6 * (1.0 + a.abs()), "{name}: {what} {b} instead of {a}");
    };
    close("volume", was.volume, is.volume);
    close("area", was.area, is.area);
    close("centre", 0.0, (was.centre - is.centre).length());
    let faces = topology(&shapes, &body).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!(faces.faces.len(), new.faces.len(), "{name}: faces");
    let before = topology(old.0, old.1).unwrap();
    let mut areas = vec![0.0; before.faces.len()];
    for face in &faces.faces {
        areas[from[face.surface as usize] as usize] += face.area;
    }
    for (face, area) in before.faces.iter().zip(&areas) {
        close("area of a face", face.area, *area);
    }
    // Every edge has two sides, one each way
    let mut walks = vec![[0; 2]; new.edges.len()];
    for border in new.faces.iter().flat_map(|face| &face.loops) {
        let Loop::Edges(sides) = border else { continue };
        for (k, side) in sides.iter().enumerate() {
            let next = sides[(k + 1) % sides.len()];
            let ends = |side: exact::Side| {
                let edge = &new.edges[side.edge as usize];
                if side.forward { [edge.start, edge.end] } else { [edge.end, edge.start] }
            };
            assert_eq!(ends(*side)[1], ends(next)[0], "{name}: a loop has a gap");
            walks[side.edge as usize][usize::from(side.forward)] += 1;
        }
    }
    if new.solid {
        assert!(walks.iter().all(|walks| *walks == [1, 1]), "{name}: an edge has not two sides");
    }
    for edge in &new.edges {
        let ends = [(edge.start, edge.curve.start_point()), (edge.end, edge.curve.end_point())];
        for (corner, p) in ends {
            let far = (new.corners[corner as usize] - p).length();
            assert!(far < 1e-4, "{name}: an edge ends {far} mm beside its corner");
        }
        assert!(edge.curve.length() > 1e-4, "{name}: an edge of {} mm", edge.curve.length());
    }
    faces
}
