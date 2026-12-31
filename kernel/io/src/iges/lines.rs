// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Entries as lines of 80 letters.

use super::{Header, Unit};
use crate::json::number_text;
use num::Vec3;
use std::fmt::Write as _;

/// What an entry is for others.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Role {
    /// It stands for itself.
    #[default]
    Alone,
    /// It is a piece of another one.
    Part,
    /// The definition of a part that stands elsewhere.
    Definition,
    /// It is a piece of another one, a curve in the u and v of its surface.
    Flat,
}

/// An entry that is not yet lines.
#[derive(Default)]
pub struct Entry {
    pub kind: i64,
    pub form: i64,
    /// Each parameter behind the type, ready to be written.
    pub words: Vec<String>,
    pub role: Role,
    /// The entry of its place, or 0.
    pub matrix: i64,
    /// 0, or the negative number of the entry that has it.
    pub color: i64,
    /// The entry that has its name, or 0.
    pub name: i64,
}

/// A number as the format wants it: with a point, also where nothing stands behind it.
pub fn real(number: f64) -> String {
    let text = number_text(number + 0.0);
    match text.split_once('e') {
        Some((front, power)) => {
            let point = if front.contains('.') { "" } else { "." };
            format!("{front}{point}E{power}")
        }
        None if text.contains('.') => text,
        None => text + ".",
    }
}

pub fn three(v: Vec3) -> [String; 3] {
    [v.x, v.y, v.z].map(real)
}

/// A text with its length before it. Letters that would end a line become blanks.
pub fn text(text: &str) -> String {
    let clean: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    if clean.is_empty() { String::new() } else { format!("{}H{clean}", clean.len()) }
}

/// Words with commas between them and a semicolon behind the last one, in lines of so many letters. Only a text goes over
/// the end of a line.
fn rows(words: &[String], width: usize) -> Vec<Vec<u8>> {
    let mut rows: Vec<Vec<u8>> = Vec::new();
    let mut row: Vec<u8> = Vec::new();
    for (i, word) in words.iter().enumerate() {
        let mark = if i + 1 == words.len() { b';' } else { b',' };
        let is_text = word.trim_start_matches(|c: char| c.is_ascii_digit()).starts_with('H');
        if !is_text && row.len() + word.len() + 1 > width {
            rows.push(std::mem::take(&mut row));
        }
        // The number before a text stays on one line with the H
        let front = if is_text { word.find('H').unwrap_or(0) + 1 } else { 0 };
        if row.len() + front > width {
            rows.push(std::mem::take(&mut row));
        }
        for byte in word.bytes().chain([mark]) {
            if row.len() == width {
                rows.push(std::mem::take(&mut row));
            }
            row.push(byte);
        }
    }
    rows.push(row);
    rows
}

/// The whole file. `size` is the largest coordinate and `accuracy` the least distance that counts, both in the unit.
pub fn file(header: &Header, unit: Unit, product: &str, size: f64, accuracy: f64, entries: &[Entry]) -> Vec<u8> {
    let (flag, unit) = unit.words();
    let or = |given: &str, usual: &str| text(if given.is_empty() { usual } else { given });
    let whole = |number: i64| number.to_string();
    let global = [
        "1H,".into(),
        "1H;".into(),
        text(product),
        text(&header.name),
        text(&header.system),
        or(&header.program, "CAD kernel"),
        // How exact the numbers of the receiver may be: 32 bits, and numbers up to 1e308 with 15 digits
        whole(32),
        whole(308),
        whole(15),
        whole(308),
        whole(15),
        text(product),
        real(1.0),
        whole(flag),
        text(unit),
        whole(1),
        real(0.0),
        text(&header.time),
        real(accuracy),
        real(size),
        text(&header.author),
        text(&header.organization),
        // Version 5.3 of the format, no rules for drawings
        whole(11),
        whole(0),
        text(&header.time),
    ];
    let mut out = Vec::new();
    let mut line = |content: &[u8], letter: char, number: usize| {
        out.extend_from_slice(content);
        out.resize(out.len() + 72 - content.len(), b' ');
        out.extend_from_slice(format!("{letter}{number:7}\n").as_bytes());
    };
    line(b"", 'S', 1);
    let global = rows(&global, 72);
    for (i, row) in global.iter().enumerate() {
        line(row, 'G', i + 1);
    }
    let mut parameters: Vec<(Vec<u8>, usize)> = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let number = 2 * i + 1;
        let mut words = vec![entry.kind.to_string()];
        words.extend(entry.words.iter().cloned());
        if entry.name != 0 {
            // Nothing refers back to it, and one property belongs to it
            words.extend(["0".into(), "1".into(), entry.name.to_string()]);
        }
        let first = parameters.len() + 1;
        parameters.extend(rows(&words, 64).into_iter().map(|row| (row, number)));
        let status = match entry.role {
            Role::Alone => "00000000",
            Role::Part => "00010000",
            Role::Definition => "00000200",
            Role::Flat => "00010500",
        };
        let Entry { kind, form, matrix, color, .. } = entry;
        let mut text = String::new();
        let _ = write!(text, "{kind:8}{first:8}{:8}{:8}{:8}{:8}{matrix:8}{:8}{status}", 0, 0, 0, 0, 0);
        line(text.as_bytes(), 'D', number);
        text.clear();
        let _ = write!(
            text,
            "{kind:8}{:8}{color:8}{:8}{form:8}{:8}{:8}{:8}{:8}",
            0,
            parameters.len() + 1 - first,
            "",
            "",
            "",
            0
        );
        line(text.as_bytes(), 'D', number + 1);
    }
    for (i, (row, number)) in parameters.iter().enumerate() {
        let mut content = row.clone();
        content.resize(64, b' ');
        content.extend_from_slice(format!("{number:8}").as_bytes());
        line(&content, 'P', i + 1);
    }
    let count = format!("S{:7}G{:7}D{:7}P{:7}", 1, global.len(), 2 * entries.len(), parameters.len());
    line(count.as_bytes(), 'T', 1);
    out
}
