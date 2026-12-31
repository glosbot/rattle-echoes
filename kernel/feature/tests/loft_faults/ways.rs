// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the tests share: a clock, and sizes that do not come from the code that is tested.

use crate::shapes::*;
use body::{Body, Measure, Shapes, measure};
use geom::{Curve, Segment};
use num::{Matrix, Result, Vec3};
use sketch::Border;
use std::f64::consts::PI;
use std::sync::{PoisonError, RwLock, RwLockReadGuard};
use std::time::{Duration, Instant};

/// So long a step may take, and so long the measuring of what it made. The longest need below 2 s on a computer that does
/// little else, and up to 3.3 s beside other work. The faults that these tests stand for took 6.6 to 70 s, but for one.
const PATIENCE: Duration = Duration::from_secs(5);

/// Who looks at the clock is alone, and long work of the other tests waits.
static CLOCK: RwLock<()> = RwLock::new(());

/// Held during long work without a clock. One that failed leaves nothing broken behind.
pub fn busy() -> RwLockReadGuard<'static, ()> {
    CLOCK.read().unwrap_or_else(PoisonError::into_inner)
}

/// What the call gives, within the time: the quickest of three counts. Without optimising nothing is said about it.
fn quick<T>(name: &str, call: impl Fn() -> T) -> T {
    let _alone = CLOCK.write().unwrap_or_else(PoisonError::into_inner);
    let mut best = Duration::MAX;
    for _ in 0..3 {
        let start = Instant::now();
        let result = call();
        best = best.min(start.elapsed());
        if cfg!(debug_assertions) || best < PATIENCE {
            return result;
        }
    }
    panic!("{name} takes {best:?}");
}

/// The body and its sizes, both within the time, and the body is sound.
pub fn made(name: &str, make: impl Fn(&mut Shapes) -> Result<Body>) -> (Shapes, Body, Measure) {
    let (shapes, body) = quick(name, || {
        let mut shapes = Shapes::default();
        let body = make(&mut shapes).unwrap_or_else(|fault| panic!("{name}: {fault}"));
        (shapes, body)
    });
    let sizes = quick(name, || measure(&shapes, &body)).unwrap_or_else(|fault| panic!("{name}: {fault}"));
    let _busy = busy();
    sound(&shapes, &body);
    (shapes, body, sizes)
}

/// Both are the same but for a part of `part`.
pub fn same(name: &str, ours: f64, right: f64, part: f64) {
    assert!((ours - right).abs() <= part * right.abs(), "{name}: {ours} instead of {right}");
}

/// Places and weights of Gauss for five places between 0 and 1.
const GAUSS: [(f64, f64); 5] = [
    (0.046_910_077_030_668, 0.118_463_442_528_094_5),
    (0.230_765_344_947_158_5, 0.239_314_335_249_683_2),
    (0.5, 0.284_444_444_444_444_4),
    (0.769_234_655_052_841_5, 0.239_314_335_249_683_2),
    (0.953_089_922_969_332, 0.118_463_442_528_094_5),
];

/// The integral from `low` to `high`, in so many parts.
pub fn integral([low, high]: [f64; 2], parts: usize, value: impl Fn(f64) -> f64) -> f64 {
    let step = (high - low) / parts as f64;
    let part = |i: usize| GAUSS.iter().map(|(t, w)| w * value(low + step * (i as f64 + t))).sum::<f64>();
    (0..parts).map(part).sum::<f64>() * step
}

/// The volume (from the origin) and the area of a patch over 0..1 x 0..1, by its points and differences of them.
pub fn patch(parts: [usize; 2], point: impl Fn(f64, f64) -> Vec3) -> [f64; 2] {
    let small = 1e-4;
    let ahead = |t: f64, at: &dyn Fn(f64) -> Vec3| {
        ((at(t + small) - at(t - small)) * 8.0 - (at(t + 2.0 * small) - at(t - 2.0 * small))) / (12.0 * small)
    };
    let across = |u: f64, v: f64| ahead(u, &|u| point(u, v)).cross(ahead(v, &|v| point(u, v)));
    let over = |value: &dyn Fn(f64, f64) -> f64| {
        integral([0.0, 1.0], parts[0], |u| integral([0.0, 1.0], parts[1], |v| value(u, v)))
    };
    [over(&|u, v| point(u, v).dot(across(u, v)) / 3.0), over(&|u, v| across(u, v).length())]
}

/// The content of the areas inside of borders, from Green's formula over their curves.
pub fn content<'a>(pieces: impl IntoIterator<Item = &'a Segment>) -> f64 {
    let part = |piece: &Segment| {
        let mut stops = vec![piece.start, piece.end];
        if let Curve::Spline(spline) = &piece.curve {
            let inside = |t: &f64| *t > piece.start.min(piece.end) && *t < piece.start.max(piece.end);
            stops.extend(spline.knots.iter().copied().filter(inside));
        }
        stops.sort_by(f64::total_cmp);
        let area = |t: f64| {
            let [point, way, _] = piece.curve.derivatives(t);
            point.cross(way).z / 2.0
        };
        let whole: f64 = stops.windows(2).map(|ends| integral([ends[0], ends[1]], 8, area)).sum();
        if piece.start < piece.end { whole } else { -whole }
    };
    pieces.into_iter().map(part).sum()
}

/// A border turned around the origin.
pub fn turned(border: &Border, by: f64) -> Border {
    let (sin, cos) = by.sin_cos();
    let space = Matrix { x: v(cos, sin), y: v(-sin, cos), z: Vec3::Z, origin: Vec3::ZERO };
    border.iter().map(|(number, piece)| (*number, piece.moved(&space).expect("a turn"))).collect()
}

/// A circle of four quarters that begins at -135 degrees.
pub fn quarters(radius: f64) -> Border {
    let quarter = |i: usize| arc(Vec3::ZERO, radius, (i as f64 - 1.5) * PI / 2.0, (i as f64 - 0.5) * PI / 2.0);
    border((0..4).map(quarter).collect())
}
