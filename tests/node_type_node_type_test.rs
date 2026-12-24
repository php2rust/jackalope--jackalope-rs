//! Upstream: jackalope/jackalope tests/Jackalope/NodeType/NodeTypeTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_jackalope_jackalope::node_type::{NodeDefinition, NodeType, PropertyDefinition};
use php2rs_phpcr_phpcr::PropertyType;
use php2rs_phpcr_phpcr::node_type::{NodeTypeInterface, NodeTypeManagerInterface};
use php2rs_phpcr_phpcr::version::OnParentVersionAction;

use crate::support::{NodeTypes, node_type_manager, same};

type Types = Vec<Arc<dyn NodeTypeInterface>>;

/// The types must be the objects that the manager has for these names.
#[track_caller]
fn assert_types(manager: &NodeTypes, types: &Types, names: &[&str]) {
    assert_eq!(types.len(), names.len());
    for (node_type, name) in types.iter().zip(names) {
        assert!(same(node_type, &manager.get_node_type(name).unwrap()));
    }
}

#[test]
fn testNodeGetSuperTypesMultiple() {
    let manager = node_type_manager();
    let node_type = manager.get_node_type("nt:configuration").unwrap();
    let supertypes = node_type.get_supertypes().unwrap();
    let again = node_type.get_supertypes().unwrap();
    assert_eq!(supertypes.len(), again.len());
    assert!(supertypes.iter().zip(&again).all(|(a, b)| same(a, b)));
}

#[test]
fn testNodeTypeMethods() {
    let manager = node_type_manager();
    let node_type = manager.get_node_type("nt:configuration").unwrap();
    assert_eq!(
        node_type.get_declared_supertype_names(),
        ["mix:versionable", "nt:base"]
    );
    assert_types(
        &manager,
        &node_type.get_supertypes().unwrap(),
        &[
            "mix:versionable",
            "mix:referenceable",
            "mix:simpleVersionable",
            "nt:base",
        ],
    );
    assert_types(
        &manager,
        &node_type.get_declared_supertypes().unwrap(),
        &["mix:versionable", "nt:base"],
    );
    assert!(node_type.get_declared_subtypes().unwrap().next().is_none());
    assert!(node_type.get_subtypes().unwrap().next().is_none());
    for (name, expected) in [
        ("nt:configuration", true),
        ("nt:base", true),
        ("mix:simpleVersionable", true),
        ("notanodetype", false),
    ] {
        assert_eq!(node_type.is_node_type(name).unwrap(), expected, "{name}");
    }

    let definitions = node_type.get_property_definitions().unwrap();
    let names: Vec<_> = definitions
        .iter()
        .inspect(|definition| {
            assert!((definition.as_ref() as &dyn Any).is::<PropertyDefinition>());
        })
        .map(|definition| definition.get_name().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "jcr:root",
            "jcr:predecessors",
            "jcr:configuration",
            "jcr:activity",
            "jcr:mergeFailed",
            "jcr:versionHistory",
            "jcr:baseVersion",
            "jcr:uuid",
            "jcr:isCheckedOut",
            "jcr:mixinTypes",
            "jcr:primaryType"
        ]
    );
    assert!(node_type.get_child_node_definitions().unwrap().is_empty());

    let node_type = manager.get_node_type("nt:hierarchyNode").unwrap();
    let subtypes: Vec<_> = node_type
        .get_declared_subtypes()
        .unwrap()
        .map(|subtype| subtype.unwrap().1)
        .collect();
    assert_eq!(subtypes.len(), 5);
    assert!((subtypes[0].as_ref() as &dyn Any).is::<NodeType>());
    assert_eq!(subtypes[0].get_name().as_deref(), Some("nt:file"));

    let subtypes: Vec<_> = node_type
        .get_subtypes()
        .unwrap()
        .map(|subtype| subtype.unwrap().1)
        .collect();
    assert_eq!(subtypes.len(), 7);
    assert!((subtypes[4].as_ref() as &dyn Any).is::<NodeType>());
    assert_eq!(subtypes[4].get_name().as_deref(), Some("rep:Group"));

    let node_type = manager.get_node_type("rep:PrincipalAccessControl").unwrap();
    let children = node_type.get_child_node_definitions().unwrap();
    let names: Vec<_> = children
        .iter()
        .inspect(|child| {
            assert!((child.as_ref() as &dyn Any).is::<NodeDefinition>());
        })
        .map(|child| child.get_name().unwrap())
        .collect();
    assert_eq!(names, ["rep:policy", "*", "*"]);
}

#[test]
fn testGetDefinedChildNodesAndNodeDefinitions() {
    let manager = node_type_manager();
    let node_type = manager.get_node_type("nt:folder").unwrap();
    let nodes = node_type.get_declared_child_node_definitions().unwrap();
    assert_eq!(nodes.len(), 1);
    let node = &nodes[0];
    assert!((node.as_ref() as &dyn Any).is::<NodeDefinition>());
    assert_eq!(node.get_name().as_deref(), Some("*"));
    assert_types(
        &manager,
        &node.get_required_primary_types().unwrap().unwrap(),
        &["nt:hierarchyNode"],
    );
    assert_eq!(
        node.get_required_primary_type_names().unwrap(),
        ["nt:hierarchyNode"]
    );
    assert_eq!(node.get_default_primary_type_name(), None);
    assert!(node.get_default_primary_type().unwrap().is_none());
    assert!(!node.allows_same_name_siblings());

    let node_type = manager.get_node_type("nt:file").unwrap();
    let nodes = node_type.get_declared_child_node_definitions().unwrap();
    assert_eq!(nodes.len(), 1);
    let node = &nodes[0];
    assert!((node.as_ref() as &dyn Any).is::<NodeDefinition>());
    assert_eq!(node.get_name().as_deref(), Some("jcr:content"));
    assert_types(
        &manager,
        &node.get_required_primary_types().unwrap().unwrap(),
        &["nt:base", "nt:folder"],
    );
    assert_eq!(
        node.get_required_primary_type_names().unwrap(),
        ["nt:base", "nt:folder"]
    );
    assert_eq!(node.get_default_primary_type_name(), None);
    assert!(node.get_default_primary_type().unwrap().is_none());

    // Test defaultPrimaryType
    let node_type = manager.get_node_type("nt:nodeType").unwrap();
    let nodes = node_type.get_declared_child_node_definitions().unwrap();
    assert_eq!(nodes.len(), 2);
    let node = &nodes[0];
    assert_eq!(
        node.get_default_primary_type_name().as_deref(),
        Some("nt:childNodeDefinition")
    );
    assert_types(
        &manager,
        &vec![node.get_default_primary_type().unwrap().unwrap()],
        &["nt:childNodeDefinition"],
    );
    assert!(node.allows_same_name_siblings());
}

#[test]
fn testGetDefinedPropertysAndPropertyDefinition() {
    let manager = node_type_manager();
    let node_type = manager.get_node_type("nt:file").unwrap();
    let properties = node_type.get_declared_property_definitions().unwrap();
    assert!(properties.is_empty());

    let node_type = manager.get_node_type("mix:created").unwrap();
    assert!((node_type.as_ref() as &dyn Any).is::<NodeType>());
    assert_eq!(node_type.get_name().as_deref(), Some("mix:created"));
    assert_eq!(node_type.get_declared_supertype_names(), [""; 0]);
    assert!(!node_type.is_abstract());
    assert!(node_type.is_mixin());
    assert!(!node_type.has_orderable_child_nodes());
    assert!(node_type.is_queryable());
    assert_eq!(node_type.get_primary_item_name(), None);

    // ItemDefinition
    let properties = node_type.get_declared_property_definitions().unwrap();
    assert_eq!(properties.len(), 2);
    let property = &properties[0];
    let declaring = property.get_declaring_node_type().unwrap().unwrap();
    assert!(same(&declaring, &node_type));
    assert_eq!(property.get_name().as_deref(), Some("jcr:createdBy"));
    assert!(property.is_auto_created());
    assert!(!property.is_mandatory());
    assert_eq!(
        property.get_on_parent_version(),
        OnParentVersionAction::COPY
    );
    assert!(property.is_protected());
    assert_eq!(property.get_default_values().unwrap(), [Value::Null; 0]);

    // PropertyDefinition
    assert_eq!(property.get_required_type(), PropertyType::STRING);
    assert_eq!(property.get_value_constraints(), Some(Vec::new()));
    assert!(!property.is_multiple());
    assert_eq!(
        property.get_available_query_operators(),
        [
            "jcr.operator.equal.to",
            "jcr.operator.not.equal.to",
            "jcr.operator.greater.than",
            "jcr.operator.greater.than.or.equal.to",
            "jcr.operator.less.than",
            "jcr.operator.less.than.or.equal.to",
            "jcr.operator.like"
        ]
    );
    assert!(property.is_full_text_searchable());
    assert!(property.is_query_orderable());

    let first_property = |name| {
        let node_type = manager.get_node_type(name).unwrap();
        let properties = node_type.get_declared_property_definitions().unwrap();
        Arc::clone(&properties[0])
    };
    let property = first_property("mix:versionable");
    assert_eq!(property.get_value_constraints().unwrap(), ["nt:version"]);

    let defaults = first_property("mix:simpleVersionable")
        .get_default_values()
        .unwrap();
    assert_eq!(defaults.len(), 1);
    assert!(defaults[0].identical(&Value::from("true")));
}
