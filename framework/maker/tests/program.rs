// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The program with the words of a command line. The numbers are those of the test box, worked out by hand.

use std::fs;
use std::path::PathBuf;

/// Runs the program with these words and gives its exit code, what it prints, and its errors.
fn maker(words: &[&str]) -> (u8, String, String) {
    let ended = maker::start(words);
    (ended.code, ended.printed, ended.errors)
}

/// A folder of its own for one test, which goes with it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        Folder(std::env::temp_dir().join(format!("maker-{name}-{}", std::process::id())))
    }

    fn name(&self) -> &str {
        self.0.to_str().expect("a plain name")
    }

    fn file(&self, name: &str) -> Vec<u8> {
        fs::read(self.0.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The volume inside the triangles of a binary STL file.
fn volume(stl: &[u8]) -> f64 {
    let number = |at: usize| f64::from(f32::from_le_bytes(stl[at..at + 4].try_into().unwrap()));
    let corner = |at: usize| [number(at), number(at + 4), number(at + 8)];
    let triangles = (84..stl.len()).step_by(50).map(|at| {
        // The normal comes first.
        let [a, b, c] = [corner(at + 12), corner(at + 24), corner(at + 36)];
        a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0])
    });
    triangles.sum::<f64>() / 6.0
}

#[test]
fn builds_a_design_into_four_files() {
    let folder = Folder::new("box");
    let (code, printed, errors) = maker(&["build", "hello_box", "--out", folder.name()]);
    assert_eq!((code, errors.as_str()), (0, ""), "{printed}");
    let lines: Vec<&str> = printed.lines().collect();
    assert_eq!(lines[0], "hello_box_base               60.00 x 40.00 x 30.00 mm     15.552 cm³, 11 faces");
    assert_eq!(lines[1], "hello_box_lid                60.00 x 40.00 x 4.00 mm      8.759 cm³, 11 faces");

    // 15552 mm³ of the base and 8758.72 of the lid; the file has its lengths with seven digits.
    let found = volume(&folder.file("hello_box.stl"));
    assert!((found - 24310.72).abs() < 0.01, "{found}");
    let step = io::step::read(&folder.file("hello_box.step")).expect("a STEP file");
    let names: Vec<_> =
        step.model.placed(10).expect("two bodies").iter().map(|one| one.body.name.to_string()).collect();
    assert_eq!(names, ["hello_box_base", "hello_box_lid"]);
    assert!(folder.file("hello_box.3mf").starts_with(b"PK") && folder.file("hello_box.glb").starts_with(b"glTF"));
}

/// Builds a design that Fusion built before, and reads its STEP file again.
fn writes_all_its_bodies(design: &str, settings: &[&str]) {
    let folder = Folder::new(design);
    let (code, printed, errors) = maker(&[&["build", design], settings, &["--out", folder.name()]].concat());
    let said: Vec<&str> = printed.lines().filter(|line| line.starts_with("stop")).collect();
    assert_eq!((code, errors.as_str()), (0, ""), "{said:?}");
    let count = printed.lines().filter(|line| line.contains(" cm³, ")).count();
    let step = io::step::read(&folder.file(&format!("{design}.step"))).expect("a STEP file");
    assert_eq!(step.model.placed(1000).expect("its bodies").len(), count);
    for kind in ["stl", "3mf", "glb"] {
        assert!(!folder.file(&format!("{design}.{kind}")).is_empty(), "{kind}");
    }
}

#[test]
fn icefinder_v0_goes_into_all_files() {
    writes_all_its_bodies("icefinder_v0", &[]);
}

/// Without its letters, whose fonts are not in the repository.
#[test]
fn te_sign_v3_goes_into_all_files() {
    let without =
        ["enable_gt_annotations", "enable_build_book", "enable_hole_labels", "pb_hole_labels", "td_hole_labels"];
    let without = without.map(|name| format!("{name}=false"));
    writes_all_its_bodies("te_sign_v3", &without.each_ref().map(String::as_str));
}

#[test]
fn takes_settings_and_gives_the_same_file_again() {
    let (once, again) = (Folder::new("once"), Folder::new("again"));
    for folder in [&once, &again] {
        let words = ["build", "hello_box", "width=100", "lid_enabled=false", "--out", folder.name()];
        assert_eq!(maker(&words).0, 0);
    }
    // 100·40·30 - 96·36·28
    let found = volume(&once.file("hello_box.stl"));
    assert!((found - 23232.0).abs() < 0.01, "{found}");
    for kind in ["step", "stl", "3mf", "glb"] {
        let name = format!("hello_box.{kind}");
        assert!(once.file(&name) == again.file(&name), "{name} is another one");
    }
}

#[test]
fn a_build_that_stops_writes_nothing() {
    let folder = Folder::new("stop");
    let words = ["build", "hello_box", "height=10", "depth=20", "width=20", "lid_clearance=1", "wall=5"];
    // The cavity is 10 mm wide and the lip 8, which is allowed.
    assert_eq!(maker(&[&words[..], &["--out", folder.name()]].concat()).0, 0);
    fs::remove_dir_all(&folder.0).expect("it wrote its files");
    let (code, printed, _) = maker(&["build", "hello_box", "enable_hello_box=false", "--out", folder.name()]);
    assert_eq!((code, printed.lines().next()), (1, Some("stop: hello_box: there is no body to export")));
    assert!(!folder.0.exists());
}

#[test]
fn says_what_is_wrong_with_the_words() {
    let first = |words: &[&str]| {
        let (code, printed, errors) = maker(words);
        assert_eq!((code, printed.as_str()), (2, ""));
        errors.lines().next().unwrap_or_default().to_string()
    };
    assert_eq!(first(&[]), "maker list");
    assert_eq!(first(&["describe", "house"]), "there is no design house, but hello_box, te_sign_v3, icefinder_v0");
    assert_eq!(first(&["build", "hello_box", "wide"]), "wide is not NAME=VALUE");
    assert_eq!(first(&["build", "hello_box", "wall=9"]), "wall=9 is not from 1 to 5");
    assert_eq!(first(&["build", "hello_box", "width=80", "width=90"]), "width stands there twice");
}

#[test]
fn lists_and_describes() {
    let list = "hello_box        Hello Box, 6 settings\n\
                te_sign_v3       TE Sign V3, 80 settings\n\
                icefinder_v0     IceFinder_v0 (base import + deltas), 37 settings\n";
    assert_eq!(maker(&["list"]).1, list);
    let (code, printed, _) = maker(&["describe", "hello_box", "--json"]);
    let schema = io::json::Json::read(printed.as_bytes()).expect("JSON");
    assert_eq!((code, schema.get("model_name").and_then(|name| name.as_text())), (0, Some("Hello Box")));
}
