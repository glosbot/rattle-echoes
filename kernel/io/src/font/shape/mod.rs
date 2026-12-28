// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sets a line as the font wants it: which letters stand for its characters, and where. The font's rules lie in the tables
//! 'GSUB' (other letters), 'GPOS' (other places), 'GDEF' (what kind each letter is) and in the older 'kern'.
//!
//! Written from the published description of OpenType. The order in which the features are applied is that of Microsoft's
//! pages on developing fonts for the standard, Arabic, Hebrew, Syriac, Hangul and Thai scripts.

mod context;
mod joined;
mod layout;
mod line;
mod normal;
mod position;
mod substitute;
mod tables;
mod unicode;

use super::face::Face;
use super::store::Store;
use super::{Error, Result};
use context::Call;
use joined::{ALL, FORMS};
use layout::Layout;
use line::{Kinds, Line, MARK, Slot};
use num::{Fault, Vec2};
use position::{Position, settle};
use sketch::letters::bidi::mirrored;
use sketch::letters::{Font, Run, Set, Shaping};
use substitute::Substitute;
use unicode::{COMMON, Joining, is_mark, is_unseen, joining, script, tag};

/// Bits after those of the joined forms: the parts of a syllable of Hangul, signs without a letter that is their mirror
/// image, and letters that stand below each other.
const FIRST: u32 = 1 << 8;
const VOWEL: u32 = 1 << 9;
const LAST: u32 = 1 << 10;
const TURNED: u32 = 1 << 11;

/// Features that every text gets, unless it says otherwise.
const ALWAYS: [&str; 3] = ["ccmp", "locl", "rlig"];
const USUAL: [&str; 4] = ["calt", "clig", "liga", "rclt"];
const PLACES: [&str; 6] = ["abvm", "blwm", "curs", "dist", "mark", "mkmk"];

/// The letters of a stretch, from left to right.
pub(super) fn shaped(face: &Face, run: &Run) -> Result<Vec<Set>> {
    // Stretches of one script each. What belongs to no script goes with the letters before it, or behind it at the start.
    let mut stretches: Vec<(usize, usize, u8)> = Vec::new();
    for at in run.from..run.to {
        let own = script(run.text[at]);
        match stretches.last_mut() {
            Some((_, to, last)) if own == COMMON || own == *last || *last == COMMON => {
                (*to, *last) = (at + 1, own.max(*last));
            }
            _ => stretches.push((at, at + 1, own)),
        }
    }
    let mut out: Vec<Vec<Set>> = Vec::new();
    for (from, to, script) in stretches {
        out.push(stretch(face, &Run { from, to, ..*run }, script)?);
    }
    if run.right_to_left {
        out.reverse();
    }
    Ok(out.concat())
}

/// What a text wants of a feature: 0 for nothing, 1 for having it, more for one of its forms.
fn wanted(shaping: &Shaping, name: &str, usual: bool) -> u32 {
    let own = shaping.features.iter().rev().find(|(feature, _)| feature == name);
    own.map_or(u32::from(usual), |&(_, value)| value)
}

fn missing(what: String) -> Error {
    Error { fault: Fault::Missing, text: format!("{what}, which is not written yet"), case: None }
}

fn stretch(face: &Face, run: &Run, script: u8) -> Result<Vec<Set>> {
    let shaping = run.shaping;
    let (name, simple) = tag(script);
    if !simple {
        return Err(missing(format!("the letters of the script '{name}' change their order")));
    }
    if let Some((bad, _)) = shaping.features.iter().find(|(name, _)| name.len() != 4) {
        return Err(Error::refused(format!("the name of a font's feature has four letters, not {bad:?}")));
    }
    let scripts = [name, "DFLT", "dflt", "latn"];
    let language = shaping.language.as_deref();
    let rules = |tag| -> Result<Option<Layout>> {
        face.optional(tag)?.map(|table| Layout::new(table, &scripts, language, face.place())).transpose()
    };
    let substitute = rules("GSUB")?.map(Substitute);
    let places = rules("GPOS")?;
    let marked = match &places {
        Some(places) => places.feature("mark")?.is_some(),
        None => false,
    };

    let characters = characters(face, run, marked);
    let joins = characters
        .iter()
        .any(|&(character, _)| !matches!(joining(character), Joining::No | Joining::Passed | Joining::Causing));
    let has = |name: &str| -> Result<bool> {
        Ok(match &substitute {
            Some(rules) => rules.0.feature(name)?.is_some(),
            None => false,
        })
    };
    // Without rules for joined letters a font may still have a character for each form.
    let by_character = joins && !(has("fina")? || has("medi")? || has("init")?);
    let mut slots = Vec::with_capacity(characters.len());
    for (character, from) in characters {
        slots.push(slot(face, run, character, from, joins, by_character)?);
    }
    let mut line = Line::new(slots, Kinds::read(face.optional("GDEF")?)?)?;
    if let Some(rules) = &substitute {
        change(rules, &mut line, run, joins)?;
    }
    if run.down {
        return below(face, places, line, run);
    }
    for slot in &mut line.slots {
        slot.advance = if slot.unseen { 0.0 } else { face.advance(slot.glyph)? };
    }
    put(face, places, &mut line, run, marked)?;
    let right_to_left = run.right_to_left;
    if right_to_left {
        line.slots.reverse();
    }
    let seen = line.slots.iter().filter(|slot| !slot.unseen);
    Ok(seen
        .map(|slot| Set {
            glyph: slot.glyph,
            advance: slot.advance,
            shift: slot.shift,
            from: slot.from,
            sits: slot.class == MARK || slot.on.is_some(),
        })
        .collect())
}

/// The characters of a stretch as the font can show them.
fn characters(face: &Face, run: &Run, marked: bool) -> Vec<normal::Known> {
    let text: Vec<normal::Known> = (run.from..run.to).map(|at| (run.text[at], at)).collect();
    normal::settled(&text, |character| face.glyph(character).is_some(), marked)
}

/// The letter that shows a character at first.
fn slot(face: &Face, run: &Run, character: char, from: usize, joins: bool, by_character: bool) -> Result<Slot> {
    let mut wants = ALL;
    let mut shown = character;
    if run.right_to_left {
        match mirrored(character) {
            Some(other) if face.glyph(other).is_some() => shown = other,
            Some(_) => wants |= TURNED,
            None => {}
        }
    }
    wants |= match character {
        '\u{1100}'..='\u{115F}' | '\u{A960}'..='\u{A97C}' => FIRST,
        '\u{1160}'..='\u{11A7}' | '\u{D7B0}'..='\u{D7C6}' => VOWEL,
        '\u{11A8}'..='\u{11FF}' | '\u{D7CB}'..='\u{D7FB}' => LAST,
        _ => 0,
    };
    if joins && !run.down {
        let form = joined::form(run.text, from);
        wants |= form;
        if by_character && form != 0 {
            shown = formed(face, character, form)?;
        }
    }
    let glyph = match face.glyph(shown) {
        Some(glyph) => glyph,
        // It is left out again, unless the font's rules put something there.
        None if is_unseen(character) => 0,
        None => return Err(Error::refused(format!("the font has no letter for {:?}", run.text[from]))),
    };
    Ok(Slot {
        glyph,
        character,
        from,
        wants,
        class: 0,
        kind: 0,
        unseen: false,
        family: 0,
        part: 0,
        parts: 0,
        split: false,
        advance: 0.0,
        shift: Vec2::ZERO,
        on: None,
        hung: None,
    })
}

/// The character that shows a joined letter in its form, for a font without rules for it.
fn formed(face: &Face, character: char, form: u32) -> Result<char> {
    let number = match form {
        joined::ISOL => return Ok(character),
        joined::FINA | joined::FIN2 | joined::FIN3 => 1,
        joined::INIT => 2,
        _ => 3,
    };
    // A letter that only joins to the right has no other forms.
    let found = unicode::form(character, number).filter(|&found| face.glyph(found).is_some());
    found.ok_or_else(|| Error::refused(format!("the font doesn't say how {character:?} joins the letters beside it")))
}

/// Puts other letters into the line, in the order of the features.
fn change(rules: &Substitute, line: &mut Line, run: &Run, joins: bool) -> Result<()> {
    let shaping = run.shaping;
    let own = |name: &str, usual: bool| (name.to_string(), ALL, wanted(shaping, name, usual));
    let one = |name: &str, bit: u32| (name.to_string(), bit, 1);
    let always = ALWAYS.map(|name| own(name, true));
    let usual = USUAL.map(|name| own(name, shaping.ligatures || name == "rclt" || name == "calt"));
    let mut stages = vec![vec![one("rvrn", ALL)]];
    let mut first = if run.right_to_left {
        vec![one("rtla", ALL), one("rtlm", TURNED)]
    } else {
        vec![one("ltra", ALL), one("ltrm", ALL)]
    };
    let named = |name: &str| {
        let forms = FORMS.iter().any(|&(form, _)| form == name);
        forms || PLACES.contains(&name) || ALWAYS.contains(&name) || USUAL.contains(&name) || name == "kern"
    };
    let more = shaping.features.iter().filter(|(name, _)| !named(name)).map(|(name, _)| own(name, false));
    let mut more: Vec<_> = more.collect();
    more.dedup();
    let [ccmp, locl, rlig] = always;
    let [calt, clig, liga, rclt] = usual;
    if run.down {
        first.push(one(if rules.0.feature("vrt2")?.is_some() { "vrt2" } else { "vert" }, ALL));
    }
    if joins {
        first.extend([ccmp, locl]);
        stages.push(first);
        stages.extend(FORMS.map(|(name, bit)| vec![one(name, bit)]));
        stages.extend([vec![rlig], vec![calt]]);
        let mut last = vec![rclt, clig, liga, one("mset", ALL)];
        last.extend(more);
        stages.push(last);
    } else {
        first.extend([ccmp, locl, rlig, clig, liga, rclt]);
        let hangul = line.slots.iter().any(|slot| slot.wants & (FIRST | VOWEL | LAST) != 0);
        if hangul {
            first.extend([one("ljmo", FIRST), one("vjmo", VOWEL), one("tjmo", LAST)]);
        } else {
            first.push(calt);
        }
        first.extend(more);
        stages.push(first);
    }
    for (number, stage) in stages.iter().enumerate() {
        let required = if number == 0 { rules.0.required()? } else { Vec::new() };
        for (lookup, call) in calls(&rules.0, stage, required)? {
            rules.run(line, lookup, call)?;
        }
    }
    Ok(())
}

/// The lists of rules behind some features, each once, in the order of the font.
fn calls(layout: &Layout, features: &[(String, u32, u32)], required: Vec<usize>) -> Result<Vec<(usize, Call)>> {
    let mut calls: Vec<(usize, Call)> = Vec::new();
    let mut add = |lookup: usize, wants: u32, choice: u32| match calls.iter_mut().find(|(known, _)| *known == lookup) {
        Some((_, call)) => (call.wants, call.choice) = (call.wants | wants, call.choice.max(choice)),
        None => calls.push((lookup, Call { depth: 0, wants, choice })),
    };
    for lookup in required {
        add(lookup, ALL, 1);
    }
    for (name, wants, value) in features {
        if *value > 0 {
            for lookup in layout.feature(name)?.unwrap_or_default() {
                add(lookup, *wants, *value);
            }
        }
    }
    calls.sort_by_key(|&(lookup, _)| lookup);
    Ok(calls)
}

/// Gives the letters their places beside each other.
fn put(face: &Face, places: Option<Layout>, line: &mut Line, run: &Run, marked: bool) -> Result<()> {
    let kerning = wanted(run.shaping, "kern", run.shaping.kerning) > 0;
    let pairs_name = if run.down { "vkrn" } else { "kern" };
    let mut has_pairs = false;
    if let Some(layout) = places {
        has_pairs = layout.feature(pairs_name)?.is_some();
        let mut features: Vec<_> = PLACES.map(|name| (name.to_string(), ALL, wanted(run.shaping, name, true))).to_vec();
        if run.down {
            features.clear();
        }
        features.push((pairs_name.to_string(), ALL, u32::from(kerning)));
        let more = run.shaping.features.iter().filter(|(name, _)| !PLACES.contains(&name.as_str()) && name != "kern");
        features.extend(more.map(|(name, _)| (name.clone(), ALL, wanted(run.shaping, name, false))));
        let required = layout.required()?;
        let calls = calls(&layout, &features, required)?;
        let store = store(face)?;
        let vary = |outer: u16, inner: u16| match &store {
            Some(store) => store.delta(outer, inner, face.place()),
            None => Ok(0.0),
        };
        let position = Position { layout, vary: &vary, right_to_left: run.right_to_left, down: run.down };
        for (lookup, call) in calls {
            position.run(line, lookup, call)?;
        }
    }
    if run.down {
        return Ok(());
    }
    if kerning && !has_pairs {
        if face.kerning.contextual {
            return Err(missing("the font's table 'kern' has rules for whole words (format 1)".to_string()));
        }
        pairs(face, line, run.right_to_left);
    }
    for at in 0..line.slots.len() {
        let slot = &line.slots[at];
        if slot.class != MARK || slot.unseen {
            continue;
        }
        if !marked && is_mark(slot.character) && at > 0 && !drawn_back(face, slot)? {
            let text = format!("the font doesn't say where the accent {:?} goes", slot.character);
            return Err(Error::refused(text));
        }
        line.slots[at].advance = 0.0;
    }
    settle(line, run.right_to_left);
    Ok(())
}

/// Whether an accent without a width is drawn where the letter before it ends, so that it needs no rule.
fn drawn_back(face: &Face, slot: &Slot) -> Result<bool> {
    let box_ = face.outline(slot.glyph)?.bounds();
    Ok(slot.advance == 0.0 && box_.is_none_or(|(low, high)| low.x + high.x <= 0.0) || slot.on.is_some())
}

/// The pairs of table 'kern', for a font whose newer table has none. Accents in between don't count.
fn pairs(face: &Face, line: &mut Line, right_to_left: bool) {
    let mut last: Option<usize> = None;
    for at in 0..line.slots.len() {
        if line.slots[at].class == MARK || line.slots[at].unseen {
            continue;
        }
        if let Some(before) = last {
            let (left, right) = if right_to_left { (at, before) } else { (before, at) };
            line.slots[left].advance += face.kerning(line.slots[left].glyph, line.slots[right].glyph);
        }
        last = Some(at);
    }
}

/// The changes of numbers in 'GPOS' at the places of a variable font. They lie in table 'GDEF' from version 1.3 on.
fn store(face: &Face) -> Result<Option<Store<'_>>> {
    let Some(gdef) = face.optional("GDEF")? else { return Ok(None) };
    if face.place().is_empty() || gdef.u16(2)? < 3 || gdef.u32(14)? == 0 {
        return Ok(None);
    }
    Store::read(gdef.from(gdef.u32(14)? as usize)?).map(Some)
}

/// The letters of a line that runs downwards. A font without measures for that gets a square for each letter: as high as
/// ascent and descent together, with the drawn letter in its middle.
fn below(face: &Face, places: Option<Layout>, mut line: Line, run: &Run) -> Result<Vec<Set>> {
    if line.slots.iter().any(|slot| slot.class == MARK && !slot.unseen) {
        return Err(missing("an accent on letters that stand below each other".to_string()));
    }
    let measures = face.measures();
    let height = measures.ascent + measures.descent;
    for slot in &mut line.slots {
        if slot.unseen {
            continue;
        }
        slot.advance = face.advance_down(slot.glyph)?.unwrap_or(height);
        let origin = match face.top_origin(slot.glyph)? {
            Some(origin) => origin,
            None => {
                let drawn = face.outline(slot.glyph)?.bounds();
                let top = (drawn.map_or(0.0, |(low, high)| low.y + high.y) + height) / 2.0;
                Vec2::new(face.advance(slot.glyph)? / 2.0, top)
            }
        };
        slot.shift = Vec2::ZERO - origin;
    }
    put(face, places, &mut line, run, true)?;
    let seen = line.slots.iter().filter(|slot| !slot.unseen);
    Ok(seen
        .map(|slot| Set { glyph: slot.glyph, advance: slot.advance, shift: slot.shift, from: slot.from, sits: false })
        .collect())
}
