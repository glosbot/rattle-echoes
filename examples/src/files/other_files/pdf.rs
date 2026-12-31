// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Reading PDF: the objects of the pages, their packed streams and the operators that draw.

use super::inflate::unpack;
use super::read::{Drawn, Pen, number};
use echoes_kernel::{Error, Result, Vec2};

/// Points of a PDF in a millimetre.
const POINTS: f64 = 72.0 / 25.4;

fn find(data: &[u8], word: &str, from: usize) -> Option<usize> {
    data.get(from..)?.windows(word.len()).position(|w| w == word.as_bytes()).map(|at| at + from)
}

/// The text that follows a word, up to the next of `ends`.
fn after(data: &[u8], word: &str, from: usize, ends: char) -> Result<String> {
    let at = find(data, word, from).ok_or_else(|| Error::argument(format!("the file has no {word}")))? + word.len();
    let end = data[at..].iter().position(|&b| b == ends as u8).unwrap_or(0);
    Ok(String::from_utf8_lossy(&data[at..at + end]).trim().to_string())
}

pub(super) fn read(data: &[u8]) -> Result<Drawn> {
    if !data.starts_with(b"%PDF-") {
        return Err(Error::argument("the file is not a PDF"));
    }
    let mut drawn = Drawn::default();
    let mut from = 0;
    while let Some(page) = find(data, "/Type /Page ", from) {
        let sizes = after(data, "/MediaBox [", page, ']')?;
        let sizes: Vec<f64> = sizes.split(' ').map(number).collect::<Result<_>>()?;
        drawn.size = Vec2::new(sizes[2], sizes[3]) / POINTS;
        drawn.pages += 1;
        let content = after(data, "/Contents ", page, 'R')?;
        let object =
            find(data, &format!("\n{content} obj\n"), 0).ok_or_else(|| Error::argument("a page without ink"))?;
        let length = number(&after(data, "/Length ", object, '/')?)? as usize;
        let start = find(data, "stream\n", object).ok_or_else(|| Error::argument("a page without its stream"))? + 7;
        let packed = data.get(start..start + length).ok_or_else(|| Error::argument("a stream that ends too early"))?;
        operators(&String::from_utf8_lossy(&unpack(packed)?), &mut drawn)?;
        from = page + 1;
    }
    Ok(drawn)
}

/// The operators of a page: values stand before them. Text that is written unseen is only counted.
fn operators(text: &str, drawn: &mut Drawn) -> Result<()> {
    let (mut values, mut dashes) = (Vec::<f64>::new(), Vec::new());
    let (mut width, mut pen, mut unseen) = (0.0, Pen::default(), false);
    for word in text.split_ascii_whitespace() {
        if unseen {
            unseen = word != "ET";
            continue;
        }
        let point = |i: usize| Vec2::new(values[i], values[i + 1]);
        match word {
            "m" => pen.to(point(0)),
            "l" => pen.line(point(0)),
            "c" => pen.bezier([point(0), point(2), point(4)]),
            "h" | "J" | "j" | "cm" => {}
            "w" => width = values[0],
            "d" => {}
            "S" => pen.stroke(drawn, width, &dashes),
            "f" => pen.fill(drawn),
            "BT" => {
                unseen = true;
                drawn.words += 1;
            }
            _ if word.starts_with('[') || word.ends_with(']') => {
                if word.starts_with('[') {
                    dashes.clear();
                }
                let inner = word.trim_matches(['[', ']']);
                if !inner.is_empty() {
                    dashes.push(number(inner)?);
                }
                continue;
            }
            _ => {
                values.push(number(word)?);
                continue;
            }
        }
        values.clear();
    }
    Ok(())
}
