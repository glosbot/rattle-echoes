// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings along bent edges that end at other faces, compared with volumes and places calculated by hand.

use crate::parts::*;
use body::{Body, Shapes};
use geom::{Curve, Frame, Segment, Surface};
use num::{Fault, Vec3};
use sketch::Border;
use std::f64::consts::{PI, TAU};

/// A quarter of a circle or less, from the x axis on, with the arc as a spline. So its wall is a spline surface.
fn sector(radius: f64, angle: f64) -> Border {
    let arc = arc(0.0, 0.0, radius, 0.0, angle).to_spline();
    let (start, end) = arc.domain();
    let (first, last) = (arc.point(start), arc.point(end));
    outline(vec![
        line(Vec3::ZERO, first),
        Segment { curve: Curve::Spline(arc.into()), start, end },
        line(last, Vec3::ZERO),
    ])
}

/// The volume between a wall with this radius, a flat face and the ball that rolls between them, along the whole angle.
/// `side` is 1 where the ball lies outside of the wall and -1 where it lies inside.
fn around_the_axis(wall: f64, radius: f64, side: f64, angle: f64) -> f64 {
    let far = wall + side * radius;
    let square = (far * far - wall * wall).abs() / 2.0 * radius;
    let quarter = PI * radius * radius / 4.0 * (far - side * 4.0 * radius / (3.0 * PI));
    angle * (square - quarter)
}

#[track_caller]
fn adds(before: &Part, after: &Part, wanted: f64) {
    let got = after.volume() - before.volume();
    assert!((got - wanted).abs() <= 2e-5 * wanted.abs() + 5e-5, "adds {got}, by hand {wanted}");
}

fn on_circle(radius: f64, z: f64) -> impl Fn(Vec3) -> bool {
    move |p| p.z == z && (p.x.hypot(p.y) - radius).abs() < 1e-6
}

const ANGLE: f64 = 1.2;

#[test]
fn an_outer_edge_between_two_flat_ends() {
    for radius in [0.2, 1.5] {
        let mut part = Part::prism(&[sector(10.0, ANGLE)], 0.0, 5.0);
        let edges = part.edges(on_circle(10.0, 5.0));
        assert_eq!(edges.len(), 1);
        let done = part.round(edges, radius);
        adds(&part, &done, -around_the_axis(10.0, radius, -1.0, ANGLE));
        assert_eq!((done.topology.faces.len(), done.topology.edges.len()), (6, 12));
    }
}

/// The ends of the floor and of the wall lie in the same planes, and the rounding ends there, too.
#[test]
fn an_inner_edge_between_two_flat_ends() {
    for radius in [0.2, 1.5] {
        let mut shapes = Shapes::default();
        let floor = prism(&mut shapes, &[sector(10.0, ANGLE)], -2.0, 0.0);
        let post = prism(&mut shapes, &[sector(4.0, ANGLE)], -1.0, 5.0);
        let mut part = Part::new(shapes.clone(), body::join(&shapes, &[&floor, &post]).expect("a body"));
        let edges = part.edges(on_circle(4.0, 0.0));
        assert_eq!(edges.len(), 1);
        let done = part.round(edges, radius);
        adds(&part, &done, around_the_axis(4.0, radius, 1.0, ANGLE));
        assert_eq!(done.topology.faces.len(), part.topology.faces.len() + 1);
    }
}

/// The floor goes on beyond the ends of the wall. The rounding ends in the planes of these ends, which grow.
#[test]
fn a_wall_that_ends_on_a_floor() {
    for radius in [0.2, 1.5] {
        let mut shapes = Shapes::default();
        let floor = prism(&mut shapes, &[rectangle(30.0, 30.0)], -2.0, 0.0);
        let post = prism(&mut shapes, &[sector(4.0, ANGLE)], -1.0, 5.0);
        let mut part = Part::new(shapes.clone(), body::join(&shapes, &[&floor, &post]).expect("a body"));
        let edges = part.edges(on_circle(4.0, 0.0));
        assert_eq!(edges.len(), 1);
        let done = part.round(edges, radius);
        adds(&part, &done, around_the_axis(4.0, radius, 1.0, ANGLE));
        assert_eq!(done.topology.faces.len(), part.topology.faces.len() + 1);
    }
}

/// The edge ends at a wall that stands on the upper face. The wall goes down to the rounding.
#[test]
fn an_outer_edge_that_ends_at_a_wall() {
    const WALL: f64 = 0.7;
    for radius in [0.2, 1.5] {
        let mut shapes = Shapes::default();
        let block = prism(&mut shapes, &[sector(10.0, ANGLE)], 0.0, 8.0);
        let far = |angle: f64| (20.0 * angle.cos(), 20.0 * angle.sin());
        let wedge = prism(&mut shapes, &[polygon(&[(0.0, 0.0), far(-0.5), far(WALL)])], 5.0, 9.0);
        let mut part = Part::new(shapes.clone(), body::cut(&shapes, &block, &[&wedge]).expect("a body"));
        let edges = part.edges(on_circle(10.0, 5.0));
        assert_eq!(edges.len(), 1);
        let done = part.round(edges, radius);
        adds(&part, &done, -around_the_axis(10.0, radius, -1.0, WALL));
        assert_eq!(done.topology.faces.len(), part.topology.faces.len() + 1);
    }
}

/// A pin on a floor that rises along x. The pin has a flat top, and where the floor reaches it the edge between them
/// ends.
#[derive(Clone, Copy)]
struct Sinking {
    slope: f64,
    top: f64,
}

const PIN: f64 = 3.0;
const STEEP: Sinking = Sinking { slope: 0.5, top: 0.8 };
/// Here the ball touches the floor long after it has left the pin.
const SLOW: Sinking = Sinking { slope: 0.0873, top: 0.12 };

/// With `end` the pin also ends at a wall across the slope, before the floor reaches its top.
fn sinking(Sinking { slope, top }: Sinking, end: Option<f64>) -> Part {
    let frame = Frame::new(Vec3::ZERO, v(-slope.sin(), 0.0, slope.cos()), v(slope.cos(), 0.0, slope.sin()));
    let mut shapes = Shapes::default();
    let floor = placed(&mut shapes, frame.expect("a frame"), &[rectangle(40.0, 40.0)], -6.0, 0.0);
    let border = match end {
        None => circle(0.0, 0.0, PIN),
        Some(end) => {
            let half = (end / PIN).acos();
            let round = arc(0.0, 0.0, PIN, half, TAU - half);
            let (from, to) = (round.end_point(), round.start_point());
            outline(vec![round, line(from, to)])
        }
    };
    let pin = prism(&mut shapes, &[border], -4.0, top);
    Part::new(shapes.clone(), body::join(&shapes, &[&floor, &pin]).expect("a body"))
}

impl Sinking {
    /// The centre of the ball beside the pin and on the floor, for an angle around the pin.
    fn centre(self, angle: f64, radius: f64) -> Vec3 {
        let far = PIN + radius;
        let floor = far * angle.cos() * self.slope.tan();
        v(far * angle.cos(), far * angle.sin(), floor + radius / self.slope.cos())
    }

    /// Where the ball touches the floor.
    fn foot(self, angle: f64, radius: f64) -> Vec3 {
        self.centre(angle, radius) - v(-self.slope.sin(), 0.0, self.slope.cos()) * radius
    }

    /// The angles at which the ball touches the pin and the floor at the height of the top.
    fn ends(self, radius: f64) -> [f64; 2] {
        let far = (PIN + radius) * self.slope.tan();
        let up = 1.0 / self.slope.cos();
        [up, up - self.slope.cos()].map(|up| ((self.top - radius * up) / far).acos())
    }
}

#[track_caller]
fn has_corner(part: &Part, wanted: Vec3) {
    let near = part.topology.corners.iter().map(|corner| (*corner - wanted).length()).fold(f64::INFINITY, f64::min);
    assert!(near < 1e-5, "the nearest corner is {near} mm away from {wanted:?}");
}

/// What lies between the pin, the floor and the ball, below the top of the pin and up to `end` along x.
fn beside_the_pin(pin: Sinking, radius: f64, end: f64) -> f64 {
    const RINGS: i32 = 100;
    const PARTS: i32 = 800;
    let (width, part) = (1.5 * radius / f64::from(RINGS), PI / f64::from(PARTS));
    let mut sum = 0.0;
    for (i, j) in (0..RINGS).flat_map(|i| (0..PARTS).map(move |j| (i, j))) {
        let (far, angle) = (PIN + width * (f64::from(i) + 0.5), part * (f64::from(j) + 0.5));
        let (x, y) = (far * angle.cos(), far * angle.sin());
        let floor = x * pin.slope.tan();
        // From above, the line where the ball touches the floor is a circle around this place.
        let beyond = (x - radius * pin.slope.sin()).hypot(y) > PIN + radius;
        if beyond || floor > pin.top || x > end {
            continue;
        }
        // The lowest ball over this place. Beside its middle circle there is none.
        let under = |angle: f64| {
            let centre = pin.centre(angle, radius);
            let beside = (centre.x - x).hypot(centre.y - y);
            if beside > radius { f64::INFINITY } else { centre.z - (radius * radius - beside * beside).sqrt() }
        };
        let near = y.atan2(x);
        let (mut low, mut high) = (near - 0.7, near + 0.7);
        for _ in 0..40 {
            let (a, b) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
            if under(a) < under(b) || (under(b).is_infinite() && b > near) { high = b } else { low = a }
        }
        let top = under((low + high) / 2.0).min(pin.top);
        sum += 2.0 * (top - floor).max(0.0) * far * width * part;
    }
    sum
}

fn rounded(pin: Sinking, end: Option<f64>, radius: f64) -> (Part, Part) {
    let mut part = sinking(pin, end);
    let edges = part.edges(|p| p.x < 0.0 && p.z < pin.top - 1e-6 && (p.x.hypot(p.y) - PIN).abs() < 1e-5);
    let done = part.round(edges, radius);
    (part, done)
}

/// The top of the pin cuts off the rounding and grows.
#[test]
fn an_edge_that_runs_out_at_the_top() {
    for (pin, radius) in [(STEEP, 0.4), (STEEP, 1.0), (SLOW, 0.1), (SLOW, 0.2)] {
        let (part, done) = rounded(pin, None, radius);
        let [wall, floor] = pin.ends(radius);
        for side in [1.0, -1.0] {
            has_corner(&done, v(PIN * wall.cos(), side * PIN * wall.sin(), pin.top));
            has_corner(&done, pin.foot(side * floor, radius));
        }
        let (got, by_hand) = (done.volume() - part.volume(), beside_the_pin(pin, radius, pin.top / pin.slope.tan()));
        assert!((got - by_hand).abs() < 3e-3 * by_hand, "adds {got}, by hand {by_hand}");
        let bent = done
            .topology
            .faces
            .iter()
            .filter(|face| matches!(done.shapes.surfaces[face.surface as usize], Surface::Spline(_)));
        assert_eq!(bent.count(), 1);
    }
}

/// The ball first comes to the top of the pin and then to the wall across: both cut off the rounding, and nothing is left
/// of the edge between the round wall and the one across.
#[test]
fn an_edge_that_ends_at_two_faces() {
    const END: f64 = 1.2;
    for radius in [0.4, 1.0] {
        let (part, done) = rounded(STEEP, Some(END), radius);
        let [wall, _] = STEEP.ends(radius);
        let floor = ((END - radius * STEEP.slope.sin()) / (PIN + radius)).acos();
        for side in [1.0, -1.0] {
            has_corner(&done, v(PIN * wall.cos(), side * PIN * wall.sin(), STEEP.top));
            has_corner(&done, STEEP.foot(side * floor, radius));
        }
        let (got, by_hand) = (done.volume() - part.volume(), beside_the_pin(STEEP, radius, END));
        assert!((got - by_hand).abs() < 3e-3 * by_hand, "adds {got}, by hand {by_hand}");
        assert_eq!(done.topology.faces.len(), part.topology.faces.len() + 1);
    }
}

/// A pocket with a slanted roof, cut into a block from above. The roof goes down into the block at x < 0, so a wedge of
/// the block lies over it there, and the pocket is open at x > 0. In the plane of the roof the pocket is an ellipse.
#[derive(Clone, Copy)]
struct Pocket {
    along: f64,
    across: f64,
    slope: f64,
}

const POCKET: Pocket = Pocket { along: 6.0, across: 2.0, slope: 0.0873 };

impl Pocket {
    fn part(self) -> Part {
        let mut shapes = Shapes::default();
        let block = prism(&mut shapes, &[rectangle(20.0, 20.0)], -8.0, 0.0);
        self.cut_into(shapes, &block)
    }

    fn cut_into(self, mut shapes: Shapes, block: &Body) -> Part {
        let Pocket { along, across, slope } = self;
        let roof = Frame::new(Vec3::ZERO, v(-slope.sin(), 0.0, slope.cos()), v(slope.cos(), 0.0, slope.sin()));
        // The two ends of the pieces lie where the pocket is open.
        let piece = |start: f64, end: f64| {
            let (major, minor) = (along, across);
            let curve = Curve::Ellipse { frame: Frame::WORLD, major, minor };
            let spline = Segment { curve, start, end }.to_spline();
            let (start, end) = spline.domain();
            Segment { curve: Curve::Spline(spline.into()), start, end }
        };
        let border = outline(vec![piece(-0.4, 0.4), piece(0.4, TAU - 0.4)]);
        let tool = placed(&mut shapes, roof.expect("a frame"), &[border], -4.0, 0.0);
        Part::new(shapes.clone(), body::cut(&shapes, block, &[&tool]).expect("a body"))
    }

    /// What a ball leaves under the roof, all around at the wall: its height at each distance from the wall, less what
    /// would stand out of the block.
    fn under_the_roof(self, radius: f64) -> f64 {
        sum(0.0, 1.0, |turn| {
            let (sin, cos) = (TAU * turn).sin_cos();
            let speed = (self.along * sin).hypot(self.across * cos);
            let bend = self.along * self.across / speed.powi(3);
            TAU * speed
                * sum(0.0, radius, |far| {
                    let height = radius - (radius * radius - (radius - far).powi(2)).sqrt();
                    let x = self.along * cos - far * self.across * cos / speed;
                    (height - (x * self.slope.tan()).max(0.0)).max(0.0) * (1.0 - bend * far)
                })
        })
    }

    /// The radius of the ball that touches the roof just at its far end.
    fn largest(self) -> f64 {
        self.along * (self.slope / 2.0).tan()
    }

    /// The inner edge between the roof and the wall, and the sharp outer one between the roof and the block's top.
    fn edges(self, part: &Part) -> [Vec<u32>; 2] {
        let [inner, outer] = [-self.along, 0.0].map(|x| {
            let wanted = v(x * self.slope.cos(), 0.0, x * self.slope.sin());
            part.edges(|p| (p - wanted).length() < 1e-3)
        });
        assert_eq!((inner.len(), outer.len()), (1, 1));
        [inner, outer]
    }
}

/// The rounding of the sharp edge would take away most of the roof and of the inner edge around it. With a smaller ball,
/// or a blunt edge, both have room. The wall of the pocket is a spline that ends at the roof; the rounding of the outer edge
/// ends where that surface goes on above it, but the corner between both roundings has a shape that is not written yet.
#[test]
fn an_inner_edge_and_a_sharp_outer_one() {
    let mut part = POCKET.part();
    let edges = POCKET.edges(&part).concat();
    for radius in [0.99 * POCKET.largest(), 0.2] {
        assert_eq!(why_not(&mut part, &edges, radius), Fault::Limit);
    }
    is_missing(&mut part, edges, 0.05, "meet in a corner of this shape");
    let blunt = Pocket { slope: 1.0, ..POCKET };
    let mut part = blunt.part();
    let edges = blunt.edges(&part).concat();
    is_missing(&mut part, edges, 0.2, "meet in a corner of this shape");
}

/// The inner edge alone. The rounding goes on under the open part of the pocket, narrower and narrower, until the ball
/// touches the wall at the height of the block's top.
#[test]
fn an_inner_edge_under_a_slanted_roof() {
    for (across, radius) in [(1.6, 0.4), (2.0, 0.2)] {
        let pocket = Pocket { across, ..POCKET };
        let mut part = pocket.part();
        let [inner, _] = pocket.edges(&part);
        let done = part.round(inner, radius);
        let (got, by_hand) = (done.volume() - part.volume(), pocket.under_the_roof(radius));
        assert!((got - by_hand).abs() < 1e-4 * by_hand, "adds {got}, by hand {by_hand}");
        assert_eq!(done.topology.faces.len(), part.topology.faces.len() + 1);
    }
}

/// The rounding of the sharp edge would be wider than the roof is long.
#[test]
fn an_outer_edge_wider_than_the_face_up_to_an_inner_one() {
    let mut part = POCKET.part();
    let edges = POCKET.edges(&part).concat();
    for radius in [1.01 * POCKET.largest(), 0.4] {
        assert_eq!(why_not(&mut part, &edges, radius), Fault::Refused);
        assert_eq!(part.chosen(&edges, radius), 1);
    }

    // With a step up on the block nobody knows where the ball of the sharp edge would rest.
    let mut shapes = Shapes::default();
    let block = prism(&mut shapes, &[rectangle(20.0, 20.0)], -8.0, 3.0);
    let beside = Frame { origin: v(7.0, 0.0, 0.0), ..Frame::WORLD };
    let above = placed(&mut shapes, beside, &[rectangle(20.0, 22.0)], 0.0, 4.0);
    let block = body::cut(&shapes, &block, &[&above]).expect("a block with a step");
    let mut part = POCKET.cut_into(shapes, &block);
    let edges = POCKET.edges(&part).concat();
    assert_eq!(why_not(&mut part, &edges, 0.4), Fault::Limit);
}

#[track_caller]
fn why_not(part: &mut Part, edges: &[u32], radius: f64) -> Fault {
    part.try_round(edges.to_vec(), radius).err().expect("no rounding").fault
}

#[track_caller]
fn is_missing(part: &mut Part, edges: Vec<u32>, radius: f64, why: &str) {
    let error = part.try_round(edges, radius).err().expect("this is not written yet");
    assert!(error.to_string().contains(why), "{error}");
}

#[test]
fn what_is_missing_says_so() {
    let mut part = Part::prism(&[sector(10.0, ANGLE)], 0.0, 5.0);
    let edges = part.edges(|p| p.z == 5.0 && p.x > 4.0);
    assert_eq!(edges.len(), 2);
    is_missing(&mut part, edges, 0.5, "meets it at an angle");
}
