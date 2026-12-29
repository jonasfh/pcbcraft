//! End-to-end stories: each `a_newcomer_*` test drives the real window like a
//! first-time user. One file per area; helpers live in `support`.

pub(crate) mod support;

#[cfg(test)]
mod a11y_gate;
#[cfg(test)]
mod acute_corner_drc;
#[cfg(test)]
mod add_tool_preview;
#[cfg(test)]
mod analyze;
#[cfg(test)]
mod artifact_rows;
#[cfg(test)]
mod artifacts;
#[cfg(test)]
mod aside_widths;
#[cfg(test)]
mod assistant;
#[cfg(test)]
mod assistant_browser;
pub(crate) mod audit;
#[cfg(test)]
mod board;
#[cfg(test)]
mod board3d;
#[cfg(test)]
mod board_labels;
#[cfg(test)]
mod board_shape;
#[cfg(test)]
mod board_side;
#[cfg(test)]
mod bom_flavours;
#[cfg(test)]
mod bottom_sheet;
#[cfg(test)]
mod browser_limits;
#[cfg(test)]
mod builds;
#[cfg(test)]
mod capture_sheet;
#[cfg(test)]
mod checks;
#[cfg(test)]
mod cloud;
#[cfg(test)]
mod collab;
#[cfg(test)]
mod common_pins;
#[cfg(test)]
mod compare;
#[cfg(test)]
mod connector_series;
#[cfg(test)]
mod context_menus;
#[cfg(test)]
mod copper_layers;
#[cfg(test)]
mod cutout_holes;
#[cfg(test)]
mod cutout_shapes;
#[cfg(test)]
mod datasheet;
#[cfg(test)]
mod datasheet_browser;
#[cfg(not(target_arch = "wasm32"))]
#[cfg(test)]
mod digikey;
#[cfg(test)]
mod distributor_place;
#[cfg(test)]
mod drag_items;
#[cfg(test)]
mod drill_table;
#[cfg(test)]
mod editing;
#[cfg(test)]
mod export;

#[cfg(test)]
mod export_packages;

#[cfg(test)]
mod a_newcomer_types_a_rise_time_in_nanoseconds;
#[cfg(test)]
mod bipolar_cards;
#[cfg(test)]
mod fiber_laser;
#[cfg(test)]
mod files_home;
#[cfg(test)]
mod files_shape;
#[cfg(test)]
mod findings_counts;
#[cfg(test)]
mod footer;
#[cfg(test)]
mod glyphs;
#[cfg(test)]
mod header_cards;
#[cfg(test)]
mod hide_board;
#[cfg(test)]
mod hide_layer;
#[cfg(test)]
mod i18n;
#[cfg(test)]
mod images;
#[cfg(test)]
mod impedance_target;
#[cfg(test)]
mod import_dialog;
#[cfg(test)]
mod keymap;
#[cfg(test)]
mod layer_shape;
#[cfg(test)]
mod layers;
#[cfg(test)]
mod layout;
#[cfg(test)]
mod led_tvs_cards;
#[cfg(test)]
mod library;
#[cfg(test)]
mod library_browser;
#[cfg(test)]
mod library_cad;
#[cfg(test)]
mod library_datasheet;
#[cfg(test)]
mod library_dock;
#[cfg(test)]
mod library_drop;
#[cfg(test)]
mod library_online_update;
#[cfg(test)]
mod library_part_3d;
#[cfg(test)]
mod library_real_part;
#[cfg(test)]
mod library_sources;
#[cfg(test)]
mod library_workspace;
#[cfg(test)]
mod machine_library;
#[cfg(test)]
mod minimap;
#[cfg(test)]
mod modifiers;
#[cfg(test)]
mod net_class_si;
#[cfg(test)]
mod nets;
#[cfg(test)]
mod network_cards;
#[cfg(test)]
mod online;
#[cfg(test)]
mod outline_arcs;
#[cfg(test)]
mod pads;
#[cfg(test)]
mod pairs;
#[cfg(test)]
mod part_listing;
#[cfg(test)]
mod parts_table;
#[cfg(test)]
mod passive_cards;
#[cfg(test)]
mod pick_covered;
#[cfg(test)]
mod pin_map;
#[cfg(test)]
mod plot_viewer_layout;
#[cfg(test)]
mod plugins_panel;
#[cfg(test)]
mod pnp_machine;
#[cfg(test)]
mod polar_cap_cards;
#[cfg(test)]
mod pours;
#[cfg(test)]
mod preferences;
#[cfg(test)]
mod probes;
#[cfg(test)]
mod project_settings;
#[cfg(test)]
mod protocol_template;
#[cfg(test)]
mod rename_part;
#[cfg(test)]
mod route_drag;
#[cfg(test)]
mod rules;
#[cfg(test)]
mod rules_dialog;
#[cfg(test)]
mod samtec_cards;
#[cfg(test)]
mod samtec_manufacturer;
#[cfg(test)]
mod samtec_partnumber;
#[cfg(test)]
mod schematic_add;
#[cfg(test)]
mod schematic_label_edit;
#[cfg(test)]
mod schematic_labels;
#[cfg(test)]
mod schematic_new_page;
#[cfg(test)]
mod schematic_page_scope;
#[cfg(test)]
mod schematic_pages;
#[cfg(test)]
mod schematic_power_port_move;
#[cfg(test)]
mod schematic_selection_outline;
#[cfg(test)]
mod schematic_symbols;
#[cfg(test)]
mod schematic_wire_follow;
#[cfg(test)]
mod schematic_wire_reconnect;
#[cfg(test)]
mod selection;
#[cfg(test)]
mod settings;
#[cfg(test)]
mod settings_freeze;
#[cfg(test)]
mod sheet_rows;
#[cfg(test)]
mod shell;
#[cfg(test)]
mod showcase;
#[cfg(test)]
mod showcase_schematic_layout;
#[cfg(test)]
mod silk_visibility;
#[cfg(test)]
mod sim;
#[cfg(test)]
mod sourcing;
#[cfg(test)]
mod symbol_body;
#[cfg(test)]
mod test_point_cards;
#[cfg(test)]
mod timing_cards;
#[cfg(test)]
mod toolbar;
#[cfg(test)]
mod tours;
#[cfg(test)]
mod tours_progress;
#[cfg(test)]
mod tours_replay;
#[cfg(test)]
mod track_follow;
#[cfg(test)]
mod track_round_corners;
#[cfg(test)]
mod tree_rows;
#[cfg(test)]
mod type_scale_audit;
#[cfg(test)]
mod ui_kit_rows;
#[cfg(test)]
mod via_backdrill;
#[cfg(test)]
mod via_covering;
#[cfg(test)]
mod vias;
#[cfg(test)]
mod view_side;
#[cfg(test)]
mod web_library;
#[cfg(test)]
mod webfs;
#[cfg(test)]
mod wire_canvas;
#[cfg(test)]
mod workbench;
