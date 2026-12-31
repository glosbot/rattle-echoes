// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The quick view against OpenCascade's `HLRBRep_PolyAlgo`, see `cases/judges/ops/drawings_quick.py`. Both sides are
//! cleaned in the same way before they are measured: lines on one straight line are put together, and from the hidden
//! ones is taken what lies under a seen one.
//!
//! `judged.rs` asks for CARGO_MANIFEST_DIR, which Rattle gives only to a crate whose own folder names it.

#[path = "../../cases/judged.rs"]
mod judged;
#[allow(dead_code)]
#[path = "../../feature/tests/judged_sections/parts.rs"]
mod parts;

use body::Shapes;
use drawing::{Kind, QUICK_TOLERANCE, QuickBody, View, quick_lines};
use judged::{Case, Ours};
use num::{Result, Vec2};

type Piece = (Vec2, Vec2);

/// A straight line: its direction, its distance from the origin and intervals on it.
struct Straight {
    way: Vec2,
    off: f64,
    intervals: Vec<(f64, f64)>,
}

impl Straight {
    fn is_the_line_of(&self, way: Vec2, ends: &[Vec2]) -> bool {
        self.way.cross(way).abs() < 1e-5 && ends.iter().all(|&p| (self.way.cross(p) - self.off).abs() < 1e-5)
    }
}

fn straight(pieces: &[Piece]) -> Vec<Straight> {
    let mut lines: Vec<Straight> = Vec::new();
    for &(p, q) in pieces {
        let size = (q - p).length();
        if size < 1e-4 {
            continue;
        }
        let mut way = (q - p) / size;
        if way.x < -1e-6 || way.x.abs() <= 1e-6 && way.y < 0.0 {
            way = -way;
        }
        let at = lines.iter().position(|line| line.is_the_line_of(way, &[p, q])).unwrap_or_else(|| {
            lines.push(Straight { way, off: way.cross(p), intervals: Vec::new() });
            lines.len() - 1
        });
        let line = &mut lines[at];
        let (a, b) = (line.way.dot(p), line.way.dot(q));
        line.intervals.push((a.min(b), a.max(b)));
    }
    lines
}

fn union(mut intervals: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    intervals.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (a, b) in intervals {
        match out.last_mut() {
            Some(last) if a <= last.1 + 1e-5 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

fn without(intervals: Vec<(f64, f64)>, cover: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for (mut a, b) in intervals {
        for &(c, d) in cover {
            if d <= a || c >= b {
                continue;
            }
            if c > a {
                out.push((a, c));
            }
            a = a.max(d);
        }
        if b > a {
            out.push((a, b));
        }
    }
    out
}

/// Length and box of intervals on straight lines.
fn measured(lines: &[Straight]) -> (f64, Vec<f64>) {
    let mut length = 0.0;
    let mut found = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for line in lines {
        for &(a, b) in line.intervals.iter().filter(|(a, b)| b - a >= 1e-4) {
            length += b - a;
            for t in [a, b] {
                let p = Vec2::new(line.way.x * t - line.way.y * line.off, line.way.y * t + line.way.x * line.off);
                found = [found[0].min(p.x), found[1].min(p.y), found[2].max(p.x), found[3].max(p.y)];
            }
        }
    }
    (length, if length > 0.0 { found.to_vec() } else { vec![0.0; 4] })
}

fn tidy(visible: &[Piece], hidden: &[Piece]) -> Ours {
    let mut seen = straight(visible);
    for line in &mut seen {
        line.intervals = union(std::mem::take(&mut line.intervals));
    }
    let mut behind = straight(hidden);
    for line in &mut behind {
        let same = seen.iter().filter(|s| s.way.cross(line.way).abs() < 1e-5 && (s.off - line.off).abs() < 1e-5);
        let cover = union(same.flat_map(|s| s.intervals.iter().copied()).collect());
        line.intervals = without(union(std::mem::take(&mut line.intervals)), &cover);
    }
    let ((a, box_a), (b, box_b)) = (measured(&seen), measured(&behind));
    let values = [("visible", vec![a]), ("hidden", vec![b]), ("visible_box", box_a), ("hidden_box", box_b)];
    Ours { values: values.into_iter().map(|(name, x)| (name.to_string(), x)).collect(), ..Ours::default() }
}

fn make(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let body = parts::made(&mut shapes, &case.rows("body"))?;
    let view = case.rows("view");
    let way = View::along(parts::vector(&view[0]), parts::vector(&view[1]))?;
    let lines = quick_lines(&[QuickBody::from_body(&shapes, &body, None)?], &way, QUICK_TOLERANCE)?;
    let pieces = |visible: bool| -> Vec<Piece> {
        let these = lines.iter().filter(|line| line.kind == Kind::Sharp && line.visible == visible);
        these.flat_map(|line| line.flat.windows(2).map(|two| (two[0], two[1]))).collect()
    };
    Ok(tidy(&pieces(true), &pieces(false)))
}

#[test]
fn drawings_quick() {
    judged::compare("drawings_quick", make);
}
