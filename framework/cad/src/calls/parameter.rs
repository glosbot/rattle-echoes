// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Parameters with a name.

use crate::calls::*;

classes! {
    /// Works out lengths and angles that are written with units.
    UnitsManager: Thing {
        /// A number of one unit in another, for example 1 `in` in `mm`.
        call convert "convert"(value_in_input_units: f64, input_units: &str, output_units: &str) -> f64;
        /// What a formula is worth, in centimetres or radians. It may quote parameters. `units` is the unit of a number
        /// without one; when it is left out, that of the design counts.
        call evaluate_expression "evaluateExpression"(expression: &str, units: Option<&str>) -> f64;
    }

    Parameter: Thing {
        read comment "comment" -> String;
        set set_comment "comment"(comment: &str);
        /// As it was typed, for example `2 mm * count`.
        read expression "expression" -> String;
        set set_expression "expression"(expression: &str);
        /// In centimetres or radians.
        read value "value" -> f64;
        set set_value "value"(value: f64);
    }

    /// The number behind one dimension or one feature.
    ModelParameter: Parameter {}

    /// A parameter that the model made itself.
    UserParameter: Parameter {}

    UserParameters: Thing {
        /// `units` says how to read a number without a unit; `''` stands for a count.
        call add "add"(name: &str, value: &ValueInput, units: &str, comment: &str) -> UserParameter;
        call item_by_name "itemByName"(name: &str) -> Option<UserParameter>;
        /// `add`, or None when Fusion refuses it.
        call try_add "add"(name: &str, value: &ValueInput, units: &str, comment: &str) -> Option<UserParameter>;
    }
}
