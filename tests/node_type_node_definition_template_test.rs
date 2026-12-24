//! Upstream: jackalope/jackalope tests/Jackalope/NodeType/NodeDefinitionTemplateTest.php

use php2rs_phpcr_phpcr::node_type::NodeTypeManagerInterface;
use php2rs_phpcr_phpcr::version::OnParentVersionAction;

use crate::support::node_type_manager;

#[test]
fn testCreateNodeDefinitionTemplateEmpty() {
    let manager = node_type_manager();
    let template = manager.create_node_definition_template().unwrap();

    // is empty as defined by doc
    assert_eq!(template.get_name(), None);
    assert!(!template.is_auto_created());
    assert!(!template.is_mandatory());
    assert_eq!(
        template.get_on_parent_version(),
        OnParentVersionAction::COPY
    );
    assert!(!template.is_protected());
    assert_eq!(template.get_required_primary_type_names(), None);
    assert_eq!(template.get_default_primary_type_name(), None);
    assert!(!template.allows_same_name_siblings());
}
