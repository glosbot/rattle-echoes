// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Fixed random mixtures of ordinary and wrong values given to the functions that draw signs and sheets: what comes back
//! is an error or ink of numbers.

use crate::{files, sound};
use drawing::notes::{self, Direction, Label, Style, Surface, Weld};
use drawing::sheet::{self, Balloon, Balloons, Hole, Paper, Reading, Rect};
use drawing::{Anchor, Ink, arc, line};
use num::Vec2;

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, count: usize) -> usize {
        (self.next() >> 11) as usize % count
    }

    fn number(&mut self) -> f64 {
        const ODD: [f64; 12] =
            [0.0, -1.0, f64::NAN, f64::INFINITY, -f64::INFINITY, 1e300, -1e300, 1e-300, 1e9, 1e-12, -0.0, 2e9];
        if self.below(8) == 0 { ODD[self.below(ODD.len())] } else { self.below(3000) as f64 / 10.0 }
    }

    fn point(&mut self) -> Vec2 {
        Vec2::new(self.number(), self.number())
    }

    fn word(&mut self) -> &'static str {
        const WORDS: [&str; 8] =
            ["", "A", "M10", "Ra 1.6", "H7", "\u{0}", "\u{4e16}", "a very long text that fits nowhere at all"];
        WORDS[self.below(WORDS.len())]
    }

    fn style(&mut self) -> Style {
        let mut style = Style::default();
        if self.below(3) == 0 {
            let value = self.number();
            match self.below(7) {
                0 => style.height = value,
                1 => style.arrow = value,
                2 => style.scale = value,
                3 => style.gap = value,
                4 => style.spacing = value,
                5 => style.text_gap = value,
                _ => style.half_angle = value,
            }
        }
        style
    }

    fn paper(&mut self) -> Paper {
        match self.below(4) {
            0 => Paper::A(self.below(7) as u8),
            1 => Paper::Ansi(['A', 'E', 'Z'][self.below(3)]),
            2 => Paper::Long(self.below(8) as u8, self.below(12) as u8),
            _ => Paper::Free(self.number(), self.number()),
        }
    }
}

/// What a call gave: its ink is looked at.
#[track_caller]
fn check(made: &mut usize, result: num::Result<Ink>) {
    if let Ok(ink) = result {
        sound(&ink);
        *made += 1;
    }
}

#[test]
fn notes_of_random_values() {
    let mut r = Random(0x2545_f491_4f6c_dd1d);
    let mut made = 0;
    for _ in 0..600 {
        let style = r.style();
        let (a, b, c, d) = (r.point(), r.point(), r.point(), r.point());
        let label =
            Label { count: r.below(5) as u32, prefix: r.word().into(), suffix: r.word().into(), ..Label::default() };
        let piece = arc(a, r.number(), r.number(), r.number());
        let other = line(b, c).unwrap_or_else(|| arc(b, 5.0, 0.0, 1.0));
        let direction =
            [Direction::Horizontal, Direction::Vertical, Direction::Aligned, Direction::Angle(r.number())][r.below(4)];
        check(&mut made, notes::linear(a, b, direction, c, &label, &style));
        check(&mut made, notes::chain(&[a, b, c], direction, d, &label, &style));
        check(&mut made, notes::baseline(a, &[b, c], direction, d, &label, &style));
        check(&mut made, notes::ordinate(a, &[b, c], direction, d, &style));
        check(&mut made, notes::symmetrical(a, [b, c], d, &label, &style));
        check(&mut made, notes::angular(a, b, c, d, &label, &style));
        check(&mut made, notes::angle_between(&piece, &other, d, &label, &style));
        check(&mut made, notes::arc_length(&piece, d, &label, &style));
        check(&mut made, notes::radius(&piece, d, &label, &style));
        check(&mut made, notes::diameter(&piece, d, &label, &style));
        check(&mut made, notes::chamfer(a, b, r.number(), r.below(2) == 0, c, &label, &style));
        check(&mut made, notes::measured(&[&piece, &other], d, &label, &style));
        check(&mut made, notes::centre_mark(a, r.number(), r.number(), &style));
        check(&mut made, notes::centre_line(a, b, &style));
        check(&mut made, notes::centre_between(&piece, &other, &style));
        check(&mut made, notes::pitch_circle(a, r.number(), &[b, c], r.number(), &style));
        check(&mut made, notes::symmetry_mark(a, r.number(), &style));
        check(&mut made, notes::leader(a, b, &[r.word(), r.word()], notes::Head::default(), &style));
        check(&mut made, notes::note(a, &[r.word()], &style));
        check(&mut made, notes::datum(a, b, r.word(), r.number(), &style));
        check(&mut made, notes::datum_target(a, b, r.word(), Some(r.word()), &style));
        check(&mut made, notes::edge_sign(a, b, &[r.number(), r.number()], &style));
        let surface = Surface { first: r.word().into(), lay: r.word().into(), ..Surface::default() };
        check(&mut made, notes::surface_sign(a, b, &surface, &style));
        let weld = Weld { tail: r.word().into(), ..Weld::default() };
        check(&mut made, notes::weld_sign(a, b, &weld, &style));
        _ = notes::deviations(r.number(), r.word());
        let value = r.number();
        if value.is_finite() {
            _ = notes::number(value, r.below(20) as u8, r.below(2) == 0);
        }
    }
    println!("{made} of the notes were drawn");
    assert!(made > 1000);
}

#[test]
fn sheets_of_random_values() {
    let mut r = Random(0x1f83_d9ab_fb41_bd6b);
    let (mut made, mut written) = (0, 0);
    for _ in 0..300 {
        let paper = r.paper();
        _ = paper.size().map(|size| assert!(size.x > 0.0 && size.y > 0.0 && size.x.is_finite() && size.y.is_finite()));
        _ = paper.name();
        check(&mut made, sheet::frame(paper, r.below(2) == 0));
        _ = sheet::zone(paper, r.point());
        _ = sheet::grid(paper);
        _ = sheet::drawing_space(paper);
        check(&mut made, sheet::projection_sign(r.point(), r.number(), sheet::Angle::First));
        check(&mut made, sheet::north_arrow(r.point(), r.number(), r.number()));
        _ = sheet::scale_text(r.number());
        check(&mut made, sheet::notes(r.word(), &[r.word().into()], r.number()).map(|n| n.0));
        check(&mut made, sheet::scale_bar(r.number(), r.point()).map(|n| n.0));
        _ = sheet::width(r.word(), r.number());
        _ = sheet::wrap("x", r.word(), r.number(), r.number());
        _ = sheet::fitting("x", r.word(), r.number(), r.number(), r.number());
        let hole = Hole { at: r.point(), size: r.word().into() };
        if let Ok(table) = sheet::hole_table(&[hole]) {
            check(&mut made, table.table.ink(r.point(), Reading::Up));
            _ = table.table.csv();
        }
        let balloons = [Balloon::new(1, r.point(), sheet::Mark::Arrow), Balloon::new(2, r.point(), sheet::Mark::Dot)];
        let style = Balloons { diameter: r.number(), away: r.number(), ..Balloons::default() };
        let view = Rect::new(r.number(), r.number(), r.number(), r.number());
        let room = Rect::new(0.0, 0.0, 420.0, 297.0);
        if let Ok(laid) = sheet::balloon_places(&balloons, view, &style, room) {
            check(&mut made, sheet::balloon_ink(&balloons, &laid, style.diameter));
        }
        let mut ink = Ink::default();
        ink.write(r.point(), r.number(), Anchor::Middle, r.word());
        ink.circle(r.point(), r.number(), drawing::Pen::Visible);
        ink.line(r.point(), r.point(), drawing::Pen::Thin);
        _ = ink.bounds();
        written += files(ink);
        if let Ok(mut page) = sheet::Sheet::new(paper) {
            _ = page.reserve(view);
        }
    }
    println!("{made} of the parts of sheets were drawn, {written} files written");
    assert!(made > 100 && written > 0);
}
