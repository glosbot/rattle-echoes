// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The words of a USD file: names, texts and numbers.

use crate::json::number_text;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// The lines of a file, with what is open at the moment.
#[derive(Default)]
pub(super) struct Text {
    pub text: String,
    depth: usize,
}

impl Text {
    pub fn line(&mut self, line: &str) {
        self.indent();
        self.text.push_str(line);
        self.text.push('\n');
    }

    /// The beginning of a line that somebody else goes on with.
    pub fn indent(&mut self) {
        for _ in 0..self.depth {
            self.text.push_str("    ");
        }
    }

    /// Begins an object: its kind, its name in the file, its real name, and the lines about it.
    pub fn open(&mut self, kind: &str, name: &str, real: &str, about: &[String]) {
        let mut about = about.to_vec();
        if name != real && !real.is_empty() {
            about.push(format!("displayName = {}", quoted(real)));
        }
        if about.is_empty() {
            self.line(&format!("{kind} \"{name}\""));
        } else {
            self.line(&format!("{kind} \"{name}\" ("));
            about.iter().for_each(|line| self.line(&format!("    {line}")));
            self.line(")");
        }
        self.line("{");
        self.depth += 1;
    }

    pub fn close(&mut self) {
        self.depth -= 1;
        self.line("}");
    }
}

/// The names that neighbours have already.
#[derive(Default)]
pub(super) struct Names {
    taken: BTreeSet<String>,
    /// How often a name was asked for, so that many equal ones do not each search from the beginning.
    counts: BTreeMap<String, usize>,
}

impl Names {
    /// A name of its own: `lid`, then `lid_2`, `lid_3`. `otherwise` stands for a name without any letter.
    pub fn take(&mut self, real: &str, otherwise: &str) -> String {
        let name = identifier(real, otherwise);
        let count = self.counts.entry(name.clone()).or_default();
        loop {
            *count += 1;
            let own = if *count == 1 { name.clone() } else { format!("{name}_{count}") };
            if self.taken.insert(own.clone()) {
                return own;
            }
        }
    }
}

/// A name of letters, digits and `_` that does not begin with a digit. Newer versions of USD take other letters too, older
/// ones refuse the whole file for them.
pub(super) fn identifier(real: &str, otherwise: &str) -> String {
    let mut out = String::new();
    for c in real.chars() {
        match c {
            'ä' => out += "ae",
            'ö' => out += "oe",
            'ü' => out += "ue",
            'Ä' => out += "Ae",
            'Ö' => out += "Oe",
            'Ü' => out += "Ue",
            'ß' => out += "ss",
            c if c.is_ascii_alphanumeric() => out.push(c),
            _ => out.push('_'),
        }
    }
    if !out.contains(|c: char| c.is_ascii_alphanumeric()) {
        return otherwise.to_string();
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) { format!("_{out}") } else { out }
}

/// A text in quotes. Signs that nobody can see are written as U+FFFD, but for tabs and ends of lines.
pub(super) fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            '\n' => out += "\\n",
            '\r' => out += "\\r",
            '\t' => out += "\\t",
            c if c.is_control() => out.push('\u{fffd}'),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The fewest digits that give the same 64 bits back.
pub(super) fn real(number: f64) -> String {
    number_text(number)
}

/// The fewest digits that give the same 32 bits back.
pub(super) fn add_short(out: &mut String, number: f32) {
    let size = number.abs();
    // Writing to a text cannot fail
    let _ = if number == 0.0 {
        write!(out, "0")
    } else if (1e-5..1e9).contains(&size) {
        write!(out, "{number}")
    } else {
        write!(out, "{number:e}")
    };
}

/// Three numbers as USD wants them.
pub(super) fn add_three(out: &mut String, p: [f32; 3]) {
    for (mark, number) in ["(", ", ", ", "].into_iter().zip(p) {
        out.push_str(mark);
        add_short(out, number);
    }
    out.push(')');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_valid_and_differ() {
        let mut names = Names::default();
        let real = ["lid", "lid", "lid_2", "Größe \"3\"", "3 mm", "", "日本", "a/b", "lid", "Öse"];
        let own: Vec<String> = real.iter().map(|name| names.take(name, "Body")).collect();
        let expected = ["lid", "lid_2", "lid_2_2", "Groesse__3_", "_3_mm", "Body", "Body_2", "a_b", "lid_3", "Oese"];
        assert_eq!(own, expected);
    }

    #[test]
    fn texts_and_numbers() {
        assert_eq!(quoted("a \"b\" \\ c\nd\u{1}"), "\"a \\\"b\\\" \\\\ c\\nd\u{fffd}\"");
        let short = |number: f32| {
            let mut out = String::new();
            add_short(&mut out, number);
            out
        };
        assert_eq!([0.1, -0.0, 1e-7, 2.5e12, -1.0].map(short), ["0.1", "0", "1e-7", "2.5e12", "-1"]);
    }
}
