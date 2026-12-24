//! Upstream: jackalope/jackalope tests/Jackalope/NodeType/NodeTypeManagerTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_jackalope_jackalope::node_type::{NamedNodeTypes, NodeType};
use php2rs_phpcr_phpcr::NamedIter;
use php2rs_phpcr_phpcr::node_type::{NodeTypeInterface, NodeTypeManagerInterface};

use crate::support::node_type_manager;

fn names(types: Result<NamedNodeTypes, Thrown>) -> Vec<String> {
    types.unwrap().into_iter().map(|(name, _)| name).collect()
}

#[test]
fn testGetNodeType() {
    let manager = node_type_manager();
    let node_type = manager.get_node_type("nt:file").unwrap();
    assert!((node_type.as_ref() as &dyn Any).is::<NodeType>());
    assert_eq!(node_type.get_name().as_deref(), Some("nt:file"));
    assert!(!node_type.is_abstract());
    assert!(!node_type.is_mixin());
    assert!(!node_type.has_orderable_child_nodes());
    assert!(node_type.is_queryable());
    assert_eq!(
        node_type.get_primary_item_name().as_deref(),
        Some("jcr:content")
    );
}

#[test]
fn testTypeHierarchies() {
    let manager = node_type_manager();
    let node_type = manager.get_node_type("nt:file").unwrap();
    assert_eq!(
        node_type.get_declared_supertype_names(),
        ["nt:hierarchyNode"]
    );
    assert_eq!(names(manager.get_declared_subtypes("nt:file")), [""; 0]);
    assert_eq!(names(manager.get_subtypes("nt:file")), [""; 0]);
    assert_eq!(
        names(manager.get_declared_subtypes("nt:hierarchyNode")),
        [
            "nt:file",
            "nt:folder",
            "nt:linkedFile",
            "rep:Authorizable",
            "rep:AuthorizableFolder"
        ]
    );
    assert_eq!(
        names(manager.get_subtypes("nt:hierarchyNode")),
        [
            "nt:file",
            "nt:folder",
            "nt:linkedFile",
            "rep:Authorizable",
            "rep:Group",
            "rep:User",
            "rep:AuthorizableFolder"
        ]
    );
}

#[test]
fn testHasNodeType() {
    let manager = node_type_manager();
    assert!(
        manager.has_node_type("nt:folder").unwrap(),
        "manager claimed to not know about nt:folder"
    );
    assert!(
        !manager.has_node_type("nonode").unwrap(),
        "manager claimed to know about nonode"
    );
}

#[test]
fn testCountTypeClasses() {
    let manager = node_type_manager();
    let count = |types: Result<NamedIter<Arc<dyn NodeTypeInterface>>, Thrown>| {
        types
            .unwrap()
            .map(|node_type| node_type.unwrap().1)
            .inspect(|node_type| {
                assert!((node_type.as_ref() as &dyn Any).is::<NodeType>());
            })
            .count()
    };
    assert_eq!(count(manager.get_all_node_types()), 52);
    assert_eq!(count(manager.get_primary_node_types()), 36);
    assert_eq!(count(manager.get_mixin_node_types()), 16);
}
