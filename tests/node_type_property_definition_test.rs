//! Upstream: jackalope/jackalope tests/Jackalope/NodeType/PropertyDefinitionTest.php

use std::sync::{Arc, Weak};

use mockall::predicate::eq;
use php2rs_compatibility_tools::value::Value;
use php2rs_jackalope_jackalope::node_type::{
    ItemDefinitionData, PropertyDefinition, PropertyDefinitionData,
};
use php2rs_phpcr_phpcr::PropertyType;
use php2rs_phpcr_phpcr::mocks::{MockNodeType, MockNodeTypeManager};
use php2rs_phpcr_phpcr::node_type::{
    ItemDefinitionInterface, NodeTypeInterface, NodeTypeManagerInterface,
    PropertyDefinitionInterface,
};
use php2rs_phpcr_phpcr::version::OnParentVersionAction;

use crate::support::same;

fn definition(manager: &Arc<dyn NodeTypeManagerInterface>) -> PropertyDefinition {
    let data = PropertyDefinitionData {
        item: ItemDefinitionData {
            declaring_node_type: Some("nt:unstructured".to_owned()),
            name: Some("foo".to_owned()),
            is_auto_created: false,
            is_mandatory: false,
            is_protected: false,
            on_parent_version: OnParentVersionAction::COPY,
        },
        required_type: PropertyType::BINARY,
        value_constraints: Vec::new(),
        default_values: vec![Value::from("")],
        is_multiple: false,
        available_query_operators: Vec::new(),
        is_full_text_searchable: false,
        is_query_orderable: false,
    };
    PropertyDefinition::new(data, Arc::downgrade(manager))
}

#[test]
fn testCreateFromArray() {
    let manager: Arc<dyn NodeTypeManagerInterface> = Arc::new(MockNodeTypeManager::new());
    let definition = definition(&manager);
    assert_eq!(definition.get_name().as_deref(), Some("foo"));
    assert!(!definition.is_auto_created());
    assert!(!definition.is_mandatory());
    assert!(!definition.is_protected());
    assert_eq!(
        definition.get_on_parent_version(),
        OnParentVersionAction::COPY
    );
    assert_eq!(definition.get_required_type(), 2);
    assert!(!definition.is_multiple());
    assert!(!definition.is_query_orderable());
    assert!(!definition.is_full_text_searchable());
}

#[test]
fn testGetDeclaringNodeType() {
    let node_type: Arc<dyn NodeTypeInterface> = Arc::new(MockNodeType::new());
    let mut manager = MockNodeTypeManager::new();
    let answer = Arc::clone(&node_type);
    manager
        .expect_get_node_type()
        .with(eq("nt:unstructured"))
        .once()
        .returning(move |_| Ok(Arc::clone(&answer)));
    let manager: Arc<dyn NodeTypeManagerInterface> = Arc::new(manager);
    let declaring = definition(&manager).get_declaring_node_type().unwrap();
    assert!(same(&declaring.unwrap(), &node_type));
}

#[test]
fn a_definition_needs_its_manager() {
    let manager: Arc<dyn NodeTypeManagerInterface> = Arc::new(MockNodeTypeManager::new());
    let definition = definition(&manager);
    let weak: Weak<_> = Arc::downgrade(&manager);
    drop(manager);
    assert!(weak.upgrade().is_none());
    let error = definition.get_declaring_node_type().unwrap_err();
    assert_eq!(error.class, "LogicException");
}
