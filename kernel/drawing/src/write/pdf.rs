// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pages as one PDF 1.4 file, one page each.
//!
//! The page keeps its size; each is drawn in millimetres by one matrix at its start, compressed. Circles, ellipses and
//! splines are cubic Bézier curves within 0.001 mm (splines without weights up to degree 3 are exact). Words are drawn
//! with the letters of the crate; over each line lies the same text unseen, so that it can be searched and copied.
//! Characters that WinAnsi lacks, such as the drawing symbols, are in a second unseen font with a map to Unicode, so
//! nothing is lost. The same pages give the same bytes: there are no dates.

use crate::ink::{Page, Pen, Words};
use crate::write::shape::{self, Cubic, Shape, number};
use num::{Error, Result, Vec2};
use std::fmt::Write;

/// Points of a PDF in a millimetre.
const POINTS: f64 = 72.0 / 25.4;
/// The height of a capital letter of Helvetica, as a share of its size.
const CAP: f64 = 0.718;

/// The widths of the printable characters of ASCII in Helvetica, in thousandths of the size (from its font metrics).
const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556,
    556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833,
    722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556,
    556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334,
    260, 334, 584,
];

/// The characters of WinAnsi between 0x80 and 0x9F.
const HIGH: [(char, u8); 27] = [
    ('€', 0x80),
    ('‚', 0x82),
    ('ƒ', 0x83),
    ('„', 0x84),
    ('…', 0x85),
    ('†', 0x86),
    ('‡', 0x87),
    ('ˆ', 0x88),
    ('‰', 0x89),
    ('Š', 0x8a),
    ('‹', 0x8b),
    ('Œ', 0x8c),
    ('Ž', 0x8e),
    ('‘', 0x91),
    ('’', 0x92),
    ('“', 0x93),
    ('”', 0x94),
    ('•', 0x95),
    ('–', 0x96),
    ('—', 0x97),
    ('˜', 0x98),
    ('™', 0x99),
    ('š', 0x9a),
    ('›', 0x9b),
    ('œ', 0x9c),
    ('ž', 0x9e),
    ('Ÿ', 0x9f),
];

/// The code of a character in WinAnsi.
fn ansi(c: char) -> Option<u8> {
    match u32::from(c) {
        n @ (0x20..=0x7e | 0xa0..=0xff) => Some(n as u8),
        _ => HIGH.iter().find(|h| h.0 == c).map(|h| h.1),
    }
}

/// The file of the pages. An argument when there is no page, or for what [`svg::write`](crate::svg::write) refuses too.
pub fn write(pages: &[Page]) -> Result<Vec<u8>> {
    if pages.is_empty() {
        return Err(Error::argument("a PDF file needs at least one page"));
    }
    // The characters outside of WinAnsi, in the order in which they come: each gets the code 33 + its place
    let mut others: Vec<char> = Vec::new();
    for c in pages.iter().flat_map(|page| page.ink.words.iter()).flat_map(|words| words.text.chars()) {
        if ansi(c).is_none() && !others.contains(&c) {
            others.push(c);
        }
    }
    let contents = pages.iter().map(|page| content(page, &others)).collect::<Result<Vec<_>>>()?;
    if others.len() > 94 {
        return Err(Error::limit("more than 94 different characters outside of WinAnsi in one PDF file"));
    }

    // Objects 1 to 3: catalogue, list of pages, first font; then the second font with its map when it is needed, and
    // for each page itself and its content; at the end the title
    let fonts = if others.is_empty() { 1 } else { 3 };
    let first_page = 3 + fonts;
    let info = first_page + 2 * pages.len();
    let mut file = File { out: b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec(), places: Vec::new() };
    file.object("<< /Type /Catalog /Pages 2 0 R >>");
    let kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", first_page + 2 * i)).collect();
    file.object(&format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()));
    file.object("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    let mut resources = String::from("/F1 3 0 R");
    if !others.is_empty() {
        file.object("<< /Type /Font /Subtype /Type1 /BaseFont /Courier /ToUnicode 5 0 R >>");
        file.stream(map(&others).as_bytes());
        resources.push_str(" /F2 4 0 R");
    }
    for (i, (page, content)) in pages.iter().zip(&contents).enumerate() {
        file.object(&format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << {resources} >> >> \
             /Contents {} 0 R >>",
            number(page.size.x * POINTS),
            number(page.size.y * POINTS),
            first_page + 2 * i + 1
        ));
        file.stream(content.as_bytes());
    }
    let title: String = pages[0].title.encode_utf16().map(|unit| format!("{unit:04X}")).collect();
    file.object(&format!("<< /Title <FEFF{title}> >>"));
    Ok(file.end(info))
}

/// The file while it grows.
struct File {
    out: Vec<u8>,
    /// Where each object begins.
    places: Vec<usize>,
}

impl File {
    fn begin(&mut self) {
        self.places.push(self.out.len());
        self.out.extend(format!("{} 0 obj\n", self.places.len()).bytes());
    }

    fn object(&mut self, body: &str) {
        self.begin();
        self.out.extend(body.bytes());
        self.out.extend(b"\nendobj\n");
    }

    /// A stream, packed.
    fn stream(&mut self, data: &[u8]) {
        let packed = io::png::zlib(data);
        self.begin();
        self.out.extend(format!("<< /Length {} /Filter /FlateDecode >>\nstream\n", packed.len()).bytes());
        self.out.extend(packed);
        self.out.extend(b"\nendstream\nendobj\n");
    }

    /// The table of places and the end. Each line of the table has 20 bytes.
    fn end(mut self, info: usize) -> Vec<u8> {
        let table = self.out.len();
        let count = self.places.len() + 1;
        let mut tail = format!("xref\n0 {count}\n0000000000 65535 f \n");
        for place in &self.places {
            let _ = writeln!(tail, "{place:010} 00000 n ");
        }
        let _ = write!(tail, "trailer\n<< /Size {count} /Root 1 0 R /Info {info} 0 R >>\nstartxref\n{table}\n%%EOF\n");
        self.out.extend(tail.bytes());
        self.out
    }
}

/// The map from the codes of the second font to Unicode.
fn map(others: &[char]) -> String {
    let mut out = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
         1 begincodespacerange\n<00> <FF>\nendcodespacerange\n",
    );
    // One list holds 100 entries at most; there are fewer
    let _ = writeln!(out, "{} beginbfchar", others.len());
    for (i, c) in others.iter().enumerate() {
        let units: String = c.encode_utf16(&mut [0; 2]).iter().map(|unit| format!("{unit:04X}")).collect();
        let _ = writeln!(out, "<{:02X}> <{units}>", 33 + i);
    }
    out.push_str("endbfchar\nendcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    out
}

fn point(p: Vec2) -> String {
    format!("{} {}", number(p.x), number(p.y))
}

fn curves(out: &mut String, cubics: &[Cubic]) {
    for c in cubics {
        let _ = writeln!(out, "{} {} {} c", point(c[1]), point(c[2]), point(c[3]));
    }
}

/// The operators of a path through curves that follow each other; a gap between two of them is another move.
fn path(out: &mut String, shapes: &[Shape]) -> Result<()> {
    let mut at: Option<Vec2> = None;
    for shape in shapes {
        let (start, end) = shape.ends();
        if at.is_none_or(|p| (p - start).length() > 1e-6) {
            let _ = writeln!(out, "{} m", point(start));
        }
        match shape {
            Shape::Line(_, to) => {
                let _ = writeln!(out, "{} l", point(*to));
            }
            Shape::Arc(arc) => curves(out, &shape::arc_cubics(arc)),
            Shape::Spline(spline) => curves(out, &shape::spline_cubics(spline)?),
        }
        at = Some(end);
    }
    Ok(())
}

/// The dashes of a pen; the round caps are taken into account as in SVG.
fn dashes(pen: Pen, width: f64) -> String {
    let lengths: Vec<String> = pen
        .dashes()
        .chunks(2)
        .flat_map(|pair| {
            let dash = (pair[0] - 1.0).max(0.01);
            [dash, pair[0] + pair[1] - dash]
        })
        .map(|length| number(length * width))
        .collect();
    format!("[{}] 0 d", lengths.join(" "))
}

/// The drawing of one page.
fn content(page: &Page, others: &[char]) -> Result<String> {
    let checked = shape::check(page)?;
    let scale = number(POINTS);
    // Millimetres from here on; round ends and corners
    let mut out = format!("{scale} 0 0 {scale} 0 0 cm\n1 J 1 j\n");
    for (pen, shapes) in &checked.pens {
        let width = pen.width(page.group);
        let _ = writeln!(out, "{} w {}", number(width), dashes(*pen, width));
        for shape in shapes {
            path(&mut out, std::slice::from_ref(shape))?;
        }
        out.push_str("S\n");
    }
    for borders in &checked.fills {
        for border in borders {
            path(&mut out, border)?;
            out.push_str("h\n");
        }
        out.push_str("f\n");
    }
    out.push_str("[] 0 d\n");
    for (words, letters) in &checked.words {
        let _ = writeln!(out, "{} w", number(words.height * crate::font::THICKNESS));
        for shape in letters {
            path(&mut out, std::slice::from_ref(shape))?;
        }
        if !letters.is_empty() {
            out.push_str("S\n");
        }
        unseen(&mut out, words, others)?;
    }
    Ok(out)
}

/// The same words as text that is not seen (rendering mode 3), as wide as the letters that are drawn.
fn unseen(out: &mut String, words: &Words, others: &[char]) -> Result<()> {
    // Runs of one font, as hexadecimal codes, and the width of all of them in thousandths of the size
    let mut runs: Vec<(u8, String)> = Vec::new();
    let mut natural = 0.0;
    for c in words.text.chars() {
        let (font, code, wide) = match ansi(c) {
            Some(code) => {
                let wide = HELVETICA.get(usize::from(code).wrapping_sub(32)).copied();
                (1, code, f64::from(wide.unwrap_or(556)))
            }
            None => {
                let place = others.iter().position(|&o| o == c).unwrap_or(0);
                (2, 33 + (place % 94) as u8, 600.0)
            }
        };
        natural += wide;
        if runs.last().is_none_or(|run| run.0 != font) {
            runs.push((font, String::new()));
        }
        if let Some(run) = runs.last_mut() {
            let _ = write!(run.1, "{code:02X}");
        }
    }
    if runs.is_empty() {
        return Ok(());
    }
    let size = words.height / CAP;
    let wide = crate::font::width(&words.text, words.height)?;
    let stretch = 100.0 * wide / (natural * size / 1000.0);
    let (sin, cos) = words.angle.sin_cos();
    let shift = match words.anchor {
        crate::ink::Anchor::Left => 0.0,
        crate::ink::Anchor::Middle => -wide / 2.0,
        crate::ink::Anchor::Right => -wide,
    };
    let start = words.at + Vec2::new(cos, sin) * shift;
    let _ = writeln!(
        out,
        "BT 3 Tr {} {} {} {} {} Tm {} Tz",
        number(cos),
        number(sin),
        number(-sin),
        number(cos),
        point(start),
        number(stretch)
    );
    for (font, codes) in runs {
        let _ = writeln!(out, "/F{font} {} Tf <{codes}> Tj", number(size));
    }
    out.push_str("ET\n");
    Ok(())
}
