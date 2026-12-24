//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "test code; a panic is a test failure"
)]
#![allow(non_snake_case, reason = "the test names of upstream")]

mod memory_transport;
mod observation_support;
mod scenario_support;
mod support;
mod validation_support;

mod factory_test;
mod import_export_test;
mod item_test;
mod logging_test;
mod namespace_registry_test;
mod node_path_iterator_test;
mod node_test;
mod node_type_node_definition_template_test;
mod node_type_node_processor_test;
mod node_type_node_type_definition_test;
mod node_type_node_type_manager_test;
mod node_type_node_type_template_test;
mod node_type_node_type_test;
mod node_type_node_type_xml_converter_test;
mod node_type_property_definition_template_test;
mod node_type_property_definition_test;
mod object_manager_test;
mod observation_event_filter_abs_path_test;
mod observation_event_filter_event_type_test;
mod observation_event_filter_identifiers_test;
mod observation_event_filter_node_type_test;
mod observation_event_filter_test;
mod observation_event_journal_test;
mod property_test;
mod query_qom_constraints_test;
mod query_qom_to_sql1_query_converter_test;
mod query_sql_query_test;
mod repository_test;
mod scenarios_test;
mod session_test;
mod validation_jackrabbit_path_validator_test;
mod validation_simple_path_validator_test;
mod workspace_test;
