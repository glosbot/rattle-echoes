// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Small bodies for the tests and ways to name their edges.

use body::{Body, Shapes, Topology, topology};
use feature::{Bevel, BevelSize, Extrude, Radius, Rounding, chamfer, chosen, extrude, fillet};
use geom::{Curve, DISTANCE, Frame, Segment, Surface};
use num::{Result, Vec3};
use sketch::Border;
use std::f64::consts::TAU;

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().expect("two points");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

pub fn arc(x: f64, y: f64, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame { origin: v(x, y, 0.0), ..Frame::WORLD }, radius }, start, end }
}

pub fn outline(pieces: Vec<Segment>) -> Border {
    pieces.into_iter().enumerate().map(|(i, piece)| (i as u32, piece)).collect()
}

pub fn polygon(corners: &[(f64, f64)]) -> Border {
    let at = |i: usize| v(corners[i % corners.len()].0, corners[i % corners.len()].1, 0.0);
    outline((0..corners.len()).map(|i| line(at(i), at(i + 1))).collect())
}

/// From -x/2 to x/2 and from -y/2 to y/2.
pub fn rectangle(x: f64, y: f64) -> Border {
    let (x, y) = (x / 2.0, y / 2.0);
    polygon(&[(-x, -y), (x, -y), (x, y), (-x, y)])
}

pub fn circle(x: f64, y: f64, radius: f64) -> Border {
    outline(vec![arc(x, y, radius, 0.0, TAU)])
}

pub fn rounded(x: f64, y: f64, radius: f64) -> Border {
    let (x, y, quarter) = (x / 2.0, y / 2.0, TAU / 4.0);
    let (a, b) = (x - radius, y - radius);
    outline(vec![
        line(v(-a, -y, 0.0), v(a, -y, 0.0)),
        arc(a, -b, radius, 3.0 * quarter, 4.0 * quarter),
        line(v(x, -b, 0.0), v(x, b, 0.0)),
        arc(a, b, radius, 0.0, quarter),
        line(v(a, y, 0.0), v(-a, y, 0.0)),
        arc(-a, b, radius, quarter, 2.0 * quarter),
        line(v(-x, b, 0.0), v(-x, -b, 0.0)),
        arc(-a, -b, radius, 2.0 * quarter, 3.0 * quarter),
    ])
}

/// A polygon with a radius at each corner, left and right turns alike. With its area and the length around it.
pub fn soft(corners: &[(f64, f64, f64)]) -> (Border, f64, f64) {
    let count = corners.len();
    let at = |i: usize| v(corners[i % count].0, corners[i % count].1, 0.0);
    let (mut pieces, mut area, mut length) = (Vec::new(), 0.0, 0.0);
    let mut from: Option<Vec3> = None;
    for i in count..=2 * count {
        let (into, out) = ((at(i) - at(i - 1)).unit().unwrap(), (at(i + 1) - at(i)).unit().unwrap());
        let (radius, turn) = (corners[i % count].2, into.cross(out).z.atan2(into.dot(out)));
        let short = radius * (turn / 2.0).tan().abs();
        let (start, end) = (at(i) - into * short, at(i) + out * short);
        if let Some(from) = from {
            pieces.push(line(from, start));
            length += (start - from).length() + radius * turn.abs();
            area += at(i - 1).cross(at(i)).z / 2.0;
            area -= turn.signum() * (radius * short - radius * radius * turn.abs() / 2.0);
            let middle = start + v(-into.y, into.x, 0.0) * (radius * turn.signum());
            let angle = |p: Vec3| (p.y - middle.y).atan2(p.x - middle.x);
            pieces.push(if turn > 0.0 {
                arc(middle.x, middle.y, radius, angle(start), angle(start) + turn)
            } else {
                arc(middle.x, middle.y, radius, angle(end), angle(end) - turn).reversed()
            });
        }
        from = Some(end);
    }
    (outline(pieces), area, length)
}

/// An outline the other way round, as a hole.
pub fn hole(border: Border) -> Border {
    border.into_iter().rev().map(|(number, piece)| (number, piece.reversed())).collect()
}

/// The part of a circle around 0 above y = 0.
pub fn half(radius: f64) -> Border {
    outline(vec![arc(0.0, 0.0, radius, 0.0, TAU / 2.0), line(v(-radius, 0.0, 0.0), v(radius, 0.0, 0.0))])
}

pub fn prism(shapes: &mut Shapes, borders: &[Border], start: f64, end: f64) -> Body {
    placed(shapes, Frame::WORLD, borders, start, end)
}

pub fn placed(shapes: &mut Shapes, place: Frame, borders: &[Border], start: f64, end: f64) -> Body {
    extrude(shapes, &Extrude { place, borders, start, end, taper: [0.0, 0.0], solid: true }).expect("a prism")
}

fn constant((edges, radius): &(Vec<u32>, f64)) -> Rounding {
    Rounding { edges: edges.clone(), radius: Radius::Constant(*radius), smooth: false }
}

#[derive(Clone)]
pub struct Part {
    pub shapes: Shapes,
    pub body: Body,
    pub topology: Topology,
}

impl Part {
    pub fn new(shapes: Shapes, body: Body) -> Part {
        let topology = topology(&shapes, &body).expect("faces and edges");
        Part { shapes, body, topology }
    }

    pub fn prism(borders: &[Border], start: f64, end: f64) -> Part {
        let mut shapes = Shapes::default();
        let body = prism(&mut shapes, borders, start, end);
        Part::new(shapes, body)
    }

    pub fn volume(&self) -> f64 {
        body::measure(&self.shapes, &self.body).expect("measures").volume
    }

    /// The edges whose middle passes a test.
    pub fn edges(&self, choose: impl Fn(Vec3) -> bool) -> Vec<u32> {
        let middle = |curve: &Segment| curve.curve.point((curve.start + curve.end) / 2.0);
        let all = self.topology.edges.iter().enumerate();
        all.filter(|(_, edge)| choose(middle(&edge.curve))).map(|(number, _)| number as u32).collect()
    }

    pub fn try_bevel(&mut self, edges: Vec<u32>, size: BevelSize) -> Result<Part> {
        let body = chamfer(&mut self.shapes, &self.body, &self.topology, &[Bevel { edges, size }])?;
        Ok(Part::new(self.shapes.clone(), body))
    }

    pub fn bevel(&mut self, edges: Vec<u32>, distance: f64) -> Part {
        self.try_bevel(edges, BevelSize::Equal(distance)).unwrap_or_else(|error| panic!("{error:?}"))
    }

    pub fn try_round(&mut self, edges: Vec<u32>, radius: f64) -> Result<Part> {
        self.round_all(&[(edges, radius)])
    }

    pub fn round_all(&mut self, roundings: &[(Vec<u32>, f64)]) -> Result<Part> {
        let roundings: Vec<Rounding> = roundings.iter().map(constant).collect();
        let body = fillet(&mut self.shapes, &self.body, &self.topology, &roundings, true)?;
        let part = Part::new(self.shapes.clone(), body);
        part.lies_on_its_surfaces();
        Ok(part)
    }

    /// Every facet lies within the allowed distance of the exact surface that it belongs to.
    #[track_caller]
    pub fn lies_on_its_surfaces(&self) {
        let mesh = &self.body.mesh;
        // One search for each spline surface: to prepare it takes longer than to use it.
        let finder = |surface: &Surface| match surface {
            Surface::Spline(spline) => Some(spline.clone()),
            _ => None,
        };
        let splines: Vec<_> = self.shapes.surfaces.iter().map(finder).collect();
        let finders: Vec<_> = splines.iter().map(|spline| spline.as_ref().map(|spline| spline.finder())).collect();
        for (triangle, surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
            let [a, b, c] = triangle.map(|i| mesh.points[i as usize]);
            for p in [a, b, c, (a + b) * 0.5, (b + c) * 0.5, (c + a) * 0.5, (a + b + c) * (1.0 / 3.0)] {
                let exact = &self.shapes.surfaces[*surface as usize];
                // The facets of a spline surface may lie a little farther away, as in the tests of `body`.
                let limit = if matches!(exact, Surface::Spline(_)) { 0.0021 } else { DISTANCE + 1e-5 };
                let finder = &finders[*surface as usize];
                let off = finder.as_ref().map_or_else(|| exact.nearest(p), |finder| finder.nearest(p)).distance;
                assert!(off.abs() <= limit, "{off} mm beside surface {surface} at {p:?}");
            }
        }
    }

    /// How many rules of ours that nobody has compared with Fusion a rounding needs.
    pub fn chosen(&self, edges: &[u32], radius: f64) -> usize {
        chosen(&self.shapes, &self.topology, &[constant(&(edges.to_vec(), radius))]).expect("rules").len()
    }

    pub fn round(&mut self, edges: Vec<u32>, radius: f64) -> Part {
        self.try_round(edges, radius).unwrap_or_else(|error| panic!("{error:?}"))
    }

    fn count(&self, kind: impl Fn(&Surface) -> bool) -> usize {
        self.topology.faces.iter().filter(|face| kind(&self.shapes.surfaces[face.surface as usize])).count()
    }

    /// How many faces are planes, cylinders and cones. There are no others.
    pub fn faces(&self) -> [usize; 3] {
        let count = [
            self.count(|surface| matches!(surface, Surface::Plane { .. })),
            self.count(|surface| matches!(surface, Surface::Cylinder { .. })),
            self.count(|surface| matches!(surface, Surface::Cone { .. })),
        ];
        assert_eq!(count.iter().sum::<usize>(), self.topology.faces.len());
        count
    }

    /// How many faces are planes, cylinders, spheres and tori. There are no others.
    pub fn round_faces(&self) -> [usize; 4] {
        let count = [
            self.count(|surface| matches!(surface, Surface::Plane { .. })),
            self.count(|surface| matches!(surface, Surface::Cylinder { .. })),
            self.count(|surface| matches!(surface, Surface::Sphere { .. })),
            self.count(|surface| matches!(surface, Surface::Torus { .. })),
        ];
        assert_eq!(count.iter().sum::<usize>(), self.topology.faces.len());
        count
    }
}

/// The exact measures of a body are found from its facets, which are 0.002 mm fine.
#[track_caller]
pub fn close(got: f64, wanted: f64) {
    assert!((got - wanted).abs() <= 1e-5 * (1.0 + wanted.abs()), "{got}, by hand {wanted}");
}

/// The integral from a to b.
pub fn sum(a: f64, b: f64, height: impl Fn(f64) -> f64) -> f64 {
    let steps = 2000;
    let step = (b - a) / f64::from(steps);
    let part = |i: u32| {
        let from = a + step * f64::from(i);
        (height(from) + 4.0 * height(from + step / 2.0) + height(from + step)) * step / 6.0
    };
    (0..steps).map(part).sum()
}
