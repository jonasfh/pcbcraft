//! Registry of [`Project`] and [`Board`] fields used by design diff and its field audit.
//!
//! Each field is declared once; the macro emits exhaustive destructuring for compile-time
//! coverage, compared and excluded name lists, and partition checks for the audit test.
use pcbcraft_doc::{Board, Project};
use std::collections::BTreeSet;

macro_rules! design_diff_fields {
    (
        struct $struct:ident
        touch $touch_fn:ident ($param:ident)
        compared const $compared_const:ident
        excluded const $excluded_const:ident
        all const $all_const:ident
        partition $partition_fn:ident ($partition_label:literal)
        fields {
            $($field:ident : $kind:ident $(, $reason:literal)?),* $(,)?
        }
    ) => {
        design_diff_fields! { @touch $struct, $touch_fn, $param, $($field),* }
        design_diff_fields! { @compared const $compared_const, $( $field : $kind ),* }
        design_diff_fields! { @excluded const $excluded_const, $( $field : $kind $(, $reason)? ),* }
        design_diff_fields! { @all const $all_const, $($field),* }
        design_diff_fields! { @partition_check $partition_fn, $partition_label, $all_const, $compared_const, $excluded_const, $( $field : $kind ),* }
    };

    (@touch $struct:ident, $touch_fn:ident, $param:ident, $($field:ident),* $(,)?) => {
        pub(crate) fn $touch_fn($param: &$struct) {
            let $struct { $($field,)* } = $param;
            let _ = ($($field,)*);
        }
    };

    (@compared const $name:ident, $( $field:ident : $kind:ident ),* $(,)?) => {
        pub(crate) const $name: &[&str] = &[
            design_diff_fields! { @compared_elems $( $field : $kind ),* }
        ];
    };
    (@compared_elems) => {};
    (@compared_elems $field:ident : compared $(, $tail:tt)*) => {
        stringify!($field),
        design_diff_fields! { @compared_elems $($tail)* }
    };
    (@compared_elems $field:ident : excluded $(, $reason:literal)? $(, $tail:tt)*) => {
        design_diff_fields! { @compared_elems $($tail)* }
    };
    (@compared_elems $field:ident : nested $(, $tail:tt)*) => {
        design_diff_fields! { @compared_elems $($tail)* }
    };

    (@excluded const $name:ident, $( $field:ident : $kind:ident $(, $reason:literal)? ),* $(,)?) => {
        pub(crate) const $name: &[(&str, &str)] = &[
            design_diff_fields! { @excluded_elems $( $field : $kind $(, $reason)? ),* }
        ];
    };
    (@excluded_elems) => {};
    (@excluded_elems $field:ident : excluded, $reason:literal $(, $tail:tt)*) => {
        (stringify!($field), $reason),
        design_diff_fields! { @excluded_elems $($tail)* }
    };
    (@excluded_elems $field:ident : compared $(, $tail:tt)*) => {
        design_diff_fields! { @excluded_elems $($tail)* }
    };
    (@excluded_elems $field:ident : nested $(, $tail:tt)*) => {
        design_diff_fields! { @excluded_elems $($tail)* }
    };

    (@all const $name:ident, $($field:ident),* $(,)?) => {
        pub(crate) const $name: &[&str] = &[ $( stringify!($field) ),* ];
    };

    (@partition_check $partition_fn:ident, $partition_label:literal, $all:ident, $compared:ident, $excluded:ident, $( $field:ident : $kind:ident ),* $(,)?) => {
        pub(crate) fn $partition_fn() {
            let stringify_struct = $partition_label;
            let all: BTreeSet<&str> = $all.iter().copied().collect();
            assert_eq!(
                all.len(),
                $all.len(),
                "{stringify_struct}: duplicate field name in registry"
            );
            let mut compared_set = BTreeSet::new();
            for name in $compared {
                assert!(
                    all.contains(name),
                    "{stringify_struct}: compared field {name} is not in the registry"
                );
                assert!(
                    compared_set.insert(*name),
                    "{stringify_struct}: compared field {name} listed twice"
                );
            }
            let mut excluded_set = BTreeSet::new();
            for (name, reason) in $excluded {
                assert!(
                    !reason.is_empty(),
                    "{stringify_struct}: excluded field {name} needs a reason"
                );
                assert!(
                    all.contains(name),
                    "{stringify_struct}: excluded field {name} is not in the registry"
                );
                assert!(
                    excluded_set.insert(*name),
                    "{stringify_struct}: excluded field {name} listed twice"
                );
            }
            let nested: BTreeSet<&str> = design_diff_fields! { @nested_names $( $field : $kind ),* };
            for name in &nested {
                assert!(
                    all.contains(name),
                    "{stringify_struct}: nested field {name} is not in the registry"
                );
            }
            for name in all {
                let in_compared = compared_set.contains(name);
                let in_excluded = excluded_set.contains(name);
                let in_nested = nested.contains(name);
                assert!(
                    in_compared as u8 + in_excluded as u8 + in_nested as u8 == 1,
                    "{stringify_struct}: field {name} must be compared, excluded, or nested exactly once"
                );
            }
        }
    };
    (@nested_names $( $field:ident : $kind:ident ),* $(,)?) => {
        {
            let mut set = BTreeSet::new();
            $( design_diff_fields! { @insert_nested set, $field, $kind } )*
            set
        }
    };
    (@insert_nested $set:ident, $field:ident, nested) => {
        let _ = $set.insert(stringify!($field));
    };
    (@insert_nested $set:ident, $field:ident, $other:ident) => {};
}

design_diff_fields! {
    struct Project
    touch project_diff_touch_fields(project)
    compared const COMPARED_PROJECT_FIELDS
    excluded const PROJECT_DIFF_EXCLUDED_FIELDS
    all const ALL_PROJECT_FIELD_NAMES
    partition assert_project_field_registry ("Project")
    fields {
        format: excluded, "file format marker, not schematic or board geometry",
        version: excluded, "file format version number, not editable design content",
        layer_naming: excluded, "stackup naming marker on save, not a design setting",
        name: compared,
        unit: compared,
        components: compared,
        nets: compared,
        net_classes: compared,
        class_pairs: compared,
        sheets: compared,
        root_sheet_name: compared,
        page_settings: compared,
        ports: compared,
        schematic_pages: compared,
        sheet_instances: compared,
        bom_fields: compared,
        manufacturers: compared,
        compliance_settings: compared,
        compliance_mutes: compared,
        export_trade: compared,
        drawing_frame: compared,
        files: compared,
        reference_images: compared,
        variants: compared,
        graphic_groups: compared,
        object_groups: compared,
        locked_objects: compared,
        output_jobs: compared,
        artifacts: compared,
        packages: compared,
        package_runs: compared,
        panel: compared,
        custom_checks: compared,
        probes: compared,
        pin_matrix: compared,
        reroute_parts: compared,
        meta: compared,
        decoupling: compared,
        parameters: compared,
        bindings: compared,
        constraints: compared,
        esd_max_distance_mm: compared,
        stitch_distance_mm: compared,
        crosstalk_gap_widths: compared,
        crosstalk_edge_fraction: compared,
        rule_severity: compared,
        rule_exclusions: compared,
        rule_regions: compared,
        companion_rules: compared,
        part_links: compared,
        library_table: compared,
        padstacks: compared,
        machine_profiles: compared,
        wires: compared,
        drawn_wires: compared,
        graphics: compared,
        labels: compared,
        no_connects: compared,
        board: nested,
        library: compared,
        auto_sync: compared,
        board_only: compared,
        collab_seq: excluded, "collaboration sequence metadata, not design geometry",
    }
}

design_diff_fields! {
    struct Board
    touch board_diff_touch_fields(board)
    compared const COMPARED_BOARD_FIELDS
    excluded const BOARD_DIFF_EXCLUDED_FIELDS
    all const ALL_BOARD_FIELD_NAMES
    partition assert_board_field_registry ("Board")
    fields {
        width: compared,
        height: compared,
        thickness: compared,
        clearance: compared,
        track_width: compared,
        rules: compared,
        finish: compared,
        er: compared,
        drill_origin: compared,
        via_covering_default: compared,
        layer_records: compared,
        copper_layer_roles: compared,
        via_spans: compared,
        machining: compared,
        conformal_coat_keepout: compared,
        pair_rules: compared,
        diff_pairs: compared,
        length_groups: compared,
        rule_areas: compared,
        outline: compared,
        outline_arcs: compared,
        layer_shapes: compared,
        footprints: compared,
        tracks: compared,
        vias: compared,
        fiducials: compared,
        netties: compared,
        holes: compared,
        datums: compared,
        enclosure: compared,
        user_layers: compared,
        zones: compared,
        cutouts: compared,
        texts: compared,
        preserved: excluded, "verbatim import subtrees kept for export round-trip",
    }
}

/// Fields omitted from `project_diff`, with a short reason (field audit test).
pub(crate) fn design_diff_excluded_fields() -> impl Iterator<Item = (&'static str, &'static str)> {
    PROJECT_DIFF_EXCLUDED_FIELDS
        .iter()
        .copied()
        .chain(BOARD_DIFF_EXCLUDED_FIELDS.iter().copied())
}

pub(crate) fn assert_design_diff_field_registries() {
    assert_project_field_registry();
    assert_board_field_registry();
    let merged = design_diff_excluded_fields().count();
    assert_eq!(
        merged,
        PROJECT_DIFF_EXCLUDED_FIELDS.len() + BOARD_DIFF_EXCLUDED_FIELDS.len()
    );
}
