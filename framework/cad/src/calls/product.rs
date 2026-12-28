// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The design with its history and its attributes.

use crate::calls::*;

classes! {
    /// Places of parts that were kept in the history.
    Snapshots: Thing {
        call add "add"() -> Snapshot;
        read has_pending_snapshot "hasPendingSnapshot" -> bool;
    }

    Snapshot: Thing {}

    Design: Product {
        read all_components "allComponents" -> Components;
        /// The room that bodies take up twice.
        call analyze_interference "analyzeInterference"(input: &InterferenceInput) -> InterferenceResults;
        read appearances "appearances" -> Appearances;
        call compute_all "computeAll"() -> bool;
        call create_interference_input "createInterferenceInput"(entities: &ObjectCollection) -> InterferenceInput;
        read design_intent "designIntent" -> DesignIntentTypes;
        set set_design_intent "designIntent"(design_intent: DesignIntentTypes);
        /// For designs that write the number itself.
        set set_design_intent_number "designIntent"(number: i64);
        /// Whether there is a history. Setting it to direct throws the history away.
        read design_type "designType" -> DesignTypes;
        set set_design_type "designType"(design_type: DesignTypes);
        read export_manager "exportManager" -> ExportManager;
        /// The things that a token of an earlier visit stands for. Several when a face was split since then.
        call find_entity_by_token "findEntityByToken"(entity_token: &str) -> Vec<Thing>;
        read materials "materials" -> Materials;
        read root_component "rootComponent" -> Component;
        read snapshots "snapshots" -> Snapshots;
        read timeline "timeline" -> Timeline;
        read user_parameters "userParameters" -> UserParameters;
    }

    /// Texts that a model keeps on a thing, by group and name.
    Attributes: Thing {
        /// An attribute that is already there gets the new text.
        call add "add"(group_name: &str, name: &str, value: &str) -> Attribute;
        read count "count" -> usize;
        call item "item"(index: usize) -> Attribute;
        call item_by_name "itemByName"(group_name: &str, name: &str) -> Option<Attribute>;
    }

    Attribute: Thing {
        read name "name" -> String;
        read value "value" -> String;
        set set_value "value"(value: &str);
    }

    /// The history, step by step.
    Timeline: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> TimelineObject;
        /// Steps before this number are done. `count` is the end.
        read marker_position "markerPosition" -> i64;
        read timeline_groups "timelineGroups" -> TimelineGroups;
    }

    TimelineObject: Thing {
        /// The feature, sketch or plane that this step made.
        read entity "entity" -> Option<Thing>;
        read index "index" -> i64;
        read name "name" -> String;
        set set_name "name"(name: &str);
        read parent_group "parentGroup" -> Option<TimelineGroup>;
    }

    TimelineGroups: Thing {
        /// Puts the steps from one number to another, both included, into a group.
        call add "add"(start_index: i64, end_index: i64) -> TimelineGroup;
        read count "count" -> usize;
        call item "item"(index: usize) -> TimelineGroup;
    }

    TimelineGroup: TimelineObject {
        read count "count" -> i64;
        read is_collapsed "isCollapsed" -> bool;
        set set_is_collapsed "isCollapsed"(is_collapsed: bool);
    }
}
