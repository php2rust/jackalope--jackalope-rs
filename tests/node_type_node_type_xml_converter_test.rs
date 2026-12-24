//! Upstream: jackalope/jackalope tests/Jackalope/NodeType/NodeTypeXmlConverterTest.php

use php2rs_compatibility_tools::dom::{Document, NodeId};
use php2rs_compatibility_tools::value::Value;
use php2rs_jackalope_jackalope::node_type::{
    ItemDefinitionData, NodeDefinitionData, NodeTypeData, NodeTypeXmlConverter,
    PropertyDefinitionData,
};

use crate::support::{strings, xml};

/// `getNodeTypeDOMElement()`.
fn node_type_element(document: &Document, name: &str) -> NodeId {
    let children = document.children(document.document_element().unwrap());
    let mut found = children
        .iter()
        .copied()
        .filter(|&node| document.node_name(node) == "nodeType")
        .filter(|&node| document.get_attribute(node, "name") == name);
    let node = found.next().unwrap();
    assert!(found.next().is_none(), "one element <nodeType> with {name}");
    node
}

fn convert(name: &str) -> NodeTypeData {
    let document = xml(include_str!("data/node_type_xml_converter.xml"));
    let node = node_type_element(&document, name);
    NodeTypeXmlConverter
        .get_node_type_definition_from_xml(&document, node)
        .unwrap()
}

fn property(item: ItemDefinitionData, required_type: i64, multiple: bool) -> String {
    let data = PropertyDefinitionData {
        item,
        required_type,
        value_constraints: Vec::new(),
        default_values: Vec::<Value>::new(),
        is_multiple: multiple,
        available_query_operators: Vec::new(),
        is_full_text_searchable: true,
        is_query_orderable: true,
    };
    format!("{data:?}")
}

#[test]
fn testConvertNtBase() {
    let item = |name: &str| ItemDefinitionData {
        declaring_node_type: Some(String::new()),
        name: Some(name.to_owned()),
        is_auto_created: true,
        is_mandatory: true,
        is_protected: true,
        on_parent_version: 4,
    };
    let data = convert("nt:base");
    assert_eq!(data.name, "nt:base");
    assert!(data.is_abstract);
    assert!(!data.is_mixin);
    assert!(data.is_queryable);
    assert!(data.has_orderable_child_nodes);
    assert_eq!(data.primary_item_name, None);
    assert_eq!(data.declared_super_type_names, [""; 0]);
    let properties: Vec<_> = data
        .declared_property_definitions
        .iter()
        .map(|definition| format!("{definition:?}"))
        .collect();
    assert_eq!(
        properties,
        [
            property(item("jcr:primaryType"), 7, false),
            property(item("jcr:mixinTypes"), 7, true),
        ]
    );
    assert!(data.declared_node_definitions.is_empty());
}

#[test]
fn testConvertNtUnstructured() {
    let item = |on_parent_version| ItemDefinitionData {
        declaring_node_type: Some("nt:unstructured".to_owned()),
        name: Some("*".to_owned()),
        is_auto_created: false,
        is_mandatory: false,
        is_protected: false,
        on_parent_version,
    };
    let data = convert("nt:unstructured");
    assert_eq!(data.name, "nt:unstructured");
    assert!(!data.is_abstract);
    assert!(!data.is_mixin);
    assert!(data.is_queryable);
    assert!(data.has_orderable_child_nodes);
    assert_eq!(data.primary_item_name, None);
    assert_eq!(data.declared_super_type_names, ["nt:base"]);
    let properties: Vec<_> = data
        .declared_property_definitions
        .iter()
        .map(|definition| format!("{definition:?}"))
        .collect();
    assert_eq!(properties, [property(item(1), 0, true)]);
    let node = NodeDefinitionData {
        item: item(2),
        required_primary_type_names: Some(strings(&["nt:base"])),
        default_primary_type_name: Some("nt:unstructured".to_owned()),
        allows_same_name_siblings: false,
    };
    assert_eq!(
        format!("{:?}", data.declared_node_definitions),
        format!("{:?}", [node])
    );
}
