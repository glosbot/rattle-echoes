// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The letters of a DXF file: its code page, and the signs that stand for letters or for the look of a text.

/// The version from which on files are written in UTF-8.
const UTF_8: &[u8] = b"AC1021";

/// The bytes 128 to 159 of the code page 1252; the others are those of Latin-1.
const WEST: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";
/// The bytes 128 to 255 of the code page 1250.
const MIDDLE: &str = "€\u{81}‚\u{83}„…†‡\u{88}‰Š‹ŚŤŽŹ\u{90}‘’“”•–—\u{98}™š›śťžź\u{a0}ˇ˘Ł¤Ą¦§¨©Ş«¬\u{ad}®Ż°±˛ł´µ¶·¸ąş»Ľ˝ľż\
                      ŔÁÂĂÄĹĆÇČÉĘËĚÍÎĎĐŃŇÓÔŐÖ×ŘŮÚŰÜÝŢßŕáâăäĺćçčéęëěíîďđńňóôőö÷řůúűüýţ˙";
/// The bytes 128 to 191 of the code page 1251; the letters А to я follow.
const CYRILLIC: &str = "ЂЃ‚ѓ„…†‡€‰Љ‹ЊЌЋЏђ‘’“”•–—\u{98}™љ›њќћџ\u{a0}ЎўЈ¤Ґ¦§Ё©Є«¬\u{ad}®Ї°±Ііґµ¶·ё№є»јЅѕї";

/// The value of a variable in the header, before anything is known about the letters.
fn header<'a>(data: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    // The header stands at the beginning; its variables take a few thousand bytes
    let start = &data[..data.len().min(200_000)];
    let at = start.windows(name.len()).position(|part| part == name)? + name.len();
    let rest = &start[at..];
    // Behind the name comes a line with the group code, and then the value
    let mut lines = rest.split(|&byte| byte == b'\n').skip(1).map(<[u8]>::trim_ascii).filter(|line| !line.is_empty());
    let first = lines.next()?;
    let is_code = first.iter().all(u8::is_ascii_digit);
    if is_code { lines.next() } else { Some(first) }
}

/// The text of a file, and the name of its code page when that is not known here: then the letters beyond ASCII are
/// lost, each becomes `U+FFFD`.
pub fn decode(data: &[u8]) -> (String, Option<String>) {
    if data.is_ascii() {
        return (String::from_utf8_lossy(data).into_owned(), None);
    }
    let version = header(data, b"$ACADVER").unwrap_or_default();
    // Many programs write UTF-8 whatever the version says, and hardly any other text is UTF-8 by chance
    if let Ok(text) = std::str::from_utf8(data) {
        return (text.to_string(), None);
    }
    let page = String::from_utf8_lossy(header(data, b"$DWGCODEPAGE").unwrap_or_default()).to_uppercase();
    let page = page.trim();
    let number = page.rsplit(['_', '-']).next().unwrap_or_default();
    let upper: Vec<char> = match number {
        _ if version >= UTF_8 && version.len() == UTF_8.len() => {
            return (String::from_utf8_lossy(data).into_owned(), Some("UTF-8".into()));
        }
        "1250" => MIDDLE.chars().collect(),
        "1251" => CYRILLIC.chars().chain('А'..='я').collect(),
        "1252" | "" | "ASCII" => WEST.chars().chain('\u{a0}'..='\u{ff}').collect(),
        "1254" => {
            let turkish = |c| match c {
                'Ð' => 'Ğ',
                'Ý' => 'İ',
                'Þ' => 'Ş',
                'ð' => 'ğ',
                'ý' => 'ı',
                'þ' => 'ş',
                c => c,
            };
            WEST.chars().chain(('\u{a0}'..='\u{ff}').map(turkish)).collect()
        }
        _ => {
            let known = |&byte: &u8| if byte < 128 { char::from(byte) } else { '\u{fffd}' };
            return (data.iter().map(known).collect(), Some(page.to_string()));
        }
    };
    let letter = |&byte: &u8| match byte.checked_sub(128) {
        None => char::from(byte),
        Some(high) => upper.get(usize::from(high)).copied().unwrap_or('\u{fffd}'),
    };
    (data.iter().map(letter).collect(), None)
}

/// Letters that are written as `\U+XXXX`, and those as `^J`. `\M+nXXXX` stays: it needs tables of East Asian pages.
pub fn unescape(text: &str) -> String {
    let letters: Vec<char> = text.chars().collect();
    // UTF-16, because a letter beyond U+FFFF comes as two halves
    let (mut units, mut at) = (Vec::with_capacity(letters.len()), 0);
    let mut buffer = [0; 2];
    while at < letters.len() {
        let code = || {
            let digits: String = letters.get(at + 3..at + 7)?.iter().collect();
            digits.bytes().all(|b| b.is_ascii_hexdigit()).then(|| u16::from_str_radix(&digits, 16).ok()).flatten()
        };
        if letters[at] == '\\'
            && matches!(letters.get(at + 1), Some('U' | 'u'))
            && letters.get(at + 2) == Some(&'+')
            && let Some(code) = code()
        {
            units.push(code);
            at += 7;
        } else if letters[at] == '^' && letters.get(at + 1).is_some_and(|c| (' '..='_').contains(c)) {
            let next = letters[at + 1];
            // `^ ` is the sign itself, `^I` a tabulator, `^J` a new line
            units.push(if next == ' ' { u16::from(b'^') } else { (next as u16).wrapping_sub(64) & 31 });
            at += 2;
        } else {
            units.extend_from_slice(letters[at].encode_utf16(&mut buffer));
            at += 1;
        }
    }
    String::from_utf16_lossy(&units)
}

/// The plain words of a `TEXT`: `%%c`, `%%d` and `%%p` are ⌀, ° and ±; lines under and over the words are left out.
pub fn plain(text: &str) -> String {
    let text = unescape(text);
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("%%") {
        out.push_str(&rest[..at]);
        let behind = &rest[at + 2..];
        let mut letters = behind.chars();
        let next = letters.next();
        rest = letters.as_str();
        match next {
            Some('c' | 'C') => out.push('⌀'),
            Some('d' | 'D') => out.push('°'),
            Some('p' | 'P') => out.push('±'),
            Some('%') => out.push('%'),
            Some('u' | 'U' | 'o' | 'O' | 'k' | 'K') => {}
            Some('0'..='9') => {
                let digits = behind.bytes().take(3).take_while(u8::is_ascii_digit).count();
                let code = behind[..digits].parse::<u32>().ok().and_then(char::from_u32);
                out.extend(code);
                rest = &behind[digits..];
            }
            _ => {
                out.push_str("%%");
                rest = behind;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The plain words of an `MTEXT`, one line for each paragraph, and whether it had signs for a look (fonts, heights,
/// colours, lines) that are lost here. One number over another, `\S1/2;`, becomes `1/2`; two limits, `\S+0.1^-0.2;`,
/// have a blank between them.
pub fn plain_paragraphs(text: &str) -> (String, bool) {
    // `^` divides the halves of a stack, so it is not taken for the sign before a control letter there
    let letters: Vec<char> = text.chars().collect();
    let (mut out, mut look, mut at) = (String::new(), false, 0);
    while at < letters.len() {
        let letter = letters[at];
        at += 1;
        if letter == '{' || letter == '}' {
            look = true;
            continue;
        }
        if letter != '\\' {
            out.push(letter);
            continue;
        }
        let Some(&next) = letters.get(at) else {
            out.push('\\');
            break;
        };
        at += 1;
        let until = letters[at..].iter().position(|&c| c == ';');
        match next {
            'P' | 'N' | 'X' => out.push('\n'),
            '~' => out.push('\u{a0}'),
            '\\' | '{' | '}' => {
                // Kept from the second round, which looks for `\U+`
                out.push(if next == '\\' { '\u{f0000}' } else { next });
            }
            'L' | 'l' | 'O' | 'o' | 'K' | 'k' => look = true,
            'S' => {
                let end = until.map_or(letters.len(), |length| at + length);
                let stack: String = letters[at..end].iter().collect();
                let stack = stack.replace("^ ", "^");
                out.push_str(&stack.replace('#', "/").replace('^', " "));
                at = (end + 1).min(letters.len());
            }
            'A' | 'C' | 'c' | 'f' | 'F' | 'H' | 'p' | 'Q' | 'T' | 'W' if until.is_some() => {
                look = true;
                at += until.unwrap_or(0) + 1;
            }
            _ => {
                out.push('\\');
                out.push(next);
            }
        }
    }
    (plain(&out).replace('\u{f0000}', "\\"), look)
}

/// Letters for the file: those beyond ASCII as `\U+XXXX`, which every version reads.
fn ascii(letter: char, out: &mut String) {
    match letter {
        ' '..='~' => out.push(letter),
        _ => {
            for unit in letter.encode_utf16(&mut [0; 2]) {
                out.push_str(&format!("\\U+{unit:04X}"));
            }
        }
    }
}

/// A name or a title.
pub fn escape_name(text: &str) -> String {
    let mut out = String::new();
    text.chars().for_each(|letter| ascii(letter, &mut out));
    out
}

/// The words of a `TEXT`.
pub fn escape(text: &str) -> String {
    let mut out = String::new();
    for letter in text.chars() {
        match letter {
            '⌀' => out.push_str("%%c"),
            '°' => out.push_str("%%d"),
            '±' => out.push_str("%%p"),
            '%' => out.push_str("%%%"),
            '^' => out.push_str("^ "),
            '\\' => out.push_str("\\U+005C"),
            _ => ascii(letter, &mut out),
        }
    }
    out
}

/// The words of an `MTEXT`, its lines as paragraphs.
pub fn escape_paragraphs(text: &str) -> String {
    let mut out = String::new();
    // Alone `%` is itself; only two of them begin a sign
    let text = if text.contains("%%") { text.replace('%', "%%%") } else { text.to_string() };
    for letter in text.chars() {
        match letter {
            '\n' => out.push_str("\\P"),
            '\r' => {}
            '\\' | '{' | '}' => out.extend(['\\', letter]),
            '^' => out.push_str("^ "),
            '\u{a0}' => out.push_str("\\~"),
            _ => ascii(letter, &mut out),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_of_old_code_pages() {
        let file = |page: &str, letters: &[u8]| {
            let head = format!("  9\n$ACADVER\n  1\nAC1015\n  9\n$DWGCODEPAGE\n  3\n{page}\n  0\n");
            let (text, unknown) = decode(&[head.as_bytes(), letters].concat());
            (text[head.len()..].to_string(), unknown)
        };
        // Taken from the tables that Unicode publishes for these pages
        assert_eq!(file("ANSI_1252", b"\xc4\x80\x9f\xff"), ("Ä€Ÿÿ".into(), None));
        assert_eq!(file("ANSI_1250", b"\xb3\xa3\xff\xc0\xf3\x9c"), ("łŁ˙Ŕóś".into(), None));
        assert_eq!(file("ANSI_1251", b"\xc0\xff\xa8\xb8\xbf"), ("АяЁёї".into(), None));
        assert_eq!(file("ANSI_1254", b"\xdd\xfd\xd0\xe4"), ("İıĞä".into(), None));
        assert_eq!(file("ANSI_932", b"a\x82\xa0"), ("a\u{fffd}\u{fffd}".into(), Some("ANSI_932".into())));
        // UTF-8 whatever the header says
        assert_eq!(file("ANSI_1252", "⌀ä".as_bytes()), ("⌀ä".into(), None));
        assert_eq!([WEST, MIDDLE, CYRILLIC].map(|page| page.chars().count()), [32, 128, 64]);
    }

    #[test]
    fn signs_become_letters() {
        assert_eq!(plain("%%c12 %%P0.1 45%%d 100%%% %%u%%065%%zB\\U+00c4"), "⌀12 ±0.1 45° 100% A%%zBÄ");
        assert_eq!(plain("a^ b^Ic \\U+D83D\\U+DE00 \\U+12"), "a^b\tc 😀 \\U+12");
        let (words, look) =
            plain_paragraphs("{\\fArial|b0|i0;One}\\PTwo\\~2\\S1/2; \\H2.5x;%%c5\\S+0.1^ -0.2;\\\\U+0041");
        assert_eq!((words.as_str(), look), ("One\nTwo\u{a0}21/2 ⌀5+0.1 -0.2\\U+0041", true));
        assert_eq!(plain_paragraphs("\\{x\\}"), ("{x}".into(), false));
        assert_eq!(plain_paragraphs("end\\"), ("end\\".into(), false));
    }

    #[test]
    fn what_is_written_is_read_again() {
        let all = "⌀5 ±0.1° 100% %%c \\U+0041 a^b ^J {x} Ä 😀 \\ \\P;";
        assert_eq!(plain(&escape(all)), all);
        let more = format!("{all}\nnext\u{a0}line");
        assert_eq!(plain_paragraphs(&escape_paragraphs(&more)), (more, false));
        assert!(escape(all).is_ascii() && escape_paragraphs(all).is_ascii());
    }
}
