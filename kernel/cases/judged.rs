// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Compares our results with what OpenCascade and OpenSCAD say (folder `judged`; `judges/README.md` tells how the files
//! are made). Only the standard library is needed. Include it with `#[path = "../../cases/judged.rs"] mod judged;`.
//!
//! `compare` prints one line for each case and judge, made of `name=value` words, and fails at the end.
#![allow(dead_code)]

use std::fmt::Display;
use std::io::Write;

/// Of a volume, an area, a length and moments of inertia: parts of the value itself.
const PART: f64 = 1e-5;
/// Of the centre and the box, in millimetres.
const PLACE: f64 = 1e-3;
/// Of a point from our exact surface, in millimetres.
const POINT: f64 = 2e-3;
/// Between the normals, in degrees.
const NORMAL: f64 = 0.1;

/// What a case says that has to be refused, but was not put to OpenCascade.
const REASONED: &str = "nothing settles the answer";
/// Who can say something about a case.
const JUDGES: [&str; 3] = ["opencascade", "openscad", "formula"];

/// Distance from our surface and angle between the normals, for a point and its normal.
pub type Beside = Box<dyn Fn([f64; 3], [f64; 3]) -> (f64, f64)>;

/// What we measured on our result. `ours::body` in `ours.rs` fills it from a body.
#[derive(Default)]
pub struct Ours {
    /// `volume`, `area`, `length`, `centre`, `box`, `inertia` or a name of the case's own.
    pub values: Vec<(String, Vec<f64>)>,
    /// `bodies`, `cavities`, `faces` and `edges`.
    pub counts: Vec<(String, usize)>,
    /// Area and centre of every face.
    pub faces: Vec<[f64; 4]>,
    /// How far a point lies from our surface (mm), and its normal from ours (radians).
    pub beside: Option<Beside>,
    /// Points on our surface, for `judge.py ours`.
    pub points: Vec<[f64; 3]>,
    /// What this kind of result does not have: `faces` and `edges` of a body that is made as a mesh. They are not compared,
    /// and each line says so.
    pub without: &'static [&'static str],
}

impl Ours {
    /// A result that is no body but numbers.
    pub fn numbers(values: &[(&str, f64)]) -> Ours {
        Ours { values: values.iter().map(|(name, x)| (name.to_string(), vec![*x])).collect(), ..Ours::default() }
    }
}

/// Why we gave no answer. A case that has to be refused passes only when this says that the inputs are wrong.
pub trait Reason: Display {
    /// The kind of the error, in one word.
    fn kind(&self) -> String;
    /// Whether it says that nobody could do it with these inputs. A step that nobody has written yet, a limit of ours and
    /// a check that failed don't say so.
    fn refuses(&self) -> bool;
}

impl Reason for num::Error {
    fn kind(&self) -> String {
        format!("{:?}", self.fault)
    }

    fn refuses(&self) -> bool {
        matches!(self.fault, num::Fault::Refused | num::Fault::Argument)
    }
}

/// What we say when we have no answer.
struct No {
    refuses: bool,
    kind: String,
    text: String,
}

/// One case of a file.
#[derive(Default)]
pub struct Case {
    /// The name of the operation and of the case.
    pub operation: String,
    /// See `operation`.
    pub name: String,
    /// What it is and what usually goes wrong with it.
    pub why: String,
    /// `solid`, `sheet`, `curve`, `numbers`, `nothing` or `refused`.
    pub kind: String,
    /// Of a case that has to be refused: whether nobody asked OpenCascade about it.
    pub reasoned: bool,
    /// The version of the font that the judges had, where the case has one and the file says it.
    pub font: Option<String>,
    params: Vec<(String, Vec<String>)>,
    judges: Vec<Judge>,
    wider: Vec<(String, f64, String)>,
    faces: Vec<[f64; 4]>,
    points: Vec<[f64; 6]>,
}

#[derive(Default)]
struct Judge {
    name: String,
    /// Why this judge says nothing.
    cannot: Option<String>,
    /// Name, limit of the error, numbers.
    values: Vec<(String, f64, Vec<f64>)>,
    counts: Vec<(String, usize)>,
}

impl Case {
    /// The rows of a parameter: one for a number or a list, several for a list of lists.
    pub fn rows(&self, name: &str) -> Vec<Vec<f64>> {
        let rows: Vec<_> = self.params.iter().filter(|p| p.0 == name).map(|p| numbers(&p.1)).collect();
        assert!(!rows.is_empty(), "case {} has no parameter {name}", self.name);
        rows
    }

    /// A parameter that is a list of numbers.
    pub fn list(&self, name: &str) -> Vec<f64> {
        self.rows(name).swap_remove(0)
    }

    /// A parameter that is one number.
    pub fn number(&self, name: &str) -> f64 {
        self.list(name)[0]
    }

    /// A parameter of two numbers.
    pub fn two(&self, name: &str) -> [f64; 2] {
        self.list(name).try_into().unwrap_or_else(|_| panic!("{}: {name} has not two numbers", self.name))
    }

    /// A parameter of three numbers.
    pub fn three(&self, name: &str) -> [f64; 3] {
        self.list(name).try_into().unwrap_or_else(|_| panic!("{}: {name} has not three numbers", self.name))
    }

    /// A parameter that is a word.
    pub fn word(&self, name: &str) -> &str {
        let found = self.params.iter().find(|p| p.0 == name);
        found.map(|p| p.1[0].as_str()).unwrap_or_else(|| panic!("case {} has no parameter {name}", self.name))
    }

    /// What is in the file that a parameter names, such as a font. When it is not at its place, it is looked for under
    /// its name in the folder that `FONTS` names in the environment.
    pub fn file(&self, name: &str) -> Vec<u8> {
        let path = self.word(name);
        found(path).unwrap_or_else(|error| panic!("case {}: {path}: {error}", self.name))
    }

    /// Why nothing can be said about the case on this computer: its font is not here, or here is another version of it.
    /// Letters, widths and lines differ between versions, so both a difference and its absence would mean nothing.
    pub fn no_font(&self) -> Option<String> {
        let path = &self.params.iter().find(|p| p.0 == "font")?.1[0];
        let Ok(data) = found(path) else {
            return Some(format!("the font {path} is not on this computer, and FONTS names no folder with it"));
        };
        let (made, here) = (self.font.as_ref()?, version(&data).unwrap_or_default());
        (*made != here).then(|| format!("the judges had {made} of the font {path}, here is {here}"))
    }

    fn judge(&mut self, name: &str) -> &mut Judge {
        let at = self.judges.iter().position(|j| j.name == name).unwrap_or(self.judges.len());
        if at == self.judges.len() {
            self.judges.push(Judge { name: name.into(), ..Judge::default() });
        }
        &mut self.judges[at]
    }

    /// Whether this judge has said something about the case.
    fn heard(&self, judge: &str) -> bool {
        match self.judges.iter().find(|j| j.name == judge) {
            Some(judge) => judge.cannot.is_none(),
            // These have no numbers. A formula says nothing about them, and only OpenCascade can refuse.
            None => self.kind == "nothing" && judge != "formula" || self.kind == "refused" && judge == self.refuser(),
        }
    }

    /// Who says that the case has to be refused: OpenCascade, or, where nobody asked it, our own reasoning.
    fn refuser(&self) -> &'static str {
        if self.reasoned { "formula" } else { "opencascade" }
    }

    fn wider(&self, name: &str) -> Option<f64> {
        self.wider.iter().find(|w| w.0 == name).map(|w| w.1)
    }
}

/// What is in a file at this place, or under the same name in the folder that `FONTS` names.
fn found(path: &str) -> std::io::Result<Vec<u8>> {
    let path = std::path::Path::new(path);
    std::fs::read(path).or_else(|error| {
        let folder = std::env::var("FONTS").map_err(|_| error)?;
        std::fs::read(std::path::Path::new(&folder).join(path.file_name().unwrap_or_default()))
    })
}

/// The version that a font file gives itself, such as `Version 2.1.5`: entry 5 of its table `name`, first the one for
/// Windows, which has two bytes for a letter. `judge.py` reads it in the same way.
pub fn version(font: &[u8]) -> Option<String> {
    let short = |at: usize| Some(usize::from(u16::from_be_bytes(font.get(at..at + 2)?.try_into().ok()?)));
    let long = |at: usize| Some(u32::from_be_bytes(font.get(at..at + 4)?.try_into().ok()?) as usize);
    // Of a collection the first font.
    let start = if font.starts_with(b"ttcf") { long(12)? } else { 0 };
    let mut tables = (0..short(start + 4)?).map(|i| start + 12 + 16 * i);
    let table = long(tables.find(|&at| font.get(at..at + 4) == Some(&b"name"[..]))? + 8)?;
    let store = table + short(table + 4)?;
    let count = short(table + 2)?;
    let entries = || (0..count).map(|i| table + 6 + 12 * i).filter(|&at| short(at + 6) == Some(5));
    let wide = entries().find(|&at| short(at) == Some(3));
    let entry = wide.or_else(|| entries().next())?;
    let from = store + short(entry + 10)?;
    let bytes = font.get(from..from + short(entry + 8)?)?;
    let text = if wide.is_some() {
        String::from_utf16_lossy(&bytes.chunks_exact(2).map(|b| u16::from_be_bytes([b[0], b[1]])).collect::<Vec<_>>())
    } else {
        bytes.iter().map(|&byte| char::from(byte)).collect()
    };
    Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn numbers(words: &[impl AsRef<str>]) -> Vec<f64> {
    words.iter().map(|w| w.as_ref().parse().unwrap_or_else(|_| panic!("{} is no number", w.as_ref()))).collect()
}

/// The cases of the file `judged/NAME.txt`.
pub fn cases(name: &str) -> Vec<Case> {
    let path = format!("{}/../cases/judged/{name}.txt", env!("CARGO_MANIFEST_DIR"));
    read(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}")))
}

/// The cases of a text.
pub fn read(text: &str) -> Vec<Case> {
    let (mut operation, mut cases) = (String::new(), Vec::new());
    let mut case = Case::default();
    for line in text.lines() {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let words: Vec<&str> = rest.split_whitespace().collect();
        let tail = |n: usize| rest.splitn(n + 1, ' ').nth(n).unwrap_or("").to_string();
        match word {
            "#" | "about" | "judge" | "how" => {}
            "refused" => case.reasoned = rest == REASONED,
            "operation" => operation = rest.into(),
            "case" => case = Case { operation: operation.clone(), name: rest.into(), ..Case::default() },
            "why" => case.why = rest.into(),
            "kind" => case.kind = rest.into(),
            "font" => case.font = Some(rest.into()),
            "param" => {
                let values = words[1..].iter().map(|w| w.to_string()).collect();
                case.params.push((words[0].into(), values));
            }
            "cannot" => case.judge(words[0]).cannot = Some(tail(1)),
            "wider" => case.wider.push((words[0].into(), numbers(&words[1..2])[0], tail(2))),
            "value" => {
                let all = numbers(&words[2..]);
                case.judge(words[0]).values.push((words[1].into(), all[0], all[1..].to_vec()));
            }
            "count" => case.judge(words[0]).counts.push((words[1].into(), numbers(&words[2..])[0] as usize)),
            "face" => case.faces.push(numbers(&words).try_into().expect("a face is four numbers")),
            "p" => case.points.push(numbers(&words).try_into().expect("a point is six numbers")),
            "end" => cases.push(std::mem::take(&mut case)),
            _ => panic!("an unknown line: {line}"),
        }
    }
    cases
}

/// One line of the table: `name=value` words, what they say together, and what is wrong.
struct Line {
    words: Vec<String>,
    result: &'static str,
    wrong: Vec<String>,
}

impl Line {
    fn new(case: &Case, judge: &str) -> Line {
        let names = [("operation", case.operation.as_str()), ("case", case.name.as_str()), ("judge", judge)];
        let mut words = names.map(|(name, value)| format!("{name}={value}")).to_vec();
        if case.params.iter().any(|p| p.0 == "font") {
            let version = case.font.as_deref().unwrap_or("not named in the file");
            words.push(format!("font=\"{}\"", version.replace('"', "'")));
        }
        Line { words, result: "passes", wrong: Vec::new() }
    }

    fn add(&mut self, name: &str, difference: f64, allowed: f64) {
        self.words.push(format!("{name}={difference:.1e}"));
        if difference.is_nan() || difference > allowed {
            self.wrong.push(format!("{name} differs by {difference:.3e}, allowed is {allowed:.1e}"));
        }
    }

    fn text(&self) -> String {
        let words = self.words.join(" ");
        match self.wrong[..] {
            [] => format!("JUDGED {words} result={}", self.result),
            _ => format!("JUDGED {words} result=differs why=\"{}\"", self.wrong.join("; ")),
        }
    }
}

/// Runs `make` for every case of `judged/NAME.txt`, compares, prints a line for each judge, and fails when one differs.
///
/// A case that has to be refused passes when `make` gives an error that says so, see `Reason`. With `JUDGED_CASE=name` in
/// the environment only that case runs, with `JUDGED_KIND=refused` only the cases of that kind. With `JUDGED_OURS=folder` points of our surface are
/// written there for `judge.py ours`. A case whose font is not here in the same version is left out: a line with
/// `NOT RUN` says so past the test program, which hides what a test prints that passes.
pub fn compare<E: Reason>(name: &str, make: impl Fn(&Case) -> Result<Ours, E>) {
    let asked = |name: &str| std::env::var(name).ok().filter(|word| !word.is_empty());
    let (only, kind) = (asked("JUDGED_CASE"), asked("JUDGED_KIND"));
    let (mut count, mut left_out, mut failed) = (0, 0, Vec::new());
    let mut heard = JUDGES.map(|name| (name, 0));
    for case in cases(name) {
        if only.as_ref().is_some_and(|only| *only != case.name) || kind.as_ref().is_some_and(|kind| *kind != case.kind)
        {
            continue;
        }
        if let Some(why) = case.no_font() {
            left_out += 1;
            aloud(&format!("JUDGED operation={name} case={} NOT RUN: {why}", case.name));
            continue;
        }
        count += 1;
        for (judge, cases) in &mut heard {
            *cases += usize::from(case.heard(judge));
        }
        let ours =
            make(&case).map_err(|e| No { refuses: e.refuses(), kind: e.kind(), text: e.to_string().replace('"', "'") });
        if let (Ok(folder), Ok(ours)) = (std::env::var("JUDGED_OURS"), &ours) {
            let lines: Vec<String> = ours.points.iter().map(|[x, y, z]| format!("{x} {y} {z}\n")).collect();
            let path = format!("{folder}/{name}.{}.txt", case.name);
            std::fs::write(&path, lines.concat()).unwrap_or_else(|e| panic!("{path}: {e}"));
        }
        let lines = judge(&case, ours);
        lines.iter().for_each(|line| println!("{}", line.text()));
        if lines.iter().any(|line| !line.wrong.is_empty()) {
            failed.push(case.name);
        }
    }
    let passed = count - failed.len();
    let heard = heard.map(|(judge, cases)| format!("{judge}={cases}")).join(" ");
    println!("JUDGED operation={name} cases={count} passes={passed} differs={} {heard}", failed.len());
    if left_out > 0 {
        let all = count + left_out;
        aloud(&format!("JUDGED operation={name} NOT RUN: {left_out} of {all} cases, for want of the font"));
    }
    assert!(count + left_out > 0 || kind.is_some(), "{name}: there is no such case");
    assert!(failed.is_empty(), "{name}: {} of {count} cases differ: {}", failed.len(), failed.join(", "));
}

/// Prints a line that also shows when the test passes.
fn aloud(line: &str) {
    writeln!(std::io::stderr(), "{line}").expect("the output for errors is closed");
}

/// What is wrong with a result, as texts: none when all judges agree with it. For tests of the comparison itself.
pub fn wrong(case: &Case, ours: Ours) -> Vec<String> {
    judge(case, Ok(ours)).into_iter().flat_map(|line| line.wrong).collect()
}

/// The line of each judge, and what is wrong with it. For tests that go through the cases in their own way.
pub fn lines(case: &Case, ours: Ours) -> Vec<(String, Vec<String>)> {
    judge(case, Ok(ours)).into_iter().map(|line| (line.text(), line.wrong)).collect()
}

fn judge(case: &Case, ours: Result<Ours, No>) -> Vec<Line> {
    let one = |judge: &str, wrong: String| {
        let mut line = Line::new(case, judge);
        line.wrong.push(wrong);
        vec![line]
    };
    let ours = match ours {
        Ok(_) if case.kind == "refused" => {
            return one(case.refuser(), "it has to be refused, and we give an answer".into());
        }
        Err(no) if case.kind == "refused" && no.refuses => {
            let mut line = Line { result: "passes refused=yes", ..Line::new(case, case.refuser()) };
            line.words.push(format!("says=\"{}\"", no.text));
            return vec![line];
        }
        Err(no) => return one("all", format!("we give no answer ({}): {}", no.kind, no.text)),
        Ok(ours) => ours,
    };
    let mut lines: Vec<_> = case.judges.iter().map(|judge| sizes(case, judge, &ours)).collect();
    if case.kind == "nothing" {
        for judge in JUDGES.iter().filter(|judge| case.heard(judge)) {
            let mut line = Line { result: "passes nothing=yes", ..Line::new(case, judge) };
            if !ours.faces.is_empty() || !ours.values.is_empty() {
                line.wrong.push("nothing may be left, and we give a body".into());
            }
            lines.push(line);
        }
    }
    if !JUDGES.iter().any(|judge| case.heard(judge)) {
        lines.extend(one("all", "no judge says anything about this case".into()));
    }
    lines
}

/// One judge against our result.
fn sizes(case: &Case, judge: &Judge, ours: &Ours) -> Line {
    let mut line = Line::new(case, &judge.name);
    if let Some(why) = &judge.cannot {
        line.words.push(format!("cannot=\"{}\"", why.replace('"', "'")));
        line.result = "none";
        return line;
    }
    let mut share: f64 = 0.0;
    for (name, limit, theirs) in &judge.values {
        if name == "points" {
            continue;
        }
        let own = ours.values.iter().find(|v| v.0 == *name && v.1.len() == theirs.len());
        let Some((_, own)) = own else {
            line.wrong.push(format!("our side does not measure {name}"));
            continue;
        };
        let most = theirs.iter().fold(0.0, |most: f64, x| most.max(x.abs()));
        let apart = theirs.iter().zip(own).map(|(a, b)| (a - b).abs());
        // Not `f64::max`, which would drop a value that is no number.
        let apart = apart.fold(0.0, larger);
        let (unit, usual) = match name.as_str() {
            "volume" | "area" | "length" | "inertia" => (most.max(1e-12), PART),
            "centre" | "box" => (1.0, PLACE),
            _ => (1.0, (PART * most).max(1e-6)),
        };
        let allowed = case.wider(name).unwrap_or(usual);
        share = share.max(limit / unit / allowed);
        line.add(name, apart / unit, allowed.max(limit / unit));
    }
    counts(judge, ours, &mut line);
    if judge.name == "opencascade" {
        if !ours.without.contains(&"faces") {
            faces(case, ours, &mut line);
        }
        points(case, ours, &mut line);
    }
    if !ours.without.is_empty() {
        line.words.push(format!("without={}", ours.without.join(",")));
    }
    if share > 0.0 {
        line.words.push(format!("limit={share:.1e}"));
    }
    for (name, most, why) in &case.wider {
        line.words.push(format!("wider_{name}={most:.1e} wider_why=\"{}\"", why.replace('"', "'")));
    }
    line
}

/// The larger of two numbers, and the one that is no number when there is one.
fn larger(a: f64, b: f64) -> f64 {
    if worse(b, a) { b } else { a }
}

/// Whether a number is larger than another one. Nothing is worse than one that is no number.
fn worse(new: f64, old: f64) -> bool {
    !old.is_nan() && (new.is_nan() || new > old)
}

fn counts(judge: &Judge, ours: &Ours, line: &mut Line) {
    let mut words = Vec::new();
    for (name, theirs) in judge.counts.iter().filter(|(name, _)| !ours.without.contains(&name.as_str())) {
        let own = ours.counts.iter().find(|c| c.0 == *name).map(|c| c.1);
        words.push(format!("{name}:{theirs}"));
        if own != Some(*theirs) {
            let own = own.map_or("nothing".into(), |n| n.to_string());
            line.wrong.push(format!("{name}: we count {own}, {} counts {theirs}", judge.name));
        }
    }
    if !words.is_empty() {
        line.words.push(format!("counts={}", words.join(",")));
    }
}

/// Every face of the judge has one of ours with the same area at the same place. With the points, which lie on all of
/// its faces, this leaves no room for a face of ours that runs elsewhere.
fn faces(case: &Case, ours: &Ours, line: &mut Line) {
    if case.faces.is_empty() {
        return;
    }
    let whole: f64 = case.faces.iter().map(|f| f[0]).sum();
    let (size, place) = (PART.max(case.wider("area").unwrap_or(0.0)) * whole, 2.0 * PLACE);
    let place = place.max(case.wider("centre").unwrap_or(0.0));
    let mut free: Vec<&[f64; 4]> = ours.faces.iter().collect();
    let mut lost = Vec::new();
    for face in &case.faces {
        // A tiny face may have its centre a little farther off: what counts is what that does to the whole.
        let apart = |own: &[f64; 4]| (1..4).map(|i| (face[i] - own[i]).powi(2)).sum::<f64>().sqrt();
        let fits = |own: &[f64; 4]| {
            (face[0] - own[0]).abs() <= size && (apart(own) <= place || apart(own) * face[0] <= place * whole * 1e-3)
        };
        // Of several tiny faces that fit, the nearest one: the others have partners of their own.
        let fitting = (0..free.len()).filter(|&i| fits(free[i]));
        match fitting.min_by(|&a, &b| apart(free[a]).total_cmp(&apart(free[b]))) {
            Some(at) => _ = free.swap_remove(at),
            None => lost.push(face),
        }
    }
    line.words.push(format!("matched={}/{}", case.faces.len() - lost.len(), case.faces.len()));
    if let Some([area, x, y, z]) = lost.first() {
        let text = format!("{} faces have no partner, one of {area} mm2 with its centre at {x} {y} {z}", lost.len());
        line.wrong.push(text);
    }
}

fn points(case: &Case, ours: &Ours, line: &mut Line) {
    if case.points.is_empty() {
        return;
    }
    let Some(beside) = &ours.beside else {
        line.wrong.push("our side has no surface for the points".into());
        return;
    };
    let (mut far, mut turned): ((f64, [f64; 3]), (f64, [f64; 3])) = Default::default();
    for &[x, y, z, a, b, c] in &case.points {
        let (distance, angle) = beside([x, y, z], [a, b, c]);
        // A sheet has no outside, so either side of it will do.
        let angle = if case.kind == "sheet" { angle.min(std::f64::consts::PI - angle) } else { angle };
        if worse(distance, far.0) {
            far = (distance, [x, y, z]);
        }
        if worse(angle, turned.0) {
            turned = (angle, [x, y, z]);
        }
    }
    line.add("points", far.0, case.wider("points").unwrap_or(POINT));
    line.add("normals", turned.0.to_degrees(), case.wider("normals").unwrap_or(NORMAL));
    if !line.wrong.is_empty() {
        line.wrong.push(format!("the farthest point is {:?}, the most turned one {:?}", far.1, turned.1));
    }
}
