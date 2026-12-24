//! Upstream: jackalope/jackalope tests/Jackalope/NodeType/PropertyDefinitionTemplateTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_phpcr_phpcr::PropertyType;
use php2rs_phpcr_phpcr::node_type::NodeTypeManagerInterface;
use php2rs_phpcr_phpcr::version::OnParentVersionAction;

use crate::support::node_type_manager;

#[test]
fn testCreatePropertyDefinitionTemplateEmpty() {
    let manager = node_type_manager();
    let template = manager.create_property_definition_template().unwrap();

    // is empty as defined by doc
    assert_eq!(template.get_name(), None);
    assert!(!template.is_auto_created());
    assert!(!template.is_mandatory());
    assert_eq!(
        template.get_on_parent_version(),
        OnParentVersionAction::COPY
    );
    assert!(!template.is_protected());
    assert_eq!(template.get_required_type(), PropertyType::STRING);
    assert_eq!(template.get_value_constraints(), Some(Vec::new()));
    assert_eq!(template.get_default_values().unwrap(), [Value::Null; 0]);
    assert!(!template.is_multiple());
    assert!(!template.is_full_text_searchable());
    assert!(!template.is_query_orderable());
}
