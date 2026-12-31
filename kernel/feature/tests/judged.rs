// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Our operations against OpenCascade and OpenSCAD: the cases of `kernel/cases/judged`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::measure::{Thing, Tree, apart};
use body::{Body, Shapes, topology};
use feature::{Axis, Extrude, Radius, Revolve, Rounding, extrude, fillet, revolve};
use geom::{Curve, Frame, Segment};
use judged::{Case, Ours, compare};
use num::{Error, Matrix, Result, Vec3};
use sketch::Border;
use std::f64::consts::TAU;

/// Lines from corner to corner, and back to the first one when they are a border.
fn lines(corners: &[Vec<f64>], closed: bool) -> Border {
    let at = |i: usize| Vec3::new(corners[i % corners.len()][0], corners[i % corners.len()][1], 0.0);
    let line = |i: usize| {
        let (a, along) = (at(i), at(i + 1) - at(i));
        let curve = Curve::Line { origin: a, direction: along.unit().expect("two points") };
        (i as u32, Segment { curve, start: 0.0, end: along.length() })
    };
    (0..corners.len() - usize::from(!closed)).map(line).collect()
}

fn polygon(corners: &[Vec<f64>]) -> Border {
    lines(corners, true)
}

fn circle(radius: f64, x: f64, y: f64) -> Border {
    let frame = Frame { origin: Vec3::new(x, y, 0.0), ..Frame::WORLD };
    vec![(0, Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU })]
}

/// A round hole from below, for `cut`.
fn drill(shapes: &mut Shapes, [x, y]: [f64; 2], radius: f64) -> Result<Body> {
    raised(shapes, Frame { origin: Vec3::new(x, y, -1.0), ..Frame::WORLD }, circle(radius, 0.0, 0.0), 12.0)
}

/// A border raised along the z axis of a place.
fn raised(shapes: &mut Shapes, place: Frame, border: Border, height: f64) -> Result<Body> {
    extrude(shapes, &Extrude { place, borders: &[border], start: 0.0, end: height, taper: [0.0; 2], solid: true })
}

fn block(shapes: &mut Shapes, [x, y, z]: [f64; 3], [a, b, c]: [f64; 3]) -> Result<Body> {
    let corners = [vec![0.0, 0.0], vec![x, 0.0], vec![x, y], vec![0.0, y]];
    raised(shapes, Frame { origin: Vec3::new(a, b, c), ..Frame::WORLD }, polygon(&corners), z)
}

#[test]
fn extruded() {
    compare("extrude", |case| {
        let (mut shapes, solid) = (Shapes::default(), case.name != "bent_sheet");
        let borders = &[lines(&case.rows("outline"), solid)];
        let end = case.number("height");
        let step = Extrude { place: Frame::WORLD, borders, start: 0.0, end, taper: [0.0; 2], solid };
        let body = extrude(&mut shapes, &step)?;
        ours::body(&shapes, &body)
    });
}

#[test]
fn distance() {
    compare("distance", |case| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let one = block(&mut shapes, case.three("size"), [0.0; 3])?;
        let at = case.three("at");
        let two = match case.name.as_str() {
            "ball_to_face" => {
                // Half a circle about the x axis through the middle of the ball.
                let place = Frame { origin: Vec3::new(at[0], at[1], at[2]), ..Frame::WORLD };
                let radius = case.number("r");
                let half = vec![
                    (0, Segment { curve: Curve::Circle { frame: Frame::WORLD, radius }, start: 0.0, end: TAU / 2.0 }),
                    (1, lines(&[vec![-radius, 0.0], vec![radius, 0.0]], false).swap_remove(0).1),
                ];
                let axis = Axis { origin: place.origin, direction: Vec3::X };
                revolve(&mut shapes, &Revolve { place, borders: &[half], axis, start: 0.0, end: TAU, solid: true })?
            }
            _ => block(&mut shapes, case.three("other"), at)?,
        };
        let parts = [topology(&shapes, &one)?, topology(&shapes, &two)?];
        let trees = [Tree::new(&one.mesh)?, Tree::new(&two.mesh)?];
        let first = Thing::Body { shapes: &shapes, mesh: &one.mesh, topology: &parts[0], tree: &trees[0] };
        let second = Thing::Body { shapes: &shapes, mesh: &two.mesh, topology: &parts[1], tree: &trees[1] };
        let gap = apart(&first, &second, &Matrix::IDENTITY)?.distance;
        // The nearest pair of faces, of edges and of corners is as far apart as the bodies. A ball has only a face.
        let meshes = [&one.mesh, &two.mesh];
        let faces = |k: usize| -> Vec<Thing> {
            let face = |face| Thing::Face { shapes: &shapes, mesh: meshes[k], topology: &parts[k], face };
            (0..parts[k].faces.len()).map(face).collect()
        };
        let edges = |k: usize| -> Vec<Thing> { parts[k].edges.iter().map(|e| Thing::Edge(e.curve.clone())).collect() };
        let corners = |k: usize| -> Vec<Thing> {
            let ends = |e: &body::Edge| [e.curve.start, e.curve.end].map(|t| Thing::Point(e.curve.curve.point(t)));
            parts[k].edges.iter().flat_map(ends).collect()
        };
        let mut pairs = vec![("faces", faces(0), faces(1))];
        if case.name == "corner_to_corner" {
            pairs.push(("faces and edges", faces(0), edges(1)));
            pairs.push(("edges", edges(0), edges(1)));
            pairs.push(("corners and faces", corners(0), faces(1)));
            pairs.push(("corners", corners(0), corners(1)));
        }
        for (what, one, two) in &pairs {
            let mut least = f64::INFINITY;
            for (a, b) in one.iter().flat_map(|a| two.iter().map(move |b| (a, b))) {
                least = least.min(apart(a, b, &Matrix::IDENTITY)?.distance);
            }
            assert!((least - gap).abs() < 1e-9, "{}: {what} are {least} apart, the bodies {gap}", case.name);
        }
        Ok(Ours::numbers(&[("distance", gap)]))
    });
}

#[test]
fn cut() {
    compare("cut", |case| {
        let mut shapes = Shapes::default();
        let plate = block(&mut shapes, case.three("size"), [0.0; 3])?;
        let tools = match case.name.as_str() {
            "slanted_wedge" => {
                let [x, y, z] = case.three("at");
                let place = Frame { origin: Vec3::new(x, y, z), ..Frame::WORLD };
                vec![raised(&mut shapes, place, polygon(&case.rows("outline")), case.number("length"))?]
            }
            "drilled" | "round_hole" => {
                let at = case.two("at");
                let mut tools = vec![drill(&mut shapes, at, case.number("r"))?];
                if case.name == "round_hole" {
                    let side = Frame::around(Vec3::new(-1.0, at[1], 5.0), Vec3::X).ok_or(Error::broken("no frame"))?;
                    tools.push(raised(&mut shapes, side, circle(case.number("side"), 0.0, 0.0), 42.0)?);
                }
                tools
            }
            _ => vec![block(&mut shapes, case.three("hole"), case.three("at"))?],
        };
        let cut = body::cut(&shapes, &plate, &tools.iter().collect::<Vec<_>>())?;
        ours::body(&shapes, &cut)
    });
}

/// A comparison that lets everything pass would prove nothing.
#[test]
fn a_wrong_result_is_found() -> Result<()> {
    let cases = judged::cases("cut");
    let case = |name: &str| cases.iter().find(|c| c.name == name).expect("a case of the file");
    let drilled = |at: [f64; 2], radius: f64| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let plate = block(&mut shapes, case("drilled").three("size"), [0.0; 3])?;
        let hole = drill(&mut shapes, at, radius)?;
        ours::body(&shapes, &body::cut(&shapes, &plate, &[&hole])?)
    };
    let said = |ours: Ours| judged::wrong(case("drilled"), ours).join("; ");
    assert_eq!(said(drilled([9.0, 7.0], 4.0)?), "");
    // A little too large, a little beside: too little for the centre, but not for the points.
    assert!(said(drilled([9.0, 7.0], 4.003)?).contains("volume differs"));
    let beside = said(drilled([9.003, 7.0], 4.0)?);
    assert!(beside.contains("points differs") && !beside.contains("centre differs"), "{beside}");
    // Volume, area, box and all counts are right, and the hole is in the wrong half.
    let mirrored = said(drilled([11.0, 9.0], 4.0)?);
    assert!(mirrored.contains("centre differs") && !mirrored.contains("volume differs"), "{mirrored}");
    assert!(said(Ours { counts: Vec::new(), ..drilled([9.0, 7.0], 4.0)? }).contains("faces: we count nothing"));
    assert!(said(Ours { values: Vec::new(), ..drilled([9.0, 7.0], 4.0)? }).contains("does not measure volume"));
    // A mesh has no such faces and edges and says so. All else is compared, and the line tells what was not.
    let mesh = |radius: f64| -> Result<Ours> {
        Ok(Ours { without: &["faces", "edges"], faces: Vec::new(), ..drilled([9.0, 7.0], radius)? })
    };
    let lines = judged::lines(case("drilled"), mesh(4.0)?);
    assert!(lines.iter().all(|(text, wrong)| wrong.is_empty() && text.contains(" without=faces,edges ")), "{lines:?}");
    assert!(said(mesh(4.003)?).contains("volume differs"));
    assert!(said(Ours { counts: Vec::new(), ..mesh(4.0)? }).contains("bodies: we count nothing"));
    // One distance that is no number, before many that are fine.
    let first = std::cell::Cell::new(f64::NAN);
    let beside: judged::Beside = Box::new(move |_, _| (first.replace(0.0), 0.0));
    let lost = said(Ours { beside: Some(beside), ..drilled([9.0, 7.0], 4.0)? });
    assert!(lost.contains("points differs by NaN"), "{lost}");
    // A body where nothing may be left, and a case that nobody has judged.
    assert!(!judged::wrong(case("nothing_left"), drilled([9.0, 7.0], 4.0)?).is_empty());
    let alone = judged::read("case alone\nkind solid\ncannot opencascade NOT RUN: not here\nend\n");
    assert!(judged::wrong(&alone[0], Ours::default())[0].contains("no judge says anything"));
    Ok(())
}

/// A font file with nothing but a table `name`: platform, number and letters of each entry.
fn font_with(entries: &[(u16, u16, &[u8])]) -> Vec<u8> {
    let pair = |x: u16| x.to_be_bytes().to_vec();
    let store = 6 + 12 * entries.len() as u16;
    let mut names = [pair(0), pair(entries.len() as u16), pair(store)].concat();
    let mut letters = Vec::new();
    for (platform, number, bytes) in entries {
        for word in [*platform, 0, 0, *number, bytes.len() as u16, letters.len() as u16] {
            names.extend(pair(word));
        }
        letters.extend_from_slice(bytes);
    }
    let head = [pair(1), pair(0), pair(1), pair(0), pair(0), pair(0)].concat();
    let table = [b"name".to_vec(), vec![0; 4], 28u32.to_be_bytes().to_vec(), vec![0; 4]].concat();
    [head, table, names, letters].concat()
}

/// Letters of two versions of a font cannot be compared, so the version has to be read rightly.
#[test]
fn another_version_of_a_font_is_noticed() {
    let wide: Vec<u8> = "Version 2.1.5".bytes().flat_map(|letter| [0, letter]).collect();
    let both = font_with(&[(1, 4, b"A Font"), (1, 5, b"old  2.1"), (3, 4, b"\0A"), (3, 5, &wide)]);
    assert_eq!(judged::version(&both).as_deref(), Some("Version 2.1.5"));
    assert_eq!(judged::version(&font_with(&[(1, 5, b"old  2.1")])).as_deref(), Some("old 2.1"));
    assert_eq!(judged::version(&font_with(&[(1, 4, b"A Font")])), None);
    assert_eq!(judged::version(b"no font"), None);

    let path = std::env::temp_dir().join(format!("judged-{}.ttf", std::process::id()));
    std::fs::write(&path, &both).expect("a place for a file");
    let case = |line: &str| {
        let text = format!("case a\nparam font {}\n{line}kind solid\nend\n", path.display());
        judged::read(&text).remove(0).no_font()
    };
    assert_eq!(case("font Version 2.1.5\n"), None);
    assert_eq!(case(""), None, "a file that names no version is compared, and the lines say so");
    let other = case("font Version 2.00.1\n").expect("another version");
    assert!(other.contains("had Version 2.00.1") && other.contains("here is Version 2.1.5"), "{other}");
    std::fs::remove_file(&path).expect("the file is ours");
    assert!(case("").expect("no font").contains("not on this computer"));
}

#[test]
fn revolved() {
    compare("revolve", |case| {
        let border = match case.name.as_str() {
            "torus" => circle(case.number("tube"), case.number("ring"), 0.0),
            _ => polygon(&case.rows("outline")),
        };
        let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
        let end = case.number("angle").to_radians();
        let mut shapes = Shapes::default();
        let step = Revolve { place: Frame::WORLD, borders: &[border], axis, start: 0.0, end, solid: true };
        let body = revolve(&mut shapes, &step)?;
        ours::body(&shapes, &body)
    });
}

#[test]
fn filleted() {
    compare("fillet", rounded);
}

fn rounded(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let size @ [x, y, z] = case.three("size");
    let mut body = block(&mut shapes, size, [0.0; 3])?;
    if case.name == "rim_of_a_hole" {
        let [a, b] = case.two("at");
        let place = Frame { origin: Vec3::new(a, b, -1.0), ..Frame::WORLD };
        let hole = raised(&mut shapes, place, circle(case.number("hole"), 0.0, 0.0), z + 2.0)?;
        body = body::cut(&shapes, &body, &[&hole])?;
    }
    let parts = topology(&shapes, &body)?;
    let chosen = |edge: &body::Edge| {
        let middle = edge.curve.curve.point((edge.curve.start + edge.curve.end) / 2.0);
        match case.name.as_str() {
            "all_edges" => true,
            "rim_of_a_hole" => matches!(edge.curve.curve, Curve::Circle { .. }) && (middle.z - z).abs() < 1e-9,
            _ => (middle.x - x).abs() + (middle.y - y).abs() < 1e-9,
        }
    };
    let edges = (0..parts.edges.len() as u32).filter(|&i| chosen(&parts.edges[i as usize])).collect();
    let rounding = Rounding { edges, radius: Radius::Constant(case.number("r")), smooth: false };
    let body = fillet(&mut shapes, &body, &parts, &[rounding], true)?;
    ours::body(&shapes, &body)
}
