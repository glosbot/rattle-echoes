// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surface bodies whose free borders come to a sharp fold at a slant.

use crate::parts::{Part, arc, close, line, outline, polygon, v};
use crate::{area, face, try_offset};
use feature::thicken;
use std::f64::consts::PI;

/// Two flat faces with a fold along y from 0 to `wide`: one in z = 0 towards -x, `long[0]` mm, the other bent down by
/// `angle`. Their borders begin at the fold with the slopes `low`, and end there with the slopes `high`: so many
/// millimetres of y for each away from the fold.
struct Fold {
    angle: f64,
    long: [f64; 2],
    wide: f64,
    low: [f64; 2],
    high: [f64; 2],
}

impl Fold {
    fn part(&self) -> Part {
        let (sin, cos) = self.angle.to_radians().sin_cos();
        let [a, b] = self.long;
        let row = |x: f64, z: f64, long: f64, i: usize| {
            [v(x, self.low[i] * long, z), v(x, self.wide + self.high[i] * long, z)]
        };
        let [[p, q], [r, s]] = [row(-a, 0.0, a, 0), row(b * cos, -b * sin, b, 1)];
        let corners = [v(0.0, 0.0, 0.0), v(0.0, self.wide, 0.0), q, p, r, s];
        crate::vanish::flat_sheet(&corners, &[&[0, 1, 2, 3], &[0, 4, 5, 1]])
    }

    /// The area behind: each face keeps its borders as lines, and ends at the new fold.
    fn area(&self, by: f64) -> f64 {
        let more = by * (self.angle.to_radians() / 2.0).tan();
        let one = |i: usize| {
            let far = self.long[i];
            // From -more to far, as wide as wide + (high - low) * u
            let slope = self.high[i] - self.low[i];
            self.wide * (far + more) + slope * (far * far - more * more) / 2.0
        };
        one(0) + one(1)
    }
}

fn cot(degrees: f64) -> f64 {
    1.0 / degrees.to_radians().tan()
}

#[test]
fn two_flat_faces() {
    let (a, b) = (cot(45.0), cot(80.0));
    let square = [0.0, 0.0];
    for (fold, edges) in [
        (Fold { angle: 90.0, long: [20.0, 20.0], wide: 60.0, low: [a, b], high: [-b, -a] }, 9),
        (Fold { angle: 30.0, long: [20.0, 20.0], wide: 60.0, low: [a, b], high: [-b, -a] }, 9),
        (Fold { angle: 150.0, long: [20.0, 20.0], wide: 60.0, low: [a, b], high: [-b, -a] }, 9),
        // Mirrored to each other: both come to the same place
        (Fold { angle: 90.0, long: [20.0, 20.0], wide: 60.0, low: [a, a], high: [-a, -a] }, 7),
        // One end only, and one face only
        (Fold { angle: 90.0, long: [20.0, 15.0], wide: 40.0, low: [a, 0.0], high: square }, 8),
        // They become wider
        (Fold { angle: 90.0, long: [20.0, 20.0], wide: 40.0, low: [-a, -b], high: square }, 8),
        // Both borders lean the same way
        (Fold { angle: 60.0, long: [25.0, 12.0], wide: 30.0, low: [a, -b], high: [a, -b] }, 9),
    ] {
        let part = fold.part();
        let all = [0, 1];
        for by in [2.0, -2.0, 0.01, -0.01] {
            let sheet = try_offset(&part, &all, by).unwrap_or_else(|error| panic!("{by}: {error}"));
            close(area(&sheet), fold.area(by));
            assert_eq!((sheet.topology.faces.len(), sheet.topology.edges.len()), (2, edges), "{by}");
        }
    }
}

#[test]
fn faces_of_a_prism() {
    let slanted = Part::prism(&[polygon(&[(0.0, 0.0), (20.0, 5.0), (20.0, 30.0), (0.0, 30.0)])], 0.0, 10.0);
    let faces = [face(&slanted, 10.0, 15.0, 10.0), face(&slanted, 20.0, 15.0, 5.0)];
    let sheet = try_offset(&slanted, &faces, 1.0).expect("a sheet");
    // The top is longer by a quarter of a millimetre: that is the piece of free border along the fold
    let short = sheet.topology.edges.iter().filter(|edge| edge.length < 1.0).collect::<Vec<_>>();
    let [step] = short[..] else { panic!("{} short edges", short.len()) };
    close(step.length, 0.25);
    assert_eq!(step.faces.len(), 1);
    // With the bottom, there and back
    let other = face(&slanted, 10.0, 15.0, 0.0);
    let sheet = try_offset(&slanted, &[faces[0], faces[1], other], -1.0).expect("a sheet");
    close(area(&sheet), 2.0 * (30.0 * 19.0 - 19.0 * 19.0 / 8.0) + 25.0 * 8.0);
}

#[test]
fn a_flat_and_a_round_face() {
    // A quarter of a rod, cut off by the plane y = x / 2 at one end. Its flat side x = 0 ends square to the fold
    let r = 20.0;
    let sides = vec![
        line(v(0.0, 0.0, 0.0), v(r, 0.0, 0.0)),
        arc(0.0, 0.0, r, 0.0, PI / 2.0),
        line(v(0.0, r, 0.0), v(0.0, 0.0, 0.0)),
    ];
    let mut rod = Part::prism(&[outline(sides)], 0.0, 60.0);
    // The knife: a wedge below z = (r - x) / 2, so that nothing is cut at x = r
    let place = geom::Frame { origin: v(0.0, 0.0, 0.0), x: num::Vec3::X, y: num::Vec3::Z, z: v(0.0, -1.0, 0.0) };
    let border = polygon(&[(-20.0, -10.0), (40.0, -10.0), (-20.0, 20.0)]);
    let knife = crate::parts::placed(&mut rod.shapes, place, &[border], -40.0, 40.0);
    let body = body::cut(&rod.shapes, &rod.body, &[&knife]).expect("a slanted end");
    let rod = Part::new(rod.shapes, body);
    let faces = [face(&rod, r * 0.6, r * 0.8, 40.0), face(&rod, 0.0, 10.0, 40.0)];
    for by in [2.0, -2.0] {
        let sheet = try_offset(&rod, &faces, by).unwrap_or_else(|error| panic!("{by}: {error}"));
        // The flat side goes to x = -by and ends at z = 10. The round one: its border goes along its own normals, so at
        // the angle a it is where it was, z = (r - r cos a) / 2, from x = -by up to z along the arc, down to y = 0
        let big = r + by;
        let last = (-by / big).acos();
        let round = big * (60.0 * last - (r * last - r * last.sin()) / 2.0);
        let flat = (60.0 - 10.0) * (big * big - by * by).sqrt();
        close(area(&sheet), round + flat);
    }
}

/// Both rims go to the middle between the two places to which the normals of their faces lead, because the two skins need
/// one line there. With the corner at (20 + d, 5 + d / 8, 10 + d), the solid between the sheet and its copy at the distance
/// d is a polyhedron with two bent quadrilaterals for the slanted rims, which has the volume below.
#[test]
fn a_thick_one_has_its_corner_halfway() {
    let slanted = Part::prism(&[polygon(&[(0.0, 0.0), (20.0, 5.0), (20.0, 30.0), (0.0, 30.0)])], 0.0, 10.0);
    let faces = [face(&slanted, 10.0, 15.0, 10.0), face(&slanted, 20.0, 15.0, 5.0)];
    let sheet = try_offset(&slanted, &faces, 0.0).expect("a sheet");
    let volume = |d: f64| 800.0 * d + 25.3125 * d * d - d * d * d / 24.0;
    for (by, both) in [(1.0, false), (-1.0, false), (1.0, true), (0.5, true)] {
        let mut shapes = sheet.shapes.clone();
        let solid = thicken(&mut shapes, &sheet.body, by, both).unwrap_or_else(|error| panic!("{by} {both}: {error}"));
        let expected = if both { volume(by) - volume(-by) } else { volume(by).abs() };
        close(body::measure(&shapes, &solid).unwrap().volume, expected);
        let topology = body::topology(&shapes, &solid).unwrap();
        assert_eq!((topology.faces.len(), topology.edges.len(), topology.corners.len()), (9, 19, 12), "{by} {both}");
        let ends = if both { vec![by, -by] } else { vec![by] };
        for d in ends {
            let halfway = v(20.0 + d, 5.0 + d / 8.0, 10.0 + d);
            assert!(topology.corners.iter().any(|corner| (*corner - halfway).length() < 1e-9), "{by} {both}: {d}");
        }
    }
}
