// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cages from triangles, fitted and pulled cages and crossing surfaces, against OpenCascade and known shapes. The
//! parameters stand in `cases/judges/ops/forms_fit.py`.

#[path = "../../cases/judged.rs"]
mod judged;
mod judging;
#[path = "../../cases/ours.rs"]
mod ours;

use body::Mesh;
use body::measure::Tree;
use form::{Cage, FitOptions, QuadOptions, crossing, fit, fit_points, pulled_onto, quads_of};
use judged::{Case, Ours};
use judging::{cage, smoothed};
use num::{Result, Vec3};

fn points(case: &Case, name: &str) -> Vec<Vec3> {
    case.rows(name).iter().filter(|p| p.len() == 3).map(|p| Vec3::new(p[0], p[1], p[2])).collect()
}

fn triangles(case: &Case, name: &str) -> Vec<[u32; 3]> {
    let rows = case.rows(name);
    rows.iter().filter(|t| t.len() == 3).map(|t| [t[0] as u32, t[1] as u32, t[2] as u32]).collect()
}

fn target(case: &Case) -> Mesh {
    let triangles = triangles(case, "mesh_triangles");
    let surfaces = vec![0; triangles.len()];
    Mesh { points: points(case, "mesh_points"), triangles, surfaces }
}

/// How far a point lies from the ellipsoid with the half axes `a`: the nearest place is (a² p / (a² + t)) with the t
/// that puts it on the ellipsoid, found by halving.
fn to_ellipsoid(p: Vec3, a: [f64; 3]) -> f64 {
    let p = [p.x, p.y, p.z];
    let off = |t: f64| (0..3).map(|i| (a[i] * p[i] / (a[i] * a[i] + t)).powi(2)).sum::<f64>() - 1.0;
    let least = a.iter().fold(f64::INFINITY, |m, x| m.min(*x));
    let (mut low, mut high) = (-least * least, 1e12);
    for _ in 0..200 {
        let middle = 0.5 * (low + high);
        if off(middle) > 0.0 { low = middle } else { high = middle }
    }
    let t = 0.5 * (low + high);
    (0..3).map(|i| (p[i] - a[i] * a[i] * p[i] / (a[i] * a[i] + t)).powi(2)).sum::<f64>().sqrt()
}

/// How far a point lies from the exact shape of the case, and points spread over that shape.
fn shape(case: &Case) -> (Box<dyn Fn(Vec3) -> f64>, Vec<Vec3>) {
    let [x, y, z] = case.three("at");
    let at = Vec3::new(x, y, z);
    let size = case.list("size");
    let turns = |n: u32| (0..n).map(move |i| std::f64::consts::TAU * (f64::from(i) + 0.3) / f64::from(n));
    match case.word("shape") {
        "ball" | "ellipsoid" => {
            let a = if size.len() == 1 { [size[0]; 3] } else { [size[0], size[1], size[2]] };
            let samples = turns(40).flat_map(|u| {
                turns(40).map(move |v| {
                    let w = v / 2.0;
                    at + Vec3::new(a[0] * w.sin() * u.cos(), a[1] * w.sin() * u.sin(), a[2] * w.cos())
                })
            });
            (Box::new(move |p| to_ellipsoid(p - at, a)), samples.collect())
        }
        "ring" => {
            let (major, minor) = (size[0], size[1]);
            let samples = turns(64).flat_map(|u| {
                turns(24).map(move |v| {
                    let out = major + minor * v.cos();
                    at + Vec3::new(out * u.cos(), out * u.sin(), minor * v.sin())
                })
            });
            let far = move |p: Vec3| {
                let q = p - at;
                ((q.x.hypot(q.y) - major).hypot(q.z) - minor).abs()
            };
            (Box::new(far), samples.collect())
        }
        other => panic!("{other}"),
    }
}

/// `within`: every place of the fitted surface lies within the bound of the shape. `covers`: every part of the shape has
/// the surface within the bound, plus what the triangles between these places are off.
fn measure_fit(case: &Case, fitted: &Cage) -> Result<Ours> {
    let fine = fitted.refined(4)?;
    let places = fine.on_surface()?;
    let (far, samples) = shape(case);
    let bound = case.number("bound");
    let most = places.iter().map(|p| far(*p)).fold(0.0, f64::max);
    let triangles: Vec<[u32; 3]> = fine.faces.iter().flat_map(|f| [[f[0], f[1], f[2]], [f[0], f[2], f[3]]]).collect();
    let surfaces = vec![0; triangles.len()];
    let tree = Tree::new(&Mesh { points: places, triangles, surfaces })?;
    let missed = samples.iter().map(|p| tree.nearest(*p).distance).fold(0.0, f64::max);
    println!("fit case={} most={most:.2e} missed={missed:.2e} bound={bound}", case.name);
    let flag = |x: bool| f64::from(u8::from(x));
    Ok(Ours::numbers(&[("within", flag(most <= bound)), ("covers", flag(missed <= 1.2 * bound))]))
}

#[test]
fn forms_fit() {
    judged::compare("forms_fit", |case| match case.word("how") {
        "quads" => {
            let options = QuadOptions { sharp: case.number("sharp").to_radians() };
            smoothed(&quads_of(&points(case, "points"), &triangles(case, "triangles"), &options)?)
        }
        "pulled" => smoothed(&pulled_onto(&cage(case)?, &target(case))?),
        "fit_body" => smoothed(&fit(&cage(case)?, &target(case), &FitOptions::default())?.cage),
        "cloud_body" => {
            let options = FitOptions { rounds: case.number("rounds") as u32, ..FitOptions::default() };
            smoothed(&fit_points(&cage(case)?, &points(case, "cloud"), &options)?.cage)
        }
        "fit" => {
            let options = FitOptions { rounds: case.number("rounds") as u32, ..FitOptions::default() };
            measure_fit(case, &fit(&cage(case)?, &target(case), &options)?.cage)
        }
        "fit_points" => {
            let options = FitOptions { rounds: case.number("rounds") as u32, ..FitOptions::default() };
            measure_fit(case, &fit_points(&cage(case)?, &points(case, "cloud"), &options)?.cage)
        }
        "crossing" => {
            let found = crossing(&cage(case)?)?.is_some();
            Ok(Ours::numbers(&[("crossing", f64::from(u8::from(found)))]))
        }
        other => panic!("{other}"),
    });
}
