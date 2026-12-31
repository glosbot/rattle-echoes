// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the tables are made of.

use geom::crossing::{Common, Crossing, Hit, Meeting};
use geom::curve_tools::{CurveBend, Fit, Near, SpecialPlace, SurfaceBend};
use geom::patches::{Bend, Filled, Laid, Offset};
use geom::{
    Conic, Curve, Follows, Frame, Helix, Hyperbola, Parabola, Parallel, Segment, Spline, SplineSurface, Surface, Whole,
};
use num::Vec3;
use std::sync::Arc;

pub type Call = Box<dyn Fn() -> Option<String> + Send>;

/// One call with its name. It gives the text of its error, if it has one.
pub type Row = (String, Call);

pub const NAN: f64 = f64::NAN;
pub const INF: f64 = f64::INFINITY;

/// Numbers that a caller can get wrong.
pub const NUMBERS: [f64; 8] = [NAN, INF, -INF, 0.0, -1.0, 1e300, -1e300, 1e-300];

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Whether what came back is a sound answer: finite numbers, curves and surfaces that pass their own check.
pub trait Sound {
    fn sound(&self) -> bool;
}

impl Sound for f64 {
    fn sound(&self) -> bool {
        self.is_finite()
    }
}
impl Sound for Vec3 {
    fn sound(&self) -> bool {
        self.is_finite()
    }
}
impl Sound for Segment {
    fn sound(&self) -> bool {
        self.check().is_ok()
    }
}
impl Sound for Spline {
    fn sound(&self) -> bool {
        self.check().is_ok()
    }
}
impl Sound for SplineSurface {
    fn sound(&self) -> bool {
        self.check().is_ok()
    }
}
impl Sound for Surface {
    fn sound(&self) -> bool {
        self.check().is_ok()
    }
}
impl Sound for Curve {
    fn sound(&self) -> bool {
        Segment { curve: self.clone(), start: 0.0, end: 1.0 }.check().is_ok()
    }
}
impl<T: Sound> Sound for Vec<T> {
    fn sound(&self) -> bool {
        self.iter().all(Sound::sound)
    }
}
impl<T: Sound> Sound for (Vec<T>, usize) {
    fn sound(&self) -> bool {
        self.0.sound()
    }
}
impl Sound for Fit {
    fn sound(&self) -> bool {
        self.curve.sound() && self.distance.is_finite()
    }
}
impl Sound for Laid {
    fn sound(&self) -> bool {
        self.surface.sound() && self.gap.is_finite()
    }
}
impl Sound for Filled {
    fn sound(&self) -> bool {
        self.surface.sound() && self.gap.is_finite()
    }
}
impl Sound for Offset {
    fn sound(&self) -> bool {
        self.surface.sound() && self.gap.is_finite()
    }
}
impl Sound for Parallel {
    fn sound(&self) -> bool {
        self.surface.sound() && self.gap.is_finite()
    }
}
impl Sound for Near {
    fn sound(&self) -> bool {
        self.spots.iter().chain(&self.level).all(|s| s.points[0].is_finite() && s.points[1].is_finite())
    }
}
impl Sound for Crossing {
    fn sound(&self) -> bool {
        self.lines.iter().all(|line| line.segment.sound())
    }
}
impl Sound for Common<Hit> {
    fn sound(&self) -> bool {
        self.places.iter().all(|p| p.point.is_finite())
    }
}
impl Sound for Common<Meeting> {
    fn sound(&self) -> bool {
        self.places.iter().all(|p| p.point.is_finite())
    }
}
impl Sound for SpecialPlace {
    fn sound(&self) -> bool {
        self.point.is_finite() && self.at.is_finite()
    }
}
impl Sound for CurveBend {
    fn sound(&self) -> bool {
        self.point.is_finite() && self.tangent.is_finite()
    }
}
impl Sound for SurfaceBend {
    fn sound(&self) -> bool {
        self.point.is_finite() && self.normal.is_finite()
    }
}
impl Sound for Bend {
    fn sound(&self) -> bool {
        self.point.is_finite() && self.normal.is_finite() && self.least.is_finite() && self.most.is_finite()
    }
}
impl Sound for Follows {
    fn sound(&self) -> bool {
        true
    }
}
impl Sound for Helix {
    fn sound(&self) -> bool {
        self.turns.is_finite() && self.radius.is_finite()
    }
}
impl Sound for Parabola {
    fn sound(&self) -> bool {
        self.point(0.0).is_finite()
    }
}
impl Sound for Hyperbola {
    fn sound(&self) -> bool {
        self.point(0.0).is_finite()
    }
}
impl Sound for Conic {
    fn sound(&self) -> bool {
        self.segment().sound()
    }
}
impl Sound for Whole {
    fn sound(&self) -> bool {
        true
    }
}

/// The error of a result, when there is one; what is no error has to be sound.
#[track_caller]
pub fn error<T: Sound, E: std::fmt::Display>(result: Result<T, E>) -> Option<String> {
    match result {
        Ok(value) => {
            assert!(value.sound(), "an answer that is not sound");
            None
        }
        Err(error) => Some(error.to_string()),
    }
}

pub fn spline(points: &[Vec3], degree: usize) -> Spline {
    let spans = points.len() - degree;
    let knots = (0..points.len() + degree + 1).map(|i| i.saturating_sub(degree).min(spans) as f64 / spans as f64);
    Spline { degree, knots: knots.collect(), points: points.to_vec(), weights: Vec::new() }
}

pub fn wave() -> Spline {
    spline(&[v(0.0, 0.0, 0.0), v(3.0, 5.0, 2.0), v(7.0, -3.0, 4.0), v(10.0, 1.0, 1.0), v(12.0, 4.0, 0.0)], 3)
}

pub fn of_spline(spline: Spline) -> Segment {
    let (start, end) = (spline.knots[0], spline.knots[spline.knots.len() - 1]);
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

pub fn circle(radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame::WORLD, radius }, start, end }
}

pub fn line(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    let direction = way.unit().unwrap_or(Vec3::X);
    Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() }
}

pub fn sheet() -> SplineSurface {
    let points = (0..4).flat_map(|i| (0..4).map(move |j| v(i as f64 * 3.0, j as f64 * 3.0, ((i + j) % 3) as f64)));
    let points: Vec<Vec3> = points.collect();
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    SplineSurface { degree_u: 3, degree_v: 3, knots_u: knots.clone(), knots_v: knots, points, weights: Vec::new() }
}

pub fn spline_surface() -> Surface {
    Surface::Spline(Arc::new(sheet()))
}

/// Curves that are no curves, each with the reason.
pub fn bad_segments() -> Vec<(&'static str, Segment)> {
    let mut found = Vec::new();
    let mut add = |name, segment| found.push((name, segment));
    add("nan_start", circle(1.0, NAN, 1.0));
    add("inf_end", circle(1.0, 0.0, INF));
    add("zero_radius", circle(0.0, 0.0, 1.0));
    add("negative_radius", circle(-1.0, 0.0, 1.0));
    add("nan_radius", circle(NAN, 0.0, 1.0));
    let mut frame = Frame::WORLD;
    frame.x = Vec3::ZERO;
    add("flat_frame", Segment { curve: Curve::Circle { frame, radius: 1.0 }, start: 0.0, end: 1.0 });
    let curve = Curve::Line { origin: v(NAN, 0.0, 0.0), direction: Vec3::X };
    add("nan_origin", Segment { curve, start: 0.0, end: 1.0 });
    let curve = Curve::Ellipse { frame: Frame::WORLD, major: 1.0, minor: 0.0 };
    add("flat_ellipse", Segment { curve, start: 0.0, end: 1.0 });
    let mut empty = wave();
    empty.knots.clear();
    add("no_knots", Segment { curve: Curve::Spline(Arc::new(empty)), start: 0.0, end: 1.0 });
    let mut few = wave();
    few.points.truncate(2);
    add("few_points", Segment { curve: Curve::Spline(Arc::new(few)), start: 0.0, end: 1.0 });
    let mut zero = wave();
    zero.degree = 0;
    add("degree_0", Segment { curve: Curve::Spline(Arc::new(zero)), start: 0.0, end: 1.0 });
    let mut high = wave();
    high.degree = 1000;
    add("degree_1000", Segment { curve: Curve::Spline(Arc::new(high)), start: 0.0, end: 1.0 });
    let mut lost = wave();
    lost.points[2] = v(0.0, NAN, 0.0);
    add("nan_point", of_spline(lost));
    let mut weight = wave();
    weight.weights = vec![1.0, -1.0, 1.0, 1.0, 1.0];
    add("negative_weight", of_spline(weight));
    let mut falling = wave();
    falling.knots[4] = -1.0;
    add("falling_knots", of_spline(falling));
    found
}

pub fn bad_surfaces() -> Vec<(&'static str, Surface)> {
    let frame = Frame::WORLD;
    let mut flat = frame;
    flat.y = Vec3::ZERO;
    let mut empty = sheet();
    empty.points.clear();
    let mut nan = sheet();
    nan.points[5] = v(NAN, 0.0, 0.0);
    let mut high = sheet();
    high.degree_u = 1000;
    let mut none = sheet();
    none.knots_u.clear();
    vec![
        ("flat_frame", Surface::Plane { frame: flat }),
        ("zero_radius", Surface::Cylinder { frame, radius: 0.0 }),
        ("nan_radius", Surface::Sphere { frame, radius: NAN }),
        ("inf_angle", Surface::Cone { frame, radius: 1.0, half_angle: INF }),
        ("negative_minor", Surface::Torus { frame, major: 1.0, minor: -1.0 }),
        ("no_points", Surface::Spline(Arc::new(empty))),
        ("nan_point", Surface::Spline(Arc::new(nan))),
        ("degree_1000", Surface::Spline(Arc::new(high))),
        ("no_knots", Surface::Spline(Arc::new(none))),
    ]
}
