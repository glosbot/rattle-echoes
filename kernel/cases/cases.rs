// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reads the kernel's test cases (README.md in this folder). Only the standard library is needed. Copy it or include it:
//! `#[path = "../../cases/cases.rs"] mod cases;`

/// One file.
pub struct Case {
    /// The name of the file without its ending.
    pub name: String,
    /// What usually goes wrong with it.
    pub why: String,
    /// Something in it is thinner than 0.00001 mm and a kernel may leave it out: compare the volume only.
    pub thin: bool,
    /// What goes in.
    pub inputs: Vec<Input>,
    /// What has to come out, one for each operation.
    pub results: Vec<Answer>,
}

/// A solid (closed), a sheet (open, to split with) or a plane (one point and its normal, not of length 1).
pub struct Input {
    /// `solid`, `sheet` or `plane`.
    pub kind: String,
    /// The answers name it by this.
    pub name: String,
    /// The corners in millimetres; of a plane the one point on it.
    pub points: Vec<[f64; 3]>,
    /// Counted from 0, counter-clockwise seen from outside or from the front. None for a plane.
    pub triangles: Vec<[u32; 3]>,
    /// Of a plane, to its front. Zero for the others.
    pub normal: [f64; 3],
}

/// The exact result of one operation, rounded once.
pub struct Answer {
    /// `cut`, `join`, `common`, `front` or `behind`.
    pub op: String,
    /// The inputs in their order: the first one is cut or split.
    pub names: Vec<String>,
    /// In cubic millimetres; 0 when nothing is left.
    pub volume: f64,
    /// Of all faces, in square millimetres.
    pub area: f64,
    /// The centre of mass; like the box it is 0, 0, 0 when nothing is left.
    pub centre: [f64; 3],
    /// The smallest coordinates.
    pub low: [f64; 3],
    /// The largest coordinates.
    pub high: [f64; 3],
    /// Pieces of material that hang together by more than an edge.
    pub bodies: usize,
    /// Closed empty spaces.
    pub cavities: usize,
    /// Flat faces, after neighbours in one plane are merged.
    pub faces: usize,
    /// Volume and centre of each body, small ones first; empty if there is only one body or none.
    pub each: Vec<(f64, [f64; 3])>,
}

fn numbers(words: &[&str]) -> Vec<f64> {
    words.iter().map(|w| w.parse::<f64>().expect("a number")).collect()
}

fn three(n: &[f64]) -> [f64; 3] {
    [n[0], n[1], n[2]]
}

/// One case from the text of its file. Panics when the text is not one.
pub fn read(text: &str) -> Case {
    let mut case =
        Case { name: String::new(), why: String::new(), thin: false, inputs: Vec::new(), results: Vec::new() };
    let mut ended = false;
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let rest = &words[1..];
        match words[0] {
            "case" => case.name = rest[0].to_string(),
            "why" => case.why = rest.join(" "),
            "thin" => case.thin = true,
            "solid" | "sheet" => case.inputs.push(Input {
                kind: words[0].to_string(),
                name: rest[0].to_string(),
                points: Vec::new(),
                triangles: Vec::new(),
                normal: [0.0, 0.0, 0.0],
            }),
            "plane" => {
                let n = numbers(&rest[1..]);
                case.inputs.push(Input {
                    kind: "plane".to_string(),
                    name: rest[0].to_string(),
                    points: vec![three(&n)],
                    triangles: Vec::new(),
                    normal: three(&n[3..]),
                });
            }
            "v" => case.inputs.last_mut().expect("a solid").points.push(three(&numbers(rest))),
            "t" => {
                let n: Vec<u32> = rest.iter().map(|w| w.parse::<u32>().expect("a corner")).collect();
                case.inputs.last_mut().expect("a solid").triangles.push([n[0], n[1], n[2]]);
            }
            "result" => case.results.push(Answer {
                op: rest[0].to_string(),
                names: rest[1..].iter().map(|w| w.to_string()).collect(),
                volume: 0.0,
                area: 0.0,
                centre: [0.0, 0.0, 0.0],
                low: [0.0, 0.0, 0.0],
                high: [0.0, 0.0, 0.0],
                bodies: 0,
                cavities: 0,
                faces: 0,
                each: Vec::new(),
            }),
            "end" => ended = true,
            word => {
                let n = numbers(rest);
                let r = case.results.last_mut().expect("a result");
                match word {
                    "volume" => r.volume = n[0],
                    "area" => r.area = n[0],
                    "centre" => r.centre = three(&n),
                    "box" => {
                        r.low = three(&n);
                        r.high = three(&n[3..]);
                    }
                    "bodies" => r.bodies = n[0] as usize,
                    "cavities" => r.cavities = n[0] as usize,
                    "faces" => r.faces = n[0] as usize,
                    "body" => r.each.push((n[0], three(&n[1..]))),
                    _ => panic!("an unknown word: {word}"),
                }
            }
        }
    }
    assert!(ended, "the file is cut off");
    case
}

/// Every file of the folder, in the order of their names.
pub fn read_all(folder: &str) -> Vec<Case> {
    let mut files: Vec<_> = std::fs::read_dir(folder).expect(folder).map(|f| f.expect("a file").path()).collect();
    files.retain(|file| file.extension().is_some_and(|end| end == "txt"));
    files.sort();
    files.iter().map(|f| read(&std::fs::read_to_string(f).expect("a case"))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(s: &Input) -> f64 {
        let sum: f64 = s
            .triangles
            .iter()
            .map(|t| {
                let p = |i: usize| {
                    let (q, o) = (s.points[t[i] as usize], s.points[0]);
                    [q[0] - o[0], q[1] - o[1], q[2] - o[2]]
                };
                let (a, b, c) = (p(0), p(1), p(2));
                a[0] * (b[1] * c[2] - b[2] * c[1])
                    + a[1] * (b[2] * c[0] - b[0] * c[2])
                    + a[2] * (b[0] * c[1] - b[1] * c[0])
            })
            .sum();
        sum / 6.0
    }

    /// What a cut takes away, the common part must have: that ties the meshes to the answers.
    #[test]
    fn the_files_can_be_read_and_fit_together() {
        let cases = read_all(&std::env::var("CASES").expect("CASES"));
        let (mut results, mut tied) = (0, 0);
        for c in &cases {
            results += c.results.len();
            let find = |op: &str, first: &str| {
                c.results.iter().find(|r| r.op == op && r.names[0] == first && r.names.len() == 2)
            };
            for (one, other) in [("cut", "common"), ("front", "behind")] {
                if let (Some(x), Some(y)) = (find(one, "a"), find(other, "a")) {
                    let whole = volume(&c.inputs[0]);
                    assert!(
                        (x.volume + y.volume - whole).abs() <= 1e-9 * whole,
                        "{}: {} + {} is not {}",
                        c.name,
                        x.volume,
                        y.volume,
                        whole
                    );
                    tied += 1;
                }
            }
            for r in c.results.iter().filter(|r| r.bodies > 1) {
                let sum: f64 = r.each.iter().map(|b| b.0).sum();
                assert!(r.each.len() == r.bodies && (sum - r.volume).abs() <= 1e-9 * r.volume, "{}", c.name);
            }
        }
        println!("{} cases, {} results, {} tied to their meshes", cases.len(), results, tied);
        assert!(cases.len() > 100 && tied > 80);
    }
}
