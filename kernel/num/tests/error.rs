// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The kinds of errors: which of them say something about the design, and which only about this program.

use num::{Error, Fault};

/// A caller goes on after `Refused`. After an error that is counted here nothing that it makes is complete.
#[test]
fn missing_and_limit_say_nothing_about_the_design() {
    let lacks = |error: Error| error.fault.lacks_answer();
    assert!(lacks(Error::missing("a loft with rails", "feature")) && lacks(Error::limit("too many triangles")));
    for error in [Error::refused("no"), Error::argument("no"), Error::name("no"), Error::broken("no")] {
        assert!(!lacks(error.clone()), "{error:?}");
    }
}

#[test]
fn a_limit_says_in_its_text_whose_it_is() {
    let error = Error::limit(format!("a radius of {} mm", 2e9));
    assert_eq!(
        (error.fault, error.text.as_str()),
        (Fault::Limit, "a radius of 2000000000 mm (a limit of this program)")
    );
}
