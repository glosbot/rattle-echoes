// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reading STEP files: small invented ones from `judge/make_examples.py`, with OpenCascade's answers, and damaged ones.

mod facts;

use facts::{color, off_surface, plane_areas, surface_kind};
use io::exact::Body;
use io::step::{Step, read};
use num::Vec3;
use std::collections::BTreeMap;

const PARTS: &str = include_str!("data/parts.step");
const SHAPES: &str = include_str!("data/shapes.step");
const SURFACE: &str = include_str!("data/surface.step");

fn step(text: &str) -> Step {
    read(text.as_bytes()).unwrap()
}

/// What is wrong with a file.
fn fault(text: &str) -> String {
    read(text.as_bytes()).unwrap_err().to_string()
}

fn near(a: Vec3, b: Vec3) -> bool {
    (a - b).length() < 1e-6
}

#[test]
fn reads_names_colors_and_places_of_parts() {
    let step = step(PARTS);
    assert_eq!((step.header.system.as_str(), step.header.time.as_str()), ("Open CASCADE 7.8", "2026-01-01T00:00:00"));
    assert!(step.left_out.is_empty() && step.repairs.is_empty());
    let placed = step.model.placed(100).unwrap();
    let paths: Vec<String> = placed.iter().map(|p| p.path.join("/")).collect();
    assert_eq!(paths, ["Lamp/body/Gehäuse Ω", "Lamp/feet/Feet/right/Foot", "Lamp/feet/Feet/left/Foot"]);
    // The foot is there once and used twice
    assert_eq!(step.model.products.iter().map(|p| p.bodies.len()).sum::<usize>(), 2);

    let hull = placed[0].body;
    assert_eq!((hull.solid, hull.shells.len(), hull.faces.len()), (true, 2, 7));
    assert_eq!(color(hull.color.as_ref()), "ff8000");
    let tints: Vec<String> = hull.faces.iter().filter_map(|f| f.color.as_ref()).map(|c| color(Some(c))).collect();
    assert_eq!(tints, ["00ff00"]);

    // OpenCascade finds the corners of the feet at (0, 23, 0..10) and, for the tilted one, from (0, -7, 0) to (5, -7, 8.66)
    let ends = |i: usize| {
        let mut ends: Vec<Vec3> = placed[i].body.corners.iter().map(|&p| placed[i].place.point(p)).collect();
        ends.sort_by(|a, b| a.z.total_cmp(&b.z));
        ends
    };
    let right = ends(1);
    assert!(near(right[0], Vec3::new(0.0, 23.0, 0.0)) && near(right[1], Vec3::new(0.0, 23.0, 10.0)), "{right:?}");
    let left = ends(2);
    assert!(near(left[0], Vec3::new(0.0, -7.0, 0.0)) && near(left[1], Vec3::new(5.0, -7.0, 75f64.sqrt())), "{left:?}");
}

/// Faces by kind and the area of the plane ones, both from OpenCascade.
#[test]
fn reads_every_kind_of_surface() {
    let step = step(SHAPES);
    let expected = [
        ("box with fillets", vec![("cylinder", 12), ("plane", 6), ("sphere", 8)], 142.0),
        ("cone", vec![("cone", 1), ("plane", 1)], 50.26548),
        ("half cone", vec![("cone", 1), ("plane", 4)], 73.41593),
        ("sphere", vec![("sphere", 1)], 0.0),
        ("torus", vec![("torus", 1)], 0.0),
        ("ellipse", vec![("plane", 2), ("spline", 1)], 94.24778),
        ("cut cone", vec![("cone", 1), ("plane", 3)], 66.00252),
        ("turned spline", vec![("cylinder", 1), ("plane", 2), ("spline", 1)], 75.39822),
        ("cylinder as a spline with weights", vec![("spline", 3)], 0.0),
        ("mirrored", vec![("cylinder", 1), ("plane", 2), ("torus", 1)], 191.63715),
    ];
    let placed = step.model.placed(100).unwrap();
    assert_eq!(placed.len(), expected.len());
    for (one, (name, kinds, area)) in placed.iter().zip(expected) {
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        for face in &one.body.faces {
            *count.entry(surface_kind(&face.surface)).or_default() += 1;
        }
        assert_eq!((one.path[0], count.into_iter().collect::<Vec<_>>()), (name, kinds));
        let areas = plane_areas(one.body);
        assert!(areas.iter().all(|&a| a > 0.0), "{name}: {areas:?}");
        assert!((areas.iter().sum::<f64>() - area).abs() < 1e-5 * area.max(1.0), "{name}: {areas:?}, not {area}");
        assert!(one.body.gap < 1e-6 && off_surface(one.body) < 1e-6, "{name}");
    }
}

/// OpenCascade writes the torus of a mirrored part so. The file says it, the neighbours show it, and the reader tells.
#[test]
fn turns_borders_that_run_the_wrong_way_round() {
    let repairs = step(SHAPES).repairs;
    assert_eq!(repairs.len(), 1);
    assert!(
        repairs[0]
            .to_string()
            .ends_with("the borders of this face ran the wrong way round, against its neighbours; they were turned")
    );
}

#[test]
fn reads_surface_bodies_in_inches() {
    let step = step(SURFACE);
    let bodies: Vec<&Body> = step.model.placed(100).unwrap().iter().map(|p| p.body).collect();
    let shape = |b: &Body| (b.solid, b.shells.len(), b.shells[0].closed, b.faces.len(), b.edges.len(), b.corners.len());
    assert_eq!(
        bodies.iter().map(|b| shape(b)).collect::<Vec<_>>(),
        [(false, 1, false, 5, 12, 8), (false, 1, true, 6, 12, 8)]
    );
    let far = bodies[0].corners.iter().fold(Vec3::ZERO, |a, &b| if b.length() > a.length() { b } else { a });
    assert!(near(far, Vec3::new(25.4, 50.8, 12.7)), "{far:?}");
}

#[test]
fn says_where_a_file_is_wrong() {
    assert_eq!(fault("solid cube\n"), "line 1: this is not a STEP file: it does not begin with ISO-10303-21");
    let place = PARTS.lines().position(|line| line.contains("= CYLINDRICAL_SURFACE(")).unwrap() + 1;
    let error = fault(&PARTS.replace("= CYLINDRICAL_SURFACE(", "= BLENDED_SURFACE("));
    assert!(
        error.starts_with(&format!("line {place}, #"))
            && error.ends_with("surfaces of the kind BLENDED_SURFACE cannot be read"),
        "{error}"
    );
}

/// A file cut off anywhere, or with one byte changed, is an error or another file, and never a crash or an endless wait.
#[test]
fn survives_damage() {
    for text in [PARTS, SURFACE] {
        let data = text.as_bytes();
        for end in (0..data.len() - 40).step_by(97) {
            assert!(read(&data[..end]).is_err(), "cut at {end}");
        }
        let bytes = b"0123456789#(),.'*$;-EF\\\n\xff";
        let mut random = 1u64;
        let mut copy = data.to_vec();
        for _ in 0..1500 {
            random = random.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let at = (random >> 33) as usize % data.len();
            copy[at] = bytes[(random >> 20) as usize % bytes.len()];
            if let Ok(step) = read(&copy) {
                step.model.placed(1000);
            }
            copy[at] = data[at];
        }
    }
}

/// Records that lead back to themselves, or to the same thing again and again.
#[test]
fn survives_circles() {
    let find = |text: &str| -> String {
        let line = PARTS.lines().find(|line| line.contains(text)).unwrap();
        line.split(' ').next().unwrap().to_string()
    };
    // The assembly of the feet inside itself: every use gets the same parent and child
    let uses: Vec<&str> = PARTS.split(';').filter(|r| r.contains("NEXT_ASSEMBLY_USAGE_OCCURRENCE")).collect();
    let product = uses[0].rsplit('#').next().unwrap().split([',', ')']).next().unwrap();
    let ends: Vec<&str> = uses[0].split('#').collect();
    let circle = uses[0].replace(&format!("#{}", ends[2]), &format!("#{product},"));
    let error = fault(&PARTS.replace(uses[0], &circle));
    assert!(error.contains("inside itself"), "{error}");

    // A shell that is its own turned copy
    let shell = find("= CLOSED_SHELL(");
    let record = PARTS.split(';').find(|r| r.trim_start().starts_with(&format!("{shell} ="))).unwrap();
    let error = fault(&PARTS.replace(record, &format!("\n{shell} = ORIENTED_CLOSED_SHELL('',*,{shell},.F.)")));
    assert!(error.contains("this should be a shell"), "{error}");
    // The same as one record of two kinds, once with its own faces
    let both = format!("\n{shell} = (CLOSED_SHELL('',(#39))ORIENTED_CLOSED_SHELL('',*,{shell},.T.))");
    let error = fault(&PARTS.replace(record, &both));
    assert!(error.contains("this should be a shell"), "{error}");
    assert!(
        !fault(&format!("ISO-10303-21;HEADER;ENDSEC;DATA;#1=A({});ENDSEC;END-ISO-10303-21;", "(".repeat(1_000_000)))
            .is_empty()
    );
}

/// `PARTS` with other faces in the outer shell of its hollow block.
fn with_faces(list: &str) -> String {
    const FACES: &str = "(#39,#159,#235,#284,#333,#360)";
    assert_eq!(PARTS.matches(FACES).count(), 1);
    PARTS.replace(FACES, &format!("({list})"))
}

#[test]
fn a_shell_has_each_of_its_faces_once() {
    let error = fault(&with_faces(""));
    assert!(error.ends_with("a shell without faces"), "{error}");
    let error = fault(&with_faces("#39,#159,#235,#284,#333,#360,#159"));
    assert!(error.ends_with("this shell names the face #159 twice"), "{error}");
}

#[test]
fn sizes_that_nobody_can_compute_with_are_refused() {
    let radius = "= CYLINDRICAL_SURFACE('',#63,1.5);";
    assert!(SHAPES.contains(radius));
    let kilometres = SHAPES.replace("SI_UNIT(.MILLI.,.METRE.)", "SI_UNIT(.KILO.,.METRE.)");
    let error = fault(&kilometres.replace(radius, "= CYLINDRICAL_SURFACE('',#63,1.5E308);"));
    assert!(error.ends_with("value 3 of CYLINDRICAL_SURFACE is too large"), "{error}");
}

/// The file promises 1e-7 mm. One corner is moved by a millimetre: the shell still closes, its edges end beside it.
#[test]
fn a_corner_beside_its_edges_is_told() {
    let at = PARTS.find("= VERTEX_POINT(").unwrap();
    let point = PARTS[at..].split(['#', ')']).nth(1).unwrap();
    let begin = PARTS.find(&format!("#{point} = CARTESIAN_POINT(")).unwrap();
    let record = PARTS[begin..].split(';').next().unwrap();
    let moved = record.replacen("(-20.,", "(-21.,", 1);
    assert_ne!(moved, record);
    let step = step(&PARTS.replace(record, &moved));
    assert_eq!(step.repairs.len(), 1);
    let said = step.repairs[0].to_string();
    assert!(said.contains("up to 1 mm beside their corners, and the file promises 0.0000001 mm"), "{said}");
}

/// One straight edge as a spline through many points, which begins before its corner and ends behind it: the time has to
/// grow with the number of points and not with its square. A name of a megabyte is not read once for each use.
#[test]
fn large_records_take_no_endless_time() {
    let line = "#49 = LINE('',#50,#51);";
    assert!(PARTS.contains(line));
    let count = 64_000;
    let (mut points, mut ids, mut often, mut knots) = (String::new(), Vec::new(), Vec::new(), Vec::new());
    for i in 0..count {
        let id = 1_000_000 + i;
        let z = -1.0 + 14.0 * i as f64 / (count - 1) as f64;
        points += &format!("#{id} = CARTESIAN_POINT('',(-20.,-10.,{z:?}));\n");
        ids.push(format!("#{id}"));
        often.push(if i == 0 || i + 1 == count { "2" } else { "1" });
        knots.push(format!("{i}."));
    }
    let [ids, knots] = [ids, knots].map(|list| list.join(","));
    let spline = format!(
        "{points}#49 = B_SPLINE_CURVE_WITH_KNOTS('',1,({ids}),.UNSPECIFIED.,.F.,.F.,({}),({knots}),.UNSPECIFIED.);",
        often.join(",")
    );
    let begin = std::time::Instant::now();
    let read = step(&PARTS.replace(line, &spline));
    assert!(read.model.products.iter().flat_map(|product| &product.bodies).all(|body| body.gap < 1e-6));
    // Without optimization a second or two, and before it was the square a minute
    assert!(begin.elapsed().as_secs() < 30, "{:?}", begin.elapsed());

    let plane = "= PLANE('',";
    let long = PARTS.replacen(plane, &format!("= PLANE('{}',", "x".repeat(1_000_000)), 1);
    let face = &PARTS[..PARTS.find(plane).unwrap()];
    let plane = &face[face.rfind('#').unwrap()..];
    let faces: String =
        (0..2000).map(|i| format!("#{} = ADVANCED_FACE('',(#40),{plane},.T.);\n", 2_000_000 + i)).collect();
    let list: Vec<String> = (0..2000).map(|i| format!("#{}", 2_000_000 + i)).collect();
    let text = long.replace("(#39,#159,#235,#284,#333,#360)", &format!("({})", list.join(",")));
    let error = fault(&text.replace("DATA;", &format!("DATA;\n{faces}")));
    assert!(error.ends_with("so often that the shapes would never end"), "{error}");
}
