//! Upstream: jackalope/jackalope tests/Jackalope/NodeType/NodeTypeDefinitionTest.php

use std::sync::Weak;

use php2rs_jackalope_jackalope::node_type::{NodeTypeData, NodeTypeDefinition};
use php2rs_phpcr_phpcr::PropertyType;
use php2rs_phpcr_phpcr::node_type::NodeTypeDefinitionInterface;

use crate::support::{factory, xml};

const OPERATORS: [&str; 7] = [
    "jcr.operator.equal.to",
    "jcr.operator.not.equal.to",
    "jcr.operator.greater.than",
    "jcr.operator.greater.than.or.equal.to",
    "jcr.operator.less.than",
    "jcr.operator.less.than.or.equal.to",
    "jcr.operator.like",
];

/// The definition of the two array tests, with this value for each flag.
fn definition(flag: bool) -> NodeTypeDefinition {
    let data = NodeTypeData {
        name: "test".to_owned(),
        is_abstract: flag,
        is_mixin: flag,
        is_queryable: flag,
        has_orderable_child_nodes: flag,
        primary_item_name: Some("foo".to_owned()),
        ..NodeTypeData::default()
    };
    NodeTypeDefinition::from_data(&factory(), Weak::new(), data)
}

#[test]
fn testCreateFromArray() {
    let definition = definition(true);
    assert_eq!(definition.get_name().as_deref(), Some("test"));
    assert!(definition.is_abstract());
    assert!(definition.is_mixin());
    assert!(definition.is_queryable());
    assert!(definition.has_orderable_child_nodes());
    assert_eq!(definition.get_primary_item_name().as_deref(), Some("foo"));
    assert!(
        definition.get_declared_supertype_names().is_empty(),
        "Supertypes should be empty"
    );
}

#[test]
fn testCreateFromArrayFalse() {
    let definition = definition(false);
    assert!(!definition.is_abstract());
    assert!(!definition.is_mixin());
    assert!(!definition.is_queryable());
    assert!(!definition.has_orderable_child_nodes());
}

#[test]
fn testCreateFromXml() {
    let document = xml(include_str!("data/mix_created.xml"));
    let node = document.document_element().unwrap();
    assert_eq!(document.node_name(node), "nodeType");
    let definition =
        NodeTypeDefinition::from_xml(&factory(), Weak::new(), &document, node).unwrap();

    assert_eq!(definition.get_name().as_deref(), Some("mix:created"));
    assert!(!definition.has_orderable_child_nodes());
    assert!(!definition.is_abstract());
    assert!(definition.is_mixin());
    assert!(definition.is_queryable());

    // Property assertions
    let properties = definition.get_declared_property_definitions().unwrap();
    assert_eq!(properties.len(), 2);
    for (property, (name, required_type)) in properties.iter().zip([
        ("jcr:createdBy", PropertyType::STRING),
        ("jcr:created", PropertyType::DATE),
    ]) {
        assert_eq!(property.get_name().as_deref(), Some(name));
        assert_eq!(property.get_required_type(), required_type);
        assert!(property.is_auto_created());
        assert!(!property.is_mandatory());
        assert!(!property.is_multiple());
        assert!(property.is_full_text_searchable());
        assert!(property.is_query_orderable());
        assert_eq!(property.get_available_query_operators(), OPERATORS);
    }
}
