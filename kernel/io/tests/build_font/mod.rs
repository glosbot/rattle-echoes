// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Writes small invented fonts as bytes, for tests: the tables of the OpenType format with numbers chosen here.
#![allow(dead_code)] // no test uses all of it

/// Bytes of a table, written number by number.
#[derive(Default, Clone)]
pub struct Out(pub Vec<u8>);

impl Out {
    pub fn new() -> Out {
        Out::default()
    }
    pub fn u8(mut self, v: u32) -> Out {
        self.0.push(v as u8);
        self
    }
    pub fn u16(mut self, v: i64) -> Out {
        self.0.extend_from_slice(&(v as u16).to_be_bytes());
        self
    }
    pub fn u32(mut self, v: i64) -> Out {
        self.0.extend_from_slice(&(v as u32).to_be_bytes());
        self
    }
    pub fn words(mut self, values: &[i64]) -> Out {
        for &v in values {
            self = self.u16(v);
        }
        self
    }
    pub fn bytes(mut self, bytes: &[u8]) -> Out {
        self.0.extend_from_slice(bytes);
        self
    }
    /// A number with 16 bits after the point.
    pub fn fixed(self, v: f64) -> Out {
        self.u32((v * 65536.0).round() as i64)
    }
    /// A number with 14 bits after the point.
    pub fn f14(self, v: f64) -> Out {
        self.u16((v * 16384.0).round() as i64)
    }
}

/// A font file of these tables. `kind` is 0x00010000 for TrueType outlines and 'OTTO' for PostScript ones.
pub fn sfnt(kind: &[u8; 4], tables: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut head = Out::new().bytes(kind).words(&[tables.len() as i64, 0, 0, 0]);
    let mut at = 12 + 16 * tables.len();
    for (tag, data) in tables {
        head = head.bytes(tag.as_bytes()).u32(0).u32(at as i64).u32(data.len() as i64);
        at += data.len().div_ceil(4) * 4;
    }
    for (_, data) in tables {
        head = head.bytes(data);
        head.0.resize(head.0.len().div_ceil(4) * 4, 0);
    }
    head.0
}

pub const TRUE_TYPE: [u8; 4] = [0, 1, 0, 0];

pub fn head(units_per_em: i64) -> Vec<u8> {
    let mut out = Out::new().words(&[1, 0, 0, 0, 0, 0, 0, 0, 0, units_per_em]);
    out.0.resize(50, 0);
    out.u16(1).u16(0).0
}

/// Table 'maxp' with room for programs.
pub fn maxp(glyphs: i64) -> Vec<u8> {
    Out::new().u32(0x0001_0000).words(&[glyphs, 100, 10, 100, 10, 2, 0, 16, 16, 0, 64, 200, 2, 2]).0
}

/// Ascent, descent and gap of the lines, and the number of widths.
pub fn hhea(ascent: i64, descent: i64, gap: i64, widths: i64) -> Vec<u8> {
    let mut out = Out::new().u32(0x0001_0000).words(&[ascent, descent, gap]);
    out.0.resize(34, 0);
    out.u16(widths).0
}

pub fn hmtx(metrics: &[(i64, i64)]) -> Vec<u8> {
    metrics.iter().fold(Out::new(), |out, &(width, bearing)| out.words(&[width, bearing])).0
}

/// Table 'OS/2' of version 4.
pub fn os2(average: i64, strikeout: (i64, i64), heights: (i64, i64), selection: i64) -> Vec<u8> {
    let mut out = Out::new().words(&[4, average]);
    out.0.resize(26, 0);
    out = out.words(&[strikeout.0, strikeout.1]);
    out.0.resize(62, 0);
    out = out.u16(selection);
    out.0.resize(86, 0);
    out = out.words(&[heights.0, heights.1]);
    out.0.resize(96, 0);
    out.0
}

pub fn post(angle: f64, position: i64, thickness: i64) -> Vec<u8> {
    let mut out = Out::new().u32(0x0003_0000).fixed(angle).words(&[position, thickness]);
    out.0.resize(32, 0);
    out.0
}

/// A table 'cmap' of one part.
pub fn cmap(platform: i64, encoding: i64, part: &[u8]) -> Vec<u8> {
    Out::new().words(&[0, 1, platform, encoding]).u32(12).bytes(part).0
}

/// A part of format 6 from the first character on.
pub fn list(first: i64, glyphs: &[i64]) -> Vec<u8> {
    Out::new().words(&[6, 10 + 2 * glyphs.len() as i64, 0, first, glyphs.len() as i64]).words(glyphs).0
}

/// Points of a simple letter with words for each coordinate: contours of (x, y, on the curve).
pub fn simple(contours: &[&[(i64, i64, bool)]], program: &[u8]) -> Vec<u8> {
    let all: Vec<(i64, i64, bool)> = contours.iter().flat_map(|c| c.iter().copied()).collect();
    let low_x = all.iter().map(|p| p.0).min().unwrap_or(0);
    let low_y = all.iter().map(|p| p.1).min().unwrap_or(0);
    let high_x = all.iter().map(|p| p.0).max().unwrap_or(0);
    let high_y = all.iter().map(|p| p.1).max().unwrap_or(0);
    let mut out = Out::new().words(&[contours.len() as i64, low_x, low_y, high_x, high_y]);
    let mut count = 0;
    for contour in contours {
        count += contour.len() as i64;
        out = out.u16(count - 1);
    }
    out = out.u16(program.len() as i64).bytes(program);
    for p in &all {
        out = out.u8(u32::from(p.2));
    }
    let (mut x, mut y) = (0, 0);
    for p in &all {
        out = out.u16(p.0 - x);
        x = p.0;
    }
    for p in &all {
        out = out.u16(p.1 - y);
        y = p.1;
    }
    out.0
}

/// Tables 'glyf' and 'loca' (with 4 bytes each) of these letters.
pub fn glyf(letters: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>) {
    let (mut data, mut places) = (Vec::new(), Out::new().u32(0));
    for letter in letters {
        data.extend_from_slice(letter);
        data.resize(data.len().div_ceil(4) * 4, 0);
        places = places.u32(data.len() as i64);
    }
    (data, places.0)
}

/// Ask a font for everything that it has. What it answers may be an error, but it must answer.
pub fn use_all(data: Vec<u8>) {
    use io::font::Face;
    use sketch::letters::Font;
    let Ok(face) = Face::read(data, 0) else { return };
    let mut faces = vec![face.clone()];
    for axis in face.axes() {
        for value in [axis.least, axis.most, (axis.usual + axis.most) / 2.0] {
            faces.extend(face.varied(&[(axis.tag.as_str(), value)]).ok());
        }
    }
    for face in &faces {
        for glyph in 0..face.glyphs().min(12) {
            _ = (face.advance(glyph), face.left_bearing(glyph), face.advance_down(glyph), face.top_origin(glyph));
            _ = face.outline(glyph).map(|outline| (outline.area(), outline.bounds()));
            _ = face.plain_outline(glyph).map(|outline| (outline.area(), outline.bounds()));
        }
        _ = (face.glyph('A'), face.glyph('\u{3042}'), face.glyph_variant('A', '\u{FE00}'), face.kerning(1, 2));
        _ = (face.measures(), face.extras(), face.bold(), face.italic(), face.family(), face.instances());
    }
}

/// Cuts a font at every place and changes every byte in some ways: each time the font must answer or give an error.
pub fn damage(whole: &[u8]) {
    for length in 0..whole.len() {
        use_all(whole[..length].to_vec());
    }
    for place in 0..whole.len() {
        for value in [0, 1, 0x7F, 0x80, 0xFF, whole[place] ^ 1, whole[place] ^ 0x10, whole[place].wrapping_add(1)] {
            let mut damaged = whole.to_vec();
            damaged[place] = value;
            use_all(damaged);
        }
    }
}
