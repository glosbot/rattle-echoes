// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The printable characters of Latin-1, and the accents. See `shape` for how they are written.

/// A mark that goes over or under a letter.
#[derive(Clone, Copy, Debug)]
pub enum Accent {
    Grave,
    Acute,
    Circumflex,
    Tilde,
    Diaeresis,
    Ring,
    Cedilla,
}

/// Which accented letters there are: for each accent the letters, and the letter below each of them. The first six
/// stand over small letters (the dotless i for i), and higher over capitals.
const ACCENTED: &[(Accent, &str, &str)] = &[
    (Accent::Grave, "ÀÈÌÒÙàèìòù", "AEIOUaeıou"),
    (Accent::Acute, "ÁÉÍÓÚÝáéíóúý", "AEIOUYaeıouy"),
    (Accent::Circumflex, "ÂÊÎÔÛâêîôû", "AEIOUaeıou"),
    (Accent::Tilde, "ÃÑÕãñõ", "ANOano"),
    (Accent::Diaeresis, "ÄËÏÖÜäëïöüÿ", "AEIOUaeıouy"),
    (Accent::Ring, "Åå", "Aa"),
    (Accent::Cedilla, "Çç", "Cc"),
];

/// The letter and the accent of which an accented letter is made.
pub fn accented(c: char) -> Option<(char, Accent)> {
    ACCENTED.iter().find_map(|&(accent, letters, bases)| {
        let place = letters.chars().position(|l| l == c)?;
        Some((bases.chars().nth(place)?, accent))
    })
}

impl Accent {
    /// The strokes of the accent over a letter of this width that is a capital when `capital` says so.
    pub fn strokes(self, width: f64, capital: bool) -> String {
        let x = width / 2.0;
        // The lower edge of the mark
        let y = if capital { 11.5 } else { 8.25 };
        let at = |dx: f64, dy: f64| format!("{} {}", x + dx, y + dy);
        match self {
            Accent::Grave => format!("{} {}", at(-1.0, 2.0), at(0.5, 0.0)),
            Accent::Acute => format!("{} {}", at(-0.5, 0.0), at(1.0, 2.0)),
            Accent::Circumflex => {
                let wide = if width < 3.0 { 1.2 } else { 1.4 };
                format!("{} {} {}", at(-wide, 0.0), at(0.0, 1.5), at(wide, 0.0))
            }
            Accent::Tilde => {
                format!("a {} 1.05 149 31; a {} 1.05 211 329", at(-0.9, 0.2), at(0.9, 1.28))
            }
            Accent::Diaeresis => {
                let wide = if width < 3.0 { 1.1 } else { 1.3 };
                format!("d {}; d {}", at(-wide, 0.75), at(wide, 0.75))
            }
            Accent::Ring => format!("c {} 1.1", at(0.0, if capital { 0.85 } else { 0.9 })),
            Accent::Cedilla => format!("{x} 0 {x} -1; a {} -2 1 90 -130", x),
        }
    }
}

/// Character, width in units, strokes.
pub const LATIN: &[(char, f64, &str)] = &[
    ('\u{a0}', 4.0, ""),
    ('ı', 1.0, "0.5 0 0.5 7"),
    ('¡', 1.0, "d 0.5 6.75; 0.5 4 0.5 -3"),
    ('¢', 5.0, "g c 1 0 0; 2.75 8.75 2.75 -1.75"),
    ('£', 6.0, "a 3.75 7.75 2.25 20 180; 1.5 7.75 1.5 2.5 1.25 1 0 0 6 0; 0 5 4.25 5"),
    ('¤', 6.0, "c 3 5 2; 1.6 6.4 0 8; 4.4 6.4 6 8; 1.6 3.6 0 2; 4.4 3.6 6 2"),
    ('¥', 7.0, "g Y 1 0 0; 1 5 6 5; 1 2.5 6 2.5"),
    ('¦', 1.0, "0.5 11 0.5 6.25; 0.5 3.75 0.5 -1"),
    ('§', 5.0, "c 2.5 5 2; a 2.5 8.25 1.75 15 210; 0.98 7.37 2.5 7; a 2.5 1.75 1.75 195 390; 4.02 2.63 2.5 3"),
    ('¨', 3.0, "d 0.25 9; d 2.75 9"),
    ('©', 10.0, "c 5 5 5; a 5 5 2.5 40 320"),
    ('ª', 3.0, "g a 0.55 0.1 4.5; 0 3 3 3"),
    ('«', 6.0, "3 7 0 4.5 3 2; 6 7 3 4.5 6 2"),
    ('¬', 6.0, "0 5.5 6 5.5 6 2.5"),
    ('\u{ad}', 4.0, "0 4.5 4 4.5"),
    ('®', 10.0, "c 5 5 5; g R 0.5 3.5 2.5"),
    ('¯', 4.0, "0 11.5 4 11.5"),
    ('°', 3.0, "c 1.5 8.5 1.5"),
    ('±', 6.0, "3 8.5 3 2.5; 0 5.5 6 5.5; 0 0 6 0"),
    ('²', 3.5, "g 2 0.55 0 4.5"),
    ('³', 3.5, "g 3 0.55 0 4.5"),
    ('´', 2.0, "0 8 2 10"),
    ('µ', 5.0, "0 7 0 -3; a 2.5 2.5 2.5 180 360; 5 7 5 0"),
    ('¶', 6.0, "4 10 4 -2; 6 10 6 -2; 6 10 3 10; a 3 7.25 2.75 90 270; 3 4.5 4 4.5"),
    ('·', 1.0, "d 0.5 4.5"),
    ('¸', 2.0, "1 0 1 -1; a 1 -2 1 90 -130"),
    ('¹', 3.5, "g 1 0.55 0 4.5"),
    ('º', 3.0, "g o 0.55 0.1 4.5; 0 3 3 3"),
    ('»', 6.0, "0 7 3 4.5 0 2; 3 7 6 4.5 3 2"),
    ('¼', 9.0, "g 1 0.5 0 5; 1.5 0 7.5 10; g 4 0.5 6 0"),
    ('½', 9.0, "g 1 0.5 0 5; 1.5 0 7.5 10; g 2 0.5 6 0"),
    ('¾', 9.0, "g 3 0.5 0 5; 1.5 0 7.5 10; g 4 0.5 6 0"),
    ('¿', 5.5, "a 2.75 -0.25 2.75 -10 -230; 0.98 1.86 2.75 3.1 2.75 4.2; d 2.75 6.75"),
    ('×', 5.0, "0 2.5 5 7.5; 0 7.5 5 2.5"),
    ('÷', 6.0, "0 5 6 5; d 3 7.5; d 3 2.5"),
    ('Æ', 9.5, "0 0 4 10 9.5 10; 4.5 10 4.5 0 9.5 0; 4.5 5.25 8.5 5.25; 1.4 3.5 4.5 3.5"),
    ('Ð', 7.0, "g D 1 1 0; 0 5.25 3.5 5.25"),
    ('Ø', 7.0, "g O 1 0 0; -0.25 -0.25 7.25 10.25"),
    ('Þ', 6.0, "0 0 0 10; 0 8 3.25 8; a 3.25 5.25 2.75 90 -90; 3.25 2.5 0 2.5"),
    (
        'ß',
        5.75,
        "0 0 0 7.75; a 2.25 7.75 2.25 180 0; 4.5 7.75 4.5 7.25; a 2.75 7.25 1.75 0 -90; 2 5.5 3 5.5; \
         a 3 2.75 2.75 90 -90; 3 0 1.75 0",
    ),
    (
        'æ',
        8.5,
        "a 1.75 5 1.75 155 0; 3.5 5 3.5 0; 3.5 3.75 1.75 3.75; a 1.75 2 1.75 90 270; 1.75 0.25 2 0.25; \
         a 2 1.75 1.5 270 360; 3.5 3.75 8.5 3.75 8.5 4.5; a 6 4.5 2.5 0 180; 3.5 4.5 3.5 2.5; a 6 2.5 2.5 180 320",
    ),
    ('ð', 5.0, "0 4.5 0 2.5; 5 4.5 5 2.5; g \u{1} 1 0 0; a -1 3.5 6 0 55; 2.44 8.41 1.25 10; 1.25 7.75 4 9.75"),
    ('ø', 5.0, "0 4.5 0 2.5; 5 4.5 5 2.5; g \u{1} 1 0 0; -0.25 -0.25 5.25 7.25"),
    ('þ', 5.0, "0 10 0 -3; 5 4.5 5 2.5; g \u{1} 1 0 0"),
];
