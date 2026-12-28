// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The operations against what the two judges and the formulas say.

use crate::judged::{self, Case, Ours};
use crate::ours;
use crate::recipe::{Solid, Work};
use body::{Body, Mesh, Shapes};
use num::{Error, Result, Vec3};

/// The solids of a case.
fn given(case: &Case, shapes: &mut Shapes) -> Result<Vec<Body>> {
    let kinds = case.word("kinds").split('+');
    let build = |(kind, numbers): (&str, Vec<f64>)| {
        if kind == "sheet" {
            let plate = Solid { kind: "box".into(), numbers: [&numbers[..], &[1.0]].concat() }.build(shapes)?;
            return Ok(bottom(&plate));
        }
        Solid { kind: kind.into(), numbers }.build(shapes)
    };
    kinds.zip(case.rows("solids")).map(build).collect()
}

/// The lower side of a plate, as a surface body.
fn bottom(plate: &Body) -> Body {
    let mesh = &plate.mesh;
    let low = mesh.points.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
    let is_low = |t: &[u32; 3]| t.iter().all(|&corner| mesh.points[corner as usize].z == low);
    let kept = mesh.triangles.iter().zip(&mesh.surfaces).filter(|(t, _)| is_low(t));
    let (triangles, surfaces) = kept.map(|(t, surface)| (*t, *surface)).unzip();
    Body { mesh: Mesh { points: mesh.points.clone(), triangles, surfaces }, solid: false }
}

fn work(case: &Case) -> Work {
    let name = case.word("work");
    Work::ALL.into_iter().find(|work| work.name() == name).unwrap_or_else(|| panic!("no operation {name}"))
}

/// Several bodies as one list of triangles, to measure them together.
fn together(bodies: &[Body]) -> Body {
    let mut all = Mesh::default();
    for Body { mesh, .. } in bodies {
        let first = all.points.len() as u32;
        all.points.extend_from_slice(&mesh.points);
        all.triangles.extend(mesh.triangles.iter().map(|t| t.map(|corner| corner + first)));
        all.surfaces.extend_from_slice(&mesh.surfaces);
    }
    Body { mesh: all, solid: true }
}

#[test]
fn join_cut_and_common() {
    judged::compare("boolean-trials", |case| {
        let mut shapes = Shapes::default();
        let bodies = given(case, &mut shapes)?;
        let result = work(case).run(&shapes, &bodies.iter().collect::<Vec<_>>())?;
        measured(&shapes, &result)
    });
}

#[test]
fn several_targets_nearness_origins_and_wrong_input() {
    judged::compare("boolean-trials-more", |case| {
        let mut shapes = Shapes::default();
        let bodies = given(case, &mut shapes)?;
        let all: Vec<&Body> = bodies.iter().collect();
        let sizes_or_all = |result: &Body| {
            if case.word("numbers") == "yes" { sizes(&shapes, result) } else { measured(&shapes, result) }
        };
        match case.name.split('_').next() {
            Some("each") => {
                let (targets, tools) = all.split_at(case.number("targets") as usize);
                sizes_or_all(&together(&body::cut_each(&shapes, targets, tools)?))
            }
            Some("near") => {
                let near = case.number("near");
                let result = match work(case) {
                    Work::Join => body::join_near(&shapes, &all, near),
                    Work::Cut => body::cut_near(&shapes, all[0], &all[1..], near),
                    Work::Common => body::common_near(&shapes, &all, near),
                }?;
                sizes_or_all(&result)
            }
            Some("touch") => sizes_or_all(&work(case).run(&shapes, &all)?),
            Some("origin") => origins(&shapes, &all, &work(case).run(&shapes, &all)?),
            Some("sliver") => {
                let result = work(case).run(&shapes, &all)?;
                let size = body::measure(&shapes, &result)?;
                let faces = body::topology(&shapes, &result)?.faces.len() as f64;
                let bodies = body::pieces(&result)?.len() as f64;
                let counts = [("face_count", faces), ("body_count", bodies)];
                Ok(Ours::numbers(&[&[("volume", size.volume), ("area", size.area)][..], &counts].concat()))
            }
            Some("refused") => measured(&shapes, &work(case).run(&shapes, &all)?),
            _ => Err(Error::refused(format!("the case {}", case.name))),
        }
    });
}

/// `ours::body`, but with the exact box: the one that `measure` gives is that of the facets, up to 0.002 mm too small.
fn measured(shapes: &Shapes, body: &Body) -> Result<Ours> {
    let mut all = ours::body(shapes, body)?;
    let topology = body::topology(shapes, body)?;
    let here = num::Matrix::IDENTITY;
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for face in 0..topology.faces.len() {
        let bounds = body::measure::Patch::new(shapes, &body.mesh, &topology, face)?.bounds(&here)?;
        let [min, max] = [bounds.min, bounds.max].map(|p| [p.x, p.y, p.z]);
        for axis in 0..3 {
            low[axis] = low[axis].min(min[axis]);
            high[axis] = high[axis].max(max[axis]);
        }
    }
    if let Some((_, values)) = all.values.iter_mut().find(|(name, _)| name == "box") {
        *values = [low, high].concat();
    }
    Ok(all)
}

/// Volume, area and number of bodies.
fn sizes(shapes: &Shapes, body: &Body) -> Result<Ours> {
    let (size, bodies) = (body::measure(shapes, body)?, body::pieces(body)?.len() as f64);
    Ok(Ours::numbers(&[("volume", size.volume), ("area", size.area), ("body_count", bodies)]))
}

/// Of each body how many faces are gone, as before, and there in the result; and how many edges are new.
fn origins(shapes: &Shapes, bodies: &[&Body], result: &Body) -> Result<Ours> {
    let origins = body::origins(shapes, bodies, result)?;
    let mut numbers = vec![("crossings".to_string(), origins.crossings.len() as f64)];
    for (i, (left, unchanged)) in origins.left.iter().zip(&origins.unchanged).enumerate() {
        numbers.push((format!("gone{i}"), left.iter().filter(|left| left.is_empty()).count() as f64));
        numbers.push((format!("whole{i}"), unchanged.iter().filter(|same| **same).count() as f64));
        numbers.push((format!("parts{i}"), left.iter().map(Vec::len).sum::<usize>() as f64));
    }
    Ok(Ours::numbers(&numbers.iter().map(|(name, x)| (name.as_str(), *x)).collect::<Vec<_>>()))
}

fn two_boxes() -> (Shapes, [Body; 2]) {
    let mut shapes = Shapes::default();
    let a = Solid::new("box", &[10.0, 8.0, 6.0]).build(&mut shapes).expect("a box");
    let b = Solid::new("box", &[10.0, 8.0, 6.0]).at(Vec3::new(6.0, 5.0, 3.0)).build(&mut shapes).expect("a box");
    (shapes, [a, b])
}

#[test]
fn faces_know_where_they_came_from() {
    let (shapes, [a, b]) = two_boxes();
    let rest = body::cut(&shapes, &a, &[&b]).expect("a cut");
    let origins = body::origins(&shapes, &[&a, &b], &rest).expect("the origins");
    let faces = body::topology(&shapes, &rest).expect("faces").faces;
    let own = [&a, &b].map(|body| body::topology(&shapes, body).expect("faces").faces);
    for (face, sources) in faces.iter().zip(&origins.sources) {
        let [source] = sources[..] else { panic!("{sources:?}") };
        assert_eq!(face.surface, own[source.body as usize][source.face as usize].surface);
    }
    // Two plates in one plane become one face, which has two sources.
    let mut table = Shapes::default();
    let plates_in_one: Vec<Body> = [0.0, 5.0]
        .map(|x| Solid::new("box", &[5.0, 5.0, 1.0]).at(Vec3::X * x).build(&mut table).expect("a plate"))
        .into();
    let [one, two] = [&plates_in_one[0], &plates_in_one[1]];
    let joined = body::join(&table, &[one, two]).expect("a join");
    let origins = body::origins(&table, &[one, two], &joined).expect("the origins");
    assert_eq!(origins.sources.iter().filter(|sources| sources.len() == 2).count(), 4);
    assert!(origins.left.iter().all(|left| left.iter().filter(|left| left.is_empty()).count() == 1));
    assert!(origins.crossings.is_empty());
    // A result of other bodies is refused.
    let error = body::origins(&shapes, &[&a], &b).expect_err("another body");
    assert_eq!(error.fault, num::Fault::Refused);
}

#[test]
fn a_nearness_out_of_range_is_refused() {
    let (shapes, [a, b]) = two_boxes();
    for near in [0.0, -1e-4, 1e-7, 0.006, 1.0, f64::NAN, f64::INFINITY] {
        for result in [
            body::join_near(&shapes, &[&a, &b], near),
            body::cut_near(&shapes, &a, &[&b], near),
            body::common_near(&shapes, &[&a, &b], near),
        ] {
            assert_eq!(result.expect_err("a refusal").fault, num::Fault::Refused, "{near}");
        }
    }
}

/// Every operation with every kind of wrong input, in each place where a body can stand.
#[test]
fn wrong_input_is_refused() {
    let (shapes, [a, b]) = two_boxes();
    let changed = |change: &dyn Fn(&mut Body)| {
        let mut body = b.clone();
        change(&mut body);
        body
    };
    let refused = num::Fault::Refused;
    let broken = num::Fault::Broken;
    let argument = num::Fault::Argument;
    let bad = [
        ("a surface body", changed(&|body| body.solid = false), refused),
        (
            "a side is missing",
            changed(&|body| {
                body.mesh.triangles.pop();
                body.mesh.surfaces.pop();
            }),
            broken,
        ),
        ("inside out", changed(&|body| body.mesh.triangles.iter_mut().for_each(|t| t.swap(1, 2))), broken),
        ("a corner that is not there", changed(&|body| body.mesh.triangles[3][1] = 999), argument),
        ("a corner that is no number", changed(&|body| body.mesh.points[2].x = f64::NAN), argument),
        ("a corner without end", changed(&|body| body.mesh.points[2].z = f64::INFINITY), argument),
        ("fewer surfaces than triangles", changed(&|body| body.mesh.surfaces.truncate(11)), argument),
        ("a surface that is not there", changed(&|body| body.mesh.surfaces[3] = 999), argument),
        ("one triangle twice", changed(&|body| body.mesh.triangles[1] = body.mesh.triangles[0]), broken),
    ];
    for (what, bad, fault) in &bad {
        let results = [
            ("join, first", body::join(&shapes, &[bad, &a])),
            ("join, last", body::join(&shapes, &[&a, &a, bad])),
            ("cut, target", body::cut(&shapes, bad, &[&a])),
            ("cut, tool", body::cut(&shapes, &a, &[bad])),
            ("cut, second tool", body::cut(&shapes, &a, &[&a, bad])),
            ("common, first", body::common(&shapes, &[bad, &a])),
            ("common, last", body::common(&shapes, &[&a, &a, bad])),
            ("intersect", body::intersect(&shapes, &a, bad)),
            ("join_near", body::join_near(&shapes, &[&a, bad], 0.001)),
            ("cut_near", body::cut_near(&shapes, &a, &[bad], 0.001)),
            ("common_near", body::common_near(&shapes, &[&a, bad], 0.001)),
            ("cut_each, target", body::cut_each(&shapes, &[&a, bad], &[&a]).map(|all| together(&all))),
            ("cut_each, tool", body::cut_each(&shapes, &[&a], &[bad]).map(|all| together(&all))),
        ];
        for (name, result) in results {
            let error = result.map(|body| body.mesh.triangles.len()).expect_err(&format!("{name} with {what}"));
            assert_eq!(error.fault, *fault, "{name} with {what}: {error:?}");
            assert!(!error.text.is_empty(), "{name} with {what}");
        }
    }
}

#[test]
fn a_common_part_needs_a_body() {
    let (shapes, [a, b]) = two_boxes();
    assert_eq!(body::common(&shapes, &[]).expect_err("a refusal").fault, num::Fault::Refused);
    assert_eq!(body::common(&shapes, &[&a]).expect("the body itself"), a);
    let both = body::intersect(&shapes, &a, &b).expect("a common part");
    let size = |body: &Body| body::measure(&shapes, body).expect("its size").volume;
    assert!((size(&body::common(&shapes, &[&a, &b, &a]).expect("a common part")) - size(&both)).abs() < 1e-9);
    assert_eq!(body::cut_each(&shapes, &[&a, &b], &[]).expect("both as before"), [a, b]);
}
