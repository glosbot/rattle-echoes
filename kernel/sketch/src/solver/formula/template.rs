// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Texts with values in them: `Width {width:.2} mm`.

use num::{Error, Result};

use super::quantity::{Quantity, Unit, suffix};

/// The most decimals a value can be written with.
const MAX_DECIMALS: usize = 15;

/// Decimals when the braces name none; zeros at the end are then left out.
const DEFAULT_DECIMALS: usize = 6;

/// Puts `values` into `template`. Inside braces stands any formula, then optionally `:.N` for N decimals (0 to 15),
/// then optionally `:unit`, as in `{d0:.1:in}`. Without a unit lengths are written in millimetres and angles in degrees;
/// no unit sign is added. Without `:.N` at most six decimals are written and no zeros at the end. `{{` and `}}` are
/// braces. A single brace without its partner is refused.
pub fn text(template: &str, values: &[(String, Quantity)]) -> Result<String> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(at) = rest.find(['{', '}']) {
        out.push_str(&rest[..at]);
        let brace = &rest[at..at + 1];
        let after = &rest[at + 1..];
        if after.starts_with(brace) {
            out.push_str(brace);
            rest = &after[1..];
            continue;
        }
        if brace == "}" {
            return Err(Error::refused("a '}' without '{': write '}}' for a brace"));
        }
        let end = match after.find(['{', '}']) {
            Some(end) if after[end..].starts_with('}') => end,
            _ => return Err(Error::refused("a '{' is not closed: write '{{' for a brace")),
        };
        out.push_str(&field(&after[..end], values)?);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// What stands between one pair of braces.
fn field(inside: &str, values: &[(String, Quantity)]) -> Result<String> {
    let mut parts = inside.split(':');
    let formula = parts.next().unwrap_or("");
    let mut next = parts.next();
    let mut decimals = None;
    if let Some(digits) = next.and_then(|p| p.trim().strip_prefix('.')) {
        match digits.parse::<usize>() {
            Ok(n) if n <= MAX_DECIMALS => decimals = Some(n),
            _ => return Err(Error::refused(format!("decimals are .0 to .{MAX_DECIMALS}, not .{digits}"))),
        }
        next = parts.next();
    }
    let unit = next.map(str::trim);
    if parts.next().is_some() {
        return Err(Error::refused(format!("too many ':' in {{{inside}}}")));
    }
    let q = super::evaluate(formula, values)?;
    let value = match unit {
        None => q.shown(),
        Some(name) => match suffix(name) {
            Some((factor, Unit::LENGTH)) => q.length()? / factor,
            Some((factor, _)) => q.angle()? / factor,
            None => return Err(Error::refused(format!("there is no unit called '{name}'"))),
        },
    };
    if !value.is_finite() {
        return Err(Error::refused("a result is not a finite number"));
    }
    let mut out = format!("{value:.*}", decimals.unwrap_or(DEFAULT_DECIMALS));
    if decimals.is_none() && out.contains('.') {
        out = out.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    // No "-0.00": a value that is written as zero has no sign.
    if out.starts_with('-') && out.bytes().all(|b| matches!(b, b'-' | b'0' | b'.')) {
        out.remove(0);
    }
    Ok(out)
}
