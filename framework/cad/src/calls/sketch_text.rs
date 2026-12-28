// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Texts in a sketch.

use crate::calls::*;

classes! {
    /// How a text is laid out.
    SketchTextDefinition: Thing {}

    /// A text in a frame.
    MultiLineTextDefinition: SketchTextDefinition {
        read rectangle_lines "rectangleLines" -> Vec<SketchLine>;
    }

    SketchTexts: Thing {
        call add "add"(input: &SketchTextInput) -> SketchText;
        /// The older way, with a plain text and a height in centimetres.
        call create_input2 "createInput2"(formatted_text: &str, height: f64) -> SketchTextInput;
        /// The text is a formula: a plain text stands in quotes.
        call create_input3 "createInput3"(expression: &str, height: &ValueInput) -> SketchTextInput;
    }

    SketchText: SketchEntity {
        read definition "definition" -> SketchTextDefinition;
        read font_name "fontName" -> String;
        read text_style "textStyle" -> i64;
    }

    SketchTextInput: Thing {
        read font_name "fontName" -> String;
        set set_font_name "fontName"(font_name: &str);
        call set_as_along_path "setAsAlongPath"(
            path: &dyn Pass,
            is_above_path: bool,
            horizontal_alignment: HorizontalAlignments,
            character_spacing: f64,
        ) -> bool;
        /// Written into the box between two corners.
        call set_as_multi_line "setAsMultiLine"(
            corner_point: &dyn Pass,
            diagonal_point: &dyn Pass,
            horizontal_alignment: HorizontalAlignments,
            vertical_alignment: VerticalAlignments,
            character_spacing: f64,
        ) -> bool;
        read text_style "textStyle" -> i64;
        set set_text_style "textStyle"(text_style: i64);
    }
}
