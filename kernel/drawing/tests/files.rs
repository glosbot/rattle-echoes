// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The writers. What they wrote is read back by the small readers here and measured against the curves of the page; what
//! other programs make of it is looked at by `files/check.py`.

#[path = "files/dxf.rs"]
mod dxf_tests;
#[path = "files/inflate.rs"]
mod inflate;
#[path = "files/pdf.rs"]
mod pdf_tests;
#[path = "files/sample.rs"]
mod sample;
#[path = "files/svg.rs"]
mod svg_tests;

use drawing::{Fill, Pen, arc, dxf, line, pdf, svg};
use sample::{page, v};

#[test]
fn wrong_pages_are_refused_by_all_writers() {
    use drawing::Page;
    let refused = |change: &dyn Fn(&mut Page)| {
        let mut wrong = page();
        change(&mut wrong);
        for found in [svg::write(&wrong), dxf::write(&wrong), pdf::write(std::slice::from_ref(&wrong))] {
            assert_eq!(found.unwrap_err().fault, num::Fault::Argument);
        }
    };
    refused(&|p| p.size.x = 0.0);
    refused(&|p| p.size.y = -1.0);
    refused(&|p| p.size.x = f64::NAN);
    refused(&|p| p.group = 0.0);
    refused(&|p| p.title = "two\nlines".into());
    refused(&|p| p.ink.line(v(0.0, 0.0), v(2e9, 0.0), Pen::Thin));
    refused(&|p| p.ink.draw(arc(v(f64::INFINITY, 0.0), 1.0, 0.0, 1.0), Pen::Thin));
    refused(&|p| p.ink.draw(arc(v(0.0, 0.0), -1.0, 0.0, 1.0), Pen::Thin));
    refused(&|p| p.ink.draw(arc(v(0.0, 0.0), 1.0, 0.0, f64::NAN), Pen::Thin));
    // Out of the plane
    refused(&|p| {
        let mut high = arc(v(0.0, 0.0), 1.0, 0.0, 1.0);
        if let geom::Curve::Circle { frame, .. } = &mut high.curve {
            frame.origin.z = 0.1;
        }
        p.ink.draw(high, Pen::Thin);
    });
    // A piece beyond the ends of its spline
    refused(&|p| {
        let mut long = sample::cubic();
        long.end = 2.5;
        p.ink.draw(long, Pen::Thin);
    });
    // Borders that are open or empty
    refused(&|p| p.ink.fills.push(Fill { borders: vec![vec![line(v(0.0, 0.0), v(1.0, 0.0)).unwrap()]] }));
    refused(&|p| p.ink.fills.push(Fill { borders: vec![] }));
    refused(&|p| p.ink.fills.push(Fill { borders: vec![vec![]] }));
    refused(&|p| p.ink.words[0].height = 0.0);
    refused(&|p| p.ink.words[0].text = "中".into());
    assert_eq!(pdf::write(&[]).unwrap_err().fault, num::Fault::Argument);
}

#[test]
fn the_same_page_gives_the_same_bytes_and_an_empty_one_is_fine() {
    assert_eq!(svg::write(&page()).unwrap(), svg::write(&page()).unwrap());
    assert_eq!(dxf::write(&page()).unwrap(), dxf::write(&page()).unwrap());
    assert_eq!(pdf::write(&[page()]).unwrap(), pdf::write(&[page()]).unwrap());
    let mut empty = page();
    empty.ink = drawing::Ink::default();
    empty.title = String::new();
    svg::write(&empty).unwrap();
    dxf::write(&empty).unwrap();
    pdf::write(&[empty]).unwrap();
}

/// Writes the sample in all formats into the folder that `DRAWING_OUT` names, for `files/check.py`.
#[test]
fn sample_files_for_other_programs() {
    let Ok(folder) = std::env::var("DRAWING_OUT") else { return };
    let second = {
        let mut page = page();
        page.size = v(210.0, 297.0);
        page.title = "second".into();
        page
    };
    std::fs::write(format!("{folder}/sample.svg"), svg::write(&page()).unwrap()).unwrap();
    std::fs::write(format!("{folder}/sample.dxf"), dxf::write(&page()).unwrap()).unwrap();
    std::fs::write(format!("{folder}/sample.pdf"), pdf::write(&[page(), second]).unwrap()).unwrap();
}
