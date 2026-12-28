// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies that share a round surface but follow it with different facets.

use crate::shapes::{add_ears, prism, v, volume};
use body::{Body, Mesh, Shapes, cut, intersect, join, pieces};
use geom::{Frame, Surface};
use num::Vec3;
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

/// A place in space where nothing is parallel to the axes.
fn tilted() -> Frame {
    Frame::new(v(3.0, -7.0, 11.0), v(0.3, -0.5, 0.8), v(1.0, 0.2, 0.1)).unwrap()
}

/// A straight body in a frame over a convex polygon. A side between two points at `radius` from the axis lies on that
/// cylinder; or on a cone, whose radius grows by `slope` per height, and then the polygon is the one at height 0.
pub struct Maker {
    pub shapes: Shapes,
    pub frame: Frame,
    pub radius: f64,
    slope: f64,
}

impl Maker {
    pub fn new(frame: Frame, radius: f64, slope: f64) -> Maker {
        Maker { shapes: Shapes::default(), frame, radius, slope }
    }

    pub fn body(&mut self, base: &[(f64, f64)], low: f64, high: f64) -> Body {
        let mut mesh = prism(base, low, high, 0);
        for p in &mut mesh.points {
            let grown = if on_circle(base, self.radius, p) { 1.0 + self.slope * p.z / self.radius } else { 1.0 };
            *p = self.frame.point(v(p.x * grown, p.y * grown, p.z));
        }
        let plane = |origin: Vec3, z: Vec3| Surface::Plane { frame: Frame::around(origin, z).unwrap() };
        let mut numbers = vec![
            self.shapes.number(plane(self.frame.point(v(0.0, 0.0, low)), self.frame.z)),
            self.shapes.number(plane(self.frame.point(v(0.0, 0.0, high)), self.frame.z)),
        ];
        for (i, a) in base.iter().enumerate() {
            let b = base[(i + 1) % base.len()];
            let on = [*a, b].iter().all(|p| (p.0.hypot(p.1) - self.radius).abs() < 1e-9);
            // A long side between two points of the circle is a flat one.
            let round = on && (b.0 - a.0).hypot(b.1 - a.1) < self.radius;
            let out = self.frame.vector(v(b.1 - a.1, a.0 - b.0, 0.0));
            let surface = if round && self.slope == 0.0 {
                Surface::Cylinder { frame: self.frame, radius: self.radius }
            } else if round {
                Surface::Cone { frame: self.frame, radius: self.radius, half_angle: self.slope.atan() }
            } else {
                plane(self.frame.point(v(a.0, a.1, 0.0)), out)
            };
            numbers.push(self.shapes.number(surface));
        }
        for surface in &mut mesh.surfaces {
            *surface = numbers[*surface as usize];
        }
        Body { mesh, solid: true }
    }

    pub fn block(&mut self, half: f64, low: f64, high: f64) -> Body {
        self.body(&[(-half, -half), (half, -half), (half, half), (-half, half)], low, high)
    }

    pub fn rod(&mut self, sides: u32, turn: f64, low: f64, high: f64) -> Body {
        let base = self.arc(sides, turn, turn + TAU);
        self.body(&base[..sides as usize], low, high)
    }

    /// The whole cone, from its tip up to height 0.
    pub fn tip(&mut self, sides: u32, turn: f64) -> Body {
        let mut mesh = Mesh::default();
        let base = self.arc(sides, turn, turn + TAU);
        mesh.points.extend(base[..sides as usize].iter().map(|p| self.frame.point(v(p.0, p.1, 0.0))));
        mesh.points.push(self.frame.point(v(0.0, 0.0, -self.radius / self.slope)));
        let side = Surface::Cone { frame: self.frame, radius: self.radius, half_angle: self.slope.atan() };
        let numbers = [side, Surface::Plane { frame: self.frame }].map(|surface| self.shapes.number(surface));
        for i in 0..sides {
            mesh.triangles.push([i, sides, (i + 1) % sides]);
            mesh.surfaces.push(numbers[0]);
        }
        for i in 1..sides - 1 {
            mesh.triangles.push([0, i, i + 1]);
            mesh.surfaces.push(numbers[1]);
        }
        Body { mesh, solid: true }
    }

    /// The half of a ball below height 0, down to its pole.
    pub fn bowl(&mut self, sides: u32, turn: f64, rings: u32) -> Body {
        let mut mesh = Mesh::default();
        let base = self.arc(sides, turn, turn + TAU);
        for ring in 0..rings {
            let (sine, cosine) = (ring as f64 / rings as f64 * PI / 2.0).sin_cos();
            let points = base[..sides as usize].iter().map(|p| v(p.0 * cosine, p.1 * cosine, -self.radius * sine));
            mesh.points.extend(points.map(|p| self.frame.point(p)));
        }
        let pole = mesh.points.len() as u32;
        mesh.points.push(self.frame.point(v(0.0, 0.0, -self.radius)));
        let ball = Surface::Sphere { frame: self.frame, radius: self.radius };
        let numbers = [ball, Surface::Plane { frame: self.frame }].map(|surface| self.shapes.number(surface));
        let mut add = |corners: [u32; 3], surface: usize| {
            mesh.triangles.push(corners);
            mesh.surfaces.push(numbers[surface]);
        };
        for i in 0..sides {
            let next = (i + 1) % sides;
            for ring in (0..pole - sides).step_by(sides as usize) {
                add([ring + i, ring + sides + i, ring + sides + next], 0);
                add([ring + i, ring + sides + next, ring + next], 0);
            }
            add([pole - sides + i, pole, pole - sides + next], 0);
        }
        for i in 1..sides - 1 {
            add([0, i, i + 1], 1);
        }
        Body { mesh, solid: true }
    }

    /// Points on the circle, the first and the last at these angles.
    fn arc(&self, sides: u32, from: f64, to: f64) -> Vec<(f64, f64)> {
        let angle = |i: u32| from + (to - from) * i as f64 / sides as f64;
        (0..=sides).map(|i| (self.radius * angle(i).cos(), self.radius * angle(i).sin())).collect()
    }

    /// For each surface that a body has: its area and how many faces it forms.
    fn faces(&self, mesh: &Mesh) -> BTreeMap<u32, (f64, usize)> {
        let mut sides = BTreeMap::new();
        for (i, t) in mesh.triangles.iter().enumerate() {
            for k in 0..3 {
                sides.insert((t[k], t[(k + 1) % 3]), i);
            }
        }
        let mut faces: BTreeMap<u32, (f64, usize)> = BTreeMap::new();
        let mut seen = vec![false; mesh.triangles.len()];
        for first in 0..seen.len() {
            let surface = mesh.surfaces[first];
            let mut open = if seen[first] { vec![] } else { vec![first] };
            faces.entry(surface).or_default().1 += open.len();
            while let Some(i) = open.pop() {
                if !seen[i] {
                    seen[i] = true;
                    let t = mesh.triangles[i];
                    let [a, b, c] = t.map(|p| mesh.points[p as usize]);
                    faces.entry(surface).or_default().0 += (b - a).cross(c - a).length() / 2.0;
                    let next = (0..3).map(|k| sides[&(t[(k + 1) % 3], t[k])]);
                    open.extend(next.filter(|&j| mesh.surfaces[j] == surface));
                }
            }
        }
        faces
    }

    /// The number of faces of each kind: flat and round. And every point of a flat face is in its plane.
    pub fn count(&self, body: &Body) -> [usize; 2] {
        for (t, &surface) in body.mesh.triangles.iter().zip(&body.mesh.surfaces) {
            if let Surface::Plane { frame } = &self.shapes.surfaces[surface as usize] {
                let off = t.map(|i| (body.mesh.points[i as usize] - frame.origin).dot(frame.z).abs());
                assert!(off.iter().all(|&off| off < 1e-8), "{off:?} away from the plane");
            }
        }
        let mut count = [0; 2];
        for (surface, (_, faces)) in self.faces(&body.mesh) {
            count[!matches!(self.shapes.surfaces[surface as usize], Surface::Plane { .. }) as usize] += faces;
        }
        count
    }
}

fn on_circle(base: &[(f64, f64)], radius: f64, p: &Vec3) -> bool {
    base.iter().any(|q| (q.0, q.1) == (p.x, p.y)) && (p.x.hypot(p.y) - radius).abs() < 1e-9
}

#[test]
fn a_plug_fills_its_hole() {
    for (slope, frame) in [(0.0, Frame::WORLD), (0.0, tilted()), (0.4, Frame::WORLD), (-0.3, tilted())] {
        for (sides, other, turn) in [(116, 72, 0.01), (72, 116, 0.0), (90, 90, 0.03), (24, 57, 1.0), (60, 60, 1e-7)] {
            let mut make = Maker::new(frame, 4.0, slope);
            let block = make.block(10.0, 0.0, 5.0);
            let drill = make.rod(sides, 0.3, 0.0, 5.0);
            let plug = make.rod(other, turn, 0.0, 5.0);
            let plate = cut(&make.shapes, &block, &[&drill]).unwrap();
            assert_eq!(make.count(&plate), [6, 1]);
            let whole = join(&make.shapes, &[&plate, &plug]).unwrap();
            assert_eq!(make.count(&whole), [6, 0], "{sides} and {other} sides, slope {slope}");
            assert!((volume(&whole.mesh) - 2000.0).abs() < 1e-3);
            let ring = cut(&make.shapes, &plate, &[&plug]).unwrap();
            assert_eq!(make.count(&ring), [6, 1]);
            assert_eq!(pieces(&intersect(&make.shapes, &plate, &plug).unwrap()).unwrap().len(), 0);
        }
    }
}

#[test]
fn a_plug_with_a_tip_fills_its_hole() {
    for frame in [Frame::WORLD, tilted()] {
        for (sides, other, turn) in [(116, 72, 0.01), (72, 116, 0.0), (90, 90, 0.03), (24, 57, 1.0), (12, 60, 0.3)] {
            let mut make = Maker::new(frame, 4.0, 1.3);
            let block = make.block(10.0, -10.0, 0.0);
            let (drill, plug) = (make.tip(sides, 0.3), make.tip(other, turn));
            let plate = cut(&make.shapes, &block, &[&drill]).unwrap();
            assert_eq!(make.count(&plate), [6, 1]);
            assert!((volume(&plate.mesh) + volume(&drill.mesh) - 4000.0).abs() < 1e-6);
            let whole = join(&make.shapes, &[&plate, &plug]).unwrap();
            assert_eq!(make.count(&whole), [6, 0], "{sides} and {other} sides");
            assert!((volume(&whole.mesh) - 4000.0).abs() < 1e-3);
            assert_eq!(pieces(&intersect(&make.shapes, &plate, &plug).unwrap()).unwrap().len(), 0);
        }
    }
}

#[test]
fn a_pole_of_a_ball_stays_where_it_is() {
    // The tip of the cone is the pole of the ball, and both have the same circle at height 0.
    for frame in [Frame::WORLD, tilted()] {
        for (sides, turn) in [(24, 0.0), (72, 0.3), (7, 1.0)] {
            let mut make = Maker::new(frame, 4.0, 1.0);
            let block = make.block(10.0, -10.0, 0.0);
            let (bowl, tip) = (make.bowl(sides, turn, 8), make.tip(sides, turn));
            let (large, small) = (volume(&bowl.mesh), volume(&tip.mesh));
            let shell = cut(&make.shapes, &bowl, &[&tip]).unwrap();
            assert!((volume(&shell.mesh) - large + small).abs() < 1e-9 * large, "{sides} sides");
            for tools in [vec![&bowl], vec![&bowl, &tip], vec![&tip, &bowl]] {
                let socket = cut(&make.shapes, &block, &tools).unwrap();
                assert!((volume(&socket.mesh) - 4000.0 + large).abs() < 1e-8, "{sides} sides");
                let whole = join(&make.shapes, &[&socket, &bowl]).unwrap();
                assert!((volume(&whole.mesh) - 4000.0).abs() < 1e-8);
                assert_eq!(whole.mesh.points.len(), 8);
            }
        }
    }
}

/// What a bevel takes away at a round corner of the same size: the space between the cone from its tip up to height 0
/// and a wall a little farther out. Its upper side stands in the air just outside of the corner.
fn corner_bevel(make: &mut Maker, angles: &[f64], air: u32) -> Body {
    let depth = make.radius / make.slope;
    let cone = Surface::Cone { frame: make.frame, radius: make.radius, half_angle: make.slope.atan() };
    let bottom = Surface::Plane { frame: Frame { origin: make.frame.point(v(0.0, 0.0, -depth)), ..make.frame } };
    let [cone, bottom] = [cone, bottom].map(|surface| make.shapes.number(surface));
    let mut mesh = Mesh::default();
    let mut add = |corners: [u32; 3], surface| {
        mesh.triangles.push(corners);
        mesh.surfaces.push(surface);
    };
    let last = 3 * angles.len() as u32 - 3;
    let tip = last + 3;
    for one in (0..last).step_by(3) {
        let next = one + 3;
        add([one, next, tip], cone);
        add([one, one + 1, next + 1], air);
        add([one, next + 1, next], air);
        add([one + 1, one + 2, next + 2], air);
        add([one + 1, next + 2, next + 1], air);
        add([tip, next + 2, one + 2], bottom);
    }
    add([tip, 2, 1], air);
    add([tip, 1, 0], air);
    add([tip, last + 1, last + 2], air);
    add([tip, last, last + 1], air);
    let wall = 1.0125 * make.radius;
    for angle in angles {
        for (radius, height) in [(make.radius, 0.0), (wall, 0.0), (wall, -depth)] {
            mesh.points.push(make.frame.point(v(radius * angle.cos(), radius * angle.sin(), height)));
        }
    }
    mesh.points.push(make.frame.point(v(0.0, 0.0, -depth)));
    Body { mesh, solid: true }
}

#[test]
fn a_bevel_as_wide_as_the_round_corner() {
    // The bevel of the corner is a cone with its tip in the bottom. The straight bevels beside it run along the cone.
    let place = Frame { origin: v(-14.3, 29.75, 0.4), ..Frame::WORLD };
    for (frame, turn) in [(place, 0.0), (tilted(), 0.0), (place, PI / 2.0), (tilted(), PI)] {
        let (x, y) = (frame.x * turn.cos() + frame.y * turn.sin(), frame.y * turn.cos() - frame.x * turn.sin());
        let mut make = Maker::new(Frame { x, y, ..frame }, 0.4, 0.0);
        let mut base = make.arc(16, 0.0, PI / 2.0);
        base.extend([(-1.0, 0.4), (-1.0, -1.0), (0.4, -1.0)]);
        let plate = make.body(&base, -0.4, 0.1);
        make.slope = 1.0;
        let air = make.shapes.surfaces.len() as u32;
        make.shapes.surfaces.push(Surface::Plane { frame: Frame::WORLD });
        // Two columns for each facet of the corner.
        let angles: Vec<f64> = (0..=16).flat_map(|i| [0.0, 0.0056].map(|more| i as f64 * PI / 32.0 + more)).collect();
        let mut tools = vec![corner_bevel(&mut make, &angles[..33], air)];
        // Straight ones along both sides.
        for (points, along) in
            [([(0.0, -0.4), (0.4, -0.4), (0.4, 0.0)], false), ([(0.0, 0.4), (0.4, 0.0), (0.4, 0.4)], true)]
        {
            let Frame { origin, x, y, z } = make.frame;
            let frame = if along { Frame { origin, x: y, y: -z, z: -x } } else { Frame { origin, x, y: z, z: -y } };
            let mut side = Maker { shapes: std::mem::take(&mut make.shapes), frame, radius: 1.0, slope: 0.0 };
            tools.push(side.body(&points, 0.0, 2.0));
            make.shapes = side.shapes;
        }
        let done = cut(&make.shapes, &plate, &tools.iter().collect::<Vec<&Body>>()).unwrap();
        assert!(!done.mesh.surfaces.contains(&air), "a side of the tool that stands in the air is left");
        assert_eq!(make.count(&done), [8, 2]);
        // The lower part: a square, the two sides and a quarter of the cone. The upper part: a fifth of the plate.
        let lower = 0.4 + 2.0 * 0.4 * 0.4 / 2.0 + PI * 0.4 * 0.4 * 0.4 / 12.0;
        let exact = lower + 0.1 * (1.4 * 1.4 - 0.16 + PI * 0.04);
        assert!((volume(&done.mesh) - exact).abs() < 2e-4, "{} and {exact}", volume(&done.mesh));
    }
}

#[test]
fn an_end_with_more_points_than_lines() {
    for (slope, frame) in [(0.0, tilted()), (0.4, Frame::WORLD), (1.8, tilted()), (-0.3, tilted())] {
        let mut make = Maker::new(frame, 4.0, slope);
        let rod = make.rod(60, 0.2, 0.0, 5.0);
        let [lower, upper] = [false, true].map(|top| {
            let mut mesh = rod.mesh.clone();
            let radius = 4.0 + if top { 5.0 * slope } else { 0.0 };
            add_ears(&mut mesh, 60, top, |a, b| {
                let p = frame.local((a + b) / 2.0);
                let longer = radius / p.x.hypot(p.y);
                frame.point(v(p.x * longer, p.y * longer, p.z))
            });
            Body { mesh, solid: true }
        });
        let common = intersect(&make.shapes, &lower, &upper).unwrap();
        assert_eq!(make.count(&common), [2, 1], "slope {slope}");
        assert!((volume(&common.mesh) - volume(&rod.mesh)).abs() < 1e-6 * volume(&rod.mesh));
        let nothing = cut(&make.shapes, &lower, &[&upper]).unwrap();
        assert_eq!(nothing.mesh.triangles.len(), 0, "slope {slope}");
    }
}

#[test]
fn half_of_a_hole_goes_on_deeper() {
    // A keyhole: the arc of the second tool begins and ends where the hole has no line.
    for frame in [Frame::WORLD, tilted()] {
        let mut make = Maker::new(frame, 4.0, 0.0);
        let block = make.block(10.0, 0.0, 9.0);
        let drill = make.rod(116, 0.0353, 0.0, 3.0);
        let half = make.arc(71, 0.0, PI);
        let half = make.body(&half, 3.0, 7.0);
        let first = cut(&make.shapes, &block, &[&drill]).unwrap();
        let both = cut(&make.shapes, &first, &[&half]).unwrap();
        // The bottom of the hole keeps one half; the deeper half has a bottom and a flat side of its own.
        assert_eq!(make.count(&both), [6 + 3, 1]);
        let exact = 3600.0 - 16.0 * PI * 3.0 - 8.0 * PI * 4.0;
        assert!((volume(&both.mesh) - exact).abs() < 0.2);
        let at_once = cut(&make.shapes, &block, &[&half, &drill]).unwrap();
        assert_eq!(make.count(&at_once), [6 + 3, 1]);
    }
}

#[test]
fn corners_between_two_lines_stay_in_their_planes() {
    // A slot opens the side of the hole in the middle of facets. The same hole is then drilled again with others.
    for frame in [Frame::WORLD, tilted()] {
        for turn in [0.0, 0.01, 0.02, 0.05] {
            let mut make = Maker::new(frame, 4.0, 0.0);
            let block = make.block(10.0, 0.0, 9.0);
            let drill = make.rod(80, 0.0353, 0.0, 6.0);
            let slot = make.body(&[(-1.1, 0.0), (1.3, 0.0), (1.4, 7.0), (-1.2, 7.0)], 1.0, 4.0);
            let first = cut(&make.shapes, &block, &[&drill, &slot]).unwrap();
            assert_eq!(make.count(&first), [6 + 1 + 5, 1]);
            let again = make.rod(110, turn, 2.0, 8.0);
            let deeper = cut(&make.shapes, &first, &[&again]).unwrap();
            assert_eq!(make.count(&deeper), [6 + 1 + 5, 1], "turned by {turn}");
            let refill = make.rod(100, turn, 0.0, 8.0);
            let whole = join(&make.shapes, &[&deeper, &refill]).unwrap();
            assert_eq!(make.count(&whole), [6 + 5, 1], "turned by {turn}");
        }
    }
}

#[test]
fn a_round_end_goes_on_from_flat_sides() {
    // The sides of the block touch the rod where the rod has no line, and end there.
    for frame in [Frame::WORLD, tilted()] {
        // Flush: top, bottom and three sides. Rod shorter: the front and its own end as well. Longer: its own end.
        for (turn, low, flat) in [(0.0, 0.0, 5), (0.0353, 0.0, 5), (0.01, 1.0, 7), (0.05, -1.0, 6)] {
            let mut make = Maker::new(frame, 4.0, 0.0);
            let block = make.body(&[(-4.0, 0.0), (4.0, 0.0), (4.0, 10.0), (-4.0, 10.0)], 0.0, 5.0);
            let rod = make.rod(116, turn, low, 5.0);
            let whole = join(&make.shapes, &[&block, &rod]).unwrap();
            assert_eq!(make.count(&whole), [flat, 1], "turned by {turn}, from {low}");
            let exact = 400.0 + 8.0 * PI * (5.0 - low) + if low < 0.0 { 8.0 * PI * -low } else { 0.0 };
            assert!((volume(&whole.mesh) - exact).abs() < 0.1, "{} and {exact}", volume(&whole.mesh));
        }
    }
}

#[test]
fn a_pin_touches_a_round_corner_from_inside() {
    // A pocket with a quarter of a cylinder between two flat sides, and a pin on its floor. The pin touches the pocket
    // along one line: where the cylinder begins, in its middle, or nowhere by a few thousandths.
    for frame in [Frame::WORLD, tilted()] {
        for (turn, apart) in [(0.0, 0.0), (0.7, 0.0), (0.3, 1e-3), (PI / 2.0, 0.0)] {
            for (sides, own) in [(96, 72), (48, 384), (120, 60), (72, 500)] {
                let mut make = Maker::new(frame, 7.0, 0.0);
                let block = make.block(10.0, 0.0, 9.0);
                let mut base = make.arc(sides / 4, 0.0, PI / 2.0);
                base.extend([(-6.0, 7.0), (-6.0, -6.0), (7.0, -6.0)]);
                let pocket = make.body(&base, 2.0, 9.0);
                let tray = cut(&make.shapes, &block, &[&pocket]).unwrap();
                assert_eq!(make.count(&tray), [6 + 5, 1]);

                let aside = 7.0 - 3.0 - apart;
                let origin = frame.point(v(aside * turn.cos(), aside * turn.sin(), 0.0));
                let shapes = std::mem::take(&mut make.shapes);
                let mut pin = Maker { shapes, frame: Frame { origin, ..frame }, radius: 3.0, slope: 0.0 };
                let post = pin.rod(own, 0.107, 1.0, 9.0);
                let exact = volume(&tray.mesh) + volume(&post.mesh) * 7.0 / 8.0;

                // The top of the pin is a face of its own beside the rim, although both are in one plane. A line in the
                // middle of the corner divides it.
                let whole = join(&pin.shapes, &[&tray, &post]).unwrap();
                let case = format!("turned by {turn}, {apart} apart, {sides} and {own} sides");
                let corners = if turn == 0.7 { 2 } else { 1 };
                assert_eq!(pin.count(&whole), [6 + 5 + 1, corners + 1], "{case}");
                // More lines make the pocket and the pin larger, nearer to their exact size: by what lies between a facet
                // and its arc, for the two facets on each side of the line at most.
                let beyond = |radius: f64, sides: u32| {
                    let turn = 2.0 * PI / f64::from(sides);
                    4.0 * radius * radius / 2.0 * (turn - turn.sin()) * 7.0 + 1e-6
                };
                let more = volume(&whole.mesh) - exact;
                assert!(-beyond(7.0, sides) < more && more < beyond(3.0, own), "{case}: {more}");
                // A hole of this size in a plug for the pocket has a wall all round.
                let plug = cut(&pin.shapes, &pocket, &[&post]).unwrap();
                assert_eq!(pin.count(&plug), [2 + 4, 2], "{case}");
            }
        }
    }
}
