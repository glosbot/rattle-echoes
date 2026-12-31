// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a DXF file of AutoCAD 2000 holds around its entities: header, tables, blocks and objects.

use crate::ink::{Page, Pen};
use crate::write::shape::number;
use std::fmt::Write;

/// The pairs of group codes and values of a file, and the handles given out so far.
pub struct Tags {
    pub out: String,
    handle: u32,
}

impl Tags {
    pub fn new() -> Tags {
        Tags { out: String::new(), handle: 0x10 }
    }

    /// One group: its code and its value, on two lines.
    pub fn tag(&mut self, code: u16, value: impl std::fmt::Display) {
        let _ = writeln!(self.out, "{code:>3}\n{value}");
    }

    /// A number.
    pub fn real(&mut self, code: u16, value: f64) {
        self.tag(code, number(value));
    }

    /// A point of the plane: the codes of x, of y and of z are 10 apart.
    pub fn point(&mut self, code: u16, x: f64, y: f64) {
        self.real(code, x);
        self.real(code + 10, y);
        self.real(code + 20, 0.0);
    }

    /// Several groups.
    pub fn tags(&mut self, list: &[(u16, &str)]) {
        list.iter().for_each(|&(code, value)| self.tag(code, value));
    }

    /// A handle that no other object has.
    pub fn handle(&mut self) -> String {
        self.handle += 1;
        format!("{:X}", self.handle)
    }

    fn section(&mut self, name: &str) {
        self.tags(&[(0, "SECTION"), (2, name)]);
    }

    fn end_section(&mut self) {
        self.tag(0, "ENDSEC");
    }
}

/// The handles that the entities and the tables need to know of each other.
pub struct Handles {
    /// The block record of the model space: the owner of all entities.
    pub model: String,
    paper: String,
    layouts: [String; 2],
    root: String,
    group: String,
    list: String,
}

impl Handles {
    pub fn new(tags: &mut Tags) -> Handles {
        Handles {
            model: tags.handle(),
            paper: tags.handle(),
            layouts: [tags.handle(), tags.handle()],
            root: tags.handle(),
            group: tags.handle(),
            list: tags.handle(),
        }
    }
}

/// The dashes of a pen on the page, in millimetres: dashes, then gaps below 0, a dot being 0.
fn pattern(pen: Pen, width: f64) -> Vec<f64> {
    let dashes = pen.dashes();
    dashes
        .iter()
        .enumerate()
        .map(|(i, &length)| {
            if i % 2 == 1 {
                -length * width
            } else if length < 1.0 {
                0.0
            } else {
                length * width
            }
        })
        .collect()
}

/// The name of the linetype of a pen.
pub fn linetype(pen: Pen) -> &'static str {
    if pen.dashes().is_empty() { "Continuous" } else { pen.name() }
}

/// The lineweight that DXF knows which is nearest to a width, in hundredths of a millimetre.
pub fn lineweight(width: f64) -> u32 {
    const KNOWN: [u32; 24] =
        [0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];
    let apart = |w: &u32| (f64::from(*w) - width * 100.0).abs();
    KNOWN.iter().copied().min_by(|a, b| apart(a).total_cmp(&apart(b))).unwrap_or(25)
}

/// The title as a comment, the header and the empty list of classes.
pub fn header(tags: &mut Tags, page: &Page, title: &str) {
    tags.tag(999, title);
    tags.section("HEADER");
    tags.tags(&[(9, "$ACADVER"), (1, "AC1015"), (9, "$DWGCODEPAGE"), (3, "ANSI_1252")]);
    tags.tags(&[(9, "$HANDSEED"), (5, "FFFF0000")]);
    tags.tag(9, "$INSBASE");
    tags.point(10, 0.0, 0.0);
    for (name, x, y) in [("$EXTMIN", 0.0, 0.0), ("$EXTMAX", page.size.x, page.size.y)] {
        tags.tag(9, name);
        tags.point(10, x, y);
    }
    for (name, x, y) in [("$LIMMIN", 0.0, 0.0), ("$LIMMAX", page.size.x, page.size.y)] {
        tags.tag(9, name);
        tags.real(10, x);
        tags.real(20, y);
    }
    // Millimetres, metric, and lines shown as wide as they are
    tags.tags(&[(9, "$INSUNITS"), (70, "4"), (9, "$MEASUREMENT"), (70, "1"), (9, "$LTSCALE"), (40, "1")]);
    tags.tags(&[(9, "$LWDISPLAY"), (290, "1")]);
    tags.end_section();
    tags.section("CLASSES");
    tags.end_section();
}

/// Begins a table and returns its handle.
fn table(tags: &mut Tags, name: &str, count: usize) -> String {
    let handle = tags.handle();
    tags.tags(&[(0, "TABLE"), (2, name), (5, &handle), (330, "0"), (100, "AcDbSymbolTable")]);
    tags.tag(70, count);
    handle
}

/// Begins one entry of a table.
fn entry(tags: &mut Tags, kind: &str, class: &str, owner: &str, name: &str, handle: &str) {
    let code = if kind == "DIMSTYLE" { 105 } else { 5 };
    tags.tags(&[(0, kind), (code, handle), (330, owner), (100, "AcDbSymbolTableRecord"), (100, class)]);
    tags.tags(&[(2, name), (70, "0")]);
}

/// The tables: the view, the linetypes and layers of the pens, the text style and the block records.
pub fn tables(tags: &mut Tags, page: &Page, handles: &Handles) {
    tags.section("TABLES");

    let owner = table(tags, "VPORT", 1);
    let handle = tags.handle();
    entry(tags, "VPORT", "AcDbViewportTableRecord", &owner, "*Active", &handle);
    tags.tags(&[(10, "0"), (20, "0"), (11, "1"), (21, "1")]);
    tags.real(12, page.size.x / 2.0);
    tags.real(22, page.size.y / 2.0);
    tags.tags(&[(13, "0"), (23, "0"), (14, "10"), (24, "10"), (15, "10"), (25, "10")]);
    tags.tags(&[(16, "0"), (26, "0"), (36, "1"), (17, "0"), (27, "0"), (37, "0")]);
    tags.real(40, page.size.y * 1.05);
    tags.real(41, page.size.x / page.size.y);
    tags.tags(&[(42, "50"), (43, "0"), (44, "0"), (50, "0"), (51, "0"), (71, "0"), (72, "1000"), (73, "1")]);
    tags.tags(&[(74, "3"), (75, "0"), (76, "0"), (77, "0"), (78, "0"), (0, "ENDTAB")]);

    let dashed: Vec<Pen> = Pen::ALL.into_iter().filter(|p| !p.dashes().is_empty()).collect();
    let owner = table(tags, "LTYPE", 3 + dashed.len());
    let named = ["ByBlock", "ByLayer", "Continuous"].map(|name| (name, Vec::new()));
    let own = dashed.iter().map(|&pen| (pen.name(), pattern(pen, pen.width(page.group))));
    for (name, lengths) in named.into_iter().chain(own) {
        let handle = tags.handle();
        entry(tags, "LTYPE", "AcDbLinetypeTableRecord", &owner, name, &handle);
        tags.tags(&[(3, ""), (72, "65")]);
        tags.tag(73, lengths.len());
        tags.real(40, lengths.iter().map(|l| l.abs()).sum());
        for length in lengths {
            tags.real(49, length);
            tags.tag(74, 0);
        }
    }
    tags.tag(0, "ENDTAB");

    let owner = table(tags, "LAYER", 1 + Pen::ALL.len());
    let layers = Pen::ALL.iter().map(|&pen| (pen.name(), linetype(pen), lineweight(pen.width(page.group))));
    for (name, kind, weight) in [("0", "Continuous", 25)].into_iter().chain(layers) {
        let handle = tags.handle();
        entry(tags, "LAYER", "AcDbLayerTableRecord", &owner, name, &handle);
        tags.tags(&[(62, "7"), (6, kind)]);
        tags.tag(370, weight);
        tags.tag(390, "0");
    }
    tags.tag(0, "ENDTAB");

    let owner = table(tags, "STYLE", 1);
    let handle = tags.handle();
    entry(tags, "STYLE", "AcDbTextStyleTableRecord", &owner, "Standard", &handle);
    tags.tags(&[(40, "0"), (41, "1"), (50, "0"), (71, "0"), (42, "2.5"), (3, "txt"), (4, "")]);
    tags.tag(0, "ENDTAB");

    for name in ["VIEW", "UCS"] {
        table(tags, name, 0);
        tags.tag(0, "ENDTAB");
    }

    let owner = table(tags, "APPID", 1);
    let handle = tags.handle();
    entry(tags, "APPID", "AcDbRegAppTableRecord", &owner, "ACAD", &handle);
    tags.tag(0, "ENDTAB");

    let owner = table(tags, "DIMSTYLE", 1);
    tags.tags(&[(100, "AcDbDimStyleTable"), (71, "0")]);
    let handle = tags.handle();
    entry(tags, "DIMSTYLE", "AcDbDimStyleTableRecord", &owner, "Standard", &handle);
    tags.tag(0, "ENDTAB");

    let owner = table(tags, "BLOCK_RECORD", 2);
    let records = [("*Model_Space", &handles.model), ("*Paper_Space", &handles.paper)];
    for ((name, record), layout) in records.into_iter().zip(&handles.layouts) {
        tags.tags(&[(0, "BLOCK_RECORD"), (5, record), (330, &owner), (100, "AcDbSymbolTableRecord")]);
        tags.tags(&[(100, "AcDbBlockTableRecord"), (2, name), (340, layout)]);
    }
    tags.tag(0, "ENDTAB");
    tags.end_section();
}

/// The two empty blocks of the model and of the paper space.
pub fn blocks(tags: &mut Tags, handles: &Handles) {
    tags.section("BLOCKS");
    for (name, record, paper) in [("*Model_Space", &handles.model, false), ("*Paper_Space", &handles.paper, true)] {
        for begin in [true, false] {
            let handle = tags.handle();
            let kind = if begin { "BLOCK" } else { "ENDBLK" };
            tags.tags(&[(0, kind), (5, &handle), (330, record), (100, "AcDbEntity")]);
            if paper {
                tags.tag(67, 1);
            }
            tags.tag(8, "0");
            if begin {
                tags.tags(&[(100, "AcDbBlockBegin"), (2, name), (70, "0")]);
                tags.point(10, 0.0, 0.0);
                tags.tags(&[(3, name), (1, "")]);
            } else {
                tags.tag(100, "AcDbBlockEnd");
            }
        }
    }
    tags.end_section();
}

/// The dictionaries and the two layouts, and the end of the file.
pub fn objects(tags: &mut Tags, page: &Page, handles: &Handles) {
    tags.section("OBJECTS");
    let Handles { model, paper, layouts, root, group, list } = handles;
    let dictionary = |tags: &mut Tags, handle: &str, owner: &str, entries: &[(&str, &str)]| {
        tags.tags(&[(0, "DICTIONARY"), (5, handle), (330, owner), (100, "AcDbDictionary"), (281, "1")]);
        for &(name, target) in entries {
            tags.tags(&[(3, name), (350, target)]);
        }
    };
    dictionary(tags, root, "0", &[("ACAD_GROUP", group), ("ACAD_LAYOUT", list)]);
    dictionary(tags, group, root, &[]);
    dictionary(tags, list, root, &[("Layout1", &layouts[1]), ("Model", &layouts[0])]);
    let both = [("Model", model, 0), ("Layout1", paper, 1)];
    for ((name, record, order), handle) in both.into_iter().zip(layouts) {
        tags.tags(&[(0, "LAYOUT"), (5, handle), (330, list), (100, "AcDbPlotSettings")]);
        tags.tags(&[(1, ""), (2, ""), (4, ""), (6, "")]);
        tags.tags(&[(40, "0"), (41, "0"), (42, "0"), (43, "0")]);
        tags.real(44, page.size.x);
        tags.real(45, page.size.y);
        tags.tags(&[(46, "0"), (47, "0"), (48, "0"), (49, "0"), (140, "0"), (141, "0"), (142, "1"), (143, "1")]);
        tags.tag(70, if order == 0 { 1712 } else { 688 });
        tags.tags(&[(72, "1"), (73, "0"), (74, "5"), (7, ""), (75, "16"), (147, "1"), (148, "0"), (149, "0")]);
        tags.tags(&[(100, "AcDbLayout"), (1, name), (70, "1")]);
        tags.tag(71, order);
        tags.tags(&[(10, "0"), (20, "0")]);
        tags.real(11, page.size.x);
        tags.real(21, page.size.y);
        tags.point(12, 0.0, 0.0);
        tags.point(14, 0.0, 0.0);
        tags.point(15, page.size.x, page.size.y);
        tags.tag(146, 0);
        tags.point(13, 0.0, 0.0);
        tags.point(16, 1.0, 0.0);
        tags.point(17, 0.0, 1.0);
        tags.tag(76, 0);
        tags.tag(330, record);
    }
    tags.end_section();
    tags.tag(0, "EOF");
}
