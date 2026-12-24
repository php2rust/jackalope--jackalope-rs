//! Upstream: jackalope/jackalope tests/Jackalope/NodeType/NodeTypeTemplateTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_jackalope_jackalope::node_type::NodeTypeTemplate;
use php2rs_phpcr_phpcr::node_type::{NodeTypeDefinitionInterface, NodeTypeManagerInterface};

use crate::support::{node_type_manager, same};

#[test]
fn testCreateNodeTypeTemplateEmpty() {
    let manager = node_type_manager();
    let template = manager.create_node_type_template(None).unwrap();

    // is empty as defined by doc
    assert_eq!(template.get_name(), None);
    assert_eq!(template.get_declared_supertype_names(), ["nt:base"]);
    assert!(!template.is_abstract());
    assert!(!template.is_mixin());
    assert!(!template.has_orderable_child_nodes());
    assert!(template.is_queryable());
    assert_eq!(template.get_primary_item_name(), None);
    assert!(template.get_declared_property_definitions().is_none());
    assert!(template.get_declared_child_node_definitions().is_none());
}

#[test]
fn testCreateNodeTypeTemplateFromDefinition() {
    let manager = node_type_manager();
    let node_type: Arc<dyn NodeTypeDefinitionInterface> = manager.get_node_type("nt:file").unwrap();
    let template = manager.create_node_type_template(Some(&node_type)).unwrap();

    assert!((template.as_ref() as &dyn Any).is::<NodeTypeTemplate>());
    assert_eq!(node_type.get_name(), template.get_name());
    assert_eq!(node_type.is_abstract(), template.is_abstract());
    assert_eq!(node_type.is_mixin(), template.is_mixin());
    assert_eq!(node_type.is_queryable(), template.is_queryable());
    assert_eq!(
        node_type.has_orderable_child_nodes(),
        template.has_orderable_child_nodes()
    );
    assert_eq!(
        node_type.get_primary_item_name(),
        template.get_primary_item_name()
    );
    assert_eq!(
        node_type.get_declared_supertype_names(),
        template.get_declared_supertype_names()
    );
    let children = node_type.get_declared_child_node_definitions().unwrap();
    let own_children = template.get_declared_child_node_definitions().unwrap();
    assert_eq!(children.len(), own_children.len());
    assert!(
        children
            .iter()
            .zip(&own_children)
            .all(|(child, own)| same(child, own))
    );
    let properties = node_type.get_declared_property_definitions().unwrap();
    let own_properties = template.get_declared_property_definitions().unwrap();
    assert_eq!(properties.len(), own_properties.len());
    assert!(
        properties
            .iter()
            .zip(&own_properties)
            .all(|(property, own)| same(property, own))
    );
}

/// Upstream puts a node type into the list of the child nodes, which PHP
/// does not check. Here the list has only definitions of child nodes.
#[test]
fn testEmptyNodeTypeTemplatesMutable() {
    let manager = node_type_manager();
    let template = manager.create_node_type_template(None).unwrap();
    let child = manager.create_node_definition_template().unwrap();
    child.set_name("test:nodetype");

    template
        .get_node_definition_templates()
        .push(Arc::clone(&child) as _);

    let children = template.get_node_definition_templates().to_vec();
    assert_eq!(children.len(), 1);
    assert!(same(&children[0], &child));
    assert_eq!(children[0].get_name().as_deref(), Some("test:nodetype"));
}

#[test]
fn testNodeTypeTemplatesMutable() {
    let manager = node_type_manager();
    let node_type: Arc<dyn NodeTypeDefinitionInterface> = manager.get_node_type("nt:file").unwrap();
    let template = manager.create_node_type_template(Some(&node_type)).unwrap();
    let child = manager.create_node_definition_template().unwrap();
    child.set_name("test:nodetype");

    let children = template.get_node_definition_templates();
    assert_eq!(children.len(), 1);
    children.push(Arc::clone(&child) as _);

    let children = template.get_node_definition_templates().to_vec();
    assert_eq!(children.len(), 2);
    assert!(same(&children[1], &child));
    assert_eq!(children[1].get_name().as_deref(), Some("test:nodetype"));
}

#[test]
fn testPropertyDefinitionTemplatesMutable() {
    let manager = node_type_manager();
    let node_type: Arc<dyn NodeTypeDefinitionInterface> = manager.get_node_type("nt:file").unwrap();
    let template = manager.create_node_type_template(Some(&node_type)).unwrap();
    let property = manager.create_property_definition_template().unwrap();
    property.set_name("test:propdef");

    template
        .get_property_definition_templates()
        .push(Arc::clone(&property) as _);

    let properties = template.get_property_definition_templates().to_vec();
    assert_eq!(properties.len(), 1);
    assert!(same(&properties[0], &property));
    assert_eq!(properties[0].get_name().as_deref(), Some("test:propdef"));
}

#[test]
fn testEmptyPropertyDefinitionTemplatesMutable() {
    let manager = node_type_manager();
    let template = manager.create_node_type_template(None).unwrap();
    let property = manager.create_property_definition_template().unwrap();
    property.set_name("test:propdef");
    assert!(template.get_declared_property_definitions().is_none());

    template
        .get_property_definition_templates()
        .push(Arc::clone(&property) as _);

    let properties = template.get_property_definition_templates().to_vec();
    assert_eq!(properties.len(), 1);
    assert!(same(&properties[0], &property));
    assert_eq!(properties[0].get_name().as_deref(), Some("test:propdef"));
}
